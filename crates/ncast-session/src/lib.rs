//! Authenticated Ncast session service.
//!
//! The service performs a mutual Ed25519 handshake with fresh nonces, verifies
//! an out-of-band single-use pairing proof for first use, gates media on the
//! receiver's explicit consent, and binds the negotiated SDP and DTLS
//! fingerprints into a signed transcript before reporting a session ready.
//!
//! Signaling is a bounded length-prefixed JSON stream over TCP. Media is real
//! DTLS-SRTP through [`ncast_media`]. No cloud service, account or proprietary
//! casting ecosystem is required.

mod protocol;

pub use protocol::{PROFILE, WIRE_VERSION};

use ncast_media::{EngineMsg, MediaConfig, MediaSession, MediaStats, Role};
use ncast_security::{
    compute_pairing_proof, decode_fingerprint, decode_public_key, decode_signature,
    fingerprint_hex, public_key_fingerprint, verify_signature, Identity, PairingSecret,
    PairingToken, SecurityError, TrustStore,
};
use protocol::{read_msg, write_msg, WireMsg, ROLE_RECEIVER, ROLE_SENDER};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(20);
pub const DEFAULT_CONSENT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("io: {0}")]
    Io(#[from] io::Error),
    #[error("security: {0}")]
    Security(#[from] SecurityError),
    #[error("media: {0}")]
    Media(#[from] ncast_media::MediaError),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("consent denied")]
    ConsentDenied,
    #[error("timed out")]
    Timeout,
    #[error("session stopped: {0}")]
    Stopped(String),
}

pub type Result<T> = std::result::Result<T, SessionError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PeerInfo {
    pub name: String,
    pub fingerprint: String,
    pub address: String,
}

struct PendingConsent {
    peer: PeerInfo,
    decision: Option<mpsc::Sender<bool>>,
}

#[derive(Default)]
struct ConsentState {
    pending: Option<PendingConsent>,
    cancelled: bool,
}

struct ConsentGate {
    state: Mutex<ConsentState>,
}

/// A cloneable handle the GUI/CLI uses to answer a pending consent request.
#[derive(Clone)]
pub struct ConsentHandle(Arc<ConsentGate>);

impl ConsentHandle {
    pub fn pending(&self) -> Option<PeerInfo> {
        let state = self.0.state.lock().ok()?;
        let pending = state.pending.as_ref()?;
        pending.decision.as_ref()?;
        Some(pending.peer.clone())
    }

    /// Answer exactly one live request. Never queue a decision for a future peer.
    pub fn decide(&self, accept: bool) -> bool {
        let Ok(mut state) = self.0.state.lock() else {
            return false;
        };
        if state.cancelled {
            return false;
        }
        state
            .pending
            .as_mut()
            .and_then(|pending| pending.decision.take())
            .is_some_and(|tx| tx.send(accept).is_ok())
    }

    /// Permanently cancel this listener's consent gate, including future requests.
    /// Create a new gate for a new listener.
    pub fn cancel(&self) {
        if let Ok(mut state) = self.0.state.lock() {
            state.cancelled = true;
            if let Some(tx) = state.pending.as_mut().and_then(|p| p.decision.take()) {
                let _ = tx.send(false);
            }
        }
    }

    fn request(&self, peer: PeerInfo, timeout: Duration) -> bool {
        let (decision, receiver) = mpsc::channel();
        {
            let Ok(mut state) = self.0.state.lock() else {
                return false;
            };
            if state.cancelled || state.pending.is_some() {
                return false;
            }
            state.pending = Some(PendingConsent {
                peer,
                decision: Some(decision),
            });
        }
        let accepted = receiver.recv_timeout(timeout).unwrap_or(false);
        let Ok(mut state) = self.0.state.lock() else {
            return false;
        };
        state.pending = None;
        accepted && !state.cancelled
    }
}

pub enum Consent {
    Accept,
    Deny,
    Manual(ConsentHandle),
}

impl Consent {
    pub fn manual() -> (Consent, ConsentHandle) {
        let gate = Arc::new(ConsentGate {
            state: Mutex::new(ConsentState::default()),
        });
        (
            Consent::Manual(ConsentHandle(gate.clone())),
            ConsentHandle(gate),
        )
    }
}

pub struct SenderParams {
    pub identity: Identity,
    pub trust_path: PathBuf,
    pub media: MediaConfig,
    pub display_name: String,
}

pub struct ReceiverParams {
    pub identity: Identity,
    pub trust_path: PathBuf,
    pub media: MediaConfig,
}

#[derive(Clone, Serialize)]
pub struct SessionStats {
    pub role: String,
    pub peer_name: String,
    pub peer_fingerprint: String,
    pub authenticated: bool,
    pub paired: bool,
    pub transcript_verified: bool,
    pub media_ready: bool,
    pub media: MediaStats,
    pub state: String,
    pub error: Option<String>,
}

struct SessionMaterial {
    client_public: [u8; 32],
    server_public: [u8; 32],
    client_nonce: [u8; 32],
    server_nonce: [u8; 32],
    session_id: [u8; 32],
    profile: String,
    capability: String,
}

impl SessionMaterial {
    fn transcript(&self, signer_role: u8, sdp_digest: &[u8; 32], dtls: &str) -> [u8; 32] {
        ncast_security::transcript_hash(
            signer_role,
            &self.client_public,
            &self.server_public,
            ncast_core::WIRE_MAJOR,
            ncast_core::WIRE_MINOR,
            &self.profile,
            &self.session_id,
            &self.client_nonce,
            &self.server_nonce,
            sdp_digest,
            dtls,
            &self.capability,
        )
    }
}

struct Handshake {
    material: SessionMaterial,
    peer_public: [u8; 32],
    peer_name: String,
    paired: bool,
}

struct Wire {
    writer: Mutex<TcpStream>,
    reader: Mutex<Option<TcpStream>>,
    stop: Arc<AtomicBool>,
}

impl Wire {
    fn send(&self, msg: &WireMsg) -> Result<()> {
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| SessionError::Protocol("signaling writer poisoned".into()))?;
        write_msg(&mut *writer, msg)?;
        Ok(())
    }

    fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(writer) = self.writer.lock() {
            let _ = writer.shutdown(Shutdown::Both);
        }
        if let Ok(reader) = self.reader.lock() {
            if let Some(stream) = reader.as_ref() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }
}

struct Binding {
    local_is_offer: bool,
    identity: Arc<Identity>,
    self_role: u8,
    peer_role: u8,
    material: SessionMaterial,
    local_sdp: Mutex<Option<String>>,
    remote_sdp: Mutex<Option<String>>,
    local_fingerprint: Mutex<Option<String>>,
    remote_fingerprint: Mutex<Option<String>>,
    pending_bind: Mutex<Option<(String, String)>>,
    sending: AtomicBool,
    sent: AtomicBool,
    verified: AtomicBool,
    error: Mutex<Option<String>>,
}

impl Binding {
    fn new(local_is_offer: bool, identity: Arc<Identity>, material: SessionMaterial) -> Self {
        let (self_role, peer_role) = if local_is_offer {
            (ROLE_SENDER, ROLE_RECEIVER)
        } else {
            (ROLE_RECEIVER, ROLE_SENDER)
        };
        Self {
            local_is_offer,
            identity,
            self_role,
            peer_role,
            material,
            local_sdp: Mutex::new(None),
            remote_sdp: Mutex::new(None),
            local_fingerprint: Mutex::new(None),
            remote_fingerprint: Mutex::new(None),
            pending_bind: Mutex::new(None),
            sending: AtomicBool::new(false),
            sent: AtomicBool::new(false),
            verified: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }

    fn fail(&self, message: impl Into<String>) {
        if let Ok(mut slot) = self.error.lock() {
            if slot.is_none() {
                *slot = Some(message.into());
            }
        }
    }

    fn take_error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|s| s.clone())
    }

    fn set_local_sdp(&self, sdp: &str) {
        if let Ok(mut slot) = self.local_sdp.lock() {
            *slot = Some(sdp.to_owned());
        }
        if let Ok(mut slot) = self.local_fingerprint.lock() {
            *slot = dtls_fingerprint(sdp);
        }
    }

    fn set_remote_sdp(&self, sdp: &str) {
        if let Ok(mut slot) = self.remote_sdp.lock() {
            *slot = Some(sdp.to_owned());
        }
        if let Ok(mut slot) = self.remote_fingerprint.lock() {
            *slot = dtls_fingerprint(sdp);
        }
    }

    fn digest(&self) -> Option<[u8; 32]> {
        let local = self.local_sdp.lock().ok()?.clone()?;
        let remote = self.remote_sdp.lock().ok()?.clone()?;
        let (offer, answer) = if self.local_is_offer {
            (local, remote)
        } else {
            (remote, local)
        };
        Some(sdp_digest(&offer, &answer))
    }

    /// Send our signed transcript binding once both descriptions are known.
    fn maybe_send(&self, wire: &Wire) {
        if self.sent.load(Ordering::SeqCst) {
            return;
        }
        if self
            .sending
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let result = self.send_inner(wire);
        self.sending.store(false, Ordering::SeqCst);
        if let Err(error) = result {
            self.fail(error.to_string());
        }
    }

    fn send_inner(&self, wire: &Wire) -> Result<()> {
        let Some(digest) = self.digest() else {
            return Ok(());
        };
        let fingerprint = self
            .local_fingerprint
            .lock()
            .map_err(|_| SessionError::Protocol("binding poisoned".into()))?
            .clone()
            .ok_or_else(|| SessionError::Protocol("local SDP has no DTLS fingerprint".into()))?;
        let transcript = self
            .material
            .transcript(self.self_role, &digest, &fingerprint);
        let signature = self.identity.sign(&transcript);
        wire.send(&WireMsg::Bind {
            signature: hex::encode(signature),
            dtls_fingerprint: fingerprint,
        })?;
        self.sent.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn receive_bind(&self, signature: String, dtls: String) {
        if let Ok(mut slot) = self.pending_bind.lock() {
            *slot = Some((signature, dtls));
        }
    }
}

fn detect_codec(sdp: &str) -> Option<String> {
    for line in sdp.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("a=rtpmap:") {
            if let Some(encoding) = rest.split_whitespace().nth(1) {
                if encoding.starts_with("VP8/") {
                    return Some("VP8".into());
                }
                if encoding.starts_with("H264/") {
                    return Some("H.264".into());
                }
            }
        }
    }
    None
}

fn dtls_fingerprint(sdp: &str) -> Option<String> {
    sdp.lines().find_map(|line| {
        line.trim()
            .strip_prefix("a=fingerprint:")
            .map(|value| value.trim().to_owned())
    })
}

fn sdp_digest(offer: &str, answer: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update((offer.len() as u64).to_be_bytes());
    hasher.update(offer.as_bytes());
    hasher.update((answer.len() as u64).to_be_bytes());
    hasher.update(answer.as_bytes());
    hasher.finalize().into()
}

fn capability_label(codec: ncast_media::VideoCodec, audio: bool) -> String {
    let mut label = match codec {
        ncast_media::VideoCodec::Vp8 => "vp8".to_string(),
        ncast_media::VideoCodec::H264 => "h264".to_string(),
    };
    if audio {
        label.push_str("+opus");
    }
    label
}

fn random_32() -> [u8; 32] {
    rand::random()
}

/// A live authenticated media session.
pub struct Session {
    media: Arc<MediaSession>,
    wire: Arc<Wire>,
    binding: Arc<Binding>,
    role: Role,
    peer: PeerInfo,
    paired: bool,
    negotiated_codec: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    joins: Mutex<Vec<JoinHandle<()>>>,
}

impl Session {
    pub fn stats(&self) -> SessionStats {
        let mut media = self.media.stats();
        if let Some(codec) = self
            .negotiated_codec
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
        {
            media.codec = codec;
        }
        let state = if self.stop.load(Ordering::SeqCst) {
            "stopped"
        } else if self.binding.verified.load(Ordering::SeqCst) {
            if media.video_buffers > 0 {
                "media_active"
            } else {
                "connected"
            }
        } else {
            "negotiating"
        };
        let media_ready = self.role == Role::Receive
            && self.binding.verified.load(Ordering::SeqCst)
            && media.changed_frames > 0;
        SessionStats {
            role: match self.role {
                Role::Send => "send".into(),
                Role::Receive => "receive".into(),
            },
            peer_name: self.peer.name.clone(),
            peer_fingerprint: self.peer.fingerprint.clone(),
            authenticated: true,
            paired: self.paired,
            transcript_verified: self.binding.verified.load(Ordering::SeqCst),
            media_ready,
            media,
            state: state.into(),
            error: self.error_now(),
        }
    }

    fn error_now(&self) -> Option<String> {
        if let Ok(slot) = self.error.lock() {
            if slot.is_some() {
                return slot.clone();
            }
        }
        self.binding.take_error()
    }

    pub fn binding_verified(&self) -> bool {
        self.binding.verified.load(Ordering::SeqCst)
    }

    pub fn media_stats(&self) -> MediaStats {
        self.media.stats()
    }

    /// Wait until the receiver has decoded changing video (and optionally audio)
    /// after transcript verification. Senders wait for DTLS/ICE connection.
    pub fn wait_ready(
        &self,
        min_video: u64,
        min_changed: u64,
        min_audio: u64,
        timeout: Duration,
    ) -> Result<MediaStats> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(error) = self.error_now() {
                return Err(SessionError::Stopped(error));
            }
            let media = self.media.stats();
            if media.failed {
                return Err(SessionError::Stopped(
                    media
                        .error
                        .clone()
                        .unwrap_or_else(|| "media pipeline failed".into()),
                ));
            }
            let connected = self.binding.verified.load(Ordering::SeqCst);
            if self.role == Role::Receive {
                if connected
                    && media.video_buffers >= min_video
                    && media.changed_frames >= min_changed
                    && media.audio_buffers >= min_audio
                {
                    return Ok(media);
                }
            } else if connected && media.connection_state == "Connected" {
                return Ok(media);
            }
            if Instant::now() >= deadline {
                return Err(SessionError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn stop(&self) {
        if self.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = self.wire.send(&WireMsg::Stop {
            reason: "local stop".into(),
        });
        self.media.send(EngineMsg::Stop);
        self.wire.shutdown();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
        if let Ok(mut joins) = self.joins.lock() {
            for join in joins.drain(..) {
                let _ = join.join();
            }
        }
    }
}

impl Session {
    fn spawn(
        media: MediaSession,
        stream: TcpStream,
        identity: Arc<Identity>,
        handshake: Handshake,
        role: Role,
    ) -> Result<Self> {
        let media = Arc::new(media);
        let stop = Arc::new(AtomicBool::new(false));
        let error = Arc::new(Mutex::new(None::<String>));
        let writer_stream = stream.try_clone()?;
        let reader_stream = stream.try_clone()?;
        let binding = Arc::new(Binding::new(
            role == Role::Send,
            identity,
            handshake.material,
        ));
        // The peer public key is stored separately for transcript verification.
        let peer_public = handshake.peer_public;
        let wire = Arc::new(Wire {
            writer: Mutex::new(writer_stream),
            reader: Mutex::new(Some(reader_stream.try_clone()?)),
            stop: stop.clone(),
        });

        let negotiated_codec = Arc::new(Mutex::new(None::<String>));
        let mut joins = Vec::new();

        // Writer: media signaling -> peer.
        {
            let media = media.clone();
            let wire = wire.clone();
            let binding = binding.clone();
            let stop = stop.clone();
            let error = error.clone();
            joins.push(std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match media.recv_timeout(Duration::from_millis(100)) {
                        Some(ncast_media::SignalingMsg::Offer { sdp }) => {
                            binding.set_local_sdp(&sdp);
                            let _ = wire.send(&WireMsg::Offer { sdp });
                            binding.maybe_send(&wire);
                            binding.maybe_verify_with(&peer_public);
                            if binding.verified.load(Ordering::SeqCst) {
                                media.authorize_media();
                            }
                        }
                        Some(ncast_media::SignalingMsg::Answer { sdp }) => {
                            binding.set_local_sdp(&sdp);
                            let _ = wire.send(&WireMsg::Answer { sdp });
                            binding.maybe_send(&wire);
                            binding.maybe_verify_with(&peer_public);
                            if binding.verified.load(Ordering::SeqCst) {
                                media.authorize_media();
                            }
                        }
                        Some(ncast_media::SignalingMsg::Ice {
                            sdp_mline_index,
                            candidate,
                        }) => {
                            let _ = wire.send(&WireMsg::Ice {
                                sdp_mline_index,
                                candidate,
                            });
                        }
                        None => {}
                    }
                    if let Some(err) = binding.take_error() {
                        if let Ok(mut slot) = error.lock() {
                            *slot = Some(err);
                        }
                        stop.store(true, Ordering::SeqCst);
                        wire.shutdown();
                        break;
                    }
                }
            }));
        }

        // Reader: peer signaling -> media, transcript/consent enforcement.
        {
            let media = media.clone();
            let wire = wire.clone();
            let binding = binding.clone();
            let stop = stop.clone();
            let error = error.clone();
            let negotiated_codec = negotiated_codec.clone();
            joins.push(std::thread::spawn(move || {
                let mut reader = match reader_stream.try_clone() {
                    Ok(stream) => stream,
                    Err(err) => {
                        if let Ok(mut slot) = error.lock() {
                            *slot = Some(err.to_string());
                        }
                        stop.store(true, Ordering::SeqCst);
                        return;
                    }
                };
                loop {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let message = match read_msg(&mut reader) {
                        Ok(message) => message,
                        Err(err) => {
                            if stop.load(Ordering::SeqCst)
                                || matches!(
                                    err.kind(),
                                    io::ErrorKind::WouldBlock
                                        | io::ErrorKind::TimedOut
                                        | io::ErrorKind::UnexpectedEof
                                        | io::ErrorKind::ConnectionReset
                                )
                            {
                                if !stop.load(Ordering::SeqCst) {
                                    if let Ok(mut slot) = error.lock() {
                                        *slot = Some(format!("signaling closed: {err}"));
                                    }
                                    stop.store(true, Ordering::SeqCst);
                                }
                                break;
                            }
                            if let Ok(mut slot) = error.lock() {
                                *slot = Some(format!("signaling read: {err}"));
                            }
                            stop.store(true, Ordering::SeqCst);
                            break;
                        }
                    };
                    match message {
                        WireMsg::Offer { sdp } => {
                            if let Some(codec) = detect_codec(&sdp) {
                                if let Ok(mut slot) = negotiated_codec.lock() {
                                    *slot = Some(codec);
                                }
                            }
                            binding.set_remote_sdp(&sdp);
                            media.send(EngineMsg::Offer { sdp });
                            binding.maybe_send(&wire);
                            binding.maybe_verify_with(&peer_public);
                            if binding.verified.load(Ordering::SeqCst) {
                                media.authorize_media();
                            }
                        }
                        WireMsg::Answer { sdp } => {
                            if let Some(codec) = detect_codec(&sdp) {
                                if let Ok(mut slot) = negotiated_codec.lock() {
                                    *slot = Some(codec);
                                }
                            }
                            binding.set_remote_sdp(&sdp);
                            media.send(EngineMsg::Answer { sdp });
                            binding.maybe_send(&wire);
                            binding.maybe_verify_with(&peer_public);
                            if binding.verified.load(Ordering::SeqCst) {
                                media.authorize_media();
                            }
                        }
                        WireMsg::Ice {
                            sdp_mline_index,
                            candidate,
                        } => {
                            media.send(EngineMsg::Ice {
                                sdp_mline_index,
                                candidate,
                            });
                        }
                        WireMsg::Bind {
                            signature,
                            dtls_fingerprint,
                        } => {
                            binding.receive_bind(signature, dtls_fingerprint);
                            binding.maybe_verify_with(&peer_public);
                            if binding.verified.load(Ordering::SeqCst) {
                                media.authorize_media();
                            }
                        }
                        WireMsg::Stop { reason } => {
                            let _ = reason;
                            media.send(EngineMsg::Stop);
                            stop.store(true, Ordering::SeqCst);
                            break;
                        }
                        WireMsg::Error { code, message } => {
                            if let Ok(mut slot) = error.lock() {
                                *slot = Some(format!("peer error {code}: {message}"));
                            }
                            stop.store(true, Ordering::SeqCst);
                            break;
                        }
                        _ => {
                            if let Ok(mut slot) = error.lock() {
                                *slot = Some("unexpected signaling message".into());
                            }
                            stop.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                }
            }));
        }

        Ok(Self {
            media,
            wire,
            binding,
            role,
            peer: PeerInfo {
                name: handshake.peer_name,
                fingerprint: fingerprint_hex(&handshake.peer_public),
                address: String::new(),
            },
            paired: handshake.paired,
            negotiated_codec,
            stop,
            error,
            joins: Mutex::new(joins),
        })
    }
}

// The binding needs the peer key for verification; keep it out of SessionMaterial
// so the canonical transcript stays symmetric.
impl Binding {
    fn maybe_verify_with(&self, peer_public: &[u8; 32]) {
        if self.verified.load(Ordering::SeqCst) {
            return;
        }
        let Some((signature_hex, dtls)) =
            self.pending_bind.lock().ok().and_then(|slot| slot.clone())
        else {
            return;
        };
        let Some(digest) = self.digest() else {
            return;
        };
        let expected_remote = self
            .remote_fingerprint
            .lock()
            .ok()
            .and_then(|slot| slot.clone());
        if expected_remote.as_deref() != Some(dtls.as_str()) {
            self.fail("transcript binding DTLS fingerprint does not match remote SDP");
            return;
        }
        let Ok(signature) = decode_signature(&signature_hex) else {
            self.fail("malformed transcript signature");
            return;
        };
        let transcript = self.material.transcript(self.peer_role, &digest, &dtls);
        match verify_signature(peer_public, &transcript, &signature) {
            Ok(()) => self.verified.store(true, Ordering::SeqCst),
            Err(_) => self.fail("transcript signature verification failed"),
        }
    }
}

impl ReceiverParams {
    pub fn new(identity: Identity, trust_path: PathBuf, media: MediaConfig) -> Self {
        Self {
            identity,
            trust_path,
            media,
        }
    }
}

pub struct Receiver {
    listener: TcpListener,
    identity: Arc<Identity>,
    trust_path: PathBuf,
    media: MediaConfig,
    pairing: Mutex<Option<PairingSecret>>,
    consent: Consent,
}

impl Receiver {
    pub fn bind(addr: SocketAddr, params: ReceiverParams, consent: Consent) -> Result<Self> {
        let listener = TcpListener::bind(addr)?;
        Ok(Self {
            listener,
            identity: Arc::new(params.identity),
            trust_path: params.trust_path,
            media: params.media,
            pairing: Mutex::new(None),
            consent,
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.listener.local_addr()?)
    }

    pub fn set_media_config(&mut self, media: MediaConfig) {
        self.media = media;
    }

    /// Create a fresh single-use pairing secret and return the out-of-band token.
    pub fn begin_pairing(&self, host: &str) -> Result<PairingToken> {
        let secret = PairingSecret::generate();
        let port = self.local_addr()?.port();
        let token = PairingToken::new(
            self.identity.fingerprint(),
            *secret.secret_bytes(),
            host.to_owned(),
            port,
        );
        PairingToken::parse(&token.encode())?;
        let mut slot = self
            .pairing
            .lock()
            .map_err(|_| SessionError::Protocol("pairing state poisoned".into()))?;
        *slot = Some(secret);
        Ok(token)
    }

    /// Accept one authenticated, consented media session. Blocking.
    pub fn accept(&self) -> Result<Session> {
        let (stream, addr) = self.listener.accept()?;
        stream.set_nodelay(true).ok();
        self.accept_stream(stream, addr)
    }

    /// Accept one session while polling a cancellation flag. The GUI uses this
    /// so Stop can release the listener without leaving a blocked thread.
    ///
    /// A failed per-connection handshake (bad/expired pairing proof, unsupported
    /// profile, consent denied, or a client that disconnects mid-handshake) is
    /// retried by returning to `accept`, because a single rejected attempt must
    /// not tear down the whole listener. Only an established session, an explicit
    /// Stop, or a fatal listener-level I/O error terminates this loop.
    pub fn accept_with_stop(&self, stop: &AtomicBool) -> Result<Option<Session>> {
        self.listener.set_nonblocking(true)?;
        let result = loop {
            if stop.load(Ordering::SeqCst) {
                break Ok(None);
            }
            match self.listener.accept() {
                Ok((stream, addr)) => {
                    stream.set_nodelay(true).ok();
                    // Accepted sockets can inherit the listener's non-blocking
                    // flag on some platforms (notably macOS), which makes the
                    // handshake reads fail immediately with EAGAIN. Restore
                    // blocking I/O for the handshake; the media session manages
                    // its own sockets afterwards.
                    stream.set_nonblocking(false).ok();
                    match self.accept_stream(stream, addr) {
                        Ok(session) => {
                            self.listener.set_nonblocking(false)?;
                            break Ok(Some(session));
                        }
                        Err(error) if Self::retryable_handshake_failure(&error) => {
                            // Keep listening: one bad attempt must not kill the
                            // receiver. `accept_stream` already closed the
                            // offending stream on error.
                            eprintln!("ncast: rejected handshake, continuing to listen: {error}");
                            self.listener.set_nonblocking(true)?;
                        }
                        Err(error) => {
                            eprintln!("ncast: fatal receiver error: {error}");
                            self.listener.set_nonblocking(false)?;
                            break Err(error);
                        }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => break Err(SessionError::Io(error)),
            }
        };
        let _ = self.listener.set_nonblocking(false);
        result
    }

    /// Whether a handshake error should keep the listener alive for another
    /// attempt. Fatal only when the listener itself broke (its I/O failed).
    fn retryable_handshake_failure(error: &SessionError) -> bool {
        match error {
            SessionError::Auth(_)
            | SessionError::ConsentDenied
            | SessionError::Protocol(_)
            | SessionError::Timeout
            | SessionError::Security(_) => true,
            SessionError::Media(_) => true,
            SessionError::Stopped(_) => false,
            // These are failures of the accepted peer socket or its framing,
            // not of TcpListener::accept (handled separately by the caller).
            SessionError::Io(error) => matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::InvalidData
                    | io::ErrorKind::TimedOut
                    | io::ErrorKind::WouldBlock
            ),
        }
    }

    fn accept_stream(&self, mut stream: TcpStream, addr: SocketAddr) -> Result<Session> {
        stream.set_read_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT))?;
        stream.set_write_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT))?;
        let handshake = server_handshake(
            &mut stream,
            &self.identity,
            &self.trust_path,
            &self.pairing,
            &self.consent,
            addr,
        )?;
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        let mut media_config = self.media.clone();
        media_config.role = Role::Receive;
        media_config.require_verified_binding = true;
        let media = MediaSession::start(media_config)?;
        let mut session = Session::spawn(
            media,
            stream,
            self.identity.clone(),
            handshake,
            Role::Receive,
        )?;
        session.peer.address = addr.to_string();
        Ok(session)
    }
}

fn server_handshake(
    stream: &mut TcpStream,
    identity: &Identity,
    trust_path: &std::path::Path,
    pairing: &Mutex<Option<PairingSecret>>,
    consent: &Consent,
    addr: SocketAddr,
) -> Result<Handshake> {
    let hello = read_msg(stream)?;
    let (client_public, client_nonce, capability, peer_name) = match hello {
        WireMsg::ClientHello {
            v,
            identity,
            nonce,
            profile,
            capability,
            name,
        } => {
            if v != WIRE_VERSION || profile != PROFILE {
                reject(
                    stream,
                    ncast_core::ERR_VERSION_UNSUPPORTED,
                    "unsupported profile",
                )?;
                return Err(SessionError::Protocol("unsupported profile".into()));
            }
            (
                decode_public_key(&identity)?,
                decode_fingerprint(&nonce)?,
                capability,
                sanitize_name(&name),
            )
        }
        other => {
            let _ = other;
            return Err(SessionError::Protocol("expected client hello".into()));
        }
    };

    let trust = TrustStore::open(trust_path.to_path_buf())?;
    let trusted = trust.is_trusted(&client_public);
    let pairing_required = !trusted;
    let server_nonce = random_32();
    let session_id = random_32();
    let server_public = identity.public_key();
    write_msg(
        stream,
        &WireMsg::ServerHello {
            v: WIRE_VERSION,
            identity: hex::encode(server_public),
            nonce: hex::encode(server_nonce),
            session_id: hex::encode(session_id),
            trusted,
            pairing_required,
        },
    )?;

    let material = SessionMaterial {
        client_public,
        server_public,
        client_nonce,
        server_nonce,
        session_id,
        profile: PROFILE.to_owned(),
        capability: capability.clone(),
    };

    let mut paired = false;
    let proof = if pairing_required {
        match read_msg(stream)? {
            WireMsg::PairProof { proof } => Some(
                hex::decode(proof)
                    .map_err(|_| SessionError::Auth("malformed pairing proof".into()))?,
            ),
            _ => {
                reject(
                    stream,
                    ncast_core::ERR_AUTHENTICATION_FAILED,
                    "missing pairing proof",
                )?;
                return Err(SessionError::Auth("missing pairing proof".into()));
            }
        }
    } else {
        None
    };

    // Read the client authentication message before deciding on the pairing
    // proof so a rejection can be delivered cleanly rather than as a broken
    // pipe while the client is still writing.
    let auth_msg = read_msg(stream)?;
    let signature = match auth_msg {
        WireMsg::ClientAuth { signature } => decode_signature(&signature)?,
        _ => {
            reject(
                stream,
                ncast_core::ERR_AUTHENTICATION_FAILED,
                "missing client auth",
            )?;
            return Err(SessionError::Auth("missing client auth".into()));
        }
    };
    let base = material.transcript(ROLE_SENDER, &[0u8; 32], "");
    if verify_signature(&client_public, &base, &signature).is_err() {
        reject(
            stream,
            ncast_core::ERR_AUTHENTICATION_FAILED,
            "client signature invalid",
        )?;
        return Err(SessionError::Auth("client signature invalid".into()));
    }

    if let Some(proof) = proof {
        let mut slot = pairing
            .lock()
            .map_err(|_| SessionError::Protocol("pairing state poisoned".into()))?;
        let secret = slot
            .as_mut()
            .ok_or_else(|| SessionError::Auth("no pairing window is open".into()))?;
        match secret.verify_proof(&server_nonce, &server_public, &client_public, &proof) {
            Ok(()) => {
                *slot = None;
                paired = true;
            }
            Err(error) => {
                drop(slot);
                reject(
                    stream,
                    ncast_core::ERR_AUTHENTICATION_FAILED,
                    &error.to_string(),
                )?;
                return Err(SessionError::Auth(error.to_string()));
            }
        }
    }

    let peer = PeerInfo {
        name: peer_name,
        fingerprint: fingerprint_hex(&client_public),
        address: addr.to_string(),
    };
    match consent {
        Consent::Accept => {}
        Consent::Deny => {
            reject(stream, ncast_core::ERR_DECLINED, "receiver declined")?;
            return Err(SessionError::ConsentDenied);
        }
        Consent::Manual(handle) => {
            let accepted = handle.request(peer.clone(), DEFAULT_CONSENT_TIMEOUT);
            if !accepted {
                reject(stream, ncast_core::ERR_DECLINED, "receiver declined")?;
                return Err(SessionError::ConsentDenied);
            }
        }
    }

    // Consent can remain pending while another process revokes this peer.
    // Authorize against current disk state, never the pre-consent snapshot.
    let mut trust = TrustStore::open(trust_path.to_path_buf())?;
    if !paired && !trust.is_trusted(&client_public) {
        reject(
            stream,
            ncast_core::ERR_AUTHENTICATION_FAILED,
            "peer trust revoked",
        )?;
        return Err(SessionError::Auth("peer trust revoked".into()));
    }
    if paired {
        trust.trust_identity(&peer.name, &client_public)?;
    }

    let server_transcript = material.transcript(ROLE_RECEIVER, &[0u8; 32], "");
    let server_signature = identity.sign(&server_transcript);
    write_msg(
        stream,
        &WireMsg::ServerAuth {
            signature: hex::encode(server_signature),
        },
    )?;
    write_msg(stream, &WireMsg::Accept)?;

    Ok(Handshake {
        material,
        peer_public: client_public,
        peer_name: peer.name,
        paired,
    })
}

fn client_handshake(
    stream: &mut TcpStream,
    params: &SenderParams,
    expected_fingerprint: [u8; 32],
    token_secret: Option<[u8; 32]>,
) -> Result<Handshake> {
    let client_public = params.identity.public_key();
    let client_nonce = random_32();
    let capability = capability_label(
        params.media.codec,
        params.media.audio_source != ncast_media::AudioSourceKind::None,
    );
    write_msg(
        stream,
        &WireMsg::ClientHello {
            v: WIRE_VERSION,
            identity: hex::encode(client_public),
            nonce: hex::encode(client_nonce),
            profile: PROFILE.to_owned(),
            capability,
            name: sanitize_name(&params.display_name),
        },
    )?;

    let hello = read_msg(stream)?;
    let (server_public, server_nonce, session_id, trusted, pairing_required, profile, capability) =
        match hello {
            WireMsg::ServerHello {
                v,
                identity,
                nonce,
                session_id,
                trusted,
                pairing_required,
            } => {
                if v != WIRE_VERSION {
                    return Err(SessionError::Protocol("server version mismatch".into()));
                }
                (
                    decode_public_key(&identity)?,
                    decode_fingerprint(&nonce)?,
                    decode_fingerprint(&session_id)?,
                    trusted,
                    pairing_required,
                    PROFILE.to_owned(),
                    capability_label(
                        params.media.codec,
                        params.media.audio_source != ncast_media::AudioSourceKind::None,
                    ),
                )
            }
            WireMsg::Reject { reason, .. } => {
                return Err(SessionError::Auth(format!("server rejected: {reason}")));
            }
            _ => return Err(SessionError::Protocol("expected server hello".into())),
        };

    if public_key_fingerprint(&server_public) != expected_fingerprint {
        return Err(SessionError::Auth(
            "server fingerprint does not match the expected pairing token".into(),
        ));
    }

    let material = SessionMaterial {
        client_public,
        server_public,
        client_nonce,
        server_nonce,
        session_id,
        profile,
        capability,
    };

    if pairing_required {
        let secret = token_secret
            .ok_or_else(|| SessionError::Auth("receiver requires a valid pairing token".into()))?;
        let proof = compute_pairing_proof(&secret, &server_nonce, &server_public, &client_public);
        write_msg(
            stream,
            &WireMsg::PairProof {
                proof: hex::encode(proof),
            },
        )?;
    }

    let transcript = material.transcript(ROLE_SENDER, &[0u8; 32], "");
    write_msg(
        stream,
        &WireMsg::ClientAuth {
            signature: hex::encode(params.identity.sign(&transcript)),
        },
    )?;

    // ServerAuth is sent only after the receiver's explicit consent.
    stream.set_read_timeout(Some(DEFAULT_CONSENT_TIMEOUT + DEFAULT_HANDSHAKE_TIMEOUT))?;
    let response = read_msg(stream)?;
    stream.set_read_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT))?;
    let server_signature = match response {
        WireMsg::ServerAuth { signature } => decode_signature(&signature)?,
        WireMsg::Reject { reason, .. } => {
            return Err(SessionError::Auth(format!("server rejected: {reason}")));
        }
        _ => return Err(SessionError::Protocol("expected server auth".into())),
    };
    let server_transcript = material.transcript(ROLE_RECEIVER, &[0u8; 32], "");
    verify_signature(&server_public, &server_transcript, &server_signature)
        .map_err(|_| SessionError::Auth("server signature invalid".into()))?;

    match read_msg(stream)? {
        WireMsg::Accept => {}
        WireMsg::Reject { reason, .. } => {
            return Err(SessionError::Auth(format!(
                "session not accepted: {reason}"
            )));
        }
        _ => return Err(SessionError::Protocol("expected accept".into())),
    }

    // Persist the verified receiver identity for trusted reconnects.
    let mut trust = TrustStore::open(params.trust_path.clone())?;
    let name = if trusted {
        "trusted-receiver"
    } else {
        "paired-receiver"
    };
    if token_secret.is_some() {
        trust.trust_identity(name, &server_public)?;
    } else if !trust.is_trusted(&server_public) {
        // A tokenless reconnect must not recreate trust revoked while waiting
        // for the receiver's consent, or overwrite concurrent store changes.
        return Err(SessionError::Auth("receiver trust revoked".into()));
    }

    Ok(Handshake {
        material,
        peer_public: server_public,
        peer_name: name.to_owned(),
        paired: pairing_required,
    })
}

fn reject(stream: &mut TcpStream, code: u64, reason: &str) -> Result<()> {
    let _ = write_msg(
        stream,
        &WireMsg::Reject {
            code,
            reason: reason.to_owned(),
        },
    );
    Ok(())
}

fn sanitize_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    if cleaned.trim().is_empty() {
        "ncast-peer".into()
    } else {
        cleaned.trim().to_owned()
    }
}

impl SenderParams {
    pub fn new(identity: Identity, trust_path: PathBuf, media: MediaConfig) -> Self {
        Self {
            identity,
            trust_path,
            media,
            display_name: "ncast-sender".into(),
        }
    }
}

impl Session {
    /// Connect to an authenticated receiver. `expected_fingerprint` binds the
    /// connection to an out-of-band token or a previously trusted receiver.
    pub fn connect(
        addr: SocketAddr,
        params: SenderParams,
        expected_fingerprint: [u8; 32],
        token_secret: Option<[u8; 32]>,
    ) -> Result<Self> {
        let mut stream = TcpStream::connect_timeout(&addr, DEFAULT_HANDSHAKE_TIMEOUT)?;
        stream.set_nodelay(true).ok();
        stream.set_read_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT))?;
        stream.set_write_timeout(Some(DEFAULT_HANDSHAKE_TIMEOUT))?;
        let handshake = client_handshake(&mut stream, &params, expected_fingerprint, token_secret)?;
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        let mut media_config = params.media.clone();
        media_config.role = Role::Send;
        media_config.require_verified_binding = true;
        let media = MediaSession::start(media_config)?;
        let session = Session::spawn(
            media,
            stream,
            Arc::new(params.identity),
            handshake,
            Role::Send,
        )?;
        // Only start capture/encoding after authentication and consent.
        session.media.send(EngineMsg::Start);
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    fn consent_test_peer() -> super::PeerInfo {
        super::PeerInfo {
            name: "test peer".into(),
            fingerprint: "test fingerprint".into(),
            address: "127.0.0.1:12345".into(),
        }
    }

    #[test]
    fn consent_cannot_be_queued_or_reused() {
        let (_, handle) = super::Consent::manual();
        assert!(!handle.decide(true));
        assert!(!handle.request(consent_test_peer(), std::time::Duration::ZERO));
        assert!(!handle.decide(true));

        let worker = handle.clone();
        let thread = std::thread::spawn(move || {
            worker.request(consent_test_peer(), std::time::Duration::from_secs(5))
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while handle.pending().is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(handle.decide(true));
        assert!(!handle.decide(true));
        assert!(thread.join().unwrap());
        assert!(!handle.request(consent_test_peer(), std::time::Duration::ZERO));
    }

    #[test]
    fn cancelled_consent_gate_rejects_future_requests() {
        let (_, handle) = super::Consent::manual();
        handle.cancel();
        assert!(!handle.decide(true));
        assert!(!handle.request(consent_test_peer(), std::time::Duration::ZERO));
    }

    use super::*;
    use ncast_media::{AudioSourceKind, DisplayMode, VideoCodec, VideoSourceKind};

    fn temp_home(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ncast-session-test-{label}-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ))
    }

    #[test]
    fn tokenless_reconnect_rechecks_revocation_during_consent() {
        for revoke_receiver_side in [None, Some(false), Some(true)] {
            let home = temp_home("revoke-consent");
            let client = Identity::generate();
            let server = Identity::generate();
            let client_path = home.join("client/peers.json");
            let server_path = home.join("server/peers.json");
            TrustStore::open(client_path.clone())
                .unwrap()
                .trust_identity("server", &server.public_key())
                .unwrap();
            TrustStore::open(server_path.clone())
                .unwrap()
                .trust_identity("client", &client.public_key())
                .unwrap();
            let (consent, handle) = Consent::manual();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let server_public = server.public_key();
            let client_public = client.public_key();
            let fingerprint = server.fingerprint();
            let server_trust = server_path.clone();
            let receiver = std::thread::spawn(move || {
                let (mut stream, addr) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                server_handshake(
                    &mut stream,
                    &server,
                    &server_trust,
                    &Mutex::new(None),
                    &consent,
                    addr,
                )
            });
            let client_trust = client_path.clone();
            let sender = std::thread::spawn(move || {
                let mut stream = TcpStream::connect(addr).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                client_handshake(
                    &mut stream,
                    &SenderParams::new(
                        client,
                        client_trust,
                        MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::Screen),
                    ),
                    fingerprint,
                    None,
                )
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            while handle.pending().is_none() {
                assert!(Instant::now() < deadline, "consent was never requested");
                std::thread::sleep(Duration::from_millis(5));
            }
            let (path, public) = if revoke_receiver_side == Some(true) {
                (&server_path, client_public)
            } else {
                (&client_path, server_public)
            };
            if revoke_receiver_side.is_some() {
                assert!(TrustStore::open(path.clone())
                    .unwrap()
                    .revoke(&fingerprint_hex(&public))
                    .unwrap());
            }
            assert!(handle.decide(true));
            assert_eq!(
                sender.join().unwrap().is_err(),
                revoke_receiver_side.is_some()
            );
            let receiver_result = receiver.join().unwrap();
            assert_eq!(receiver_result.is_err(), revoke_receiver_side == Some(true));
            assert_eq!(
                TrustStore::open(path.clone()).unwrap().is_trusted(&public),
                revoke_receiver_side.is_none()
            );
            std::fs::remove_dir_all(home).unwrap();
        }
    }

    /// GStreamer `webrtcbin` + libnice hold process-global state that cannot
    /// host two independent DTLS-SRTP sessions concurrently within one test
    /// process. Running these media tests in parallel intermittently produces
    /// an ICE "Bad file descriptor" timeout. Serialize them through a global
    /// mutex so `cargo test` can still run the rest of the suite in parallel.
    static MEDIA_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn serialize_media_test() -> std::sync::MutexGuard<'static, ()> {
        MEDIA_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn authenticated_session_decodes_real_media() {
        let _media_guard = serialize_media_test();
        ncast_media::init().unwrap();
        let receiver_home = temp_home("recv");
        let sender_home = temp_home("send");
        let receiver_identity = Identity::generate();
        let mut receiver_media = MediaConfig::receiver(DisplayMode::Headless);
        receiver_media.codec = VideoCodec::Vp8;
        let receiver = Receiver::bind(
            "127.0.0.1:0".parse().unwrap(),
            ReceiverParams::new(
                receiver_identity,
                receiver_home.join("peers.json"),
                receiver_media,
            ),
            Consent::Accept,
        )
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let token = receiver.begin_pairing("127.0.0.1").unwrap();
        let accept = std::thread::spawn(move || receiver.accept());

        let mut sender_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        sender_media.audio_source = AudioSourceKind::Test;
        sender_media.width = 640;
        sender_media.height = 360;
        let sender = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                sender_media,
            ),
            token.fingerprint,
            Some(token.secret),
        )
        .unwrap();
        let receiver_session = accept.join().unwrap().unwrap();
        let stats = receiver_session
            .wait_ready(100, 10, 20, Duration::from_secs(60))
            .unwrap();
        assert!(stats.video_buffers >= 100, "{stats:?}");
        assert!(stats.changed_frames >= 10, "{stats:?}");
        assert!(stats.audio_buffers >= 20, "{stats:?}");
        assert!(receiver_session.binding_verified());
        sender.stop();
        receiver_session.stop();
        let _ = std::fs::remove_dir_all(receiver_home);
        let _ = std::fs::remove_dir_all(sender_home);
    }

    #[test]
    fn app_sink_delivers_decoded_rgba_frames() {
        let _media_guard = serialize_media_test();
        ncast_media::init().unwrap();
        let receiver_home = temp_home("recv-app");
        let sender_home = temp_home("send-app");
        let slot = ncast_media::new_frame_slot();
        let mut receiver_media = MediaConfig::receiver(DisplayMode::AppSink);
        receiver_media.codec = VideoCodec::Vp8;
        receiver_media.frame_slot = Some(slot.clone());
        let receiver = Receiver::bind(
            "127.0.0.1:0".parse().unwrap(),
            ReceiverParams::new(
                Identity::generate(),
                receiver_home.join("peers.json"),
                receiver_media,
            ),
            Consent::Accept,
        )
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let token = receiver.begin_pairing("127.0.0.1").unwrap();
        let accept = std::thread::spawn(move || receiver.accept());

        let mut sender_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        sender_media.audio_source = AudioSourceKind::Test;
        sender_media.width = 640;
        sender_media.height = 360;
        let sender = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                sender_media,
            ),
            token.fingerprint,
            Some(token.secret),
        )
        .unwrap();
        let receiver_session = accept.join().unwrap().unwrap();
        receiver_session
            .wait_ready(30, 5, 1, Duration::from_secs(60))
            .unwrap();

        let mut delivered = None;
        for _ in 0..200 {
            if let Some(frame) = slot.lock().ok().and_then(|mut slot| slot.take()) {
                delivered = Some(frame);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let frame = delivered.expect("GUI AppSink received no decoded frame");
        assert!(frame.width >= 320 && frame.height >= 180, "{frame:?}");
        assert_eq!(
            frame.rgba.len(),
            (frame.width as usize) * (frame.height as usize) * 4
        );
        assert!(frame.rgba.iter().any(|pixel| *pixel != 0));
        sender.stop();
        receiver_session.stop();
        let _ = std::fs::remove_dir_all(receiver_home);
        let _ = std::fs::remove_dir_all(sender_home);
    }

    #[test]
    fn wrong_pairing_secret_is_rejected() {
        ncast_media::init().unwrap();
        let receiver_home = temp_home("recv-bad");
        let sender_home = temp_home("send-bad");
        let receiver = Receiver::bind(
            "127.0.0.1:0".parse().unwrap(),
            ReceiverParams::new(
                Identity::generate(),
                receiver_home.join("peers.json"),
                MediaConfig::receiver(DisplayMode::Headless),
            ),
            Consent::Accept,
        )
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let token = receiver.begin_pairing("127.0.0.1").unwrap();
        let accept = std::thread::spawn(move || receiver.accept());

        let mut sender_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        sender_media.audio_source = AudioSourceKind::Test;
        let result = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                sender_media,
            ),
            token.fingerprint,
            Some([0xAA; 32]),
        );
        assert!(result.is_err());
        let _ = accept.join();
        let _ = std::fs::remove_dir_all(receiver_home);
        let _ = std::fs::remove_dir_all(sender_home);
    }

    #[test]
    fn untrusted_identity_without_token_is_rejected() {
        ncast_media::init().unwrap();
        let receiver_home = temp_home("recv-untrusted");
        let sender_home = temp_home("send-untrusted");
        let receiver = Receiver::bind(
            "127.0.0.1:0".parse().unwrap(),
            ReceiverParams::new(
                Identity::generate(),
                receiver_home.join("peers.json"),
                MediaConfig::receiver(DisplayMode::Headless),
            ),
            Consent::Accept,
        )
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        // No begin_pairing: there is no open pairing window.
        let accept = std::thread::spawn(move || receiver.accept());
        let mut sender_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        sender_media.audio_source = AudioSourceKind::Test;
        let receiver_fp = [0u8; 32];
        let result = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                sender_media,
            ),
            receiver_fp,
            None,
        );
        assert!(result.is_err());
        let _ = accept.join();
        let _ = std::fs::remove_dir_all(receiver_home);
        let _ = std::fs::remove_dir_all(sender_home);
    }

    #[test]
    fn listener_survives_rejected_handshake() {
        let _media_guard = serialize_media_test();
        ncast_media::init().unwrap();
        let receiver_home = temp_home("recv-retry");
        let sender_home = temp_home("send-retry");
        // The media session itself needs the runtime initialized only when a
        // session actually negotiates; a rejected proof never reaches media.
        let receiver = Receiver::bind(
            "127.0.0.1:0".parse().unwrap(),
            ReceiverParams::new(
                Identity::generate(),
                receiver_home.join("peers.json"),
                MediaConfig::receiver(DisplayMode::Headless),
            ),
            Consent::Accept,
        )
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let token = receiver.begin_pairing("127.0.0.1").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let accept = std::thread::spawn(move || receiver.accept_with_stop(&stop_thread));

        // A TCP probe that disconnects before sending a frame and a malformed
        // frame must not terminate the listener either.
        drop(TcpStream::connect(addr).unwrap());
        {
            use std::io::Write;
            let mut malformed = TcpStream::connect(addr).unwrap();
            malformed.write_all(&0u32.to_be_bytes()).unwrap();
        }

        // First attempt: wrong pairing secret. The sender is rejected, but the
        // receiver must keep its listener alive for the next attempt.
        let mut bad_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        bad_media.audio_source = AudioSourceKind::Test;
        let bad = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                bad_media,
            ),
            token.fingerprint,
            Some([0xAB; 32]),
        );
        assert!(bad.is_err(), "wrong secret must be rejected");

        // Second attempt: correct secret establishes the session.
        let mut good_media = MediaConfig::sender(VideoCodec::Vp8, VideoSourceKind::TestPattern);
        good_media.audio_source = AudioSourceKind::Test;
        let sender = Session::connect(
            addr,
            SenderParams::new(
                Identity::generate(),
                sender_home.join("peers.json"),
                good_media,
            ),
            token.fingerprint,
            Some(token.secret),
        )
        .expect("listener must still accept after a rejected attempt");

        // The second connect succeeding already proves the listener survived
        // the rejected handshake. Stop the session and cancel the accept loop
        // rather than joining (full media negotiation is not this test's job).
        sender.stop();
        stop.store(true, Ordering::SeqCst);
        let _ = accept.join();
        let _ = std::fs::remove_dir_all(receiver_home);
        let _ = std::fs::remove_dir_all(sender_home);
    }
}
