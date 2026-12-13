#![cfg(target_os = "linux")]

//! Native Wayland full-output capture for wlroots-based compositors that
//! advertise `zwlr_screencopy_manager_v1` (Nuxel/Phoc and similar).
//!
//! This capture path connects to the active
//! compositor as the normal graphical user and copies a whole output through
//! the wlroots screencopy protocol. It never uses XWayland, never synthesises
//! a screen and never falls back to a non-existent PipeWire node. If the
//! compositor does not advertise the screencopy manager, capture fails loudly
//! instead of substituting media.
//!
//! # Safety
//!
//! Unsafe code includes a bounded `poll` call and the shared-memory mapping used
//! to read pixels the compositor has written into a memfd-backed `wl_shm`
//! pool. Each mapping is created after the memfd is sized, is never resized,
//! and is dropped before the backing memfd is closed, so the `unsafe` contract
//! of `memmap2::MmapOptions::map` is upheld.

use std::os::unix::io::{AsFd, AsRawFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use wayland_client::protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool};
use wayland_client::{delegate_noop, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
};

/// Error type for capture failures.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("wayland: {0}")]
    Wayland(String),
    #[error("no such output: {0}")]
    NoSuchOutput(String),
    #[error("frame copy failed")]
    FrameFailed,
    #[error("capture stopped")]
    Stopped,
}

/// Packed 32-bit pixel formats the compositor may deliver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Blue, Green, Red, unused-alpha byte order (little-endian XRGB8888).
    Bgrx,
    /// Blue, Green, Red, alpha byte order (little-endian ARGB8888).
    Bgra,
    /// Red, Green, Blue, unused-alpha byte order (little-endian XBGR8888).
    Rgbx,
    /// Red, Green, Blue, alpha byte order (little-endian ABGR8888).
    Rgba,
    /// Any other packed 32-bit layout; treated as BGRx (opaque alpha).
    Unknown,
}

impl PixelFormat {
    /// A GStreamer-friendly raw-video format string for this layout.
    pub fn gst_format(&self) -> &'static str {
        match self {
            PixelFormat::Bgrx | PixelFormat::Bgra => "BGRx",
            PixelFormat::Rgbx | PixelFormat::Rgba => "RGBx",
            PixelFormat::Unknown => "BGRx",
        }
    }
}

/// A captured frame in the compositor's packed 32-bit format.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PixelFormat,
    pub data: Vec<u8>,
    pub tv_nsec: u32,
    pub tv_sec_hi: u32,
    pub tv_sec_lo: u32,
}

enum CaptureResult {
    Pending,
    Ready,
    Failed,
}

/// Single-owner state driven by the wayland event queue.
struct State {
    shm: Option<wl_shm::WlShm>,
    manager: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1>,
    outputs: Vec<(String, wl_output::WlOutput)>,
    frame_obj: Option<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1>,
    pool: Option<wl_shm_pool::WlShmPool>,
    buffer: Option<wl_buffer::WlBuffer>,
    _memfd: Option<memfd::Memfd>,
    map: Option<memmap2::Mmap>,
    width: u32,
    height: u32,
    stride: u32,
    format: wl_shm::Format,
    result: CaptureResult,
    y_invert: bool,
    tv_nsec: u32,
    tv_sec_hi: u32,
    tv_sec_lo: u32,
}

/// A capture handle. Call [`ScreenCapture::next_frame`] repeatedly to obtain
/// one output frame at a time.
pub struct ScreenCapture {
    conn: Connection,
    queue: wayland_client::EventQueue<State>,
    state: State,
    target_id: Option<wayland_client::backend::ObjectId>,
    output_name: Option<String>,
    stop: Arc<AtomicBool>,
}

impl ScreenCapture {
    /// Connect to the compositor and resolve a target output (`None` = first).
    pub fn connect(output_name: Option<String>) -> Result<Self, Error> {
        let conn =
            Connection::connect_to_env().map_err(|e| Error::Wayland(format!("connect: {e}")))?;
        let queue = conn.new_event_queue::<State>();
        let state = State {
            shm: None,
            manager: None,
            outputs: Vec::new(),
            frame_obj: None,
            pool: None,
            buffer: None,
            _memfd: None,
            map: None,
            width: 0,
            height: 0,
            stride: 0,
            format: wl_shm::Format::Argb8888,
            result: CaptureResult::Pending,
            y_invert: false,
            tv_nsec: 0,
            tv_sec_hi: 0,
            tv_sec_lo: 0,
        };
        let mut cap = ScreenCapture {
            conn,
            queue,
            state,
            target_id: None,
            output_name,
            stop: Arc::new(AtomicBool::new(false)),
        };
        {
            let qh = cap.queue.handle();
            cap.conn.display().get_registry(&qh, ());
        }
        cap.queue
            .roundtrip(&mut cap.state)
            .map_err(|e| Error::Wayland(format!("roundtrip: {e}")))?;

        cap.queue
            .roundtrip(&mut cap.state)
            .map_err(|e| Error::Wayland(format!("output discovery: {e}")))?;

        if cap.state.shm.is_none() {
            return Err(Error::Wayland("compositor did not advertise wl_shm".into()));
        }
        if cap.state.manager.is_none() {
            return Err(Error::Wayland(
                "compositor did not advertise zwlr_screencopy_manager_v1".into(),
            ));
        }
        if cap.state.outputs.is_empty() {
            return Err(Error::Wayland("compositor advertised no outputs".into()));
        }

        let id = match cap.output_name.as_deref() {
            Some(name) => cap
                .state
                .outputs
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, o)| o.id())
                .ok_or_else(|| {
                    let known: Vec<&str> =
                        cap.state.outputs.iter().map(|(n, _)| n.as_str()).collect();
                    Error::NoSuchOutput(format!("{name:?} (available {known:?})"))
                })?,
            None => cap.state.outputs[0].1.id(),
        };
        cap.target_id = Some(id);
        Ok(cap)
    }

    /// The first advertised output name (useful for diagnostics).
    pub fn output_names(&self) -> Vec<&str> {
        self.state.outputs.iter().map(|(n, _)| n.as_str()).collect()
    }

    /// Request and await exactly one frame.
    pub fn next_frame(&mut self) -> Result<Frame, Error> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(Error::Stopped);
        }
        let target_id = self.target_id.clone().ok_or(Error::Stopped)?;
        let target = self
            .state
            .outputs
            .iter()
            .find(|(_, o)| o.id() == target_id)
            .map(|(_, o)| o.clone())
            .ok_or(Error::Stopped)?;

        self.state.result = CaptureResult::Pending;
        self.state.frame_obj = None;
        self.state.pool = None;
        self.state.width = 0;
        self.state.height = 0;
        self.state.stride = 0;
        self.state.y_invert = false;
        self.state.tv_nsec = 0;
        self.state.tv_sec_hi = 0;
        self.state.tv_sec_lo = 0;

        let manager = self.state.manager.as_ref().expect("manager bound").clone();
        let qh = self.queue.handle();
        let frame = manager.capture_output(1, &target, &qh, ());
        self.state.frame_obj = Some(frame);

        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(Error::Stopped);
            }
            if !matches!(self.state.result, CaptureResult::Pending) {
                break;
            }
            self.queue
                .dispatch_pending(&mut self.state)
                .map_err(|e| Error::Wayland(format!("dispatch: {e}")))?;
            if !matches!(self.state.result, CaptureResult::Pending) {
                continue;
            }
            self.conn
                .flush()
                .map_err(|e| Error::Wayland(format!("flush: {e}")))?;
            if let Some(guard) = self.queue.prepare_read() {
                let mut fd = libc::pollfd {
                    fd: guard.connection_fd().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: fd points to one initialized pollfd for this call.
                let ready = unsafe { libc::poll(&mut fd, 1, 100) };
                if ready > 0 {
                    guard
                        .read()
                        .map_err(|e| Error::Wayland(format!("read: {e}")))?;
                } else if ready < 0
                    && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                {
                    return Err(Error::Wayland(std::io::Error::last_os_error().to_string()));
                }
            }
        }

        self.state.release_frame();
        match self.state.result {
            CaptureResult::Failed => Err(Error::FrameFailed),
            CaptureResult::Ready => {
                let data = match self.state.map.as_ref() {
                    Some(m) => pack_rows(
                        m,
                        self.state.width,
                        self.state.height,
                        self.state.stride,
                        self.state.y_invert,
                    )?,
                    None => return Err(Error::Wayland("no mapped frame buffer".into())),
                };
                let format = match self.state.format {
                    wl_shm::Format::Xbgr8888 => PixelFormat::Rgbx,
                    wl_shm::Format::Abgr8888 => PixelFormat::Rgba,
                    wl_shm::Format::Xrgb8888 => PixelFormat::Bgrx,
                    wl_shm::Format::Argb8888 => PixelFormat::Bgra,
                    _ => return Err(Error::Wayland("unsupported pixel format".into())),
                };
                let frame = Frame {
                    width: self.state.width,
                    height: self.state.height,
                    stride: self.state.width * 4,
                    format,
                    data,
                    tv_nsec: self.state.tv_nsec,
                    tv_sec_hi: self.state.tv_sec_hi,
                    tv_sec_lo: self.state.tv_sec_lo,
                };
                self.state.frame_obj = None;
                self.state.pool = None;
                Ok(frame)
            }
            CaptureResult::Pending => Err(Error::Wayland("capture ended without result".into())),
        }
    }

    /// Most recently negotiated dimensions.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.state.width, self.state.height)
    }

    /// Request the capture stop.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        self.stop();
        self.state.release_frame();
        let _ = self.conn.flush();
    }
}

delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);

impl State {
    fn release_frame(&mut self) {
        if let Some(frame) = self.frame_obj.take() {
            frame.destroy();
        }
        if let Some(buffer) = self.buffer.take() {
            buffer.destroy();
        }
        if let Some(pool) = self.pool.take() {
            pool.destroy();
        }
    }
    fn begin_shm(&mut self, qh: &QueueHandle<Self>) {
        let width = self.width;
        let height = self.height;
        let stride = self.stride;
        let format = self.format;
        let size = stride as usize * height as usize;

        // Create the shared memfd and its mapping only once, then reuse them
        // for every frame. Recreating an O_TMPFILE/tmpfs backing every frame
        // eventually faults (SIGBUS) on this kernel once the anonymous file
        // pages are reclaimed under sustained capture.
        if size == 0 || size > i32::MAX as usize || stride < width.saturating_mul(4) {
            self.result = CaptureResult::Failed;
            return;
        }
        if self.map.as_ref().map(|m| m.len()) != Some(size) {
            self.map = None;
            self._memfd = None;
            let memfd = match memfd::MemfdOptions::default()
                .close_on_exec(true)
                .allow_sealing(true)
                .create("ncast-screen")
            {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[screencopy] memfd_create failed: {e}");
                    self.result = CaptureResult::Failed;
                    return;
                }
            };
            if let Err(e) = memfd.as_file().set_len(size as u64) {
                eprintln!("[screencopy] memfd set_len({size}) failed: {e}");
                self.result = CaptureResult::Failed;
                return;
            }
            // SAFETY: the memfd is sized exactly `size`, never resized, and the
            // mapping is dropped (at capture teardown) before the memfd fd. The
            // compositor writes through its own mapping of the same fd.
            let map = match unsafe { memmap2::MmapOptions::new().map(&memfd) } {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[screencopy] mmap failed: {e}");
                    self.result = CaptureResult::Failed;
                    return;
                }
            };
            self.map = Some(map);
            self._memfd = Some(memfd);
        }
        let memfd = match self._memfd.as_ref() {
            Some(m) => m,
            None => {
                self.result = CaptureResult::Failed;
                return;
            }
        };
        let shm = match self.shm.as_ref() {
            Some(s) => s,
            None => {
                eprintln!("[screencopy] shm not bound in begin_shm");
                self.result = CaptureResult::Failed;
                return;
            }
        };
        let pool = shm.create_pool(memfd.as_file().as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride as i32,
            format,
            qh,
            (),
        );
        let frame = match self.frame_obj.as_ref() {
            Some(f) => f,
            None => {
                eprintln!("[screencopy] frame_obj missing in begin_shm");
                self.result = CaptureResult::Failed;
                return;
            }
        };
        frame.copy(&buffer);

        self.buffer = Some(buffer);
        self.pool = Some(pool);
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        reg: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_shm" => {
                    state.shm = Some(reg.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "zwlr_screencopy_manager_v1" => {
                    state.manager = Some(
                        reg.bind::<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1, _, _>(
                            name,
                            version.min(3),
                            qh,
                            (),
                        ),
                    );
                }
                "wl_output" => {
                    let obj = reg.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.push((String::new(), obj));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            if let Some(t) = state
                .outputs
                .iter_mut()
                .find(|(_, o)| o.id() == output.id())
            {
                t.0 = name;
            }
        }
    }
}

impl Dispatch<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
        _: <zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        state: &mut Self,
        _frame: &zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
        event: <zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use zwlr_screencopy_frame_v1::Event;
        match event {
            Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                let format = match format.into_result() {
                    Ok(f) => f,
                    Err(_) => {
                        state.result = CaptureResult::Failed;
                        return;
                    }
                };
                state.width = width;
                state.height = height;
                state.stride = stride;
                state.format = format;
                state.begin_shm(qh);
            }
            Event::Ready {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => {
                state.tv_sec_hi = tv_sec_hi;
                state.tv_sec_lo = tv_sec_lo;
                state.tv_nsec = tv_nsec;
                state.result = CaptureResult::Ready;
            }
            Event::Flags { flags } => {
                state.y_invert = flags
                    .into_result()
                    .map(|f| f.contains(zwlr_screencopy_frame_v1::Flags::YInvert))
                    .unwrap_or(false);
            }
            Event::Failed => {
                eprintln!("[screencopy] compositor sent frame Failed event");
                state.result = CaptureResult::Failed;
            }
            _ => {}
        }
    }
}

/// Convenience: drive the capture in a background thread emitting frames to a
/// bounded channel, for feeding into a GStreamer `appsrc`.
pub fn spawn_capture(
    output_name: Option<String>,
) -> Result<
    (
        std::sync::mpsc::Receiver<Result<Frame, Error>>,
        CaptureHandle,
    ),
    Error,
> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Frame, Error>>(2);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let handle = std::thread::Builder::new()
        .name("ncast-screen".into())
        .spawn(move || {
            let mut cap = match ScreenCapture::connect(output_name) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            cap.stop = stop_thread.clone();
            while !stop_thread.load(Ordering::SeqCst) {
                match cap.next_frame() {
                    Ok(frame) => {
                        if matches!(
                            tx.try_send(Ok(frame)),
                            Err(std::sync::mpsc::TrySendError::Disconnected(_))
                        ) {
                            break;
                        }
                    }
                    Err(Error::Stopped) => break,
                    Err(e) => {
                        let _ = tx.try_send(Err(e));
                        break;
                    }
                }
            }
            cap.stop();
        })
        .map_err(|e| Error::Wayland(format!("spawn: {e}")))?;
    Ok((
        rx,
        CaptureHandle {
            stop,
            _handle: Mutex::new(Some(handle)),
        },
    ))
}

/// Owned handle to a background capture thread.
pub struct CaptureHandle {
    stop: Arc<AtomicBool>,
    _handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl CaptureHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop();
        if let Some(h) = self._handle.lock().unwrap().take() {
            let _ = h.join();
        }
    }
}

fn pack_rows(
    data: &[u8],
    width: u32,
    height: u32,
    stride: u32,
    inverted: bool,
) -> Result<Vec<u8>, Error> {
    let row = (width as usize).checked_mul(4).ok_or(Error::FrameFailed)?;
    let length = (stride as usize)
        .checked_mul(height as usize)
        .ok_or(Error::FrameFailed)?;
    if row == 0 || height == 0 || row > stride as usize || length > data.len() {
        return Err(Error::FrameFailed);
    }
    let mut packed = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        let source_y = if inverted { height as usize - 1 - y } else { y };
        let offset = source_y * stride as usize;
        packed.extend_from_slice(&data[offset..offset + row]);
    }
    Ok(packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_and_inverted_rows_are_packed_without_padding() {
        let source = [1, 2, 3, 4, 99, 99, 99, 99, 5, 6, 7, 8, 99, 99, 99, 99];
        assert_eq!(
            pack_rows(&source, 1, 2, 8, false).unwrap(),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(
            pack_rows(&source, 1, 2, 8, true).unwrap(),
            [5, 6, 7, 8, 1, 2, 3, 4]
        );
    }

    #[test]
    fn malformed_frame_layout_is_rejected() {
        assert!(pack_rows(&[0; 8], 2, 1, 4, false).is_err());
        assert!(pack_rows(&[0; 8], 1, 3, 4, false).is_err());
        assert!(pack_rows(&[], 0, 0, 0, false).is_err());
    }
}

// ---------------------------------------------------------------------------
// DMA-BUF export capture path (zwlr_export_dmabuf_manager_v1).
//
// Phoc advertises `zwlr_export_dmabuf_manager_v1` (and `zwp_linux_dmabuf_v1`
// with LINEAR-only modifiers). This path obtains the compositor's GPU scanout
// buffer as DMA-BUF file descriptors directly, avoiding the wl_shm copy that
// `zwlr_screencopy` performs. Because GStreamer on stock Nuxel is built without
// the dmabuf allocator (no `memory:DMABuf` support) and software VP8/H.264
// encoders are the only available encoders, the LINEAR DMA-BUF is still mapped
// read-only and converted to a packed RGB frame for the encoder. That removes
// the compositor-side SHM copy at the capture boundary but does NOT make the
// encode stage zero-copy; the distinction is reported truthfully upstream.
// ---------------------------------------------------------------------------

use wayland_protocols_wlr::export_dmabuf::v1::client::{
    zwlr_export_dmabuf_frame_v1, zwlr_export_dmabuf_manager_v1,
};

/// A DMA-BUF export capture handle. Obtained from `DmaBufCapture::connect`.
pub struct DmaBufCapture {
    conn: Connection,
    queue: wayland_client::EventQueue<DmaBufState>,
    state: DmaBufState,
    target_id: Option<wayland_client::backend::ObjectId>,
    output_name: Option<String>,
    stop: Arc<AtomicBool>,
}

struct DmaBufState {
    shm: Option<wl_shm::WlShm>,
    dmabuf_advertised: bool,
    manager: Option<zwlr_export_dmabuf_manager_v1::ZwlrExportDmabufManagerV1>,
    outputs: Vec<(String, wl_output::WlOutput)>,
    frame_obj: Option<zwlr_export_dmabuf_frame_v1::ZwlrExportDmabufFrameV1>,
    fds: Vec<std::os::unix::io::OwnedFd>,
    planes: Vec<PlaneInfo>,
    width: u32,
    height: u32,
    format: u32,
    modifier: u64,
    flags: u32,
    result: CaptureResult,
    tv_nsec: u32,
    tv_sec_hi: u32,
    tv_sec_lo: u32,
    _map: Option<memmap2::Mmap>,
    _memfd: Option<memfd::Memfd>,
}

/// Per-plane metadata for a DMA-BUF export frame.
struct PlaneInfo {
    fd: std::os::unix::io::OwnedFd,
    offset: u32,
    stride: u32,
    #[allow(dead_code)]
    size: u32,
    #[allow(dead_code)]
    plane_index: u32,
}

impl DmaBufCapture {
    /// Connect to the compositor and resolve a target output.
    pub fn connect(output_name: Option<String>) -> Result<Self, Error> {
        let conn =
            Connection::connect_to_env().map_err(|e| Error::Wayland(format!("connect: {e}")))?;
        let queue = conn.new_event_queue::<DmaBufState>();
        let state = DmaBufState {
            shm: None,
            dmabuf_advertised: false,
            manager: None,
            outputs: Vec::new(),
            frame_obj: None,
            fds: Vec::new(),
            planes: Vec::new(),
            width: 0,
            height: 0,
            format: 0,
            modifier: 0,
            flags: 0,
            result: CaptureResult::Pending,
            tv_nsec: 0,
            tv_sec_hi: 0,
            tv_sec_lo: 0,
            _map: None,
            _memfd: None,
        };
        let mut cap = DmaBufCapture {
            conn,
            queue,
            state,
            target_id: None,
            output_name,
            stop: Arc::new(AtomicBool::new(false)),
        };
        {
            let qh = cap.queue.handle();
            cap.conn.display().get_registry(&qh, ());
        }
        cap.queue
            .roundtrip(&mut cap.state)
            .map_err(|e| Error::Wayland(format!("roundtrip: {e}")))?;
        cap.queue
            .roundtrip(&mut cap.state)
            .map_err(|e| Error::Wayland(format!("output discovery: {e}")))?;

        if cap.state.manager.is_none() {
            return Err(Error::Wayland(
                "compositor did not advertise zwlr_export_dmabuf_manager_v1".into(),
            ));
        }
        if cap.state.outputs.is_empty() {
            return Err(Error::Wayland("compositor advertised no outputs".into()));
        }

        let id = match cap.output_name.as_deref() {
            Some(name) => cap
                .state
                .outputs
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, o)| o.id())
                .ok_or_else(|| Error::NoSuchOutput(format!("{name:?}")))?,
            None => cap.state.outputs[0].1.id(),
        };
        cap.target_id = Some(id);
        Ok(cap)
    }

    /// Request and await exactly one DMABUF frame, mapping LINEAR planes to CPU.
    pub fn next_frame(&mut self) -> Result<Frame, Error> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(Error::Stopped);
        }
        let target_id = self.target_id.clone().ok_or(Error::Stopped)?;
        let target = self
            .state
            .outputs
            .iter()
            .find(|(_, o)| o.id() == target_id)
            .map(|(_, o)| o.clone())
            .ok_or(Error::Stopped)?;

        // Reset per-frame state.
        self.state.result = CaptureResult::Pending;
        self.state.frame_obj = None;
        self.state.fds.clear();
        self.state.planes.clear();
        self.state.width = 0;
        self.state.height = 0;
        self.state.format = 0;
        self.state.modifier = 0;
        self.state.flags = 0;
        self.state.tv_nsec = 0;
        self.state.tv_sec_hi = 0;
        self.state.tv_sec_lo = 0;

        let manager = self.state.manager.as_ref().expect("manager bound").clone();
        let qh = self.queue.handle();
        // overlay_cursor = 1 to include the cursor in the exported frame.
        let frame = manager.capture_output(1, &target, &qh, ());
        self.state.frame_obj = Some(frame);

        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(Error::Stopped);
            }
            if !matches!(self.state.result, CaptureResult::Pending) {
                break;
            }
            self.queue
                .dispatch_pending(&mut self.state)
                .map_err(|e| Error::Wayland(format!("dispatch: {e}")))?;
            if !matches!(self.state.result, CaptureResult::Pending) {
                continue;
            }
            self.conn
                .flush()
                .map_err(|e| Error::Wayland(format!("flush: {e}")))?;
            if let Some(guard) = self.queue.prepare_read() {
                let mut fd = libc::pollfd {
                    fd: guard.connection_fd().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: fd points to one initialized pollfd for this call.
                let ready = unsafe { libc::poll(&mut fd, 1, 100) };
                if ready > 0 {
                    guard
                        .read()
                        .map_err(|e| Error::Wayland(format!("read: {e}")))?;
                } else if ready < 0
                    && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                {
                    return Err(Error::Wayland(std::io::Error::last_os_error().to_string()));
                }
            }
        }

        match self.state.result {
            CaptureResult::Failed => Err(Error::FrameFailed),
            CaptureResult::Ready => {
                let width = self.state.width;
                let height = self.state.height;
                let stride = self
                    .state
                    .planes
                    .first()
                    .map(|p| p.stride)
                    .unwrap_or(width.saturating_mul(4));
                // Map the first plane (single RGB buffer) from its DMA-BUF fd.
                let data = self.map_rgb_bytes(width, height, stride)?;
                let format = drm_format_to_pixel(self.state.format);
                Ok(Frame {
                    width,
                    height,
                    stride,
                    format,
                    data,
                    tv_nsec: self.state.tv_nsec,
                    tv_sec_hi: self.state.tv_sec_hi,
                    tv_sec_lo: self.state.tv_sec_lo,
                })
            }
            CaptureResult::Pending => Err(Error::Wayland("capture ended without result".into())),
        }
    }

    /// Map the exported LINEAR DMA-BUF plane and produce packed RGB bytes.
    /// The compositor exports a single RGB24/RGB32 buffer for this output; the
    /// LINEAR modifier makes the buffer CPU-readable via mmap.
    fn map_rgb_bytes(&mut self, width: u32, height: u32, stride: u32) -> Result<Vec<u8>, Error> {
        let plane = self
            .state
            .planes
            .first()
            .ok_or_else(|| Error::Wayland("compositor exported no DMA-BUF plane".into()))?;
        // Borrow the fd and mmap it read-only. The DMA-BUF remains owned by the
        // compositor; we only read it. Ownership of the `OwnedFd` stays in the
        // state until the next frame (mirroring the SHM path's reuse).
        let raw_fd = plane.fd.as_raw_fd();
        let offset = plane.offset as usize;
        let size = (stride as usize).saturating_mul(height as usize);
        if size == 0 || size > i32::MAX as usize {
            return Err(Error::Wayland("invalid DMA-BUF size".into()));
        }
        // SAFETY: the fd is a valid DMA-BUF that remains open for the duration
        // of the mapping; the mapping is dropped before the fd is closed (state
        // owns fds until the next frame, after this map is dropped).
        let map = unsafe { memmap2::MmapOptions::new().len(offset + size).map(raw_fd) }
            .map_err(|e| Error::Wayland(format!("mmap DMA-BUF: {e}")))?;
        if map.len() < offset + size {
            return Err(Error::Wayland(
                "DMA-BUF mapping shorter than expected".into(),
            ));
        }
        let mapped = &map[offset..offset + size];
        let packed = pack_rows(mapped, width, height, stride, false)?;
        drop(map);
        Ok(packed)
    }
}

fn drm_format_to_pixel(fourcc: u32) -> PixelFormat {
    // DRM_FORMAT (little-endian fourcc) -> PixelFormat.
    // XR24 == XRGB8888, AR24 == ARGB8888, XB24 == XBGR8888, AB24 == ABGR8888.
    match fourcc {
        0x34325258 => PixelFormat::Bgrx, // XR24 (XRGB8888, little-endian bytes B,G,R,X)
        0x34325241 => PixelFormat::Bgra, // AR24 (ARGB8888)
        0x34324258 => PixelFormat::Rgbx, // XB24 (XBGR8888)
        0x34324241 => PixelFormat::Rgba, // AB24 (ABGR8888)
        _ => PixelFormat::Unknown,
    }
}

impl Drop for DmaBufCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.state.release_frame();
        let _ = self.conn.flush();
    }
}

impl DmaBufState {
    fn release_frame(&mut self) {
        if let Some(frame) = self.frame_obj.take() {
            frame.destroy();
        }
        self.fds.clear();
        self.planes.clear();
    }
}

delegate_noop!(DmaBufState: ignore wl_shm::WlShm);
delegate_noop!(DmaBufState: ignore zwlr_export_dmabuf_manager_v1::ZwlrExportDmabufManagerV1);

impl Dispatch<wl_registry::WlRegistry, ()> for DmaBufState {
    fn event(
        state: &mut Self,
        reg: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_shm" => {
                    state.shm = Some(reg.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "zwp_linux_dmabuf_v1" => {
                    // Detect (but do not bind) linux-dmabuf; the export path
                    // only consumes FDs, it never allocates buffers.
                    state.dmabuf_advertised = true;
                }
                "zwlr_export_dmabuf_manager_v1" => {
                    state.manager = Some(
                        reg.bind::<zwlr_export_dmabuf_manager_v1::ZwlrExportDmabufManagerV1, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                }
                "wl_output" => {
                    let obj = reg.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.push((String::new(), obj));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for DmaBufState {
    fn event(
        state: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            if let Some(t) = state
                .outputs
                .iter_mut()
                .find(|(_, o)| o.id() == output.id())
            {
                t.0 = name;
            }
        }
    }
}

impl Dispatch<zwlr_export_dmabuf_frame_v1::ZwlrExportDmabufFrameV1, ()> for DmaBufState {
    fn event(
        state: &mut Self,
        _frame: &zwlr_export_dmabuf_frame_v1::ZwlrExportDmabufFrameV1,
        event: <zwlr_export_dmabuf_frame_v1::ZwlrExportDmabufFrameV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_export_dmabuf_frame_v1::Event;
        match event {
            Event::Frame {
                width,
                height,
                offset_x: _,
                offset_y: _,
                buffer_flags,
                flags,
                format,
                mod_high,
                mod_low,
                num_objects: _,
            } => {
                state.width = width;
                state.height = height;
                state.format = format;
                state.modifier = ((mod_high as u64) << 32) | mod_low as u64;
                state.flags = buffer_flags;
                let _ = flags;
            }
            Event::Object {
                index: _,
                fd,
                size,
                offset,
                stride,
                plane_index,
            } => {
                state.planes.push(PlaneInfo {
                    fd,
                    offset,
                    stride,
                    size,
                    plane_index,
                });
            }
            Event::Ready {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => {
                state.tv_sec_hi = tv_sec_hi;
                state.tv_sec_lo = tv_sec_lo;
                state.tv_nsec = tv_nsec;
                state.result = CaptureResult::Ready;
            }
            Event::Cancel { reason } => {
                eprintln!("[export-dmabuf] compositor cancelled capture ({reason:?})");
                state.result = CaptureResult::Failed;
            }
            _ => {}
        }
    }
}

/// Convenience: drive DMA-BUF export capture in a background thread.
/// Prefer this only when the compositor advertises `zwlr_export_dmabuf`.
pub fn spawn_dmabuf_capture(
    output_name: Option<String>,
) -> Result<
    (
        std::sync::mpsc::Receiver<Result<Frame, Error>>,
        CaptureHandle,
    ),
    Error,
> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Frame, Error>>(2);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let handle = std::thread::Builder::new()
        .name("ncast-dmabuf-screen".into())
        .spawn(move || {
            let mut cap = match DmaBufCapture::connect(output_name) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.try_send(Err(e));
                    return;
                }
            };
            cap.stop = stop_thread.clone();
            while !stop_thread.load(Ordering::SeqCst) {
                match cap.next_frame() {
                    Ok(frame) => {
                        if matches!(
                            tx.try_send(Ok(frame)),
                            Err(std::sync::mpsc::TrySendError::Disconnected(_))
                        ) {
                            break;
                        }
                    }
                    Err(Error::Stopped) => break,
                    Err(e) => {
                        let _ = tx.try_send(Err(e));
                        break;
                    }
                }
            }
            cap.stop.store(true, Ordering::SeqCst);
        })
        .map_err(|e| Error::Wayland(format!("spawn: {e}")))?;
    Ok((
        rx,
        CaptureHandle {
            stop,
            _handle: Mutex::new(Some(handle)),
        },
    ))
}
