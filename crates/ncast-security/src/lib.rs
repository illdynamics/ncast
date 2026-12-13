//! Ncast native identities, secure pairing, atomic trust records and
//! domain-separated transcripts. This crate never logs secrets and never puts
//! private key material in normal process arguments.
#![forbid(unsafe_code)]

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const TRANSCRIPT_DOMAIN: &str = "ncast/transcript/v1";
pub const PAIRING_DOMAIN: &str = "ncast/v1/pair";
pub const IDENTITY_KEY_LEN: usize = 32;
pub const SIGNATURE_LEN: usize = 64;
pub const PAIRING_WINDOW: Duration = Duration::from_secs(300);
pub const MAX_PAIRING_ATTEMPTS: u32 = 5;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, thiserror::Error)]
pub enum SecurityError {
    #[error("invalid key material: {0}")]
    InvalidKey(String),
    #[error("signature verification failed")]
    BadSignature,
    #[error("pairing token is malformed or expired")]
    BadPairingToken,
    #[error("pairing window is closed")]
    PairingClosed,
    #[error("pairing token already used")]
    TokenReused,
    #[error("too many failed pairing attempts")]
    TooManyAttempts,
    #[error("trust store error: {0}")]
    Store(String),
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("hex error: {0}")]
    Hex(#[from] hex::FromHexError),
}

/// Ed25519 native identity. The private signing key is generated once and kept
/// in process memory; persistence is performed only by explicit [`Identity::save`].
pub struct Identity {
    signing: SigningKey,
}

impl Identity {
    pub fn generate() -> Self {
        let seed: [u8; IDENTITY_KEY_LEN] = rand::random();
        Self {
            signing: SigningKey::from_bytes(&seed),
        }
    }

    pub fn from_seed(seed: &[u8; IDENTITY_KEY_LEN]) -> Self {
        Self {
            signing: SigningKey::from_bytes(seed),
        }
    }

    pub fn public_key(&self) -> [u8; IDENTITY_KEY_LEN] {
        self.signing.verifying_key().to_bytes()
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing.verifying_key()
    }

    pub fn sign(&self, message: &[u8]) -> [u8; SIGNATURE_LEN] {
        self.signing.sign(message).to_bytes()
    }

    pub fn verify(
        &self,
        message: &[u8],
        signature: &[u8; SIGNATURE_LEN],
    ) -> Result<(), SecurityError> {
        let sig = Signature::from_bytes(signature);
        self.signing
            .verifying_key()
            .verify_strict(message, &sig)
            .map_err(|_| SecurityError::BadSignature)
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        Sha256::digest(self.public_key()).into()
    }

    pub fn load_or_create(path: &Path) -> Result<Self, SecurityError> {
        if path.exists() {
            let bytes = fs::read(path)?;
            if bytes.len() != IDENTITY_KEY_LEN {
                return Err(SecurityError::InvalidKey(format!(
                    "identity file must be {} bytes",
                    IDENTITY_KEY_LEN
                )));
            }
            let mut seed = [0u8; IDENTITY_KEY_LEN];
            seed.copy_from_slice(&bytes);
            Ok(Self::from_seed(&seed))
        } else {
            let identity = Self::generate();
            identity.save(path)?;
            Ok(identity)
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), SecurityError> {
        #[cfg(unix)]
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        }
        #[cfg(not(unix))]
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let seed = self.signing.to_bytes();
        atomic_write(path, seed.as_ref(), 0o600)
    }
}

/// A long-lived trust record for one remote peer.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct TrustedPeer {
    pub name: String,
    pub identity_pub: String,
    pub fingerprint: String,
    pub added_at_unix: u64,
    pub revoked: bool,
}

impl TrustedPeer {
    // Record consistency is necessary but does not prove remote key possession.
    fn has_matching_identity(&self) -> bool {
        let mut public = [0u8; IDENTITY_KEY_LEN];
        let mut fingerprint = [0u8; 32];
        if hex::decode_to_slice(&self.identity_pub, &mut public).is_err()
            || hex::decode_to_slice(&self.fingerprint, &mut fingerprint).is_err()
        {
            return false;
        }
        VerifyingKey::from_bytes(&public).is_ok() && public_key_fingerprint(&public) == fingerprint
    }
}

/// Atomic, permission-checked JSON trust store.
pub struct TrustStore {
    path: PathBuf,
    peers: BTreeMap<String, TrustedPeer>,
}

impl TrustStore {
    pub fn open(path: PathBuf) -> Result<Self, SecurityError> {
        let peers = if path.exists() {
            let data = fs::read(&path)?;
            serde_json::from_slice(&data).map_err(|e| SecurityError::Store(e.to_string()))?
        } else {
            BTreeMap::new()
        };
        Ok(Self { path, peers })
    }

    pub fn save(&self) -> Result<(), SecurityError> {
        #[cfg(unix)]
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        }
        #[cfg(not(unix))]
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec_pretty(&self.peers)
            .map_err(|e| SecurityError::Store(e.to_string()))?;
        atomic_write(&self.path, &data, 0o600)
    }

    pub fn upsert(&mut self, key: &str, peer: TrustedPeer) -> Result<(), SecurityError> {
        if !peer.has_matching_identity() {
            return Err(SecurityError::Store(
                "public key/fingerprint mismatch".into(),
            ));
        }
        let previous = self.peers.insert(key.to_owned(), peer);
        if let Err(error) = self.save() {
            match previous {
                Some(previous) => {
                    self.peers.insert(key.to_owned(), previous);
                }
                None => {
                    self.peers.remove(key);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&TrustedPeer> {
        self.peers
            .get(key)
            .filter(|p| !p.revoked && p.has_matching_identity())
    }

    pub fn revoke(&mut self, key: &str) -> Result<bool, SecurityError> {
        match self.peers.get_mut(key) {
            Some(p) => {
                p.revoked = true;
                self.save()?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.peers.keys()
    }

    /// Look up a non-revoked, internally consistent trust record by full
    /// Ed25519 public key.
    pub fn get_by_public_key(&self, public_key: &[u8; IDENTITY_KEY_LEN]) -> Option<&TrustedPeer> {
        let fingerprint = fingerprint_hex(public_key);
        let identity = hex::encode(public_key);
        self.peers.values().find(|peer| {
            !peer.revoked
                && peer.fingerprint == fingerprint
                && peer.identity_pub == identity
                && peer.has_matching_identity()
        })
    }

    pub fn is_trusted(&self, public_key: &[u8; IDENTITY_KEY_LEN]) -> bool {
        self.get_by_public_key(public_key).is_some()
    }

    /// Look up a non-revoked, internally consistent record by fingerprint hex.
    pub fn get_by_fingerprint(&self, fingerprint: &str) -> Option<&TrustedPeer> {
        self.peers.values().find(|peer| {
            !peer.revoked && peer.fingerprint == fingerprint && peer.has_matching_identity()
        })
    }

    /// Insert a trust record whose key is the full fingerprint. This is the
    /// canonical form used by authenticated network sessions.
    pub fn trust_identity(
        &mut self,
        name: &str,
        public_key: &[u8; IDENTITY_KEY_LEN],
    ) -> Result<(), SecurityError> {
        let key = fingerprint_hex(public_key);
        let peer = TrustedPeer {
            name: name.to_owned(),
            identity_pub: hex::encode(public_key),
            fingerprint: key.clone(),
            added_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            revoked: false,
        };
        self.upsert(&key, peer)
    }
}

/// A saved receiver locator, never a reusable pairing secret.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct RememberedReceiver {
    pub endpoint: String,
    pub fingerprint: String,
}

impl RememberedReceiver {
    /// Only restore a locator for an identity still trusted by this device.
    pub fn load(path: &Path, trust: &TrustStore) -> Result<Option<Self>, SecurityError> {
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let saved: Self =
            serde_json::from_slice(&data).map_err(|e| SecurityError::Store(e.to_string()))?;
        if saved.endpoint.parse::<std::net::SocketAddr>().is_err()
            || trust.get_by_fingerprint(&saved.fingerprint).is_none()
        {
            return Ok(None);
        }
        Ok(Some(saved))
    }

    /// Save only after successful mutual authentication. The trust store is
    /// authoritative; an endpoint or discovery advertisement never grants trust.
    pub fn save(&self, path: &Path, trust: &TrustStore) -> Result<(), SecurityError> {
        if self.endpoint.parse::<std::net::SocketAddr>().is_err()
            || trust.get_by_fingerprint(&self.fingerprint).is_none()
        {
            return Err(SecurityError::Store(
                "receiver is not trusted or endpoint invalid".into(),
            ));
        }
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|e| SecurityError::Store(e.to_string()))?;
        atomic_write(path, &bytes, 0o600)
    }

    pub fn forget(path: &Path) -> Result<(), SecurityError> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg_attr(not(unix), allow(unused_variables))]
fn atomic_write(path: &Path, bytes: &[u8], mode: u32) -> Result<(), SecurityError> {
    // A fixed .tmp path lets concurrent writers truncate each other's data
    // and follows a pre-existing symlink. Create an exclusive, private file
    // beside the destination, then atomically replace it on Unix and Windows.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// A 256-bit single-use pairing secret bound to one receiver.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingSecret {
    secret: [u8; 32],
    created: SystemTime,
    attempts: u32,
    consumed: bool,
}

impl PairingSecret {
    pub fn generate() -> Self {
        Self {
            secret: rand::random(),
            created: SystemTime::now(),
            attempts: 0,
            consumed: false,
        }
    }

    pub fn from_bytes(secret: [u8; 32]) -> Self {
        Self {
            secret,
            created: SystemTime::now(),
            attempts: 0,
            consumed: false,
        }
    }

    pub fn secret_bytes(&self) -> &[u8; 32] {
        &self.secret
    }

    pub fn expired(&self) -> bool {
        SystemTime::now()
            .duration_since(self.created)
            .map(|d| d > PAIRING_WINDOW)
            .unwrap_or(true)
    }

    /// Verify a sender proof over the receiver challenge nonce and both
    /// identities. Consumes the secret on success.
    pub fn verify_proof(
        &mut self,
        nonce_receiver: &[u8; 32],
        identity_receiver: &[u8; 32],
        identity_sender: &[u8; 32],
        proof: &[u8],
    ) -> Result<(), SecurityError> {
        if self.consumed {
            return Err(SecurityError::TokenReused);
        }
        if self.expired() {
            return Err(SecurityError::PairingClosed);
        }
        if self.attempts >= MAX_PAIRING_ATTEMPTS {
            return Err(SecurityError::TooManyAttempts);
        }
        self.attempts += 1;
        let mut mac = HmacSha256::new_from_slice(&self.secret).expect("valid HMAC key");
        mac.update(pairing_message(nonce_receiver, identity_receiver, identity_sender).as_slice());
        if mac.verify_slice(proof).is_err() {
            return Err(SecurityError::BadPairingToken);
        }
        self.consumed = true;
        Ok(())
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }
}

fn pairing_message(
    nonce_receiver: &[u8; 32],
    identity_receiver: &[u8; 32],
    identity_sender: &[u8; 32],
) -> Vec<u8> {
    let mut msg = Vec::new();
    msg.extend_from_slice(PAIRING_DOMAIN.as_bytes());
    msg.push(0);
    msg.extend_from_slice(nonce_receiver);
    msg.extend_from_slice(identity_receiver);
    msg.extend_from_slice(identity_sender);
    msg
}

/// Compute the single-use pairing proof a sender presents to a receiver.
/// The proof binds the receiver's fresh challenge nonce and both identities.
pub fn compute_pairing_proof(
    secret: &[u8; 32],
    nonce_receiver: &[u8; 32],
    identity_receiver: &[u8; 32],
    identity_sender: &[u8; 32],
) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(secret).expect("valid HMAC key");
    mac.update(&pairing_message(
        nonce_receiver,
        identity_receiver,
        identity_sender,
    ));
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    out
}

#[cfg(test)]
fn pairing_proof(
    secret: &[u8; 32],
    nonce_receiver: &[u8; 32],
    identity_receiver: &[u8; 32],
    identity_sender: &[u8; 32],
) -> Vec<u8> {
    compute_pairing_proof(secret, nonce_receiver, identity_receiver, identity_sender).to_vec()
}

/// Verify a detached Ed25519 signature against an explicit public key.
pub fn verify_signature(
    public_key: &[u8; IDENTITY_KEY_LEN],
    message: &[u8],
    signature: &[u8; SIGNATURE_LEN],
) -> Result<(), SecurityError> {
    let verifying = VerifyingKey::from_bytes(public_key)
        .map_err(|e| SecurityError::InvalidKey(e.to_string()))?;
    let signature = Signature::from_bytes(signature);
    verifying
        .verify_strict(message, &signature)
        .map_err(|_| SecurityError::BadSignature)
}

/// Lowercase hex SHA-256 fingerprint of an Ed25519 public key.
pub fn fingerprint_hex(public_key: &[u8; IDENTITY_KEY_LEN]) -> String {
    hex::encode(public_key_fingerprint(public_key))
}

/// Decode a 32-byte Ed25519 public key from hex.
pub fn decode_public_key(value: &str) -> Result<[u8; IDENTITY_KEY_LEN], SecurityError> {
    let bytes = hex::decode(value)?;
    let mut out = [0u8; IDENTITY_KEY_LEN];
    if bytes.len() != IDENTITY_KEY_LEN {
        return Err(SecurityError::InvalidKey(
            "public key must be 32 bytes".into(),
        ));
    }
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Decode a hex-encoded fingerprint.
pub fn decode_fingerprint(value: &str) -> Result<[u8; 32], SecurityError> {
    let bytes = hex::decode(value)?;
    let mut out = [0u8; 32];
    if bytes.len() != 32 {
        return Err(SecurityError::InvalidKey(
            "fingerprint must be 32 bytes".into(),
        ));
    }
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Decode a detached signature from hex.
pub fn decode_signature(value: &str) -> Result<[u8; SIGNATURE_LEN], SecurityError> {
    let bytes = hex::decode(value)?;
    let mut out = [0u8; SIGNATURE_LEN];
    if bytes.len() != SIGNATURE_LEN {
        return Err(SecurityError::InvalidKey(
            "signature must be 64 bytes".into(),
        ));
    }
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// SHA-256 fingerprint of a raw Ed25519 public key.
pub fn public_key_fingerprint(pubkey: &[u8; 32]) -> [u8; 32] {
    Sha256::digest(pubkey).into()
}

/// Out-of-band pairing token (`ncast://pair?...`) with a 256-bit secret.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingToken {
    pub version: u8,
    pub fingerprint: [u8; 32],
    pub secret: [u8; 32],
    pub host: String,
    pub port: u16,
}

impl std::fmt::Debug for PairingToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PairingToken")
            .field("version", &self.version)
            .field("fingerprint", &hex::encode(self.fingerprint))
            .field("secret", &"[REDACTED]")
            .field("host", &self.host)
            .field("port", &self.port)
            .finish()
    }
}

impl PairingToken {
    pub fn new(fingerprint: [u8; 32], secret: [u8; 32], host: String, port: u16) -> Self {
        Self {
            version: 1,
            fingerprint,
            secret,
            host,
            port,
        }
    }

    pub fn encode(&self) -> String {
        let host = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!(
            "ncast://pair?v={}&fp={}&s={}&h={}:{}",
            self.version,
            hex::encode(self.fingerprint),
            base32_nopad(&self.secret),
            host,
            self.port
        )
    }

    pub fn parse(s: &str) -> Result<Self, SecurityError> {
        if s.len() > 2048 {
            return Err(SecurityError::BadPairingToken);
        }
        let rest = s
            .strip_prefix("ncast://pair?")
            .ok_or(SecurityError::BadPairingToken)?;
        let mut version = None;
        let mut fp = None;
        let mut secret = None;
        let mut hostport = None;
        for part in rest.split('&') {
            let (k, v) = part.split_once('=').ok_or(SecurityError::BadPairingToken)?;
            match k {
                "v" if version.is_none() => {
                    version = Some(
                        v.parse::<u8>()
                            .map_err(|_| SecurityError::BadPairingToken)?,
                    )
                }
                "fp" if fp.is_none() => fp = Some(decode_hex_32(v)?),
                "s" if secret.is_none() => secret = Some(decode_base32_nopad(v)?),
                "h" if hostport.is_none() => hostport = Some(v.to_owned()),
                _ => return Err(SecurityError::BadPairingToken),
            }
        }
        let (version, fingerprint, secret, hostport) = (
            version.ok_or(SecurityError::BadPairingToken)?,
            fp.ok_or(SecurityError::BadPairingToken)?,
            secret.ok_or(SecurityError::BadPairingToken)?,
            hostport.ok_or(SecurityError::BadPairingToken)?,
        );
        if version != 1 {
            return Err(SecurityError::BadPairingToken);
        }
        let (host, port) = parse_host_port(&hostport)?;
        if port == 0 || host.is_empty() || host.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(SecurityError::BadPairingToken);
        }
        Ok(Self {
            version,
            fingerprint,
            secret,
            host,
            port,
        })
    }
}

fn parse_host_port(s: &str) -> Result<(String, u16), SecurityError> {
    if let Some(rest) = s.strip_prefix('[') {
        let (host, tail) = rest.split_once(']').ok_or(SecurityError::BadPairingToken)?;
        let port = tail
            .strip_prefix(':')
            .ok_or(SecurityError::BadPairingToken)?;
        return Ok((
            host.to_owned(),
            port.parse().map_err(|_| SecurityError::BadPairingToken)?,
        ));
    }
    let (host, port) = s.rsplit_once(':').ok_or(SecurityError::BadPairingToken)?;
    if host.contains(':') {
        return Err(SecurityError::BadPairingToken);
    }
    Ok((
        host.to_owned(),
        port.parse().map_err(|_| SecurityError::BadPairingToken)?,
    ))
}

fn decode_hex_32(s: &str) -> Result<[u8; 32], SecurityError> {
    let bytes = hex::decode(s)?;
    let mut out = [0u8; 32];
    if bytes.len() != 32 {
        return Err(SecurityError::BadPairingToken);
    }
    out.copy_from_slice(&bytes);
    Ok(out)
}

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_nopad(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for &b in bytes {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(B32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

pub fn decode_base32_nopad(s: &str) -> Result<[u8; 32], SecurityError> {
    if s.is_empty() || s.len() > 64 {
        return Err(SecurityError::BadPairingToken);
    }
    let mut buf = 0u64;
    let mut bits = 0u32;
    let mut out = Vec::with_capacity(s.len() * 5 / 8);
    for c in s.bytes() {
        let v = B32
            .iter()
            .position(|&x| x == c.to_ascii_uppercase())
            .ok_or(SecurityError::BadPairingToken)?;
        buf = (buf << 5) | v as u64;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    if out.len() != 32 {
        return Err(SecurityError::BadPairingToken);
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    Ok(arr)
}

/// Canonical, domain-separated transcript used before accepting media/control.
#[allow(clippy::too_many_arguments)]
pub fn transcript_hash(
    role: u8,
    sender_identity: &[u8; 32],
    receiver_identity: &[u8; 32],
    version_major: u8,
    version_minor: u8,
    profile: &str,
    session_id: &[u8; 32],
    sender_nonce: &[u8; 32],
    receiver_nonce: &[u8; 32],
    sdp_sha256: &[u8; 32],
    dtls_fingerprint: &str,
    media_capability: &str,
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(TRANSCRIPT_DOMAIN.as_bytes());
    h.update([0u8]);
    h.update([role]);
    h.update(sender_identity);
    h.update(receiver_identity);
    h.update([version_major, version_minor]);
    push_len(&mut h, profile.as_bytes());
    h.update(session_id);
    h.update(sender_nonce);
    h.update(receiver_nonce);
    h.update(sdp_sha256);
    push_len(&mut h, dtls_fingerprint.as_bytes());
    push_len(&mut h, media_capability.as_bytes());
    h.finalize().into()
}

fn push_len(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_be_bytes());
    h.update(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_atomic_writes_preserve_complete_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("record.json");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let workers: Vec<_> = (0..8u8)
            .map(|byte| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    for _ in 0..10 {
                        atomic_write(&path, &vec![byte; 8192], 0o600).unwrap();
                        let observed = fs::read(&path).unwrap();
                        assert_eq!(observed.len(), 8192);
                        assert!(observed.iter().all(|b| *b == observed[0]));
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_does_not_follow_legacy_temporary_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("unrelated");
        fs::write(&victim, b"preserve").unwrap();
        let path = dir.path().join("record.json");
        std::os::unix::fs::symlink(&victim, path.with_extension("tmp")).unwrap();
        atomic_write(&path, b"private record", 0o600).unwrap();
        assert_eq!(fs::read(victim).unwrap(), b"preserve");
        assert_eq!(fs::read(&path).unwrap(), b"private record");
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn identity_roundtrip_and_verify() {
        let id = Identity::generate();
        let msg = b"hello";
        let sig = id.sign(msg);
        id.verify(msg, &sig).unwrap();
        let mut bad = sig;
        bad[0] ^= 1;
        assert!(id.verify(msg, &bad).is_err());
    }

    #[test]
    fn base32_roundtrip() {
        for _ in 0..100 {
            let secret: [u8; 32] = rand::random();
            assert_eq!(decode_base32_nopad(&base32_nopad(&secret)).unwrap(), secret);
        }
    }

    #[test]
    fn pairing_token_roundtrip() {
        let token = PairingToken::new([7u8; 32], [8u8; 32], "192.168.1.20".into(), 47878);
        assert_eq!(PairingToken::parse(&token.encode()).unwrap(), token);
        assert!(PairingToken::parse("ncast://pair?v=2&fp=00&s=AA&h=a:1").is_err());
    }

    #[test]
    fn pairing_secret_single_use_and_attempts() {
        let mut secret = PairingSecret::from_bytes([1u8; 32]);
        let nr = [2u8; 32];
        let ir = [3u8; 32];
        let is = [4u8; 32];
        let proof = pairing_proof(secret.secret_bytes(), &nr, &ir, &is);
        secret.verify_proof(&nr, &ir, &is, &proof).unwrap();
        assert!(matches!(
            secret.verify_proof(&nr, &ir, &is, &proof),
            Err(SecurityError::TokenReused)
        ));
    }

    #[test]
    fn pairing_wrong_proof_increments_attempts() {
        let mut secret = PairingSecret::from_bytes([1u8; 32]);
        let nr = [2u8; 32];
        let ir = [3u8; 32];
        let is = [4u8; 32];
        for _ in 0..MAX_PAIRING_ATTEMPTS {
            assert!(matches!(
                secret.verify_proof(&nr, &ir, &is, &[0u8; 32]),
                Err(SecurityError::BadPairingToken)
            ));
        }
        let proof = pairing_proof(secret.secret_bytes(), &nr, &ir, &is);
        assert!(matches!(
            secret.verify_proof(&nr, &ir, &is, &proof),
            Err(SecurityError::TooManyAttempts)
        ));
    }

    #[test]
    fn transcript_is_domain_separated() {
        let h1 = transcript_hash(
            1,
            &[1; 32],
            &[2; 32],
            1,
            0,
            "p",
            &[3; 32],
            &[4; 32],
            &[5; 32],
            &[5; 32],
            "f",
            "h264 opus",
        );
        let h2 = transcript_hash(
            2,
            &[1; 32],
            &[2; 32],
            1,
            0,
            "p",
            &[3; 32],
            &[4; 32],
            &[5; 32],
            &[5; 32],
            "f",
            "h264 opus",
        );
        assert_ne!(h1, h2);
    }

    #[test]
    fn pairing_token_validation_and_ipv6() {
        let token = PairingToken::new([7u8; 32], [8u8; 32], "fd00::42".into(), 47878);
        let encoded = token.encode();
        assert_eq!(PairingToken::parse(&encoded).unwrap(), token);
        assert!(PairingToken::parse(&format!("{encoded}&v=1")).is_err());
        assert!(PairingToken::parse(&encoded.replace(":47878", ":0")).is_err());
        assert!(PairingToken::parse(&"a".repeat(2049)).is_err());
        let debug = format!("{token:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains(&base32_nopad(&token.secret)));
        assert!(!debug.contains(&hex::encode(token.secret)));
    }

    #[test]
    fn trust_store_rejects_fingerprint_as_public_key() {
        let mut store = TrustStore {
            path: PathBuf::new(),
            peers: BTreeMap::new(),
        };
        let fingerprint = hex::encode(Identity::generate().fingerprint());
        let peer = TrustedPeer {
            name: "unverified".into(),
            identity_pub: fingerprint.clone(),
            fingerprint,
            added_at_unix: 0,
            revoked: false,
        };
        assert!(store.upsert("legacy", peer.clone()).is_err());
        assert!(store.get("legacy").is_none());
        store.peers.insert("legacy".into(), peer);
        assert!(store.get("legacy").is_none());
    }

    #[test]
    fn trust_store_persists() {
        let dir = std::env::temp_dir().join(format!("ncast-sec-test-{}", std::process::id()));
        let path = dir.join("peers.json");
        let mut store = TrustStore::open(path.clone()).unwrap();
        let identity = Identity::generate();
        store
            .upsert(
                "abc",
                TrustedPeer {
                    name: "x".into(),
                    identity_pub: hex::encode(identity.public_key()),
                    fingerprint: hex::encode(identity.fingerprint()),
                    added_at_unix: 0,
                    revoked: false,
                },
            )
            .unwrap();
        assert!(store.get("abc").is_some());
        assert!(store.revoke("abc").unwrap());
        assert!(store.get("abc").is_none());
        #[cfg(unix)]
        {
            let meta = fs::metadata(&path).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod remembered_receiver_tests {
    use super::*;

    #[test]
    fn remembered_receiver_contains_no_secret_and_revocation_invalidates_it() {
        let dir = std::env::temp_dir().join(format!("ncast-remembered-{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        let mut trust = TrustStore::open(dir.join("peers.json")).unwrap();
        let identity = Identity::generate();
        let saved = RememberedReceiver {
            endpoint: "127.0.0.1:47878".into(),
            fingerprint: fingerprint_hex(&identity.public_key()),
        };
        let path = dir.join("receiver.json");
        assert!(saved.save(&path, &trust).is_err());
        trust
            .trust_identity("receiver", &identity.public_key())
            .unwrap();
        saved.save(&path, &trust).unwrap();
        assert_eq!(
            RememberedReceiver::load(&path, &trust).unwrap(),
            Some(saved.clone())
        );
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json.as_object().unwrap().len(), 2);
        trust.revoke(&saved.fingerprint).unwrap();
        assert!(RememberedReceiver::load(&path, &trust).unwrap().is_none());
        RememberedReceiver::forget(&path).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
