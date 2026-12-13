//! Engine thread, pipeline construction and receive/decode wiring.

use crate::{
    record_audio_buffer, record_video_buffer, AudioSourceKind, DisplayMode, EngineMsg, LiveStats,
    MediaConfig, MediaError, Result, Role, SignalingMsg, VideoCodec, VideoFrame, VideoSourceKind,
};
use gst::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_sdp as sdp;
use gstreamer_webrtc as webrtc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// Native producers are stopped and joined on every engine exit, including build errors.
#[derive(Default)]
struct CaptureWorkers {
    stop: Arc<AtomicBool>,
    joins: Vec<std::thread::JoinHandle<()>>,
}

impl Drop for CaptureWorkers {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for join in self.joins.drain(..) {
            let _ = join.join();
        }
    }
}

/// A running media session. The engine owns a dedicated GLib main loop thread;
/// callers are free to use any thread model for the UI or network.
pub struct MediaSession {
    config: MediaConfig,
    inbound: mpsc::Sender<EngineMsg>,
    outgoing: Mutex<mpsc::Receiver<SignalingMsg>>,
    stats: Arc<LiveStats>,
    stop: Arc<AtomicBool>,
    main_loop: glib::MainLoop,
    join: Option<std::thread::JoinHandle<()>>,
    authorized: Arc<AtomicBool>,
}

impl MediaSession {
    pub fn start(config: MediaConfig) -> Result<Self> {
        crate::init()?;
        let (in_tx, in_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let stats = Arc::new(LiveStats::default());
        let stop = Arc::new(AtomicBool::new(false));
        let context = glib::MainContext::new();
        let main_loop = glib::MainLoop::new(Some(&context), false);

        let cfg = config.clone();
        let stats_thread = stats.clone();
        let stop_thread = stop.clone();
        let loop_thread = main_loop.clone();
        let authorized = Arc::new(AtomicBool::new(!config.require_verified_binding));
        let authorized_thread = authorized.clone();
        let ctx_thread = context.clone();
        let join = std::thread::Builder::new()
            .name("ncast-media".into())
            .spawn(move || {
                engine_thread(
                    cfg,
                    in_rx,
                    out_tx,
                    stop_thread,
                    stats_thread,
                    ctx_thread,
                    loop_thread,
                    ready_tx,
                    authorized_thread,
                );
            })
            .map_err(|e| MediaError::Gst(e.to_string()))?;

        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Self {
                config,
                inbound: in_tx,
                outgoing: Mutex::new(out_rx),
                stats,
                stop,
                main_loop,
                join: Some(join),
                authorized,
            }),
            Ok(Err(error)) => {
                stop.store(true, Ordering::SeqCst);
                main_loop.quit();
                let _ = join.join();
                Err(MediaError::Gst(error))
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                main_loop.quit();
                let _ = join.join();
                Err(MediaError::Timeout)
            }
        }
    }

    pub fn config(&self) -> &MediaConfig {
        &self.config
    }

    /// Called only after the session verifies the peer's signed SDP binding.
    pub fn authorize_media(&self) {
        self.authorized.store(true, Ordering::SeqCst);
    }

    pub fn send(&self, msg: EngineMsg) -> bool {
        self.inbound.send(msg).is_ok()
    }

    pub fn try_recv(&self) -> Option<SignalingMsg> {
        self.outgoing.lock().ok()?.try_recv().ok()
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Option<SignalingMsg> {
        self.outgoing.lock().ok()?.recv_timeout(timeout).ok()
    }

    pub fn stats(&self) -> crate::MediaStats {
        self.stats.snapshot(self.config.role, self.config.codec)
    }

    pub fn is_failed(&self) -> bool {
        self.stats.failed.load(Ordering::SeqCst)
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if !self.stop.swap(true, Ordering::SeqCst) {
            self.main_loop.quit();
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for MediaSession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn engine_thread(
    config: MediaConfig,
    in_rx: mpsc::Receiver<EngineMsg>,
    out_tx: mpsc::Sender<SignalingMsg>,
    stop: Arc<AtomicBool>,
    stats: Arc<LiveStats>,
    context: glib::MainContext,
    main_loop: glib::MainLoop,
    ready_tx: mpsc::Sender<std::result::Result<(), String>>,
    authorized: Arc<AtomicBool>,
) {
    let _ = context.with_thread_default(|| {
        let mut capture_workers = CaptureWorkers::default();
        let built = build_pipeline(&config, &stats, &out_tx, &authorized, &mut capture_workers);
        let (pipeline, webrtc) = match built {
            Ok(value) => value,
            Err(error) => {
                let _ = ready_tx.send(Err(error.to_string()));
                return;
            }
        };

        // Start paused: local capture does not run until the authenticated caller
        // sends Start and the receiver has accepted the session.
        if let Err(error) = pipeline.set_state(gst::State::Playing) {
            let _ = ready_tx.send(Err(format!("pipeline PAUSED: {error}")));
            let _ = pipeline.set_state(gst::State::Null);
            return;
        }
        let _ = ready_tx.send(Ok(()));

        let bus = pipeline.bus();
        let pipeline_src = pipeline.clone();
        let webrtc_src = webrtc.clone();
        let stats_src = stats.clone();
        let out_src = out_tx.clone();
        let loop_src = main_loop.clone();
        let role = config.role;
        let authorized_src = authorized.clone();
        let mut keyframe_requested = false;
        let stats_pending = Arc::new(AtomicBool::new(false));
        let mut last_stats = std::time::Instant::now();
        let mut offer_created = false;
        let mut start_pending = false;
        let mut start_requested_at: Option<std::time::Instant> = None;

        let poll_source = glib::source::timeout_source_new(
            Duration::from_millis(20),
            Some("ncast-media-poll"),
            glib::Priority::DEFAULT,
            move || {
                if stop.load(Ordering::SeqCst) {
                    loop_src.quit();
                    return glib::ControlFlow::Break;
                }

                // Authentication deliberately drops pre-verification RTP. Once ICE
                // can deliver the verified stream, request a fresh random-access
                // frame and headers instead of starting midway through a GOP.
                if role == Role::Send
                    && !keyframe_requested
                    && authorized_src.load(Ordering::SeqCst)
                    && webrtc_src.property::<webrtc::WebRTCPeerConnectionState>("connection-state")
                        == webrtc::WebRTCPeerConnectionState::Connected
                {
                    if let Some(video) = pipeline_src.by_name("ncast-video") {
                        if let Some(src) = video.static_pad("src") {
                            keyframe_requested = src.send_event(
                                gstreamer_video::UpstreamForceKeyUnitEvent::builder()
                                    .all_headers(true)
                                    .build(),
                            );
                        }
                    }
                }
                while let Ok(msg) = in_rx.try_recv() {
                    match msg {
                        EngineMsg::Start => {
                            if role == Role::Send && !offer_created {
                                start_pending = true;
                                start_requested_at = Some(std::time::Instant::now());
                            }
                        }
                        EngineMsg::Stop => {
                            loop_src.quit();
                            return glib::ControlFlow::Break;
                        }
                        EngineMsg::Offer { sdp } => {
                            if role == Role::Receive {
                                if let Err(error) = handle_offer(
                                    &webrtc_src,
                                    &pipeline_src,
                                    &sdp,
                                    &out_src,
                                    &stats_src,
                                ) {
                                    stats_src.fail(error.to_string());
                                }
                            }
                        }
                        EngineMsg::Answer { sdp } => {
                            if role == Role::Send {
                                if let Err(error) =
                                    handle_answer(&webrtc_src, &pipeline_src, &sdp, &stats_src)
                                {
                                    stats_src.fail(error.to_string());
                                }
                            }
                        }
                        EngineMsg::Ice {
                            sdp_mline_index,
                            candidate,
                        } => {
                            if !candidate.is_empty() {
                                webrtc_src.emit_by_name::<()>(
                                    "add-ice-candidate",
                                    &[&sdp_mline_index, &candidate],
                                );
                            }
                        }
                    }
                }

                if role == Role::Send && start_pending && !offer_created {
                    let waited = start_requested_at
                        .map(|started| started.elapsed())
                        .unwrap_or_default();
                    if waited > Duration::from_millis(400) {
                        start_pending = false;
                        offer_created = true;
                        if let Err(error) = create_offer(&webrtc_src, &out_src, &stats_src) {
                            stats_src.fail(error.to_string());
                        }
                    }
                }

                if let Some(bus) = &bus {
                    while let Some(message) = bus.pop() {
                        match message.view() {
                            gst::MessageView::Error(error) => {
                                let source = error
                                    .src()
                                    .map(|s| s.path_string().to_string())
                                    .unwrap_or_default();
                                stats_src.fail(format!(
                                    "{source}: {} ({:?})",
                                    error.error(),
                                    error.debug()
                                ));
                            }
                            gst::MessageView::Warning(warning) => {
                                eprintln!(
                                    "[media] warning: {} ({:?})",
                                    warning.error(),
                                    warning.debug()
                                );
                            }
                            _ => {}
                        }
                    }
                }

                update_states(&webrtc_src, &pipeline_src, &stats_src);
                if last_stats.elapsed() >= Duration::from_secs(1)
                    && !stats_pending.swap(true, Ordering::SeqCst)
                {
                    last_stats = std::time::Instant::now();
                    let pending = stats_pending.clone();
                    let stats = stats_src.clone();
                    let promise = gst::Promise::with_change_func(move |reply| {
                        if let Ok(Some(report)) = reply {
                            if let Some(pair) = selected_candidate_pair(report) {
                                if let Ok(mut slot) = stats.selected_candidate_pair.lock() {
                                    *slot = Some(pair);
                                }
                            }
                        }
                        pending.store(false, Ordering::SeqCst);
                    });
                    webrtc_src.emit_by_name::<()>("get-stats", &[&None::<gst::Pad>, &promise]);
                }
                glib::ControlFlow::Continue
            },
        );
        let source_id = poll_source.attach(Some(&context));

        main_loop.run();
        let _ = source_id;
        let _ = pipeline.set_state(gst::State::Null);
        if let Ok(mut state) = stats.pipeline_state.lock() {
            *state = "NULL".into();
        }
    });
}

fn gst_err(error: impl std::fmt::Display) -> MediaError {
    MediaError::Gst(error.to_string())
}

fn make(name: &str) -> std::result::Result<gst::Element, String> {
    gst::ElementFactory::make(name)
        .build()
        .map_err(|e| format!("element {name}: {e}"))
}

fn factory_exists(name: &str) -> bool {
    gst::ElementFactory::find(name).is_some()
}

fn build_pipeline(
    config: &MediaConfig,
    stats: &Arc<LiveStats>,
    out_tx: &mpsc::Sender<SignalingMsg>,
    authorized: &Arc<AtomicBool>,
    workers: &mut CaptureWorkers,
) -> Result<(gst::Pipeline, gst::Element)> {
    let pipeline = gst::Pipeline::new();
    let webrtc = gst::ElementFactory::make("webrtcbin")
        .name("webrtcbin")
        .build()
        .map_err(gst_err)?;
    webrtc.set_property_from_str("bundle-policy", "max-bundle");
    if let Some(address) = config.local_ip {
        if address.is_unspecified() || address.is_multicast() {
            return Err(MediaError::Unsupported(
                "ICE requires a specific local unicast address".into(),
            ));
        }
        let binding = local_ice_binding(address);
        let ice = webrtc.property::<gst::glib::Object>("ice-agent");
        if !ice.emit_by_name::<bool>("add-local-ip-address", &[&binding.to_string()]) {
            return Err(MediaError::Unsupported(format!(
                "cannot bind ICE to {binding}"
            )));
        }
    }
    if let Some(stun) = config.stun_server.as_ref().filter(|s| !s.trim().is_empty()) {
        webrtc.set_property("stun-server", stun);
    }
    pipeline.add(&webrtc).map_err(gst_err)?;

    // Trickle ICE out to the signaling transport.
    let out_ice = out_tx.clone();
    webrtc.connect("on-ice-candidate", false, move |values| {
        let mline = values[1].get::<u32>().unwrap_or(0);
        let candidate = values[2].get::<String>().unwrap_or_default();
        if !candidate.is_empty() {
            let _ = out_ice.send(SignalingMsg::Ice {
                sdp_mline_index: mline,
                candidate,
            });
        }
        None
    });

    match config.role {
        Role::Send => {
            let video_bin = build_video_bin(config, workers)?;
            video_bin.set_property("name", "ncast-video");
            gate_payload(&bin_src_pad(&video_bin)?, authorized.clone());
            pipeline.add(&video_bin).map_err(gst_err)?;
            link_send_bin(&webrtc, &video_bin, "ncast-video")?;
            if config.audio_source != AudioSourceKind::None {
                let audio_bin = build_audio_bin(config, workers)?;
                gate_payload(&bin_src_pad(&audio_bin)?, authorized.clone());
                pipeline.add(&audio_bin).map_err(gst_err)?;
                link_send_bin(&webrtc, &audio_bin, "ncast-audio")?;
            }
        }
        Role::Receive => {
            let pipeline_c = pipeline.clone();
            let stats_c = stats.clone();
            let display = config.display;
            let slot = config.frame_slot.clone();
            let authorized = authorized.clone();
            webrtc.connect_pad_added(move |_, pad| {
                gate_payload(pad, authorized.clone());
                if let Err(error) =
                    attach_receiver_stream(&pipeline_c, pad, &stats_c, display, slot.clone())
                {
                    stats_c.fail(format!("receive link: {error}"));
                }
            });
        }
    }

    Ok((pipeline, webrtc))
}

/// Translate a caller-supplied local address into the address libnice may
/// actually bind for host-candidate gathering.
///
/// libnice emits candidates for the exact addresses it is given (or discovers),
/// so a loopback address must be spelled in the family that exists on the
/// platform. On Windows, `127.0.0.1` is reachable once bound but the
/// interface enumeration libnice relies on does not surface it; explicit
/// IPv4 loopback gathering there therefore silently yields no host candidates
/// and ICE later fails with "cannot bind ICE to 127.0.0.1". IPv6 loopback
/// (`::1`) is present, so both media roles normalize to it for same-host
/// qualification. On other platforms the loopback transport is IPv4.
fn local_ice_binding(address: std::net::IpAddr) -> std::net::IpAddr {
    if address.is_loopback() {
        if cfg!(target_os = "windows") {
            std::net::Ipv6Addr::LOCALHOST.into()
        } else {
            std::net::Ipv4Addr::LOCALHOST.into()
        }
    } else {
        address
    }
}

/// Extract only the selected transport endpoints, never SDP or ICE credentials.
fn selected_candidate_pair(report: &gst::StructureRef) -> Option<String> {
    for (_, value) in report.iter() {
        let Ok(transport) = value.get::<gst::Structure>() else {
            continue;
        };
        let Ok(id) = transport.get::<String>("selected-candidate-pair-id") else {
            continue;
        };
        let pair = report.get::<gst::Structure>(&id).ok()?;
        let endpoint = |key: &str| -> Option<String> {
            let id = pair.get::<String>(key).ok()?;
            let candidate = report.get::<gst::Structure>(&id).ok()?;
            let ip = candidate
                .get::<String>("address")
                .or_else(|_| candidate.get::<String>("ip"))
                .ok()?;
            let port = candidate.get::<u32>("port").ok()?;
            let protocol = candidate.get::<String>("protocol").ok()?;
            Some(format!("{ip}:{port}/{protocol}"))
        };
        return Some(format!(
            "{} ↔ {}",
            endpoint("local-candidate-id")?,
            endpoint("remote-candidate-id")?
        ));
    }
    None
}

fn gate_payload(pad: &gst::Pad, authorized: Arc<AtomicBool>) {
    pad.add_probe(
        gst::PadProbeType::BUFFER | gst::PadProbeType::BUFFER_LIST,
        move |_, _| {
            if authorized.load(Ordering::SeqCst) {
                gst::PadProbeReturn::Remove
            } else {
                gst::PadProbeReturn::Drop
            }
        },
    );
}

fn bin_src_pad(bin: &gst::Bin) -> Result<gst::Pad> {
    bin.static_pad("src")
        .or_else(|| bin.src_pads().into_iter().next())
        .ok_or_else(|| MediaError::Gst("media bin has no output pad".into()))
}

fn link_send_bin(webrtc: &gst::Element, bin: &gst::Bin, msid: &str) -> Result<()> {
    let src = bin_src_pad(bin)?;
    let sink = webrtc
        .request_pad_simple("sink_%u")
        .ok_or_else(|| MediaError::Gst("webrtcbin refused a sink pad".into()))?;
    sink.set_property("msid", msid);
    if src.link(&sink).is_err() {
        return Err(MediaError::Gst(
            "could not link payloader to webrtcbin".into(),
        ));
    }
    if let Ok(transceiver) = sink
        .property_value("transceiver")
        .get::<webrtc::WebRTCRTPTransceiver>()
    {
        transceiver.set_direction(webrtc::WebRTCRTPTransceiverDirection::Sendonly);
    }
    Ok(())
}

fn build_video_bin(config: &MediaConfig, _workers: &mut CaptureWorkers) -> Result<gst::Bin> {
    #[cfg(target_os = "linux")]
    if config.video_source == VideoSourceKind::Screen
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("NCAST_PIPEWIRE_NODE").is_none()
    {
        return build_linux_screen_video_bin(config, _workers);
    }

    #[cfg(target_os = "macos")]
    if config.video_source == VideoSourceKind::Screen {
        return build_macos_screen_video_bin(config, _workers);
    }

    let source = video_source_description(config)?;
    let width = config.width.max(320) & !1;
    let height = config.height.max(240) & !1;
    let fps = config.fps.max(1);
    let bitrate = config.bitrate_kbps.max(100) * 1000;
    let (encoder, payloader) = match config.codec {
        VideoCodec::Vp8 => (
            format!("vp8enc deadline=1 target-bitrate={bitrate} cpu-used=8 keyframe-max-dist=120"),
            "rtpvp8pay pt=96".to_string(),
        ),
        VideoCodec::H264 => (
            h264_encoder_description(config.bitrate_kbps.max(100))?,
            "rtph264pay pt=96 config-interval=-1 aggregate-mode=zero-latency".to_string(),
        ),
    };
    let description = format!(
        "{source} ! videoconvert ! videoscale add-borders=true ! videorate ! \
         video/x-raw,format=I420,width={width},height={height},framerate={fps}/1,pixel-aspect-ratio=1/1 ! \
         queue max-size-buffers=8 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         {encoder} ! {payloader}"
    );
    gst::parse::bin_from_description(&description, true).map_err(gst_err)
}

#[cfg(target_os = "macos")]
fn build_macos_screen_video_bin(
    config: &MediaConfig,
    workers: &mut CaptureWorkers,
) -> Result<gst::Bin> {
    let width = config.width.max(320) & !1;
    let height = config.height.max(240) & !1;
    let fps = config.fps.clamp(1, 120);
    let bitrate = config.bitrate_kbps.max(100).saturating_mul(1000);
    let (encoder, payloader) = match config.codec {
        VideoCodec::Vp8 => (
            format!("vp8enc deadline=1 target-bitrate={bitrate} cpu-used=8 keyframe-max-dist=120"),
            "rtpvp8pay pt=96",
        ),
        VideoCodec::H264 => (
            h264_encoder_description(config.bitrate_kbps.max(100))?,
            "rtph264pay pt=96 config-interval=-1 aggregate-mode=zero-latency",
        ),
    };
    let description = format!(
        "appsrc name=macos-screen-src is-live=true format=time ! \
         videoconvert ! videoscale add-borders=true ! videorate ! \
         video/x-raw,format=I420,width={width},height={height},framerate={fps}/1,pixel-aspect-ratio=1/1 ! \
         queue max-size-buffers=4 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         {encoder} ! {payloader}"
    );
    let bin = gst::parse::bin_from_description(&description, true).map_err(gst_err)?;
    let appsrc = bin
        .by_name("macos-screen-src")
        .ok_or_else(|| MediaError::Gst("ScreenCaptureKit appsrc missing".into()))?
        .downcast::<gst_app::AppSrc>()
        .map_err(|_| MediaError::Gst("ScreenCaptureKit source is not appsrc".into()))?;
    appsrc.set_max_buffers(2);
    appsrc.set_leaky_type(gst_app::AppLeakyType::Downstream);
    let (tx, rx) = mpsc::sync_channel::<ncast_macos_audio::ScreenFrame>(2);
    let failed = Arc::new(AtomicBool::new(false));
    let native_failed = failed.clone();
    let capture =
        ncast_macos_audio::ScreenVideoCapture::start(
            width,
            height,
            fps,
            move |event| match event {
                Ok(frame) => {
                    let _ = tx.try_send(frame);
                }
                Err(_) => native_failed.store(true, Ordering::SeqCst),
            },
        )
        .map_err(|e| MediaError::Unsupported(format!("ScreenCaptureKit video: {e}")))?;
    let first = rx.recv_timeout(Duration::from_secs(8)).map_err(|_| {
        MediaError::Unsupported("ScreenCaptureKit produced no initial frame".into())
    })?;
    let set_caps = move |appsrc: &gst_app::AppSrc, w: u32, h: u32| {
        appsrc.set_caps(Some(
            &gst::Caps::builder("video/x-raw")
                .field("format", "BGRA")
                .field("width", w as i32)
                .field("height", h as i32)
                .field("framerate", gst::Fraction::new(fps as i32, 1))
                .build(),
        ));
    };
    set_caps(&appsrc, first.width, first.height);
    let stop = workers.stop.clone();
    let join = std::thread::Builder::new()
        .name("ncast-macos-screen-push".into())
        .spawn(move || {
            let _capture = capture;
            let mut dimensions = (first.width, first.height);
            let mut pending = Some(first);
            let mut origin = None;
            let duration = gst::ClockTime::from_nseconds(1_000_000_000 / fps as u64);
            while !stop.load(Ordering::SeqCst) {
                if failed.load(Ordering::SeqCst) {
                    gst::element_error!(
                        appsrc,
                        gst::ResourceError::Read,
                        ("ScreenCaptureKit stopped")
                    );
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(frame) => pending = Some(frame),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let Some(running) = appsrc.current_running_time() else {
                    continue;
                };
                let Some(frame) = pending.take() else {
                    continue;
                };
                if dimensions != (frame.width, frame.height) {
                    dimensions = (frame.width, frame.height);
                    set_caps(&appsrc, frame.width, frame.height);
                }
                let (first_native, first_running) = *origin.get_or_insert((frame.pts_sec, running));
                let elapsed = (frame.pts_sec - first_native).max(0.0);
                let mut buffer = gst::Buffer::from_slice(frame.bgra);
                {
                    let b = buffer.make_mut();
                    b.set_pts(
                        first_running + gst::ClockTime::from_nseconds((elapsed * 1e9) as u64),
                    );
                    b.set_duration(duration);
                }
                if appsrc.push_buffer(buffer).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| MediaError::Gst(format!("ScreenCaptureKit worker: {e}")))?;
    workers.joins.push(join);
    Ok(bin)
}

#[cfg(target_os = "linux")]
fn build_linux_screen_video_bin(
    config: &MediaConfig,
    workers: &mut CaptureWorkers,
) -> Result<gst::Bin> {
    use std::time::{Duration, Instant};

    let output_name = std::env::var("NCAST_SCREEN_OUTPUT")
        .ok()
        .filter(|s| !s.trim().is_empty());
    // Prefer the DMA-BUF export path (zwlr_export_dmabuf_manager_v1) when
    // requested; it obtains the compositor's GPU scanout buffer directly as
    // LINEAR DMA-BUF FDs instead of copying through wl_shm. Fall back to the
    // wl_shm screencopy path if the compositor does not advertise export-dmabuf
    // or env disables it.
    let prefer_dmabuf = std::env::var("NCAST_SCREEN_DMABUF")
        .map(|v| !matches!(v.trim(), "" | "0" | "false" | "no"))
        .unwrap_or(false);
    let (rx, handle) = if prefer_dmabuf {
        ncast_screen::spawn_dmabuf_capture(output_name.clone())
            .or_else(|_err| ncast_screen::spawn_capture(output_name.clone()))
    } else {
        ncast_screen::spawn_capture(output_name)
    }
    .map_err(|e| MediaError::Unsupported(format!("Wayland screencopy unavailable: {e}")))?;

    let fps = config.fps.max(1);
    // Learn native dimensions and pixel format from the first frame.
    let deadline = Instant::now() + Duration::from_secs(8);
    let first = loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(frame)) => break frame,
            Ok(Err(e)) => {
                return Err(MediaError::Unsupported(format!("screencopy: {e}")));
            }
            Err(_) if Instant::now() >= deadline => {
                return Err(MediaError::Unsupported(
                    "screencopy: no frame within 8s (is the compositor reachable?)".into(),
                ));
            }
            Err(_) => continue,
        }
    };
    let format_str = first.format.gst_format();
    let width = first.width;
    let height = first.height;

    // Honor the UI's requested encoded dimensions. videoscale preserves the
    // entire output with borders when its orientation/aspect differs.
    let enc_width = config.width.max(320) & !1;
    let enc_height = config.height.max(240) & !1;

    let bitrate = config.bitrate_kbps.max(100) * 1000;
    let encoder_desc = match config.codec {
        VideoCodec::Vp8 => {
            format!("vp8enc deadline=1 target-bitrate={bitrate} cpu-used=8 keyframe-max-dist=120")
        }
        VideoCodec::H264 => h264_encoder_description(config.bitrate_kbps.max(100))?,
    };
    let payloader_desc = match config.codec {
        VideoCodec::Vp8 => "rtpvp8pay pt=96".to_string(),
        VideoCodec::H264 => {
            "rtph264pay pt=96 config-interval=-1 aggregate-mode=zero-latency".to_string()
        }
    };

    let target_caps =
        format!("video/x-raw,format=I420,width={enc_width},height={enc_height},framerate={fps}/1,pixel-aspect-ratio=1/1");
    let description = format!(
        "appsrc name=screencopy-src is-live=true format=time ! \
         videoconvert ! videoscale add-borders=true ! \
         {target_caps} ! \
         queue max-size-buffers=8 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         {encoder_desc} ! {payloader_desc}"
    );

    let bin = gst::parse::bin_from_description(&description, true).map_err(gst_err)?;

    // Look up the appsrc and configure its framing; the caps were already set
    // via the description string above.
    let appsrc_element = bin
        .by_name("screencopy-src")
        .ok_or_else(|| MediaError::Gst("appsrc missing from parsed bin".into()))?;
    let appsrc = appsrc_element
        .downcast::<gst_app::AppSrc>()
        .map_err(|_| MediaError::Gst("screencopy-src is not an appsrc".into()))?;
    appsrc.set_caps(Some(
        &gst::Caps::builder("video/x-raw")
            .field("format", format_str)
            .field("width", width as i32)
            .field("height", height as i32)
            .field("framerate", gst::Fraction::new(fps as i32, 1))
            .build(),
    ));

    // Own `rx` and `handle` in the push thread. When the pipeline stops and
    // appsrc rejects a push, the loop exits, `handle` drops, and the capture
    // thread stops and joins. No orphaned capture thread remains.
    appsrc.set_max_buffers(2);
    appsrc.set_leaky_type(gst_app::AppLeakyType::Downstream);
    let stop = workers.stop.clone();
    let appsrc_thread = appsrc.clone();
    let join = std::thread::Builder::new()
        .name("ncast-screen-push".into())
        .spawn(move || {
            let _capture_owner = handle;
            let mut frame_count: u64 = 0;
            let duration = gst::ClockTime::from_nseconds(1_000_000_000 / fps as u64);
            // Pace pushes to the requested frame rate and drop stale frames.
            // The capture backend (a 60 Hz compositor) can deliver much faster
            // than the requested encode fps; without throttling the appsrc
            // queue grows unbounded and exhausts memory.
            let frame_interval = Duration::from_nanos(1_000_000_000 / fps as u64);
            push_screencopy_frame(&appsrc_thread, first, frame_count, duration);
            frame_count += 1;
            let mut next_push = Instant::now() + frame_interval;
            while !stop.load(Ordering::SeqCst) {
                // Keep only the most recent frame; drop the rest.
                let mut latest = None;
                while let Ok(Ok(f)) = rx.recv_timeout(Duration::ZERO) {
                    latest = Some(f);
                }
                let now = Instant::now();
                if now < next_push {
                    std::thread::sleep(next_push - now);
                }
                next_push = Instant::now() + frame_interval;
                if let Some(f) = latest {
                    if !push_screencopy_frame(&appsrc_thread, f, frame_count, duration) {
                        break;
                    }
                    frame_count += 1;
                } else {
                    // No frame ready yet; wait for one, bounded.
                    match rx.recv_timeout(Duration::from_millis(50)) {
                        Ok(Ok(f)) => {
                            if !push_screencopy_frame(&appsrc_thread, f, frame_count, duration) {
                                break;
                            }
                            frame_count += 1;
                        }
                        Ok(Err(_)) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    }
                }
            }
            if !stop.load(Ordering::SeqCst) {
                gst::element_error!(
                    appsrc_thread,
                    gst::ResourceError::Read,
                    ("Wayland capture ended; output may be locked or unavailable")
                );
            }
        })
        .map_err(|e| MediaError::Gst(format!("screen push thread: {e}")))?;
    workers.joins.push(join);

    Ok(bin)
}

fn build_audio_bin(config: &MediaConfig, _workers: &mut CaptureWorkers) -> Result<gst::Bin> {
    #[cfg(target_os = "macos")]
    if config.audio_source == AudioSourceKind::System {
        match build_macos_system_audio_bin(config, _workers) {
            Ok(bin) => return Ok(bin),
            Err(e) => {
                eprintln!("[media] macOS system audio unavailable: {e}");
                return Err(e);
            }
        }
    }
    let source = audio_source_description(config.audio_source)?;
    let description = format!(
        "{source} ! audioconvert ! audioresample ! \
         audio/x-raw,rate=48000,channels=2,format=S16LE ! \
         queue max-size-buffers=8 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         opusenc bitrate=64000 ! rtpopuspay pt=97"
    );
    gst::parse::bin_from_description(&description, true).map_err(gst_err)
}

#[cfg(target_os = "macos")]
fn build_macos_system_audio_bin(
    _config: &MediaConfig,
    workers: &mut CaptureWorkers,
) -> Result<gst::Bin> {
    const SAMPLE_RATE: u32 = 48_000;
    const CHANNELS: u32 = 2;

    // The native helper delivers interleaved S16LE PCM. Push it into an appsrc.
    let description = format!(
        "appsrc name=macos-system-audio-src is-live=true format=time ! \
         audio/x-raw,format=S16LE,rate={SAMPLE_RATE},channels={CHANNELS},layout=interleaved ! \
         audioconvert ! audioresample ! \
         audio/x-raw,rate=48000,channels=2,format=S16LE ! \
         queue max-size-buffers=8 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         opusenc bitrate=64000 ! rtpopuspay pt=97"
    );
    let bin = gst::parse::bin_from_description(&description, true).map_err(gst_err)?;
    let appsrc_element = bin
        .by_name("macos-system-audio-src")
        .ok_or_else(|| MediaError::Gst("macos-system-audio-src missing from parsed bin".into()))?;
    let appsrc = appsrc_element
        .downcast::<gst_app::AppSrc>()
        .map_err(|_| MediaError::Gst("macos-system-audio-src is not an appsrc".into()))?;
    appsrc.set_caps(Some(
        &gst::Caps::builder("audio/x-raw")
            .field("format", "S16LE")
            .field("rate", SAMPLE_RATE as i32)
            .field("channels", CHANNELS as i32)
            .field("layout", "interleaved")
            .build(),
    ));

    let (tx, rx) = std::sync::mpsc::sync_channel::<(Vec<u8>, f64)>(8);

    // Start ScreenCaptureKit system-audio capture. The callback forwards PCM
    // to the channel; an overfull channel means the encoder is stalling, so we
    // drop audio rather than grow an unbounded queue.
    let capture =
        ncast_macos_audio::SystemAudioCapture::start(SAMPLE_RATE, CHANNELS, move |pcm, pts| {
            if tx.try_send((pcm.to_vec(), pts)).is_err() {
                // channel full/closed: drop sample
            }
        })
        .map_err(|e| MediaError::Unsupported(e.to_string()))?;

    appsrc.set_max_buffers(2);
    appsrc.set_leaky_type(gst_app::AppLeakyType::Downstream);
    let stop = workers.stop.clone();
    let appsrc_thread = appsrc.clone();
    let join = std::thread::Builder::new()
        .name("ncast-macos-audio-push".into())
        .spawn(move || {
            let _capture = capture; // keep alive until pipeline ends
            let mut origin = None;
            while !stop.load(Ordering::SeqCst) {
                let (pcm, native_pts) = match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(sample) => sample,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                if !native_pts.is_finite() {
                    continue;
                }
                let Some(running) = appsrc_thread.current_running_time() else {
                    continue;
                };
                let (first_native, first_running) = *origin.get_or_insert((native_pts, running));
                let elapsed = (native_pts - first_native).max(0.0);
                let pts = first_running + gst::ClockTime::from_nseconds((elapsed * 1e9) as u64);
                let duration = gst::ClockTime::from_nseconds(
                    (pcm.len() as u64 / (CHANNELS as u64 * 2)) * 1_000_000_000 / SAMPLE_RATE as u64,
                );
                let mut buff = gst::Buffer::from_slice(pcm);
                {
                    let b = buff.make_mut();
                    b.set_pts(pts);
                    b.set_duration(duration);
                }
                if appsrc_thread.push_buffer(buff).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| MediaError::Gst(format!("macos audio push thread: {e}")))?;
    workers.joins.push(join);

    Ok(bin)
}

#[cfg(target_os = "linux")]
fn push_screencopy_frame(
    appsrc: &gst_app::AppSrc,
    frame: ncast_screen::Frame,
    _index: u64,
    duration: gst::ClockTime,
) -> bool {
    let Some(pts) = appsrc.current_running_time() else {
        return true;
    };
    appsrc.set_caps(Some(
        &gst::Caps::builder("video/x-raw")
            .field("format", frame.format.gst_format())
            .field("width", frame.width as i32)
            .field("height", frame.height as i32)
            .field(
                "framerate",
                gst::Fraction::new((1_000_000_000 / duration.nseconds()) as i32, 1),
            )
            .build(),
    ));
    let mut buff = gst::Buffer::from_slice(frame.data);
    {
        let b = buff.make_mut();
        b.set_pts(Some(pts));
        b.set_duration(Some(duration));
    }
    appsrc.push_buffer(buff).is_ok()
}

/// Pick an available H.264 encoder. Homebrew/macOS and the Windows MSI do not
/// necessarily ship `openh264enc`; fall back to x264 (GStreamer good) and then
/// libav's `avenc_h264` before giving up. This keeps the same H.264 RTP path on
/// every platform while respecting each distribution's plugin set.
fn h264_encoder_description(bitrate_kbps: u32) -> Result<String> {
    let bitrate_bps = bitrate_kbps.max(100) * 1000;
    if factory_exists("openh264enc") {
        Ok(format!(
            "openh264enc bitrate={bitrate_bps} complexity=low gop-size=120 ! h264parse config-interval=-1"
        ))
    } else if factory_exists("x264enc") {
        Ok(format!(
            "x264enc bitrate={bitrate_kbps} speed-preset=ultrafast tune=zerolatency key-int-max=120 ! h264parse config-interval=-1"
        ))
    } else if factory_exists("avenc_h264") {
        Ok(format!(
            "avenc_h264 bitrate={bitrate_bps} gop-size=120 ! h264parse config-interval=-1"
        ))
    } else {
        Err(MediaError::Unsupported(
            "no H.264 encoder plugin (install gstreamer1-plugin-openh264, gst-plugins-good/x264enc, or gst-libav)"
                .into(),
        ))
    }
}

fn video_source_description(config: &MediaConfig) -> Result<String> {
    match config.video_source {
        VideoSourceKind::TestPattern => Ok("videotestsrc is-live=true pattern=ball".into()),
        VideoSourceKind::Screen => screen_source_description(),
    }
}

#[cfg(target_os = "linux")]
fn screen_source_description() -> Result<String> {
    if let Ok(node) = std::env::var("NCAST_PIPEWIRE_NODE") {
        let node = node.trim();
        if !node.is_empty() && factory_exists("pipewiresrc") {
            if !node.bytes().all(|b| b.is_ascii_digit()) {
                return Err(MediaError::Unsupported(
                    "NCAST_PIPEWIRE_NODE must be a numeric node ID".into(),
                ));
            }
            return Ok(format!("pipewiresrc path={node} do-timestamp=true"));
        }
    }
    // A bare PipeWire source is not an authorized desktop-capture session.
    // Use the explicit node above or a genuine X11 desktop, not XWayland.
    if factory_exists("ximagesrc")
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("WAYLAND_DISPLAY").is_none()
    {
        return Ok("ximagesrc use-damage=false do-timestamp=true".into());
    }
    Err(MediaError::Unsupported(
        "no screen capture backend (install PipeWire GStreamer plugins, set NCAST_PIPEWIRE_NODE, or run under X11)"
            .into(),
    ))
}

#[cfg(target_os = "windows")]
fn screen_source_description() -> Result<String> {
    if factory_exists("d3d11screencapturesrc") {
        // Download GPU-backed frames explicitly when the next stage is the
        // portable CPU videoconvert/encoder path. Zero-copy is a separate task.
        if factory_exists("d3d11download") {
            Ok("d3d11screencapturesrc show-cursor=true ! d3d11download ! video/x-raw".into())
        } else {
            Ok("d3d11screencapturesrc show-cursor=true ! video/x-raw".into())
        }
    } else if factory_exists("gdiscreencapsrc") {
        Ok("gdiscreencapsrc cursor=true".into())
    } else {
        Err(MediaError::Unsupported(
            "no Windows screen capture GStreamer plugin".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn screen_source_description() -> Result<String> {
    Err(MediaError::Unsupported(
        "macOS screen capture must use the ScreenCaptureKit appsrc backend".into(),
    ))
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn screen_source_description() -> Result<String> {
    Err(MediaError::Unsupported(
        "screen capture is not implemented on this platform".into(),
    ))
}

#[cfg(target_os = "linux")]
fn pulse_default_device(kind: AudioSourceKind) -> Result<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let query = if kind == AudioSourceKind::System {
        "get-default-sink"
    } else {
        "get-default-source"
    };
    let mut child = Command::new("pactl")
        .arg(query)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| MediaError::Unsupported(format!("query audio device: {e}")))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(MediaError::Unsupported(
                        "cannot query default audio device".into(),
                    ));
                }
                break;
            }
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MediaError::Unsupported(match result {
                    Err(error) => format!("query audio device: {error}"),
                    _ => "audio device query timed out".into(),
                }));
            }
        }
    }
    let mut name = String::new();
    child
        .stdout
        .take()
        .expect("piped stdout")
        .take(1024)
        .read_to_string(&mut name)
        .map_err(|e| MediaError::Unsupported(format!("read audio device: {e}")))?;
    pulse_capture_description(kind, name.trim())
}

#[cfg(any(target_os = "linux", test))]
fn pulse_capture_description(kind: AudioSourceKind, name: &str) -> Result<String> {
    if name.is_empty()
        || name.len() >= 1024
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        return Err(MediaError::Unsupported(
            "invalid default audio device name".into(),
        ));
    }
    match kind {
        AudioSourceKind::System => Ok(format!("pulsesrc device={name}.monitor do-timestamp=true")),
        AudioSourceKind::Microphone if !name.ends_with(".monitor") => {
            Ok(format!("pulsesrc device={name} do-timestamp=true"))
        }
        AudioSourceKind::Microphone => Err(MediaError::Unsupported(
            "default input is a playback monitor; select a microphone in system audio settings"
                .into(),
        )),
        _ => Err(MediaError::Unsupported(
            "not a PulseAudio capture mode".into(),
        )),
    }
}

#[cfg(target_os = "linux")]
fn audio_source_description(kind: AudioSourceKind) -> Result<String> {
    if matches!(kind, AudioSourceKind::System | AudioSourceKind::Microphone) {
        if !factory_exists("pulsesrc") {
            return Err(MediaError::Unsupported(
                "audio capture requires pulsesrc".into(),
            ));
        }
        return pulse_default_device(kind);
    }
    audio_source_common(kind, &[])
}

#[cfg(target_os = "windows")]
fn audio_source_description(kind: AudioSourceKind) -> Result<String> {
    if kind == AudioSourceKind::System {
        if factory_exists("wasapi2src") {
            return Ok("wasapi2src loopback=true low-latency=true".into());
        }
        if factory_exists("wasapisrc") {
            return Ok("wasapisrc loopback=true".into());
        }
        return Err(MediaError::Unsupported(
            "Windows playback capture requires WASAPI loopback".into(),
        ));
    }
    audio_source_common(kind, &["wasapi2src", "wasapisrc", "autoaudiosrc"])
}

#[cfg(target_os = "macos")]
fn audio_source_description(kind: AudioSourceKind) -> Result<String> {
    audio_source_common(kind, &["osxaudiosrc", "autoaudiosrc"])
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn audio_source_description(kind: AudioSourceKind) -> Result<String> {
    audio_source_common(kind, &["autoaudiosrc"])
}

fn audio_source_common(kind: AudioSourceKind, candidates: &[&str]) -> Result<String> {
    match kind {
        AudioSourceKind::System => Err(MediaError::Unsupported(
            "native system playback capture is not available on this platform yet".into(),
        )),
        AudioSourceKind::None => Err(MediaError::Unsupported("audio disabled".into())),
        AudioSourceKind::Test => Ok("audiotestsrc is-live=true wave=ticks volume=0.1".into()),
        AudioSourceKind::Microphone => candidates
            .iter()
            .find(|name| factory_exists(name))
            .map(|name| (*name).to_string())
            .ok_or_else(|| {
                MediaError::Unsupported("no microphone GStreamer source available".into())
            }),
    }
}

fn attach_receiver_stream(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    stats: &Arc<LiveStats>,
    display: DisplayMode,
    slot: Option<crate::FrameSlot>,
) -> std::result::Result<(), String> {
    if pad.direction() != gst::PadDirection::Src {
        return Ok(());
    }
    let caps = pad.current_caps().unwrap_or_else(|| pad.query_caps(None));
    let media = caps
        .structure(0)
        .map(|s| s.name().to_string())
        .unwrap_or_default();
    if media != "application/x-rtp" && !media.starts_with("video/") && !media.starts_with("audio/")
    {
        // Data channels and unknown pads are not media; nothing to decode.
        return Ok(());
    }

    let decodebin = make("decodebin")?;
    pipeline.add(&decodebin).map_err(|e| e.to_string())?;
    let pipeline_c = pipeline.clone();
    let stats_c = stats.clone();
    let slot_c = slot.clone();
    decodebin.connect_pad_added(move |_, decoded_pad| {
        if let Err(error) =
            attach_decoded_sink(&pipeline_c, decoded_pad, &stats_c, display, slot_c.clone())
        {
            stats_c.fail(format!("decode output: {error}"));
        }
    });
    let sinkpad = decodebin
        .static_pad("sink")
        .ok_or_else(|| "decodebin has no sink pad".to_string())?;
    // Link synchronously in the pad-added callback. Deferring this through the
    // main context races the first RTP buffers and causes `not-linked` errors
    // (the original native receive-decode blocker).
    if pad.link(&sinkpad).is_err() {
        return Err("could not link webrtc source to decodebin".into());
    }
    decodebin
        .sync_state_with_parent()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn attach_decoded_sink(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    stats: &Arc<LiveStats>,
    display: DisplayMode,
    slot: Option<crate::FrameSlot>,
) -> std::result::Result<(), String> {
    let caps = pad.current_caps().unwrap_or_else(|| pad.query_caps(None));
    let name = caps
        .structure(0)
        .map(|s| s.name().to_string())
        .unwrap_or_default();
    match name.as_str() {
        "video/x-raw" => attach_video_sink(pipeline, pad, stats, display, slot),
        "audio/x-raw" => attach_audio_sink(pipeline, pad, stats, display),
        _ => Ok(()),
    }
}

fn attach_video_sink(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    stats: &Arc<LiveStats>,
    display: DisplayMode,
    slot: Option<crate::FrameSlot>,
) -> std::result::Result<(), String> {
    let probe_stats = stats.clone();
    pad.add_probe(gst::PadProbeType::BUFFER, move |probe_pad, info| {
        if let Some(buffer) = info.buffer() {
            record_video_buffer(&probe_stats, probe_pad, buffer);
        }
        gst::PadProbeReturn::Ok
    });

    let convert = make("videoconvert")?;
    let sink = match display {
        DisplayMode::Headless => {
            let sink = make("fakesink")?;
            sink.set_property("sync", false);
            sink.set_property("async", false);
            sink
        }
        DisplayMode::AutoSink => {
            let sink = make("autovideosink")?;
            sink.set_property("sync", false);
            sink
        }
        DisplayMode::AppSink => {
            let element = make("appsink")?;
            let appsink = element
                .clone()
                .downcast::<gst_app::AppSink>()
                .map_err(|_| "appsink downcast failed".to_string())?;
            appsink.set_max_buffers(2);
            appsink.set_drop(true);
            appsink.set_sync(false);
            appsink.set_caps(Some(
                &gst::Caps::builder("video/x-raw")
                    .field("format", "RGBA")
                    .build(),
            ));
            if let Some(slot) = slot {
                appsink.set_callbacks(
                    gst_app::AppSinkCallbacks::builder()
                        .new_sample(move |appsink| {
                            if let Ok(sample) = appsink.pull_sample() {
                                if let (Some(caps), Some(buffer)) = (sample.caps(), sample.buffer())
                                {
                                    if let (Some(structure), Ok(map)) =
                                        (caps.structure(0), buffer.map_readable())
                                    {
                                        let width =
                                            structure.get::<i32>("width").unwrap_or(0).max(0)
                                                as u32;
                                        let height =
                                            structure.get::<i32>("height").unwrap_or(0).max(0)
                                                as u32;
                                        if width > 0 && height > 0 {
                                            let frame = VideoFrame {
                                                width,
                                                height,
                                                rgba: map.as_slice().to_vec(),
                                                pts_ns: buffer
                                                    .pts()
                                                    .map(|p| p.nseconds())
                                                    .unwrap_or(0),
                                            };
                                            if let Ok(mut guard) = slot.lock() {
                                                *guard = Some(frame);
                                            }
                                        }
                                    }
                                }
                            }
                            Ok(gst::FlowSuccess::Ok)
                        })
                        .build(),
                );
            }
            element
        }
    };

    pipeline
        .add_many([&convert, &sink])
        .map_err(|e| e.to_string())?;
    convert
        .link(&sink)
        .map_err(|e| format!("could not link videoconvert to video sink: {e}"))?;
    let sinkpad = convert
        .static_pad("sink")
        .ok_or_else(|| "videoconvert has no sink pad".to_string())?;
    if pad.link(&sinkpad).is_err() {
        return Err("could not link decoded video to videoconvert".into());
    }
    convert
        .sync_state_with_parent()
        .map_err(|e| e.to_string())?;
    sink.sync_state_with_parent().map_err(|e| e.to_string())?;
    Ok(())
}

fn attach_audio_sink(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    stats: &Arc<LiveStats>,
    display: DisplayMode,
) -> std::result::Result<(), String> {
    let probe_stats = stats.clone();
    pad.add_probe(gst::PadProbeType::BUFFER, move |_probe_pad, info| {
        if let Some(buffer) = info.buffer() {
            record_audio_buffer(&probe_stats, buffer);
        }
        gst::PadProbeReturn::Ok
    });

    let convert = make("audioconvert")?;
    let resample = make("audioresample")?;
    let sink = match display {
        DisplayMode::Headless => {
            let sink = make("fakesink")?;
            sink.set_property("sync", false);
            sink.set_property("async", false);
            sink
        }
        DisplayMode::AutoSink | DisplayMode::AppSink => {
            let sink = make("autoaudiosink")?;
            sink.set_property("sync", false);
            sink
        }
    };
    pipeline
        .add_many([&convert, &resample, &sink])
        .map_err(|e| e.to_string())?;
    convert
        .link(&resample)
        .map_err(|e| format!("could not link audioconvert to audioresample: {e}"))?;
    resample
        .link(&sink)
        .map_err(|e| format!("could not link audioresample to audio sink: {e}"))?;
    let sinkpad = convert
        .static_pad("sink")
        .ok_or_else(|| "audioconvert has no sink pad".to_string())?;
    if pad.link(&sinkpad).is_err() {
        return Err("could not link decoded audio to audioconvert".into());
    }
    convert
        .sync_state_with_parent()
        .map_err(|e| e.to_string())?;
    resample
        .sync_state_with_parent()
        .map_err(|e| e.to_string())?;
    sink.sync_state_with_parent().map_err(|e| e.to_string())?;
    Ok(())
}

fn create_offer(
    webrtc: &gst::Element,
    out_tx: &mpsc::Sender<SignalingMsg>,
    stats: &Arc<LiveStats>,
) -> Result<()> {
    let webrtc = webrtc.clone();
    let webrtc_emit = webrtc.clone();
    let out = out_tx.clone();
    let stats = stats.clone();
    let promise =
        gst::Promise::with_change_func(move |reply| match extract_description(reply, "offer") {
            Ok(offer) => {
                webrtc
                    .emit_by_name::<()>("set-local-description", &[&offer, &None::<gst::Promise>]);
                match description_text(&offer) {
                    Ok(text) => {
                        let _ = out.send(SignalingMsg::Offer { sdp: text });
                    }
                    Err(error) => stats.fail(error),
                }
            }
            Err(error) => stats.fail(error),
        });
    webrtc_emit.emit_by_name::<()>("create-offer", &[&None::<gst::Structure>, &promise]);
    Ok(())
}

fn handle_offer(
    webrtc: &gst::Element,
    pipeline: &gst::Pipeline,
    sdp_text: &str,
    out_tx: &mpsc::Sender<SignalingMsg>,
    stats: &Arc<LiveStats>,
) -> Result<()> {
    let message = sdp::SDPMessage::parse_buffer(sdp_text.as_bytes())
        .map_err(|_| MediaError::Gst("bad SDP offer".into()))?;
    let offer = webrtc::WebRTCSessionDescription::new(webrtc::WebRTCSDPType::Offer, message);
    let webrtc_c = webrtc.clone();
    let pipeline_c = pipeline.clone();
    let out = out_tx.clone();
    let stats_c = stats.clone();
    let promise = gst::Promise::with_change_func(move |reply| {
        if reply.is_err() {
            stats_c.fail("set-remote-description(offer) failed");
            return;
        }
        if let Err(error) = create_answer(&webrtc_c, &pipeline_c, &out, &stats_c) {
            stats_c.fail(error.to_string());
        }
    });
    webrtc.emit_by_name::<()>("set-remote-description", &[&offer, &promise]);
    Ok(())
}

fn create_answer(
    webrtc: &gst::Element,
    pipeline: &gst::Pipeline,
    out_tx: &mpsc::Sender<SignalingMsg>,
    stats: &Arc<LiveStats>,
) -> Result<()> {
    let webrtc_c = webrtc.clone();
    let pipeline_c = pipeline.clone();
    let out = out_tx.clone();
    let stats_c = stats.clone();
    let promise =
        gst::Promise::with_change_func(move |reply| match extract_description(reply, "answer") {
            Ok(answer) => {
                webrtc_c
                    .emit_by_name::<()>("set-local-description", &[&answer, &None::<gst::Promise>]);
                match description_text(&answer) {
                    Ok(text) => {
                        let _ = out.send(SignalingMsg::Answer { sdp: text });
                        if let Err(error) = pipeline_c.set_state(gst::State::Playing) {
                            stats_c.fail(format!("pipeline PLAYING: {error}"));
                        }
                    }
                    Err(error) => stats_c.fail(error),
                }
            }
            Err(error) => stats_c.fail(error),
        });
    webrtc.emit_by_name::<()>("create-answer", &[&None::<gst::Structure>, &promise]);
    Ok(())
}

fn handle_answer(
    webrtc: &gst::Element,
    pipeline: &gst::Pipeline,
    sdp_text: &str,
    stats: &Arc<LiveStats>,
) -> Result<()> {
    let message = sdp::SDPMessage::parse_buffer(sdp_text.as_bytes())
        .map_err(|_| MediaError::Gst("bad SDP answer".into()))?;
    let answer = webrtc::WebRTCSessionDescription::new(webrtc::WebRTCSDPType::Answer, message);
    let pipeline_c = pipeline.clone();
    let stats_c = stats.clone();
    let promise = gst::Promise::with_change_func(move |reply| {
        if reply.is_err() {
            stats_c.fail("set-remote-description(answer) failed");
            return;
        }
        if let Err(error) = pipeline_c.set_state(gst::State::Playing) {
            stats_c.fail(format!("pipeline PLAYING: {error}"));
        }
    });
    webrtc.emit_by_name::<()>("set-remote-description", &[&answer, &promise]);
    Ok(())
}

fn extract_description(
    reply: std::result::Result<Option<&gst::StructureRef>, gst::PromiseError>,
    key: &str,
) -> std::result::Result<webrtc::WebRTCSessionDescription, String> {
    let reply = reply.map_err(|e| format!("promise error: {e:?}"))?;
    let structure = reply.ok_or_else(|| "promise returned no reply".to_string())?;
    structure
        .get::<webrtc::WebRTCSessionDescription>(key)
        .map_err(|e| e.to_string())
}

fn description_text(
    desc: &webrtc::WebRTCSessionDescription,
) -> std::result::Result<String, String> {
    desc.sdp()
        .as_text()
        .map(|s| s.to_string())
        .map_err(|_| "SDP did not have text representation".to_string())
}

fn update_states(webrtc: &gst::Element, pipeline: &gst::Pipeline, stats: &LiveStats) {
    let connection = webrtc.property::<webrtc::WebRTCPeerConnectionState>("connection-state");
    let ice = webrtc.property::<webrtc::WebRTCICEConnectionState>("ice-connection-state");
    let gathering = webrtc.property::<webrtc::WebRTCICEGatheringState>("ice-gathering-state");
    let signaling = webrtc.property::<webrtc::WebRTCSignalingState>("signaling-state");
    let pipeline_state = pipeline.current_state();
    if let Ok(mut slot) = stats.connection_state.lock() {
        *slot = format!("{connection:?}");
    }
    if let Ok(mut slot) = stats.ice_connection_state.lock() {
        *slot = format!("{ice:?}");
    }
    if let Ok(mut slot) = stats.ice_gathering_state.lock() {
        *slot = format!("{gathering:?}");
    }
    if let Ok(mut slot) = stats.signaling_state.lock() {
        *slot = format!("{signaling:?}");
    }
    if let Ok(mut slot) = stats.pipeline_state.lock() {
        *slot = format!("{pipeline_state:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_report_requires_a_selected_transport_pair() {
        crate::init().unwrap();
        let local = gst::Structure::builder("candidate")
            .field("address", "192.0.2.1")
            .field("port", 5000u32)
            .field("protocol", "udp")
            .build();
        let remote = gst::Structure::builder("candidate")
            .field("ip", "192.0.2.2")
            .field("port", 6000u32)
            .field("protocol", "udp")
            .build();
        let pair = gst::Structure::builder("pair")
            .field("local-candidate-id", "local")
            .field("remote-candidate-id", "remote")
            .build();
        let mut report = gst::Structure::builder("report")
            .field("local", local)
            .field("remote", remote)
            .field("pair", pair)
            .build();
        assert_eq!(selected_candidate_pair(&report), None);
        report.set(
            "transport",
            gst::Structure::builder("transport")
                .field("selected-candidate-pair-id", "pair")
                .build(),
        );
        assert_eq!(
            selected_candidate_pair(&report).as_deref(),
            Some("192.0.2.1:5000/udp ↔ 192.0.2.2:6000/udp")
        );
    }

    #[test]
    fn payload_is_blocked_until_authorized() {
        crate::init().unwrap();
        let pipeline = gst::parse::launch("videotestsrc is-live=true ! identity name=gate ! fakesink name=sink signal-handoffs=true")
            .unwrap().downcast::<gst::Pipeline>().unwrap();
        let authorized = Arc::new(AtomicBool::new(false));
        gate_payload(
            &pipeline.by_name("gate").unwrap().static_pad("src").unwrap(),
            authorized.clone(),
        );
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let observed = count.clone();
        pipeline
            .by_name("sink")
            .unwrap()
            .connect("handoff", false, move |_| {
                observed.fetch_add(1, Ordering::SeqCst);
                None
            });
        pipeline.set_state(gst::State::Playing).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        authorized.store(true, Ordering::SeqCst);
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while count.load(Ordering::SeqCst) == 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        pipeline.set_state(gst::State::Null).unwrap();
        assert!(count.load(Ordering::SeqCst) > 0);
    }

    #[test]
    fn loopback_ice_binding_matches_platform() {
        // Both roles receive the same value, so host qualification binds the
        // one loopback family that exists on the platform.
        for address in ["127.0.0.1", "::1", "127.5.6.7"] {
            let bound = local_ice_binding(address.parse().unwrap());
            assert!(bound.is_loopback());
            if cfg!(target_os = "windows") {
                assert_eq!(bound, "::1".parse::<std::net::IpAddr>().unwrap());
            } else {
                assert_eq!(bound, "127.0.0.1".parse::<std::net::IpAddr>().unwrap());
            }
        }
        let lan = "192.0.2.10".parse::<std::net::IpAddr>().unwrap();
        assert_eq!(local_ice_binding(lan), lan);
    }

    #[test]
    fn send_bin_descriptions_build() {
        crate::init().unwrap();
        for codec in [VideoCodec::Vp8, VideoCodec::H264] {
            let mut config = MediaConfig::sender(codec, VideoSourceKind::TestPattern);
            config.audio_source = AudioSourceKind::Test;
            let video = build_video_bin(&config, &mut CaptureWorkers::default()).unwrap();
            let audio = build_audio_bin(&config, &mut CaptureWorkers::default()).unwrap();
            assert!(!video.src_pads().is_empty());
            assert!(!audio.src_pads().is_empty());
        }
    }
}

#[cfg(test)]
mod playback_selection_tests {
    use super::*;

    #[test]
    fn playback_uses_sink_monitor_and_microphone_rejects_monitor() {
        assert_eq!(
            pulse_capture_description(AudioSourceKind::System, "alsa_output.hw_0_1").unwrap(),
            "pulsesrc device=alsa_output.hw_0_1.monitor do-timestamp=true"
        );
        assert!(pulse_capture_description(
            AudioSourceKind::Microphone,
            "alsa_output.hw_0_1.monitor"
        )
        .is_err());
        assert_eq!(
            pulse_capture_description(AudioSourceKind::Microphone, "alsa_input.hw_0_13").unwrap(),
            "pulsesrc device=alsa_input.hw_0_13 do-timestamp=true"
        );
    }

    #[test]
    fn audio_device_names_cannot_inject_pipeline_elements() {
        for name in ["", "sink ! audiotestsrc", "sink\"", "sink\n"] {
            assert!(pulse_capture_description(AudioSourceKind::System, name).is_err());
        }
    }
}
