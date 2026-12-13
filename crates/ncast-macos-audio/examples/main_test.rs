//! Manual smoke: start ScreenCaptureKit system playback capture for 5 seconds.
//!
//! macOS-only. Off macOS the crate exports nothing, so the guard must be an
//! inner attribute: a `#[cfg(target_os = "macos")] fn main` wrapper still lets
//! `cargo clippy --workspace --all-targets` (Linux CI) type-check the body.

#![cfg(target_os = "macos")]

fn main() {
    let result = ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
        eprintln!("MAIN AUDIO {} bytes pts={:.3}", pcm.len(), pts);
    });
    match result {
        Ok(cap) => {
            eprintln!("main capture started");
            std::thread::sleep(std::time::Duration::from_secs(5));
            drop(cap);
            eprintln!("main capture stopped");
        }
        Err(e) => eprintln!("main capture failed: {e}"),
    }
}
