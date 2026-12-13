// Test: run capture from a background thread (simulating the engine thread).
fn main() {
    let h = std::thread::spawn(|| {
        match ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
            eprintln!("BG AUDIO {} bytes pts={:.3}", pcm.len(), pts);
        }) {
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
