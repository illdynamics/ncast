//! GStreamer WebRTC media engine for Ncast.
//!
//! The engine implements two genuine, independent roles:
//!
//! * [`Role::Send`] encodes a real video source (test pattern or screen) and an
//!   optional audio source into VP8 or H.264 + Opus RTP through `webrtcbin`.
//! * [`Role::Receive`] accepts an authenticated peer's RTP, depayloads and
//!   decodes it, then either renders it (video sink + audio sink) or counts
//!   genuinely decoded buffers for headless qualification.
//!
//! Media never starts by itself. The caller must authenticate the peer and send
//! [`EngineMsg::Start`] only after consent. Signaling is carried by the caller
//! (network session service or in-process loopback) through ordinary channels.
#![forbid(unsafe_code)]

mod engine;

pub use engine::MediaSession;

use gst::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("gstreamer: {0}")]
    Gst(String),
    #[error("signaling channel closed")]
    SignalingClosed,
    #[error("timed out waiting for media")]
    Timeout,
    #[error("pipeline error: {0}")]
    Pipeline(String),
    #[error("unsupported configuration: {0}")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, MediaError>;

pub fn init() -> Result<()> {
    gst::init().map_err(|e| MediaError::Gst(e.to_string()))?;
    Ok(())
}

/// Point GStreamer at the runtime bundled next to the executable.
///
/// The desktop installers place the plugin set under `lib/gstreamer-1.0` on
/// Windows and under `Ncast.app/Contents/Resources/gstreamer-1.0` on macOS.
/// Both the GUI and the command-line tools share this helper so a packaged
/// `ncast-recv --selftest` behaves exactly like the GUI.
pub fn prepare_bundled_runtime() {
    #[cfg(target_os = "windows")]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let plugins = dir.join("lib").join("gstreamer-1.0");
                if plugins.is_dir() {
                    // The installer carries its own runtime. Never discover
                    // build-host or third-party plugin directories by accident.
                    std::env::set_var("GST_PLUGIN_PATH", &plugins);
                    std::env::set_var("GST_PLUGIN_PATH_1_0", &plugins);
                    std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", "");
                }
                let scanner = dir.join("gst-plugin-scanner.exe");
                if scanner.is_file() {
                    std::env::set_var("GST_PLUGIN_SCANNER", &scanner);
                }
                let mut paths = vec![dir.to_path_buf()];
                if let Some(old) = std::env::var_os("PATH") {
                    paths.extend(std::env::split_paths(&old));
                }
                if let Ok(joined) = std::env::join_paths(paths) {
                    std::env::set_var("PATH", joined);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            // Contents/MacOS/<binary> -> Contents
            if let Some(contents) = exe.parent().and_then(|p| p.parent()) {
                let plugins = contents.join("Resources").join("gstreamer-1.0");
                if plugins.is_dir() {
                    std::env::set_var("GST_PLUGIN_PATH", &plugins);
                    // Packaged qualification must not borrow build-host plugins.
                    std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", "");
                }
                let scanner = contents.join("Resources").join("gst-plugin-scanner");
                if scanner.is_file() {
                    std::env::set_var("GST_PLUGIN_SCANNER", &scanner);
                }
                let frameworks = contents.join("Frameworks");
                if frameworks.is_dir() {
                    let mut paths = vec![frameworks];
                    if let Some(old) = std::env::var_os("DYLD_FALLBACK_LIBRARY_PATH") {
                        paths.extend(std::env::split_paths(&old));
                    }
                    if let Ok(joined) = std::env::join_paths(paths) {
                        std::env::set_var("DYLD_FALLBACK_LIBRARY_PATH", joined);
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoCodec {
    Vp8,
    H264,
}

impl VideoCodec {
    pub fn rtp_encoding(self) -> &'static str {
        match self {
            VideoCodec::Vp8 => "VP8",
            VideoCodec::H264 => "H264",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            VideoCodec::Vp8 => "VP8",
            VideoCodec::H264 => "H.264",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "vp8" => Some(VideoCodec::Vp8),
            "h264" | "h.264" | "avc" => Some(VideoCodec::H264),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Send,
    Receive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoSourceKind {
    /// Synthetic moving test pattern. Useful for diagnostics and CI.
    TestPattern,
    /// Real screen capture through the best available platform backend.
    Screen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSourceKind {
    None,
    /// Synthetic audio, used only for qualification.
    Test,
    /// Real microphone input through the platform backend.
    Microphone,
    /// Digital system playback capture; never substitutes microphone input.
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// Count decoded buffers only; no display and no audio playback.
    Headless,
    /// Render with `autovideosink` and play audio with `autoaudiosink`.
    AutoSink,
    /// Deliver decoded RGBA frames to the caller's frame slot and play audio.
    AppSink,
}

/// A decoded RGBA frame delivered to the GUI. Frames are copied and bounded to
/// the most recent one so a slow UI thread can never grow an unbounded queue.
#[derive(Clone, Debug)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub pts_ns: u64,
}

pub type FrameSlot = Arc<Mutex<Option<VideoFrame>>>;

pub fn new_frame_slot() -> FrameSlot {
    Arc::new(Mutex::new(None))
}

#[derive(Debug, Clone)]
pub struct MediaConfig {
    pub role: Role,
    pub codec: VideoCodec,
    pub video_source: VideoSourceKind,
    pub audio_source: AudioSourceKind,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub display: DisplayMode,
    pub frame_slot: Option<FrameSlot>,
    /// Optional caller-controlled STUN server (`stun://host:port`). No STUN/TURN
    /// is required for ordinary LAN operation.
    pub stun_server: Option<String>,
    /// Restrict ICE gathering to this local address; None discovers interfaces.
    pub local_ip: Option<std::net::IpAddr>,
    /// Network sessions keep payload blocked until the signed SDP binding verifies.
    pub require_verified_binding: bool,
}

impl MediaConfig {
    pub fn sender(codec: VideoCodec, source: VideoSourceKind) -> Self {
        Self {
            role: Role::Send,
            codec,
            video_source: source,
            audio_source: AudioSourceKind::Microphone,
            width: 1280,
            height: 720,
            fps: 30,
            bitrate_kbps: 2500,
            display: DisplayMode::Headless,
            frame_slot: None,
            stun_server: None,
            local_ip: None,
            require_verified_binding: false,
        }
    }

    pub fn receiver(display: DisplayMode) -> Self {
        Self {
            role: Role::Receive,
            codec: VideoCodec::Vp8,
            video_source: VideoSourceKind::TestPattern,
            audio_source: AudioSourceKind::None,
            width: 1280,
            height: 720,
            fps: 30,
            bitrate_kbps: 2500,
            display,
            frame_slot: None,
            stun_server: None,
            local_ip: None,
            require_verified_binding: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SignalingMsg {
    Offer {
        sdp: String,
    },
    Answer {
        sdp: String,
    },
    Ice {
        sdp_mline_index: u32,
        candidate: String,
    },
}

/// Control/negotiation messages injected into a running media session.
#[derive(Debug, Clone)]
pub enum EngineMsg {
    /// Begin negotiation (sender creates the offer).
    Start,
    /// Stop the session and release resources.
    Stop,
    Offer {
        sdp: String,
    },
    Answer {
        sdp: String,
    },
    Ice {
        sdp_mline_index: u32,
        candidate: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaStats {
    pub role: String,
    pub codec: String,
    /// Decoded video buffers observed at the receiver (or encoded sink for a
    /// sender-side diagnostics check).
    pub video_buffers: u64,
    /// Decoded audio buffers observed at the receiver.
    pub audio_buffers: u64,
    /// Number of decoded video frames whose pixels changed.
    pub changed_frames: u64,
    pub audio_bytes: u64,
    pub last_video_pts_ns: u64,
    pub width: u32,
    pub height: u32,
    pub connection_state: String,
    pub ice_connection_state: String,
    pub ice_gathering_state: String,
    pub signaling_state: String,
    pub pipeline_state: String,
    pub selected_candidate_pair: Option<String>,
    pub failed: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub(crate) struct LiveStats {
    pub video_buffers: AtomicU64,
    pub audio_buffers: AtomicU64,
    pub changed_frames: AtomicU64,
    pub audio_bytes: AtomicU64,
    pub last_video_pts_ns: AtomicU64,
    pub width: AtomicU32,
    pub height: AtomicU32,
    pub failed: AtomicBool,
    pub error: Mutex<Option<String>>,
    pub connection_state: Mutex<String>,
    pub ice_connection_state: Mutex<String>,
    pub ice_gathering_state: Mutex<String>,
    pub signaling_state: Mutex<String>,
    pub pipeline_state: Mutex<String>,
    pub selected_candidate_pair: Mutex<Option<String>>,
    pub last_frame_hash: AtomicU64,
}

impl LiveStats {
    pub fn fail(&self, msg: impl Into<String>) {
        self.failed.store(true, Ordering::SeqCst);
        if let Ok(mut slot) = self.error.lock() {
            if slot.is_none() {
                *slot = Some(msg.into());
            }
        }
    }

    pub fn snapshot(&self, role: Role, codec: VideoCodec) -> MediaStats {
        MediaStats {
            role: match role {
                Role::Send => "send".into(),
                Role::Receive => "receive".into(),
            },
            codec: codec.name().into(),
            video_buffers: self.video_buffers.load(Ordering::SeqCst),
            audio_buffers: self.audio_buffers.load(Ordering::SeqCst),
            changed_frames: self.changed_frames.load(Ordering::SeqCst),
            audio_bytes: self.audio_bytes.load(Ordering::SeqCst),
            last_video_pts_ns: self.last_video_pts_ns.load(Ordering::SeqCst),
            width: self.width.load(Ordering::SeqCst),
            height: self.height.load(Ordering::SeqCst),
            connection_state: self
                .connection_state
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default(),
            ice_connection_state: self
                .ice_connection_state
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default(),
            ice_gathering_state: self
                .ice_gathering_state
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default(),
            signaling_state: self
                .signaling_state
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default(),
            pipeline_state: self
                .pipeline_state
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default(),
            selected_candidate_pair: self
                .selected_candidate_pair
                .lock()
                .ok()
                .and_then(|v| v.clone()),
            failed: self.failed.load(Ordering::SeqCst),
            error: self.error.lock().ok().and_then(|s| s.clone()),
        }
    }
}

fn mix_hash(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
}

fn frame_hash(buffer: &gst::Buffer) -> u64 {
    // Important: hash the pixel payload only. Mixing PTS (or other timing
    // metadata) into this hash would make every frame look "changed" even for
    // a completely static source, which would turn the qualification gate into
    // a meaningless counter. Buffer length is included so a truncated frame
    // cannot hash the same as a complete one.
    let mut hash = 0xcbf29ce484222325u64;
    if let Ok(map) = buffer.map_readable() {
        let data = map.as_slice();
        if !data.is_empty() {
            let step = (data.len() / 128).max(1);
            for i in (0..data.len()).step_by(step).take(128) {
                hash = mix_hash(hash, data[i]);
            }
        }
        hash = mix_hash(hash, (data.len() & 0xff) as u8);
        hash = mix_hash(hash, ((data.len() >> 8) & 0xff) as u8);
    }
    hash
}

fn record_video_buffer(stats: &LiveStats, pad: &gst::Pad, buffer: &gst::Buffer) {
    stats.video_buffers.fetch_add(1, Ordering::SeqCst);
    if let Some(pts) = buffer.pts() {
        stats
            .last_video_pts_ns
            .store(pts.nseconds(), Ordering::SeqCst);
    }
    if let Some(caps) = pad.current_caps() {
        if let Some(s) = caps.structure(0) {
            if let Ok(w) = s.get::<i32>("width") {
                stats.width.store(w.max(0) as u32, Ordering::SeqCst);
            }
            if let Ok(h) = s.get::<i32>("height") {
                stats.height.store(h.max(0) as u32, Ordering::SeqCst);
            }
        }
    }
    let hash = frame_hash(buffer);
    let previous = stats.last_frame_hash.swap(hash, Ordering::SeqCst);
    if previous != 0 && previous != hash {
        stats.changed_frames.fetch_add(1, Ordering::SeqCst);
    }
}

fn record_audio_buffer(stats: &LiveStats, buffer: &gst::Buffer) {
    stats.audio_buffers.fetch_add(1, Ordering::SeqCst);
    stats
        .audio_bytes
        .fetch_add(buffer.size() as u64, Ordering::SeqCst);
}

/// Run a full in-process sender/receiver WebRTC exchange and count genuinely
/// decoded media buffers. This exercises real DTLS-SRTP/RTP transport through
/// `webrtcbin`: a send-only encoder pipeline and an independent receive-only
/// decode pipeline.
pub fn run_loopback(codec: VideoCodec, timeout: Duration) -> Result<MediaStats> {
    init()?;
    let mut sender_config = MediaConfig::sender(codec, VideoSourceKind::TestPattern);
    sender_config.audio_source = AudioSourceKind::Test;
    sender_config.display = DisplayMode::Headless;
    sender_config.width = 640;
    sender_config.height = 360;
    sender_config.fps = 30;
    sender_config.local_ip = Some(std::net::Ipv4Addr::LOCALHOST.into());

    let mut receiver_config = MediaConfig::receiver(DisplayMode::Headless);
    receiver_config.codec = codec;
    receiver_config.local_ip = Some(std::net::Ipv4Addr::LOCALHOST.into());

    let sender = MediaSession::start(sender_config)?;
    let receiver = MediaSession::start(receiver_config)?;

    let deadline = std::time::Instant::now() + timeout;
    let mut started = false;

    std::thread::sleep(Duration::from_millis(800));
    let debug = std::env::var_os("NCAST_MEDIA_DEBUG").is_some();
    let mut last_debug = std::time::Instant::now();
    while std::time::Instant::now() < deadline {
        if debug && last_debug.elapsed() > Duration::from_secs(2) {
            last_debug = std::time::Instant::now();
            eprintln!("[loopback] sender {:?}", sender.stats());
            eprintln!("[loopback] receiver {:?}", receiver.stats());
        }
        if !started {
            sender.send(EngineMsg::Start);
            started = true;
        }
        // Relay signaling both ways.
        for _ in 0..32 {
            if let Some(msg) = sender.try_recv() {
                match msg {
                    SignalingMsg::Offer { sdp } => {
                        if debug {
                            eprintln!("[loopback] offer {} bytes", sdp.len());
                        }
                        receiver.send(EngineMsg::Offer { sdp });
                    }
                    SignalingMsg::Answer { sdp } => {
                        if debug {
                            eprintln!("[loopback] answer {} bytes", sdp.len());
                        }
                        sender.send(EngineMsg::Answer { sdp });
                    }
                    SignalingMsg::Ice {
                        sdp_mline_index,
                        candidate,
                    } => {
                        receiver.send(EngineMsg::Ice {
                            sdp_mline_index,
                            candidate,
                        });
                    }
                }
            }
            if let Some(msg) = receiver.try_recv() {
                match msg {
                    SignalingMsg::Offer { sdp } => {
                        sender.send(EngineMsg::Offer { sdp });
                    }
                    SignalingMsg::Answer { sdp } => {
                        if debug {
                            eprintln!("[loopback] answer {} bytes", sdp.len());
                        }
                        sender.send(EngineMsg::Answer { sdp });
                    }
                    SignalingMsg::Ice {
                        sdp_mline_index,
                        candidate,
                    } => {
                        sender.send(EngineMsg::Ice {
                            sdp_mline_index,
                            candidate,
                        });
                    }
                }
            }
        }

        let last_stats = receiver.stats();
        let sender_stats = sender.stats();
        if last_stats.failed {
            sender.stop();
            receiver.stop();
            return Err(MediaError::Pipeline(
                last_stats
                    .error
                    .or(sender_stats.error)
                    .unwrap_or_else(|| "media pipeline failed".into()),
            ));
        }
        // Require a meaningful moving-video sample plus audio. 100 decoded
        // buffers is a little over three seconds at 30 fps.
        if last_stats.video_buffers >= 100
            && last_stats.changed_frames >= 10
            && last_stats.audio_buffers >= 20
        {
            sender.stop();
            receiver.stop();
            return Ok(last_stats);
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    sender.stop();
    receiver.stop();
    Err(MediaError::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_hash_detects_changes() {
        gst::init().unwrap();
        let a = gst::Buffer::from_slice(vec![0u8; 64]);
        let b = gst::Buffer::from_slice(vec![1u8; 64]);
        assert_ne!(frame_hash(&a), frame_hash(&b));
        assert_eq!(frame_hash(&a), frame_hash(&a));
    }

    #[test]
    fn frame_hash_ignores_timing_metadata() {
        gst::init().unwrap();
        let mut a = gst::Buffer::from_slice(vec![7u8; 64]);
        a.get_mut()
            .unwrap()
            .set_pts(gst::ClockTime::from_nseconds(1));
        let mut b = gst::Buffer::from_slice(vec![7u8; 64]);
        b.get_mut()
            .unwrap()
            .set_pts(gst::ClockTime::from_nseconds(999_999));
        assert_eq!(frame_hash(&a), frame_hash(&b));
    }

    #[test]
    fn codec_names_roundtrip() {
        for codec in [VideoCodec::Vp8, VideoCodec::H264] {
            assert_eq!(VideoCodec::parse(codec.name()), Some(codec));
        }
    }
}
