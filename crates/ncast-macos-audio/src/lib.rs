//! Native macOS system playback audio capture (ScreenCaptureKit).
//!
//! This crate exposes a minimal, permission-gated system-audio-only capture
//! backed by Apple's ScreenCaptureKit (`SCStream` with `capturesAudio = YES`).
//! It never substitutes microphone input and never installs a virtual audio
//! driver. The Objective-C helper delivers interleaved S16LE PCM at the
//! requested sample rate/channel layout via a C callback.
//!
//! Building requires macOS 13+ headers and links ScreenCaptureKit. On
//! non-macOS targets this crate still exports the same API, but [`start`]
//! returns [`Error::Unavailable`] immediately. It used to be empty off macOS
//! (`#![cfg(target_os = "macos")]`), but that made the examples impossible to
//! build under `cargo clippy --workspace --all-targets` on Linux CI: an
//! example whose content is cfg'd out provides no `main` entry point (E0601).
//!
//! [`start`]: SystemAudioCapture::start

/// Errors surfaced by the native capture helper.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("system audio capture is unavailable: {0}")]
    Unavailable(String),
}

#[cfg(target_os = "macos")]
type AudioCallback =
    unsafe extern "C" fn(data: *const c_void, len: usize, pts_sec: f64, userdata: *mut c_void);

#[cfg(target_os = "macos")]
extern "C" {
    /// Begin system-audio capture. `on_audio` is invoked (on an internal
    /// dispatch queue) with interleaved S16LE PCM samples. Returns NULL on
    /// failure; the reason is written into `error_out` (caller-supplied).
    fn ncast_macos_audio_start(
        sample_rate: i32,
        channels: i32,
        on_audio: AudioCallback,
        userdata: *mut c_void,
        error_out: *mut [u8; 256],
    ) -> *mut c_void;

    /// Stop and release a capture handle returned by `ncast_macos_audio_start`.
    fn ncast_macos_audio_stop(handle: *mut c_void);
}

#[cfg(target_os = "macos")]
use std::ffi::c_void;
#[cfg(target_os = "macos")]
use std::ptr;

/// A boxed audio-receive callback.
#[cfg(target_os = "macos")]
type BoxedAudioFn = Box<dyn FnMut(&[u8], f64) + Send>;

/// Trampoline invoked by the Objective-C helper from its dispatch queue.
#[cfg(target_os = "macos")]
unsafe extern "C" fn trampoline(
    data: *const c_void,
    len: usize,
    pts_sec: f64,
    userdata: *mut c_void,
) {
    if data.is_null() || len == 0 || userdata.is_null() {
        return;
    }
    // SAFETY: the native helper passes back the pointer stored in `start`;
    // it is valid until Drop, which stops the native stream first.
    let cb = unsafe { &mut *(userdata as *mut BoxedAudioFn) };
    // SAFETY: native guarantees `data` points to `len` initialised bytes.
    let slice = unsafe { std::slice::from_raw_parts(data as *const u8, len) };
    cb(slice, pts_sec);
}

/// An active system-audio capture. Dropping (or calling [`stop`]) stops the
/// native stream, then frees the callback closure the native side references.
///
/// [`stop`]: SystemAudioCapture::stop_inner
#[cfg(target_os = "macos")]
pub struct SystemAudioCapture {
    handle: *mut c_void,
    callback: Option<*mut BoxedAudioFn>,
    stopped: bool,
}

// SAFETY: the native SCStream runs on its own dispatch queue; the handle is
// only used from stop()/Drop (guarded by `stopped`), and the callback closure
// is `Send`.
#[cfg(target_os = "macos")]
unsafe impl Send for SystemAudioCapture {}

#[cfg(target_os = "macos")]
impl SystemAudioCapture {
    /// Start capturing system playback audio.
    ///
    /// `on_audio` is invoked with interleaved S16LE PCM and its presentation
    /// timestamp (seconds). The callback runs on an internal queue and must
    /// not block.
    pub fn start<F>(sample_rate: u32, channels: u32, on_audio: F) -> Result<Self, Error>
    where
        F: FnMut(&[u8], f64) + Send + 'static,
    {
        let cb: Box<BoxedAudioFn> = Box::new(Box::new(on_audio));
        let cb_raw = Box::into_raw(cb);
        let userdata = cb_raw as *mut c_void;

        let mut error_buf = [0u8; 256];
        let handle = unsafe {
            ncast_macos_audio_start(
                sample_rate as i32,
                channels as i32,
                trampoline,
                userdata,
                &mut error_buf,
            )
        };

        if handle.is_null() {
            // Reclaim and drop the closure box.
            unsafe { drop(Box::from_raw(cb_raw)) };
            return Err(Error::Unavailable(utf8(&error_buf)));
        }

        Ok(SystemAudioCapture {
            handle,
            callback: Some(cb_raw),
            stopped: false,
        })
    }

    fn stop_inner(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        if !self.handle.is_null() {
            unsafe { ncast_macos_audio_stop(self.handle) };
            self.handle = ptr::null_mut();
        }
        if let Some(cb_raw) = self.callback.take() {
            // SAFETY: native capture has been stopped, so no callback can be
            // in flight referencing this closure.
            unsafe { drop(Box::from_raw(cb_raw)) };
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for SystemAudioCapture {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

/// Non-macOS stub: the API exists so callers (and workspace `--all-targets`
/// checks) compile everywhere, but capture is always unavailable.
#[cfg(not(target_os = "macos"))]
pub struct SystemAudioCapture {
    _private: std::convert::Infallible,
}

#[cfg(not(target_os = "macos"))]
impl SystemAudioCapture {
    /// Fails immediately: ScreenCaptureKit system audio is macOS-only.
    pub fn start<F>(_sample_rate: u32, _channels: u32, _on_audio: F) -> Result<Self, Error>
    where
        F: FnMut(&[u8], f64) + Send + 'static,
    {
        Err(Error::Unavailable(
            "ScreenCaptureKit system audio capture requires macOS".to_owned(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn utf8(buf: &[u8; 256]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Tightly packed BGRA frame from the native screen stream.
#[derive(Debug)]
pub struct ScreenFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub pts_sec: f64,
}

#[cfg(any(target_os = "macos", test))]
fn pack_screen_rows(data: &[u8], width: u32, height: u32, stride: usize) -> Option<Vec<u8>> {
    let row = (width as usize).checked_mul(4)?;
    let height = height as usize;
    if row == 0 || height == 0 || stride < row || data.len() < stride.checked_mul(height)? {
        return None;
    }
    let size = row.checked_mul(height)?;
    if size > 128 * 1024 * 1024 {
        return None;
    }
    let mut packed = Vec::with_capacity(size);
    for line in data.chunks_exact(stride).take(height) {
        packed.extend_from_slice(&line[..row]);
    }
    Some(packed)
}

#[cfg(target_os = "macos")]
type VideoCallback = unsafe extern "C" fn(*const c_void, usize, u32, u32, usize, f64, *mut c_void);
#[cfg(target_os = "macos")]
type BoxedVideoFn = Box<dyn FnMut(Result<ScreenFrame, Error>) + Send>;

#[cfg(target_os = "macos")]
extern "C" {
    fn ncast_macos_video_start(
        width: u32,
        height: u32,
        fps: u32,
        callback: VideoCallback,
        userdata: *mut c_void,
        error_out: *mut [u8; 256],
    ) -> *mut c_void;
    fn ncast_macos_video_stop(handle: *mut c_void);
}

#[cfg(target_os = "macos")]
unsafe extern "C" fn video_trampoline(
    data: *const c_void,
    len: usize,
    width: u32,
    height: u32,
    stride: usize,
    pts_sec: f64,
    userdata: *mut c_void,
) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: native retains the locked pixel buffer for this callback and
    // serializes callbacks with teardown before releasing userdata.
    let cb = unsafe { &mut *userdata.cast::<BoxedVideoFn>() };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if data.is_null() {
            cb(Err(Error::Unavailable(
                "ScreenCaptureKit stream stopped".into(),
            )));
        } else if pts_sec.is_finite() && len > 0 && len <= 128 * 1024 * 1024 {
            let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), len) };
            if let Some(bgra) = pack_screen_rows(bytes, width, height, stride) {
                cb(Ok(ScreenFrame {
                    width,
                    height,
                    bgra,
                    pts_sec,
                }));
            }
        }
    }));
}

#[cfg(target_os = "macos")]
pub struct ScreenVideoCapture {
    handle: *mut c_void,
    callback: *mut BoxedVideoFn,
}

// SAFETY: the native stream serializes its callbacks and stop operation.
#[cfg(target_os = "macos")]
unsafe impl Send for ScreenVideoCapture {}

#[cfg(target_os = "macos")]
impl ScreenVideoCapture {
    pub fn start<F>(width: u32, height: u32, fps: u32, callback: F) -> Result<Self, Error>
    where
        F: FnMut(Result<ScreenFrame, Error>) + Send + 'static,
    {
        if !(1..=240).contains(&fps) || width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Err(Error::Unavailable(
                "invalid screen capture dimensions or FPS".into(),
            ));
        }
        let callback: Box<BoxedVideoFn> = Box::new(Box::new(callback));
        let callback = Box::into_raw(callback);
        let mut error = [0u8; 256];
        let handle = unsafe {
            ncast_macos_video_start(
                width,
                height,
                fps,
                video_trampoline,
                callback.cast(),
                &mut error,
            )
        };
        if handle.is_null() {
            unsafe { drop(Box::from_raw(callback)) };
            return Err(Error::Unavailable(utf8(&error)));
        }
        Ok(Self { handle, callback })
    }
}

#[cfg(target_os = "macos")]
impl Drop for ScreenVideoCapture {
    fn drop(&mut self) {
        unsafe {
            ncast_macos_video_stop(self.handle);
            drop(Box::from_raw(self.callback));
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub struct ScreenVideoCapture {
    _private: std::convert::Infallible,
}

#[cfg(not(target_os = "macos"))]
impl ScreenVideoCapture {
    pub fn start<F>(_width: u32, _height: u32, _fps: u32, _callback: F) -> Result<Self, Error>
    where
        F: FnMut(Result<ScreenFrame, Error>) + Send + 'static,
    {
        Err(Error::Unavailable("ScreenCaptureKit requires macOS".into()))
    }
}

#[cfg(test)]
mod screen_tests {
    use super::pack_screen_rows;

    #[test]
    fn removes_padding_without_losing_pixels() {
        let source = [1, 2, 3, 4, 99, 99, 5, 6, 7, 8, 99, 99];
        assert_eq!(
            pack_screen_rows(&source, 1, 2, 6),
            Some(vec![1, 2, 3, 4, 5, 6, 7, 8])
        );
        assert!(pack_screen_rows(&source[..11], 1, 2, 6).is_none());
        assert!(pack_screen_rows(&source, 2, 2, 6).is_none());
    }
}
