//! Exercises the native `DmaBufCapture` path: capture N frames via
//! zwlr_export_dmabuf_manager_v1, verify pixels change, print metadata only.
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    let mut cap = ncast_screen::DmaBufCapture::connect(None).expect("connect");
    let mut total: u64 = 0;
    let mut changed: u64 = 0;
    let mut last: Option<Vec<u8>> = None;
    for i in 0..10 {
        match cap.next_frame() {
            Ok(f) => {
                total += 1;
                if let Some(prev) = &last {
                    if prev != &f.data {
                        changed += 1;
                    }
                }
                if i == 0 {
                    println!(
                        "frame {}x{} stride={} format={:?} bytes={}",
                        f.width,
                        f.height,
                        f.stride,
                        f.format,
                        f.data.len()
                    );
                }
                last = Some(f.data);
            }
            Err(e) => {
                eprintln!("frame {i}: {e}");
                break;
            }
        }
    }
    println!("captured={total} changed={changed}");
}
