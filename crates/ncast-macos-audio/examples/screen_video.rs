//! Manual smoke: start ScreenCaptureKit display-video capture for a few seconds.
//!
//! The crate exports the same API on every host (returning an error off macOS),
//! so this example builds under workspace `--all-targets` checks on Linux CI and
//! simply reports "unavailable" there.

fn main() {
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let last = std::sync::Arc::new(std::sync::Mutex::new(None));
    let c2 = count.clone();
    let l2 = last.clone();
    let result =
        ncast_macos_audio::ScreenVideoCapture::start(1280, 720, 30, move |event| match event {
            Ok(frame) => {
                let n = c2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n < 3 || n % 30 == 0 {
                    eprintln!(
                        "FRAME {} {}x{} pts={:.3} bytes={}",
                        n,
                        frame.width,
                        frame.height,
                        frame.pts_sec,
                        frame.bgra.len()
                    );
                }
                *l2.lock().unwrap() = Some((frame.width, frame.height));
            }
            Err(error) => eprintln!("video capture error: {error}"),
        });
    match result {
        Ok(capture) => {
            // Hold the capture alive for 4 seconds, then release it. Not
            // `drop(capture)`: the non-macOS stub has no Drop impl.
            eprintln!("video capture started");
            std::thread::sleep(std::time::Duration::from_secs(4));
            let n = count.load(std::sync::atomic::Ordering::Relaxed);
            let last = *last.lock().unwrap();
            eprintln!("video capture stopped: frames={n} last={last:?}");
            let _ = capture;
        }
        Err(error) => eprintln!("video capture failed: {error}"),
    }
}
