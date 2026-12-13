//! Manual smoke: run system playback capture from a background thread.
//!
//! macOS-only. Off macOS the crate exports nothing, so the guard must be an
//! inner attribute: a `#[cfg(target_os = "macos")] fn main` wrapper still lets
//! workspace `--all-targets` checks (Linux CI) type-check the body.

#![cfg(target_os = "macos")]

fn main() {
    let h = std::thread::spawn(|| {
        let result = ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
            eprintln!("BG AUDIO {} bytes pts={:.3}", pcm.len(), pts);
        });
        match result {
            Ok(cap) => {
                eprintln!("bg capture started");
                std::thread::sleep(std::time::Duration::from_secs(5));
                drop(cap);
                eprintln!("bg capture stopped");
            }
            Err(e) => eprintln!("bg capture failed: {e}"),
        }
    });
    std::thread::sleep(std::time::Duration::from_secs(6));
    let _ = h.join();
}
