//! Ncast desktop application.
//!
//! A shared Rust GUI (eframe/egui) that provides the Ncast control plane on
//! Linux, Windows and macOS: device identity, cast/receive configuration,
//! local interface inspection, first-use pairing, trusted-device management
//! and build information. Screen/audio capture and media transport are owned
//! by platform-specific backends and are reported as not-yet-wired where that
//! is the case; the application never advertises capabilities it does not have.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use ncast_security::{Identity, PairingSecret, PairingToken, TrustStore, TrustedPeer};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn app_home() -> PathBuf {
    #[cfg(unix)]
    if let Ok(run) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(run).join("ncast");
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
    #[cfg(unix)]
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
    #[cfg(not(unix))]
    {
        Vec::new()
    }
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
    codec: usize,
    audio: bool,
}

impl Default for CastConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 30,
            codec: 0,
            audio: true,
        }
    }
}

struct NcastApp {
    home: PathBuf,
    identity: Identity,
    store: TrustStore,
    logo: egui::TextureHandle,
    tab: Tab,
    cast: CastConfig,
    receive_port: String,
    pairing_secret: Option<PairingSecret>,
    pairing_token: Option<String>,
    status: String,
    manual_token: String,
    peer_name: String,
    interfaces: Vec<String>,
}

impl NcastApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let home = app_home();
        let identity = Identity::load_or_create(&home.join("identity.key")).unwrap_or_else(|e| {
            eprintln!("ncast-app: identity load failed ({e}); generating in-memory identity");
            Identity::generate()
        });
        let store = TrustStore::open(home.join("peers.json")).unwrap_or_else(|e| {
            eprintln!("ncast-app: trust store load failed: {e}");
            TrustStore::open(home.join("peers.json.broken")).unwrap_or_else(|_| {
                // Fresh store if the original cannot be read; never silently reuse corrupt data.
                std::fs::remove_file(home.join("peers.json.broken")).ok();
                TrustStore::open(home.join("peers.json")).expect("fresh trust store")
            })
        });
        let logo = load_logo(cc);
        Self {
            home,
            identity,
            store,
            logo,
            tab: Tab::Cast,
            cast: CastConfig::default(),
            receive_port: "47878".to_owned(),
            pairing_secret: None,
            pairing_token: None,
            status: "Ready.".to_owned(),
            manual_token: String::new(),
            peer_name: String::new(),
            interfaces: discover_interfaces(),
        }
    }

    fn push_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
    }

    fn begin_pairing(&mut self) {
        let secret = PairingSecret::generate();
        let port: u16 = self.receive_port.trim().parse().unwrap_or(47878);
        let host = first_non_loopback_ip().unwrap_or_else(|| "0.0.0.0".to_owned());
        let token = PairingToken::new(
            self.identity.fingerprint(),
            *secret.secret_bytes(),
            host,
            port,
        );
        let encoded = token.encode();
        self.pairing_secret = Some(secret);
        self.pairing_token = Some(encoded.clone());
        self.push_status("Pairing token generated. Share it out-of-band with the sender.");
    }

    fn pair_with_token(&mut self) {
        let token_str = self.manual_token.trim();
        if token_str.is_empty() {
            self.push_status("Enter a ncast://pair token first.");
            return;
        }
        match PairingToken::parse(token_str) {
            Ok(token) => {
                let key = hex::encode(&token.fingerprint[..8]);
                let peer = TrustedPeer {
                    name: if self.peer_name.trim().is_empty() {
                        "paired-sender".to_owned()
                    } else {
                        self.peer_name.trim().to_owned()
                    },
                    identity_pub: hex::encode(token.fingerprint),
                    fingerprint: hex::encode(token.fingerprint),
                    added_at_unix: now_unix(),
                    revoked: false,
                };
                match self.store.upsert(&key, peer) {
                    Ok(()) => {
                        self.manual_token.clear();
                        self.peer_name.clear();
                        self.push_status(format!(
                            "Trusted device added (first-use fingerprint {key})."
                        ));
                    }
                    Err(e) => self.push_status(format!("Could not save trusted device: {e}")),
                }
            }
            Err(e) => self.push_status(format!("Invalid pairing token: {e}")),
        }
    }

    fn revoke(&mut self, key: &str) {
        match self.store.revoke(key) {
            Ok(true) => self.push_status(format!("Revoked {key}.")),
            Ok(false) => self.push_status("Trusted device not found."),
            Err(e) => self.push_status(format!("Revoke failed: {e}")),
        }
    }
}

#[cfg(unix)]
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

#[cfg(not(unix))]
fn first_non_loopback_ip() -> Option<String> {
    None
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
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&self.logo).max_height(44.0));
                ui.vertical(|ui| {
                    ui.heading("Ncast");
                    ui.small("Independent casting. Any network. Any supported device.");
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
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label("Status:");
                ui.monospace(&self.status);
            });
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Cast => self.cast_tab(ui),
            Tab::Receive => self.receive_tab(ui),
            Tab::Devices => self.devices_tab(ui),
            Tab::About => self.about_tab(ui),
        });
    }
}

impl NcastApp {
    fn cast_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Cast");
        ui.label("Configure and start a Ncast session. Media transport and capture backends are platform-specific; this build exposes configuration and session intent, and never starts capture silently.");
        ui.separator();

        egui::Grid::new("cast-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Source");
                egui::ComboBox::from_id_salt("source")
                    .selected_text("Test pattern / none (capture not yet wired)")
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut 0usize,
                            0usize,
                            "Test pattern / none (capture not yet wired)",
                        );
                    });
                ui.end_row();

                ui.label("Resolution");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.cast.width).range(320..=3840));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut self.cast.height).range(240..=2160));
                });
                ui.end_row();

                ui.label("Frame rate");
                ui.add(egui::Slider::new(&mut self.cast.fps, 1..=60).suffix(" fps"));
                ui.end_row();

                ui.label("Video codec");
                egui::ComboBox::from_id_salt("codec")
                    .selected_text(if self.cast.codec == 0 { "VP8" } else { "H.264" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.cast.codec, 0, "VP8");
                        ui.selectable_value(&mut self.cast.codec, 1, "H.264");
                    });
                ui.end_row();

                ui.label("Include audio");
                ui.checkbox(&mut self.cast.audio, "Transmit audio when available");
                ui.end_row();
            });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Prepare session").clicked() {
                self.push_status(format!(
                    "Session intent: {}x{}@{} {}{}. Media transport/capture backend is not wired in this build.",
                    self.cast.width,
                    self.cast.height,
                    self.cast.fps,
                    if self.cast.codec == 0 { "VP8" } else { "H.264" },
                    if self.cast.audio { " + audio" } else { "" }
                ));
            }
            if ui.button("Clear status").clicked() {
                self.push_status("Ready.");
            }
        });
        ui.add_space(6.0);
        ui.label("Note: screen/microphone capture requires an explicit OS permission flow. No capture starts from this screen.");
    }

    fn receive_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Receive");
        ui.label("Make this device discoverable and generate a single-use pairing token.");
        ui.separator();

        egui::Grid::new("recv-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Listen port");
                ui.text_edit_singleline(&mut self.receive_port);
                ui.end_row();
            });

        ui.horizontal(|ui| {
            if ui.button("Begin pairing").clicked() {
                self.begin_pairing();
            }
            if ui.button("Discard token").clicked() {
                self.pairing_secret = None;
                self.pairing_token = None;
                self.push_status("Pairing token discarded.");
            }
        });

        if let Some(token) = &self.pairing_token {
            ui.separator();
            ui.label("Single-use pairing token (share out-of-band):");
            ui.add(
                egui::Label::new(egui::RichText::new(token).monospace())
                    .wrap()
                    .selectable(true),
            );
            ui.small("This token binds the receiver identity fingerprint and a 256-bit secret. It must never be published in a public place.");
        }

        ui.separator();
        ui.label("Local interface addresses (for manual connection):");
        if self.interfaces.is_empty() {
            ui.label("Interface enumeration is not available on this platform.");
        } else {
            for line in &self.interfaces {
                ui.monospace(line);
            }
        }
    }

    fn devices_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Trusted devices");
        ui.label(
            "Pair a sender using its out-of-band token, and revoke devices you no longer trust.",
        );
        ui.separator();

        ui.label("Pairing token from sender:");
        ui.text_edit_singleline(&mut self.manual_token);
        ui.horizontal(|ui| {
            ui.label("Display name:");
            ui.text_edit_singleline(&mut self.peer_name);
        });
        if ui.button("Add trusted device").clicked() {
            self.pair_with_token();
        }

        ui.separator();
        let peers: Vec<(String, String)> = self
            .store
            .keys()
            .filter_map(|k| self.store.get(k).map(|p| (k.clone(), p.name.clone())))
            .collect();
        if peers.is_empty() {
            ui.label("No trusted devices.");
        } else {
            let mut revoke_key: Option<String> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (key, name) in peers {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.strong(&name);
                                ui.small(format!("fingerprint {key}"));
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
                ui.label("ncast.control.v1 (deterministic CBOR, WebRTC transport)");
                ui.end_row();
                ui.label("Repository");
                ui.hyperlink("https://github.com/illdynamics/ncast");
                ui.end_row();
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 700.0])
            .with_min_inner_size([640.0, 480.0])
            .with_title("Ncast"),
        ..Default::default()
    };
    eframe::run_native(
        "Ncast",
        options,
        Box::new(|cc| Ok(Box::new(NcastApp::new(cc)))),
    )
}
