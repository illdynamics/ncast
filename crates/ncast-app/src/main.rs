//! Ncast desktop application.
//!
//! The GUI is a thin control plane over the shared [`ncast_session`] engine:
//! Cast starts a real authenticated WebRTC sender, Receive runs a real
//! authenticated listener, and decoded remote video is rendered in the window
//! from decoded RGBA frames while audio plays through the system sink.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use ncast_media::{
    new_frame_slot, AudioSourceKind, DisplayMode, FrameSlot, MediaConfig, VideoCodec,
    VideoSourceKind,
};
use ncast_security::{decode_fingerprint, Identity, PairingToken, RememberedReceiver, TrustStore};
use ncast_session::{
    Consent, ConsentHandle, PeerInfo, Receiver, ReceiverParams, SenderParams, Session, SessionStats,
};
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn app_home() -> PathBuf {
    if let Some(home) = std::env::var_os("NCAST_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(home);
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("Ncast");
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Ncast");
    }
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".ncast")
    } else {
        PathBuf::from("ncast-data")
    }
}

fn discover_interfaces() -> Vec<String> {
    #[cfg(any(unix, windows))]
    {
        ncast_discovery::enumerate_interfaces()
            .map(|ifaces| {
                let mut out: Vec<String> = ifaces
                    .iter()
                    .filter(|i| !i.addr.is_loopback() && !i.addr.is_unspecified())
                    .map(|i| format!("{} — {}", i.name, i.addr))
                    .collect();
                out.sort();
                out.dedup();
                out
            })
            .unwrap_or_default()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Vec::new()
    }
}

#[cfg(any(unix, windows))]
fn first_non_loopback_ip() -> Option<String> {
    ncast_discovery::candidate_ips(ncast_discovery::CandidatePolicy {
        allow_loopback: false,
        allow_link_local: false,
        allow_unspecified: false,
    })
    .ok()
    .and_then(|ips| {
        ips.into_iter()
            .find(|ip| !ip.is_loopback())
            .map(|ip| ip.to_string())
    })
}

#[cfg(not(any(unix, windows)))]
fn first_non_loopback_ip() -> Option<String> {
    None
}

fn resolve_endpoint(address: &str) -> Result<SocketAddr, String> {
    address
        .to_socket_addrs()
        .map_err(|e| format!("resolve {address}: {e}"))?
        .next()
        .ok_or_else(|| format!("{address} resolved to no addresses"))
}

#[derive(Clone, PartialEq)]
enum Tab {
    Cast,
    Receive,
    Devices,
    About,
}

struct CastConfig {
    width: u32,
    height: u32,
    fps: u32,
    bitrate: u32,
    codec: usize,
    audio: usize,
    source: usize,
}

impl Default for CastConfig {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            fps: 30,
            bitrate: 2500,
            codec: 0,
            audio: 1,
            source: 0,
        }
    }
}

struct CastUi {
    cfg: CastConfig,
    address: String,
    token: String,
    expect: String,
    remember: bool,
    pending_endpoint: Option<SocketAddr>,
    session: Option<Arc<Session>>,
    worker: Option<mpsc::Receiver<Result<Arc<Session>, String>>>,
    status: String,
    busy: bool,
}

struct ReceiveUi {
    port: String,
    token: Option<String>,
    fingerprint: String,
    pending: Option<PeerInfo>,
    handle: Option<ConsentHandle>,
    frame_slot: FrameSlot,
    texture: Option<egui::TextureHandle>,
    session: Option<Arc<Session>>,
    worker: Option<mpsc::Receiver<Result<Option<Arc<Session>>, String>>>,
    stop: Option<Arc<AtomicBool>>,
    listening: bool,
    status: String,
}

impl Default for ReceiveUi {
    fn default() -> Self {
        Self {
            port: "47878".into(),
            token: None,
            fingerprint: String::new(),
            pending: None,
            handle: None,
            frame_slot: new_frame_slot(),
            texture: None,
            session: None,
            worker: None,
            stop: None,
            listening: false,
            status: "Not listening.".into(),
        }
    }
}

struct NcastApp {
    home: PathBuf,
    identity: Identity,
    store: TrustStore,
    logo: egui::TextureHandle,
    tab: Tab,
    cast: CastUi,
    receive: ReceiveUi,
    interface_lines: Vec<String>,
    local_ip: String,
    #[cfg(any(unix, windows))]
    discovery: Option<mpsc::Receiver<Result<Vec<ncast_discovery::DiscoveredReceiver>, String>>>,
    #[cfg(any(unix, windows))]
    discovered: Vec<ncast_discovery::DiscoveredReceiver>,
    #[cfg(any(unix, windows))]
    advertiser: Option<ncast_discovery::Advertiser>,
}

impl NcastApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, ncast_security::SecurityError> {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let home = app_home();
        let identity = Identity::load_or_create(&home.join("identity.key"))?;
        let store = TrustStore::open(home.join("peers.json"))?;
        let remembered = RememberedReceiver::load(&home.join("remembered-receiver.json"), &store)
            .unwrap_or_else(|error| {
                eprintln!("ncast-app: could not read remembered receiver: {error}");
                None
            });
        let logo = load_logo(cc);
        Ok(Self {
            home,
            identity,
            store,
            logo,
            tab: Tab::Cast,
            cast: CastUi {
                cfg: CastConfig::default(),
                address: remembered
                    .as_ref()
                    .map(|r| r.endpoint.clone())
                    .unwrap_or_default(),
                token: String::new(),
                expect: remembered
                    .as_ref()
                    .map(|r| r.fingerprint.clone())
                    .unwrap_or_default(),
                remember: remembered.is_some(),
                pending_endpoint: None,
                session: None,
                worker: None,
                status: if remembered.is_some() {
                    "Remembered receiver ready. Press Cast to reconnect.".into()
                } else {
                    "Ready. Paste a pairing token and press Cast.".into()
                },
                busy: false,
            },
            receive: ReceiveUi::default(),
            interface_lines: discover_interfaces(),
            local_ip: String::new(),
            #[cfg(any(unix, windows))]
            discovery: None,
            #[cfg(any(unix, windows))]
            discovered: Vec::new(),
            #[cfg(any(unix, windows))]
            advertiser: None,
        })
    }

    fn load_identity(&self) -> Result<Identity, String> {
        Identity::load_or_create(&self.home.join("identity.key"))
            .map_err(|e| format!("identity: {e}"))
    }

    fn start_cast(&mut self) {
        if self.cast.busy || self.cast.session.is_some() {
            return;
        }
        let token = match self.cast.token.trim() {
            "" => None,
            text => match PairingToken::parse(text) {
                Ok(token) => Some(token),
                Err(error) => {
                    self.cast.status = format!("Invalid pairing token: {error}");
                    return;
                }
            },
        };
        let (address, expected, secret) = if let Some(token) = &token {
            let address = if self.cast.address.trim().is_empty() {
                if token.host.contains(':') {
                    format!("[{}]:{}", token.host, token.port)
                } else {
                    format!("{}:{}", token.host, token.port)
                }
            } else {
                self.cast.address.trim().to_owned()
            };
            let expected = if self.cast.expect.trim().is_empty() {
                token.fingerprint
            } else {
                match decode_fingerprint(self.cast.expect.trim()) {
                    Ok(fp) if fp == token.fingerprint => fp,
                    Ok(_) => {
                        self.cast.status = "Fingerprint does not match pairing token.".into();
                        return;
                    }
                    Err(error) => {
                        self.cast.status = format!("Invalid fingerprint: {error}");
                        return;
                    }
                }
            };
            (address, expected, Some(token.secret))
        } else {
            let address = self.cast.address.trim().to_owned();
            let expect = self.cast.expect.trim().to_owned();
            if address.is_empty() || expect.is_empty() {
                self.cast.status =
                    "Enter a pairing token, or a manual address plus the receiver fingerprint."
                        .into();
                return;
            }
            match decode_fingerprint(&expect) {
                Ok(fp) => (address, fp, None),
                Err(error) => {
                    self.cast.status = format!("Invalid fingerprint: {error}");
                    return;
                }
            }
        };
        let addr = match resolve_endpoint(&address) {
            Ok(addr) => addr,
            Err(error) => {
                self.cast.status = error;
                return;
            }
        };
        let identity = match self.load_identity() {
            Ok(identity) => identity,
            Err(error) => {
                self.cast.status = error;
                return;
            }
        };

        let codec = if self.cast.cfg.codec == 0 {
            VideoCodec::Vp8
        } else {
            VideoCodec::H264
        };
        let source = if self.cast.cfg.source == 0 {
            VideoSourceKind::TestPattern
        } else {
            VideoSourceKind::Screen
        };
        let mut media = MediaConfig::sender(codec, source);
        media.width = self.cast.cfg.width.max(320);
        media.height = self.cast.cfg.height.max(240);
        media.fps = self.cast.cfg.fps.max(1);
        media.bitrate_kbps = self.cast.cfg.bitrate.max(100);
        media.audio_source = match self.cast.cfg.audio {
            0 => AudioSourceKind::None,
            2 => AudioSourceKind::Microphone,
            3 => AudioSourceKind::System,
            _ => AudioSourceKind::Test,
        };
        media.display = DisplayMode::Headless;
        media.local_ip = match self.selected_local_ip() {
            Ok(ip) => ip,
            Err(error) => {
                self.cast.status = error;
                return;
            }
        };

        let mut params = SenderParams::new(identity, self.home.join("peers.json"), media);
        params.display_name = device_name();
        let (tx, rx) = mpsc::channel();
        self.cast.worker = Some(rx);
        self.cast.pending_endpoint = Some(addr);
        self.cast.busy = true;
        self.cast.status = format!("Authenticating with {addr}…");
        std::thread::spawn(move || {
            let result = Session::connect(addr, params, expected, secret)
                .map(Arc::new)
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
    }

    fn stop_cast(&mut self) {
        if let Some(session) = self.cast.session.take() {
            session.stop();
        }
        self.cast.worker = None;
        self.cast.pending_endpoint = None;
        self.cast.busy = false;
        self.cast.status = "Stopped.".into();
    }

    fn start_receive(&mut self) {
        if self.receive.listening || self.receive.session.is_some() {
            return;
        }
        let port: u16 = match self.receive.port.trim().parse() {
            Ok(port) if port != 0 => port,
            _ => {
                self.receive.status = "Enter a valid listen port.".into();
                return;
            }
        };
        let identity = match self.load_identity() {
            Ok(identity) => identity,
            Err(error) => {
                self.receive.status = error;
                return;
            }
        };
        let codec = if self.cast.cfg.codec == 0 {
            VideoCodec::Vp8
        } else {
            VideoCodec::H264
        };
        let mut media = MediaConfig::receiver(DisplayMode::AppSink);
        media.codec = codec;
        // Each listener owns a fresh slot so a stopped worker cannot publish
        // stale frames into a new session.
        self.receive.frame_slot = new_frame_slot();
        self.receive.texture = None;
        media.frame_slot = Some(self.receive.frame_slot.clone());
        let local_ip = match self.selected_local_ip() {
            Ok(ip) => ip,
            Err(error) => {
                self.receive.status = error;
                return;
            }
        };
        media.local_ip = local_ip;
        let (consent, handle) = Consent::manual();
        let receiver = match Receiver::bind(
            SocketAddr::new(
                local_ip.unwrap_or(std::net::Ipv4Addr::UNSPECIFIED.into()),
                port,
            ),
            ReceiverParams::new(identity, self.home.join("peers.json"), media),
            consent,
        ) {
            Ok(receiver) => receiver,
            Err(error) => {
                self.receive.status = format!("Listen failed: {error}");
                return;
            }
        };
        let bound = match receiver.local_addr() {
            Ok(bound) => bound,
            Err(error) => {
                self.receive.status = format!("Listen failed: {error}");
                return;
            }
        };
        let token_host = local_ip
            .map(|ip| ip.to_string())
            .or_else(first_non_loopback_ip)
            .unwrap_or_else(|| "127.0.0.1".into());
        let token = match receiver.begin_pairing(&token_host) {
            Ok(token) => token,
            Err(error) => {
                self.receive.status = format!("Pairing failed: {error}");
                return;
            }
        };
        #[cfg(any(unix, windows))]
        if let Some(ip) = local_ip {
            let fp = hex::encode(self.identity.fingerprint());
            let name = format!("ncast-{}", &fp[..12]);
            match ncast_discovery::Advertiser::scoped(ip).and_then(|mut advert| {
                advert.register(&name, &name, bound.port(), &[ip], &[("fp", fp.as_str())])?;
                Ok(advert)
            }) {
                Ok(advert) => self.advertiser = Some(advert),
                Err(error) => eprintln!("ncast-app: discovery advertisement: {error}"),
            }
        }
        self.receive.token = Some(token.encode());
        self.receive.fingerprint = hex::encode(self.identity.fingerprint());
        self.receive.handle = Some(handle);
        self.receive.pending = None;
        let stop = Arc::new(AtomicBool::new(false));
        self.receive.stop = Some(stop.clone());
        let (tx, rx) = mpsc::channel();
        self.receive.worker = Some(rx);
        self.receive.listening = true;
        self.receive.status = format!("Listening on {bound}; waiting for an authenticated peer.");
        std::thread::spawn(move || {
            let result = receiver
                .accept_with_stop(&stop)
                .map(|session| session.map(Arc::new))
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
    }

    fn stop_receive(&mut self) {
        #[cfg(any(unix, windows))]
        {
            self.advertiser = None;
        }
        if let Some(stop) = &self.receive.stop {
            stop.store(true, Ordering::SeqCst);
        }
        if let Some(session) = self.receive.session.take() {
            session.stop();
        }
        if let Some(handle) = &self.receive.handle {
            handle.cancel();
        }
        self.receive.worker = None;
        self.receive.handle = None;
        self.receive.pending = None;
        self.receive.listening = false;
        self.receive.token = None;
        self.receive.stop = None;
        self.receive.frame_slot = new_frame_slot();
        self.receive.texture = None;
        self.receive.status = "Stopped.".into();
    }

    fn poll_workers(&mut self, ctx: &egui::Context) {
        #[cfg(any(unix, windows))]
        self.poll_discovery(ctx);
        if let Some(rx) = &self.cast.worker {
            match rx.try_recv() {
                Ok(Ok(session)) => {
                    self.cast.status = "Authenticated. Media starting…".into();
                    // Session::connect has authenticated the peer and persisted
                    // its identity; never persist the single-use token secret.
                    if let Ok(store) = TrustStore::open(self.home.join("peers.json")) {
                        self.store = store;
                    }
                    if let Some(endpoint) = self.cast.pending_endpoint.take() {
                        let stats = session.stats();
                        if stats.authenticated {
                            self.cast.address = endpoint.to_string();
                            self.cast.expect = stats.peer_fingerprint;
                            self.cast.token.clear();
                            if self.cast.remember {
                                let saved = RememberedReceiver {
                                    endpoint: self.cast.address.clone(),
                                    fingerprint: self.cast.expect.clone(),
                                };
                                if let Err(error) = saved
                                    .save(&self.home.join("remembered-receiver.json"), &self.store)
                                {
                                    self.cast.status =
                                        format!("Authenticated; saving receiver failed: {error}");
                                }
                            }
                        }
                    }
                    self.cast.session = Some(session);
                    self.cast.worker = None;
                    self.cast.busy = false;
                }
                Ok(Err(error)) => {
                    self.cast.status = format!("Cast failed: {error}");
                    self.cast.worker = None;
                    self.cast.busy = false;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.cast.status = "Cast worker stopped unexpectedly.".into();
                    self.cast.worker = None;
                    self.cast.busy = false;
                }
            }
        }
        self.receive.pending = self
            .receive
            .handle
            .as_ref()
            .and_then(ConsentHandle::pending);
        if let Some(rx) = &self.receive.worker {
            match rx.try_recv() {
                Ok(Ok(Some(session))) => {
                    self.receive.status = "Peer accepted. Receiving media…".into();
                    if let Ok(store) = TrustStore::open(self.home.join("peers.json")) {
                        self.store = store;
                    }
                    self.receive.session = Some(session);
                    self.receive.worker = None;
                    self.receive.listening = false;
                    self.receive.pending = None;
                    self.receive.token = None;
                }
                Ok(Ok(None)) => {
                    self.receive.worker = None;
                    self.receive.listening = false;
                }
                Ok(Err(error)) => {
                    self.receive.status = format!("Receive failed: {error}");
                    self.receive.worker = None;
                    self.receive.listening = false;
                    self.receive.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receive.worker = None;
                    self.receive.listening = false;
                    if !self.receive.status.starts_with("Receive failed:") {
                        self.receive.status =
                            "Receiver stopped unexpectedly. Start listening again.".into();
                    }
                }
            }
        }
        if let Some(stats) = self.cast.session.as_ref().map(|session| session.stats()) {
            if stats.state == "stopped" || stats.media.failed {
                self.stop_cast();
                self.cast.status = stats.error.unwrap_or_else(|| "Session ended.".into());
            } else if stats.authenticated && stats.transcript_verified {
                self.cast.status = format!(
                    "Authenticated. Connection: {} · pipeline: {}",
                    stats.media.connection_state, stats.media.pipeline_state
                );
            }
        }
        if let Some(stats) = self.receive.session.as_ref().map(|session| session.stats()) {
            if stats.state == "stopped" || stats.media.failed {
                self.stop_receive();
                self.receive.status = stats
                    .error
                    .unwrap_or_else(|| "Session ended. Start listening to reconnect.".into());
            }
        }
        #[cfg(any(unix, windows))]
        if !self.receive.listening {
            self.advertiser = None;
        }
        if let Some(frame) = self
            .receive
            .frame_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
        {
            let expected = (frame.width as usize) * (frame.height as usize) * 4;
            if frame.rgba.len() == expected && frame.width > 0 && frame.height > 0 {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [frame.width as usize, frame.height as usize],
                    &frame.rgba,
                );
                if let Some(texture) = &mut self.receive.texture {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.receive.texture = Some(ctx.load_texture(
                        "ncast-remote-video",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
        if self.cast.session.is_some() || self.receive.session.is_some() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.cast.worker.is_some() || self.receive.worker.is_some() {
            // Worker messages and consent requests do not themselves wake egui.
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    #[cfg(any(unix, windows))]
    fn poll_discovery(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.discovery {
            match rx.try_recv() {
                Ok(Ok(found)) => {
                    self.discovered = found;
                    self.discovery = None;
                }
                Ok(Err(error)) => {
                    self.cast.status = format!("Discovery failed: {error}");
                    self.discovery = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.discovery = None,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100))
                }
            }
        }
    }

    #[cfg(any(unix, windows))]
    fn discovery_ui(&mut self, ui: &mut egui::Ui) {
        let can_discover =
            self.discovery.is_none() && !self.cast.busy && self.cast.session.is_none();
        if ui
            .add_enabled(can_discover, egui::Button::new("Discover receivers"))
            .clicked()
        {
            match self.selected_local_ip() {
                Ok(Some(ip)) => {
                    self.discovered.clear();
                    let (tx, rx) = mpsc::channel();
                    self.discovery = Some(rx);
                    std::thread::spawn(move || {
                        let result =
                            ncast_discovery::discover_receivers(ip, Duration::from_secs(3))
                                .map_err(|e| e.to_string());
                        let _ = tx.send(result);
                    });
                }
                _ => self.cast.status = "Select the local network IP before discovery.".into(),
            }
        }
        if self.discovery.is_some() {
            ui.label("Searching the selected interface…");
        }
        // Reload trust to avoid using stale or revoked identity records.
        if let Ok(store) = TrustStore::open(self.home.join("peers.json")) {
            self.store = store;
        }
        for receiver in &self.discovered {
            let trusted = self
                .store
                .get_by_fingerprint(&receiver.fingerprint)
                .is_some();
            let label = format!(
                "{} · {}{}",
                receiver.name,
                receiver.endpoint,
                if trusted {
                    " (trusted)"
                } else {
                    " (pair first)"
                }
            );
            if ui
                .add_enabled(
                    trusted && !self.cast.busy && self.cast.session.is_none(),
                    egui::Button::new(label),
                )
                .clicked()
            {
                self.cast.address = receiver.endpoint.to_string();
                self.cast.expect = receiver.fingerprint.clone();
                self.cast.token.clear();
                self.cast.status =
                    "Receiver selected. Press Cast to authenticate and request consent.".into();
            }
        }
        ui.small("Discovery never grants trust. Unpaired receivers need a fresh pairing token.");
    }

    fn revoke(&mut self, key: &str) {
        if let Ok(store) = TrustStore::open(self.home.join("peers.json")) {
            self.store = store;
        }
        match self.store.revoke(key) {
            Ok(true) => {
                if self.cast.expect == key {
                    self.cast.remember = false;
                    self.cast.address.clear();
                    self.cast.expect.clear();
                    self.cast.token.clear();
                    if let Err(error) =
                        RememberedReceiver::forget(&self.home.join("remembered-receiver.json"))
                    {
                        self.cast.status = format!("Forget receiver failed: {error}");
                    }
                }
            }
            Ok(false) => {}
            Err(error) => eprintln!("ncast-app: revoke failed: {error}"),
        }
    }
}

fn device_name() -> String {
    std::env::var("NCAST_DEVICE_NAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| "ncast-desktop".into())
}

fn load_logo(cc: &eframe::CreationContext<'_>) -> egui::TextureHandle {
    let bytes = include_bytes!("../../../ncast-logo.png");
    match image::load_from_memory(bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            cc.egui_ctx
                .load_texture("ncast-logo", color, egui::TextureOptions::LINEAR)
        }
        Err(e) => {
            eprintln!("ncast-app: could not decode logo: {e}");
            cc.egui_ctx.load_texture(
                "ncast-logo",
                egui::ColorImage::new([1, 1], egui::Color32::TRANSPARENT),
                egui::TextureOptions::NEAREST,
            )
        }
    }
}

impl eframe::App for NcastApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_workers(ctx);

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&self.logo).max_height(44.0));
                ui.vertical(|ui| {
                    ui.heading("Ncast");
                    if ctx.screen_rect().width() > 600.0 {
                        ui.small("Independent casting. Any network. Any supported device.");
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("v{APP_VERSION}"));
                });
            });
        });

        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Cast, "Cast");
                ui.selectable_value(&mut self.tab, Tab::Receive, "Receive");
                ui.selectable_value(&mut self.tab, Tab::Devices, "Devices");
                ui.selectable_value(&mut self.tab, Tab::About, "About");
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_enabled_ui(
                !self.cast.busy
                    && self.cast.session.is_none()
                    && !self.receive.listening
                    && self.receive.session.is_none(),
                |ui| {
                    ui.label("Listening/media IP (blank = automatic)");
                    ui.text_edit_singleline(&mut self.local_ip);
                },
            );
            ui.add_space(2.0);
            let status = match self.tab {
                Tab::Receive => &self.receive.status,
                _ => &self.cast.status,
            };
            ui.horizontal(|ui| {
                ui.label("Status:");
                ui.monospace(status);
            });
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Cast => self.cast_tab(ui),
                Tab::Receive => self.receive_tab(ui),
                Tab::Devices => self.devices_tab(ui),
                Tab::About => self.about_tab(ui),
            });
        });
    }
}

impl NcastApp {
    fn selected_local_ip(&self) -> Result<Option<std::net::IpAddr>, String> {
        let text = self.local_ip.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let ip: std::net::IpAddr = text
            .parse()
            .map_err(|_| "Enter a valid local IP address.".to_string())?;
        if ip.is_unspecified() || ip.is_multicast() {
            return Err("Select a specific local unicast IP address.".into());
        }
        Ok(Some(ip))
    }

    fn cast_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Cast");
        ui.label("Starts a real authenticated WebRTC session. Screen capture requires explicit local OS permission.");
        ui.separator();

        egui::Grid::new("cast-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Source");
                egui::ComboBox::from_id_salt("source")
                    .selected_text(if self.cast.cfg.source == 0 {
                        "Test pattern (diagnostics)"
                    } else {
                        "Screen capture"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.cast.cfg.source,
                            0,
                            "Test pattern (diagnostics)",
                        );
                        ui.selectable_value(&mut self.cast.cfg.source, 1, "Screen capture");
                    });
                ui.end_row();

                ui.label("Resolution");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.cast.cfg.width).range(320..=3840));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut self.cast.cfg.height).range(240..=2160));
                });
                ui.end_row();

                ui.label("Frame rate");
                ui.add(egui::Slider::new(&mut self.cast.cfg.fps, 1..=60).suffix(" fps"));
                ui.end_row();

                ui.label("Bitrate");
                ui.add(egui::Slider::new(&mut self.cast.cfg.bitrate, 200..=20000).suffix(" kbps"));
                ui.end_row();

                ui.label("Video codec");
                egui::ComboBox::from_id_salt("codec")
                    .selected_text(if self.cast.cfg.codec == 0 {
                        "VP8"
                    } else {
                        "H.264"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.cast.cfg.codec, 0, "VP8");
                        ui.selectable_value(&mut self.cast.cfg.codec, 1, "H.264");
                    });
                ui.end_row();

                ui.label("Audio");
                egui::ComboBox::from_id_salt("audio")
                    .selected_text(match self.cast.cfg.audio {
                        0 => "No audio",
                        2 => "Microphone",
                        3 => "System playback audio",
                        _ => "Test tone (diagnostics)",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.cast.cfg.audio, 3, "System playback audio");
                        ui.selectable_value(&mut self.cast.cfg.audio, 0, "No audio");
                        ui.selectable_value(&mut self.cast.cfg.audio, 1, "Test tone (diagnostics)");
                        ui.selectable_value(&mut self.cast.cfg.audio, 2, "Microphone");
                    });
                ui.end_row();
            });

        ui.separator();
        #[cfg(any(unix, windows))]
        self.discovery_ui(ui);
        ui.label("Pairing token from receiver:");
        if ui
            .add_enabled(
                !self.cast.busy && self.cast.session.is_none(),
                egui::TextEdit::singleline(&mut self.cast.token)
                    .password(true)
                    .hint_text("ncast://pair?...")
                    .desired_width(f32::INFINITY),
            )
            .changed()
            && !self.cast.token.trim().is_empty()
        {
            // A new token must not accidentally reuse the old remembered peer.
            self.cast.address.clear();
            self.cast.expect.clear();
        }
        ui.label("Manual endpoint (optional if the token contains one):");
        ui.add(
            egui::TextEdit::singleline(&mut self.cast.address)
                .hint_text("192.168.1.20:47878, [fd00::20]:47878 or hostname:47878")
                .desired_width(f32::INFINITY),
        );
        ui.label("Receiver fingerprint for trusted reconnect (optional):");
        ui.add(
            egui::TextEdit::singleline(&mut self.cast.expect)
                .hint_text("64 hex characters")
                .desired_width(f32::INFINITY),
        );

        let can_edit = !self.cast.busy && self.cast.session.is_none();
        if ui
            .add_enabled(
                can_edit,
                egui::Checkbox::new(&mut self.cast.remember, "Remember authenticated receiver"),
            )
            .changed()
            && !self.cast.remember
        {
            if let Err(error) =
                RememberedReceiver::forget(&self.home.join("remembered-receiver.json"))
            {
                self.cast.status = format!("Forget receiver failed: {error}");
            }
        }
        ui.small("Pair once; remember the verified receiver, not the single-use token. Receiver consent is still required.");

        ui.separator();
        ui.horizontal(|ui| {
            let can_start = !self.cast.busy && self.cast.session.is_none();
            if ui
                .add_enabled(can_start, egui::Button::new("Cast"))
                .clicked()
            {
                self.start_cast();
            }
            if ui.button("Stop").clicked() {
                self.stop_cast();
            }
        });

        if let Some(session) = &self.cast.session {
            let stats = session.stats();
            ui.separator();
            cast_stats(ui, &stats);
        }
        if !self.interface_lines.is_empty() {
            ui.collapsing("Local interfaces", |ui| {
                for line in &self.interface_lines {
                    ui.monospace(line);
                }
            });
        }
    }

    fn receive_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Receive");
        ui.label("Runs a real listener. A peer must authenticate and you must accept before media is negotiated.");
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Listen port");
            ui.add(egui::TextEdit::singleline(&mut self.receive.port).desired_width(90.0));
            if ui
                .add_enabled(
                    !self.receive.listening && self.receive.session.is_none(),
                    egui::Button::new("Start listening"),
                )
                .clicked()
            {
                self.start_receive();
            }
            if ui.button("Stop").clicked() {
                self.stop_receive();
            }
        });

        if let Some(token) = &self.receive.token {
            ui.separator();
            if ui.button("Copy pairing token").clicked() {
                ui.ctx().copy_text(token.clone());
            }
            ui.collapsing("Show single-use pairing token", |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(token).monospace())
                        .wrap()
                        .selectable(true),
                );
            });
        }
        if let Some(peer) = &self.receive.pending {
            ui.separator();
            ui.colored_label(
                egui::Color32::YELLOW,
                format!(
                    "Consent request: {} ({}) from {}",
                    peer.name, peer.fingerprint, peer.address
                ),
            );
            ui.horizontal(|ui| {
                if ui.button("Accept").clicked() {
                    if let Some(handle) = &self.receive.handle {
                        handle.decide(true);
                    }
                }
                if ui.button("Deny").clicked() {
                    if let Some(handle) = &self.receive.handle {
                        handle.decide(false);
                    }
                }
            });
        }

        if let Some(session) = &self.receive.session {
            let stats = session.stats();
            ui.separator();
            receive_stats(ui, &stats);
            if let Some(texture) = &self.receive.texture {
                let size = texture.size_vec2();
                let available = ui.available_size();
                let scale = (available.x / size.x)
                    .min((available.y - 20.0) / size.y)
                    .clamp(0.05, 1.0);
                ui.add(egui::Image::new((texture.id(), size * scale)));
            } else {
                ui.label("Waiting for the first decoded video frame…");
            }
        } else if self.receive.listening {
            ui.separator();
            ui.label("Waiting for a peer…");
        }
    }

    fn devices_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Trusted devices");
        ui.label("Authenticated peers are recorded only after successful Ed25519 pairing. Revoking a peer requires pairing again.");
        ui.separator();
        let peers: Vec<(String, String, String)> = self
            .store
            .keys()
            .filter_map(|key| {
                self.store
                    .get(key)
                    .map(|peer| (key.clone(), peer.name.clone(), peer.fingerprint.clone()))
            })
            .collect();
        if peers.is_empty() {
            ui.label("No trusted devices.");
        } else {
            let mut revoke_key: Option<String> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (key, name, fingerprint) in peers {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.strong(&name);
                                ui.small(format!("fingerprint {fingerprint}"));
                                ui.monospace(format!("key {key}"));
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Revoke").clicked() {
                                        revoke_key = Some(key);
                                    }
                                },
                            );
                        });
                    });
                }
            });
            if let Some(key) = revoke_key {
                self.revoke(&key);
            }
        }
        ui.separator();
        ui.label("This device identity");
        ui.monospace(hex::encode(self.identity.fingerprint()));
    }

    fn about_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("About Ncast");
        ui.add(egui::Image::new(&self.logo).max_width(160.0));
        ui.label(format!("Ncast v{APP_VERSION}"));
        ui.label("Independent, local-first casting across ordinary IP networks. No required proprietary casting ecosystem and no mandatory cloud.");
        ui.separator();
        egui::Grid::new("about-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Device identity fingerprint");
                ui.monospace(hex::encode(self.identity.fingerprint()));
                ui.end_row();
                ui.label("Data directory");
                ui.monospace(self.home.display().to_string());
                ui.end_row();
                ui.label("Protocol");
                ui.label("ncast.control.v1 signaling + DTLS-SRTP media");
                ui.end_row();
                ui.label("Repository");
                ui.hyperlink("https://github.com/illdynamics/ncast");
                ui.end_row();
            });
    }
}

fn cast_stats(ui: &mut egui::Ui, stats: &SessionStats) {
    ui.label(format!(
        "Peer {} ({}), authenticated={} transcript={} state={}",
        stats.peer_name,
        stats.peer_fingerprint,
        stats.authenticated,
        stats.transcript_verified,
        stats.state
    ));
    ui.label(format!(
        "Codec {} · connection {} · ICE {} · pipeline {}",
        stats.media.codec,
        stats.media.connection_state,
        stats.media.ice_connection_state,
        stats.media.pipeline_state
    ));
    ui.label(format!(
        "Selected ICE pair: {}",
        stats
            .media
            .selected_candidate_pair
            .as_deref()
            .unwrap_or("not reported")
    ));
    if let Some(error) = &stats.error {
        ui.colored_label(egui::Color32::LIGHT_RED, error);
    }
}

fn receive_stats(ui: &mut egui::Ui, stats: &SessionStats) {
    ui.label(format!(
        "Peer {} ({}), authenticated={} transcript={} media_ready={}",
        stats.peer_name,
        stats.peer_fingerprint,
        stats.authenticated,
        stats.transcript_verified,
        stats.media_ready
    ));
    ui.label(format!(
        "Decoded video {} buffers / {} changed · audio {} buffers ({:.1} KiB) · {}x{} {}",
        stats.media.video_buffers,
        stats.media.changed_frames,
        stats.media.audio_buffers,
        stats.media.audio_bytes as f64 / 1024.0,
        stats.media.width,
        stats.media.height,
        stats.media.codec
    ));
    ui.label(format!(
        "Connection {} · ICE {} · pipeline {}",
        stats.media.connection_state, stats.media.ice_connection_state, stats.media.pipeline_state
    ));
    ui.label(format!(
        "Selected ICE pair: {}",
        stats
            .media
            .selected_candidate_pair
            .as_deref()
            .unwrap_or("not reported")
    ));
    if let Some(error) = &stats.error {
        ui.colored_label(egui::Color32::LIGHT_RED, error);
    }
}

fn main() -> eframe::Result<()> {
    ncast_media::prepare_bundled_runtime();
    let mobile = cfg!(target_os = "linux")
        && std::path::Path::new("/usr/lib/nuxel/nuxel-graphics-profile").exists();
    let initial_size = if mobile {
        [360.0, 640.0]
    } else {
        [1040.0, 760.0]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(initial_size)
            // Winit initially applies the output scale before Phoc's first
            // configure. A desktop minimum then exceeds the phone output.
            .with_min_inner_size(if mobile { [1.0, 1.0] } else { [320.0, 400.0] })
            .with_title("Ncast")
            .with_app_id(if cfg!(target_os = "linux") {
                "ncast"
            } else {
                "org.ncast.Ncast"
            })
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../ncast-logo.png"))
                    .expect("bundled Ncast logo must be valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Ncast",
        options,
        Box::new(|cc| Ok(Box::new(NcastApp::new(cc)?))),
    )
}
