//! One-frame export capability probe. Prints metadata only, never pixels.
//! Run as the graphical user on an unlocked, authorized output under a timeout.
#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    probe::run();
}

#[cfg(target_os = "linux")]
mod probe {
    use gst::prelude::*;
    use gstreamer_allocators::prelude::*;
    use std::os::fd::OwnedFd;
    use wayland_client::{
        delegate_noop,
        protocol::{wl_output, wl_registry},
        Connection, Dispatch, Proxy, QueueHandle,
    };
    use wayland_protocols_wlr::export_dmabuf::v1::client::{
        zwlr_export_dmabuf_frame_v1 as frame, zwlr_export_dmabuf_manager_v1 as manager,
    };

    #[derive(Default)]
    struct State {
        manager: Option<manager::ZwlrExportDmabufManagerV1>,
        output: Option<wl_output::WlOutput>,
        done: bool,
        objects: u32,
        layout: Option<(u32, u32, u32, u64, u32)>,
        plane: Option<(OwnedFd, u32, u32, u32)>,
        import: bool,
    }
    delegate_noop!(State: ignore wl_output::WlOutput);
    delegate_noop!(State: ignore manager::ZwlrExportDmabufManagerV1);
    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            s: &mut Self,
            r: &wl_registry::WlRegistry,
            e: wl_registry::Event,
            _: &(),
            _: &Connection,
            q: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = e
            {
                match interface.as_str() {
                    "zwlr_export_dmabuf_manager_v1" => s.manager = Some(r.bind(name, 1, q, ())),
                    "wl_output" if s.output.is_none() => {
                        s.output = Some(r.bind(name, version.min(4), q, ()))
                    }
                    _ => {}
                }
            }
        }
    }
    impl Dispatch<frame::ZwlrExportDmabufFrameV1, ()> for State {
        fn event(
            s: &mut Self,
            f: &frame::ZwlrExportDmabufFrameV1,
            e: <frame::ZwlrExportDmabufFrameV1 as Proxy>::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match e {
                frame::Event::Frame {
                    width,
                    height,
                    format,
                    mod_high,
                    mod_low,
                    num_objects,
                    flags,
                    offset_x,
                    offset_y,
                    buffer_flags,
                } => {
                    if offset_x == 0 && offset_y == 0 && buffer_flags == 0 {
                        s.layout = Some((
                            width,
                            height,
                            format,
                            ((mod_high as u64) << 32) | mod_low as u64,
                            num_objects,
                        ));
                    }
                    println!("frame {width}x{height} fourcc={format:#x} modifier={mod_high:08x}{mod_low:08x} objects={num_objects} flags={flags:?}");
                }
                frame::Event::Object {
                    fd,
                    index,
                    size,
                    offset,
                    stride,
                    plane_index,
                } => {
                    println!("object index={index} size={size} offset={offset} stride={stride} plane={plane_index} fd_received=true");
                    s.objects += 1;
                    if index == 0 && plane_index == 0 && s.plane.is_none() {
                        s.plane = Some((fd, size, offset, stride));
                    }
                }
                frame::Event::Ready { .. } => {
                    println!(
                        "ready objects_received={}; import/presentation NOT TESTED",
                        s.objects
                    );
                    if s.import {
                        import_frame(s).expect("DMA-BUF GPU import failed");
                    }
                    s.done = true;
                    f.destroy();
                }
                frame::Event::Cancel { reason } => {
                    println!("cancel reason={reason:?} objects_received={}", s.objects);
                    s.done = true;
                    f.destroy();
                }
                _ => {}
            }
        }
    }
    // Supplementary capability probe only: never presents or records pixels.
    // The exported buffer is transient. glcolorconvert renders into a separate
    // GL texture; this does not establish a production zero-copy capture path.
    fn import_frame(s: &mut State) -> Result<(), Box<dyn std::error::Error>> {
        let (width, height, format, modifier, objects) =
            s.layout.ok_or("unsupported crop/flags")?;
        if format != 0x34325258 || modifier != 0 || objects != 1 || s.objects != 1 {
            return Err("probe requires one-plane LINEAR XRGB8888".into());
        }
        let (fd, size, offset, stride) = s.plane.take().ok_or("missing DMA-BUF FD")?;
        let row = width.checked_mul(4).ok_or("width overflow")?;
        let end = offset as u64 + stride as u64 * height.saturating_sub(1) as u64 + row as u64;
        if width == 0
            || height == 0
            || stride < row
            || stride > i32::MAX as u32
            || end > size as u64
        {
            return Err("invalid DMA-BUF layout".into());
        }
        gst::init()?;
        if let Some(plugin) = std::env::var_os("NCAST_PROBE_GL_PLUGIN") {
            gst::Plugin::load_file(plugin)?;
        }
        let pipeline = gst::parse::launch(
            "appsrc name=input format=time ! glupload ! glcolorconvert ! video/x-raw(memory:GLMemory),format=RGBA ! appsink name=output sync=false max-buffers=1"
        )?.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline")?;
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let input = pipeline
                .by_name("input")
                .unwrap()
                .downcast::<gstreamer_app::AppSrc>()
                .unwrap();
            let output = pipeline
                .by_name("output")
                .unwrap()
                .downcast::<gstreamer_app::AppSink>()
                .unwrap();
            input.set_caps(Some(
                &gst::Caps::builder("video/x-raw")
                    .features(["memory:DMABuf"])
                    .field("format", "BGRx")
                    .field("width", width as i32)
                    .field("height", height as i32)
                    .field("framerate", gst::Fraction::new(1, 1))
                    .build(),
            ));
            let allocator = gstreamer_allocators::DmaBufAllocator::new();
            // SAFETY: fd is an owned, compositor-exported DMA-BUF; the protocol
            // supplies its allocation size. Ownership transfers to GstMemory.
            let memory = unsafe { allocator.alloc_dmabuf(fd, size as usize)? };
            assert!(memory.is_memory_type::<gstreamer_allocators::DmaBufMemory>());
            let mut buffer = gst::Buffer::new();
            let b = buffer.get_mut().unwrap();
            b.append_memory(memory);
            gstreamer_video::VideoMeta::add_full(
                b,
                gstreamer_video::VideoFrameFlags::empty(),
                gstreamer_video::VideoFormat::Bgrx,
                width,
                height,
                &[offset as usize],
                &[stride as i32],
            )?;
            b.set_pts(gst::ClockTime::ZERO);
            pipeline.set_state(gst::State::Playing)?;
            input.push_buffer(buffer)?;
            input.end_of_stream()?;
            let sample = output
                .try_pull_sample(gst::ClockTime::from_seconds(5))
                .ok_or("GPU import timed out")?;
            let buffer = sample.buffer().ok_or("no output buffer")?;
            let caps = sample.caps().ok_or("no output caps")?;
            if !caps
                .features(0)
                .is_some_and(|f| f.contains("memory:GLMemory"))
                || buffer.n_memory() == 0
                || !buffer.peek_memory(0).is_type("GLMemory")
            {
                return Err("output is not actual GLMemory".into());
            }
            println!("GPU import PASS: real DMA-BUF FD -> GLMemory RGBA {width}x{height}; no CPU map; transient frame GPU conversion; presentation NOT TESTED");
            Ok(())
        })();
        pipeline.set_state(gst::State::Null)?;
        result
    }

    pub fn run() {
        let import = std::env::args().any(|a| a == "--import");
        if import {
            let lock = std::fs::read_to_string("/run/nuxel/security/lock-state.json")
                .expect("Nuxel lock state required for import probe");
            assert!(
                lock.contains("\"locked\": false"),
                "output must be unlocked"
            );
        }
        let conn = Connection::connect_to_env().expect("Wayland connection");
        let mut queue = conn.new_event_queue::<State>();
        let q = queue.handle();
        conn.display().get_registry(&q, ());
        let mut state = State {
            import,
            ..State::default()
        };
        queue.roundtrip(&mut state).expect("registry");
        let manager = state.manager.as_ref().expect("export protocol absent");
        let output = state.output.as_ref().expect("no output");
        manager.capture_output(0, output, &q, ());
        while !state.done {
            queue.blocking_dispatch(&mut state).expect("dispatch");
        }
        conn.flush().expect("flush");
    }
}
