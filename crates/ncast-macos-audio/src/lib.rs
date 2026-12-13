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
