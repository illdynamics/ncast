//! Manual smoke: run system playback capture from a background thread.
//!
//! The crate now exports the same API on every host (returning an error off
//! macOS), so this example builds under workspace `--all-targets` checks on
//! Linux CI and simply reports "unavailable" there.

fn main() {
    let h = std::thread::spawn(|| {
        let result = ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
            eprintln!("BG AUDIO {} bytes pts={:.3}", pcm.len(), pts);
        });
        match result {
            Ok(_cap) => {
                // Hold the capture alive for 5 seconds, then release it. Not
                // `drop(cap)`: the non-macOS stub has no Drop impl, and
                // `drop_non_drop` is denied under `-D warnings`.
                eprintln!("bg capture started");
                std::thread::sleep(std::time::Duration::from_secs(5));
                eprintln!("bg capture stopped");
            }
            Err(e) => eprintln!("bg capture failed: {e}"),
        }
    });
    std::thread::sleep(std::time::Duration::from_secs(6));
    let _ = h.join();
}
