fn main() {
    match ncast_macos_audio::SystemAudioCapture::start(48_000, 2, |pcm, pts| {
        eprintln!("MAIN AUDIO {} bytes pts={:.3}", pcm.len(), pts);
    }) {
        Ok(cap) => {
            eprintln!("main capture started");
            std::thread::sleep(std::time::Duration::from_secs(5));
            drop(cap);
            eprintln!("main capture stopped");
        }
        Err(e) => eprintln!("main capture failed: {e}"),
    }
}
