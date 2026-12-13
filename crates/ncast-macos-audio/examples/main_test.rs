//! Manual smoke: start ScreenCaptureKit system playback capture for 5 seconds.
//!
//! The crate now exports the same API on every host (returning an error off
//! macOS), so this example builds under `cargo clippy --workspace --all-targets`
//! on Linux CI and simply reports "unavailable" there.

fn main() {
    let result = ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
        eprintln!("MAIN AUDIO {} bytes pts={:.3}", pcm.len(), pts);
    });
    match result {
        Ok(_cap) => {
            // Hold the capture alive for 5 seconds, then release it. Not
            // `drop(cap)`: the non-macOS stub has no Drop impl, and
            // `drop_non_drop` is denied under `-D warnings`.
            eprintln!("main capture started");
            std::thread::sleep(std::time::Duration::from_secs(5));
            eprintln!("main capture stopped");
        }
        Err(e) => eprintln!("main capture failed: {e}"),
    }
}
