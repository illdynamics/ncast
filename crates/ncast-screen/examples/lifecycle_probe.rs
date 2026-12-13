//! Supplemental capture/teardown diagnostic. No pixels are persisted.
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    use std::time::{Duration, Instant};
    let fd_count = || std::fs::read_dir("/proc/self/fd").unwrap().count();
    println!("initial_fds={}", fd_count());
    for session in 0..3 {
        let (rx, handle) = ncast_screen::spawn_capture(None).unwrap();
        let started = Instant::now();
        let mut frames = 0;
        let mut dimensions = (0, 0);
        while started.elapsed() < Duration::from_secs(3) {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Ok(frame)) => {
                    frames += 1;
                    dimensions = (frame.width, frame.height);
                }
                Ok(Err(error)) => panic!("capture failed: {error}"),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(error) => panic!("producer failed: {error}"),
            }
        }
        let stopped = Instant::now();
        drop(handle);
        drop(rx);
        let stop_ms = stopped.elapsed().as_millis();
        println!(
            "session={session} frames={frames} dimensions={dimensions:?} stop_ms={stop_ms} fds={}",
            fd_count()
        );
        assert!(frames > 0);
        assert!(stop_ms < 1500);
    }
}
