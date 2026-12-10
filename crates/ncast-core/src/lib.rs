//! Ncast wire core: the `ncast.control.v1` envelope, deterministic CBOR subset,
//! stable message registry, schema validation, session policy and replay guards.
//!
//! This crate is deliberately dependency-free. It performs no network I/O, no
//! cryptography and no local authorization. Peers are never trusted to assert a
//! local consent or authentication event; those come only from separately verified
//! local adapters.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

/// Total fixed envelope size in bytes.
pub const HEADER: usize = 24;
/// Maximum payload size in bytes (1..=65536 for a complete message).
pub const MAX_PAYLOAD: usize = 65536;
/// Wire major version.
pub const WIRE_MAJOR: u8 = 1;
/// Wire minor version.
pub const WIRE_MINOR: u8 = 0;
/// Critical flag bit.
pub const FLAG_CRITICAL: u16 = 1;
/// Maximum CBOR container nesting depth (root is depth 0).
pub const MAX_CBOR_DEPTH: usize = 16;
/// Maximum number of CBOR items (keys and containers count).
pub const MAX_CBOR_ITEMS: usize = 4096;

// Stable message types.
pub const HELLO: u16 = 1;
pub const PING: u16 = 2;
pub const PONG: u16 = 3;
pub const OFFER: u16 = 4;
pub const ANSWER: u16 = 5;
pub const SESSION_REQUEST: u16 = 6;
pub const SESSION_ACCEPT: u16 = 7;
pub const SESSION_REJECT: u16 = 8;
pub const STREAM_START: u16 = 9;
pub const STREAM_STOP: u16 = 10;
pub const PRIVACY_PAUSE: u16 = 11;
pub const PRIVACY_RESUME: u16 = 12;
pub const PLAY: u16 = 13;
pub const PAUSE: u16 = 14;
pub const SEEK: u16 = 15;
pub const VOLUME: u16 = 16;
pub const STATS: u16 = 17;
pub const ERROR: u16 = 18;
pub const STOP: u16 = 19;
pub const RESUME_REQUEST: u16 = 20;
pub const RESUME_RESPONSE: u16 = 21;
pub const TRANSCRIPT_BIND: u16 = 22;

// Stable field keys.
pub const KEY_VERSION_MAJOR: u64 = 0;
pub const KEY_VERSION_MINOR: u64 = 1;
pub const KEY_ROLE: u64 = 2;
pub const KEY_IDENTITY_PUB: u64 = 3;
pub const KEY_NAME: u64 = 4;
pub const KEY_CAPABILITIES: u64 = 5;
pub const KEY_SESSION_ID: u64 = 6;
pub const KEY_NONCE: u64 = 7;
pub const KEY_SDP: u64 = 8;
pub const KEY_DTLS_FINGERPRINT: u64 = 9;
pub const KEY_OFFER: u64 = 10;
pub const KEY_PROFILE: u64 = 11;
pub const KEY_REASON: u64 = 12;
pub const KEY_VIDEO_CODEC: u64 = 13;
pub const KEY_AUDIO_CODEC: u64 = 14;
pub const KEY_WIDTH: u64 = 15;
pub const KEY_HEIGHT: u64 = 16;
pub const KEY_FPS: u64 = 17;
pub const KEY_AUDIO_ENABLED: u64 = 18;
pub const KEY_VIDEO_ENABLED: u64 = 19;
pub const KEY_POSITION_MS: u64 = 20;
pub const KEY_VOLUME: u64 = 21;
pub const KEY_STATS: u64 = 22;
pub const KEY_TRANSCRIPT_HASH: u64 = 23;
pub const KEY_SIGNATURE: u64 = 24;
pub const KEY_RESUME_TOKEN: u64 = 25;
pub const KEY_CORRELATION_ID: u64 = 26;
pub const KEY_ERROR_CODE: u64 = 27;
pub const KEY_RETRY_AFTER_MS: u64 = 28;
pub const KEY_REASON_TEXT: u64 = 29;

// Error codes (wire key 27).
pub const ERR_MALFORMED: u64 = 1;
pub const ERR_VERSION_UNSUPPORTED: u64 = 2;
pub const ERR_AUTHENTICATION_FAILED: u64 = 3;
pub const ERR_UNTRUSTED_PEER: u64 = 4;
pub const ERR_PAIRING_CLOSED: u64 = 5;
pub const ERR_PAIRING_EXPIRED: u64 = 6;
pub const ERR_TOKEN_REUSED: u64 = 7;
pub const ERR_CAPABILITY_MISMATCH: u64 = 8;
pub const ERR_DECLINED: u64 = 9;
pub const ERR_UNSUPPORTED: u64 = 10;
pub const ERR_BUSY: u64 = 11;
pub const ERR_RESOURCE_EXHAUSTED: u64 = 12;
pub const ERR_STATE_CONFLICT: u64 = 13;
pub const ERR_INTERNAL: u64 = 14;

/// Protocol and validation error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Length,
    Magic,
    Version,
    Flags,
    Reserved,
    Id,
    Cbor,
    Critical,
    Transition,
    UnknownKey,
    MissingField,
    WrongType,
    ValueRange,
    Utf8,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Error::Length => "length out of range",
            Error::Magic => "bad magic",
            Error::Version => "unsupported wire version",
            Error::Flags => "reserved flag bits set",
            Error::Reserved => "reserved header field nonzero",
            Error::Id => "message id must be nonzero",
            Error::Cbor => "malformed or non-deterministic CBOR",
            Error::Critical => "unknown critical message",
            Error::Transition => "illegal state transition",
            Error::UnknownKey => "unknown critical payload key",
            Error::MissingField => "required payload field missing",
            Error::WrongType => "payload field has wrong CBOR type",
            Error::ValueRange => "payload field value out of range",
            Error::Utf8 => "invalid UTF-8",
        };
        f.write_str(s)
    }
}

impl std::error::Error for Error {}

/// A decoded, deterministic-CBOR value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cbor {
    UInt(u64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Cbor>),
    Map(BTreeMap<u64, Cbor>),
    Bool(bool),
    Null,
}

impl Cbor {
    pub fn as_uint(&self) -> Option<u64> {
        match self {
            Cbor::UInt(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Cbor::Bytes(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Cbor::Text(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&[Cbor]> {
        match self {
            Cbor::Array(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_map(&self) -> Option<&BTreeMap<u64, Cbor>> {
        match self {
            Cbor::Map(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Cbor::Bool(v) => Some(*v),
            _ => None,
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Cbor::Null)
    }
}

struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    items: usize,
}

impl<'a> Scanner<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::Cbor)?;
        let out = self.bytes.get(self.pos..end).ok_or(Error::Cbor)?;
        self.pos = end;
        Ok(out)
    }

    fn spend(&mut self) -> Result<(), Error> {
        self.items = self.items.checked_sub(1).ok_or(Error::Cbor)?;
        Ok(())
    }

    fn head(&mut self) -> Result<(u8, u64), Error> {
        self.spend()?;
        let b = self.take(1)?[0];
        let a = b & 31;
        let n = match a {
            0..=23 => a as u64,
            24..=27 => {
                let len = 1usize << (a - 24);
                let mut v = 0u64;
                for byte in self.take(len)? {
                    v = (v << 8) | (*byte as u64);
                }
                let min = [0u64, 24, 256, 65536, 4294967296][a as usize - 23];
                if v < min {
                    return Err(Error::Cbor);
                }
                v
            }
            _ => return Err(Error::Cbor),
        };
        Ok((b >> 5, n))
    }

    fn value(&mut self, depth: usize) -> Result<Cbor, Error> {
        if depth > MAX_CBOR_DEPTH {
            return Err(Error::Cbor);
        }
        let (major, n) = self.head()?;
        match major {
            0 => Ok(Cbor::UInt(n)),
            2 => Ok(Cbor::Bytes(
                self.take(usize::try_from(n).map_err(|_| Error::Cbor)?)?
                    .to_vec(),
            )),
            3 => {
                let s = self.take(usize::try_from(n).map_err(|_| Error::Cbor)?)?;
                let s = std::str::from_utf8(s).map_err(|_| Error::Utf8)?;
                Ok(Cbor::Text(s.to_owned()))
            }
            4 => {
                let len = usize::try_from(n).map_err(|_| Error::Cbor)?;
                if len > self.items {
                    return Err(Error::Cbor);
                }
                let mut out = Vec::with_capacity(len.min(4096));
                for _ in 0..len {
                    out.push(self.value(depth + 1)?);
                }
                Ok(Cbor::Array(out))
            }
            5 => {
                let len = usize::try_from(n).map_err(|_| Error::Cbor)?;
                if len > self.items / 2 {
                    return Err(Error::Cbor);
                }
                let mut out = BTreeMap::new();
                let mut prev: Option<u64> = None;
                for _ in 0..len {
                    let (kmajor, key) = self.head()?;
                    if kmajor != 0 {
                        return Err(Error::Cbor);
                    }
                    if prev.is_some_and(|p| key <= p) {
                        return Err(Error::Cbor);
                    }
                    prev = Some(key);
                    let value = self.value(depth + 1)?;
                    out.insert(key, value);
                }
                Ok(Cbor::Map(out))
            }
            7 if n == 20 => Ok(Cbor::Bool(false)),
            7 if n == 21 => Ok(Cbor::Bool(true)),
            7 if n == 22 => Ok(Cbor::Null),
            _ => Err(Error::Cbor),
        }
    }
}

/// Parse a restricted deterministic CBOR value. The root MUST be a map.
pub fn parse_cbor(bytes: &[u8]) -> Result<Cbor, Error> {
    if bytes.is_empty() || bytes.len() > MAX_PAYLOAD || bytes[0] >> 5 != 5 {
        return Err(Error::Cbor);
    }
    let mut s = Scanner {
        bytes,
        pos: 0,
        items: MAX_CBOR_ITEMS,
    };
    let value = s.value(0)?;
    if s.pos != bytes.len() {
        return Err(Error::Cbor);
    }
    Ok(value)
}

/// Serialize a value using the same deterministic subset. The result is always
/// a single CBOR item and can be fed back to [`parse_cbor`].
pub fn encode_cbor(value: &Cbor) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    write_cbor(value, &mut out, 0)?;
    if out.len() > MAX_PAYLOAD {
        return Err(Error::Length);
    }
    Ok(out)
}

fn write_head(major: u8, n: u64, out: &mut Vec<u8>) {
    if n < 24 {
        out.push((major << 5) | (n as u8));
        return;
    }
    let a = if n <= 0xff {
        24
    } else if n <= 0xffff {
        25
    } else if n <= 0xffff_ffff {
        26
    } else {
        27
    };
    out.push((major << 5) | a);
    match a {
        24 => out.push(n as u8),
        25 => out.extend_from_slice(&(n as u16).to_be_bytes()),
        26 => out.extend_from_slice(&(n as u32).to_be_bytes()),
        27 => out.extend_from_slice(&n.to_be_bytes()),
        _ => unreachable!(),
    }
}

fn write_cbor(value: &Cbor, out: &mut Vec<u8>, depth: usize) -> Result<(), Error> {
    if depth > MAX_CBOR_DEPTH {
        return Err(Error::Cbor);
    }
    match value {
        Cbor::UInt(n) => write_head(0, *n, out),
        Cbor::Bytes(b) => {
            write_head(2, b.len() as u64, out);
            out.extend_from_slice(b);
        }
        Cbor::Text(s) => {
            write_head(3, s.len() as u64, out);
            out.extend_from_slice(s.as_bytes());
        }
        Cbor::Array(items) => {
            write_head(4, items.len() as u64, out);
            for item in items {
                write_cbor(item, out, depth + 1)?;
            }
        }
        Cbor::Map(map) => {
            write_head(5, map.len() as u64, out);
            for (key, val) in map {
                write_head(0, *key, out);
                write_cbor(val, out, depth + 1)?;
            }
        }
        Cbor::Bool(false) => write_head(7, 20, out),
        Cbor::Bool(true) => write_head(7, 21, out),
        Cbor::Null => write_head(7, 22, out),
    }
    Ok(())
}

/// A parsed envelope. The payload is the exact bytes after the 24-byte header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    pub kind: u16,
    pub flags: u16,
    pub id: u64,
    pub payload: &'a [u8],
}

impl<'a> Frame<'a> {
    pub fn decode(data: &'a [u8]) -> Result<Self, Error> {
        if data.len() < HEADER {
            return Err(Error::Length);
        }
        if &data[..4] != b"NCST" {
            return Err(Error::Magic);
        }
        if data[4] != WIRE_MAJOR || data[5] != WIRE_MINOR {
            return Err(Error::Version);
        }
        let kind = u16::from_be_bytes([data[6], data[7]]);
        let flags = u16::from_be_bytes([data[8], data[9]]);
        if flags & !FLAG_CRITICAL != 0 {
            return Err(Error::Flags);
        }
        if data[10..12] != [0, 0] {
            return Err(Error::Reserved);
        }
        let n = u32::from_be_bytes(data[12..16].try_into().unwrap()) as usize;
        let id = u64::from_be_bytes(data[16..24].try_into().unwrap());
        if n == 0 || n > MAX_PAYLOAD || data.len() - HEADER != n {
            return Err(Error::Length);
        }
        if id == 0 {
            return Err(Error::Id);
        }
        let payload = &data[HEADER..];
        parse_cbor(payload)?;
        if is_known(kind) {
            Message::validate(kind, payload)?;
        } else if flags & FLAG_CRITICAL != 0 {
            return Err(Error::Critical);
        }
        Ok(Self {
            kind,
            flags,
            id,
            payload,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        if self.payload.is_empty() || self.payload.len() > MAX_PAYLOAD {
            return Err(Error::Length);
        }
        if self.id == 0 {
            return Err(Error::Id);
        }
        if self.flags & !FLAG_CRITICAL != 0 {
            return Err(Error::Flags);
        }
        let mut out = Vec::with_capacity(HEADER + self.payload.len());
        out.extend_from_slice(b"NCST");
        out.push(WIRE_MAJOR);
        out.push(WIRE_MINOR);
        out.extend_from_slice(&self.kind.to_be_bytes());
        out.extend_from_slice(&self.flags.to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.id.to_be_bytes());
        out.extend_from_slice(self.payload);
        Frame::decode(&out)?;
        Ok(out)
    }

    pub fn is_critical(&self) -> bool {
        self.flags & FLAG_CRITICAL != 0
    }

    pub fn kind_name(&self) -> Option<&'static str> {
        kind_name(self.kind)
    }

    pub fn message(&self) -> Result<Message, Error> {
        Message::decode(self.kind, self.payload)
    }
}

/// Stable numeric message registry lookup.
pub fn is_known(kind: u16) -> bool {
    matches!(
        kind,
        HELLO
            | PING
            | PONG
            | OFFER
            | ANSWER
            | SESSION_REQUEST
            | SESSION_ACCEPT
            | SESSION_REJECT
            | STREAM_START
            | STREAM_STOP
            | PRIVACY_PAUSE
            | PRIVACY_RESUME
            | PLAY
            | PAUSE
            | SEEK
            | VOLUME
            | STATS
            | ERROR
            | STOP
            | RESUME_REQUEST
            | RESUME_RESPONSE
            | TRANSCRIPT_BIND
    )
}

pub fn kind_name(kind: u16) -> Option<&'static str> {
    Some(match kind {
        HELLO => "HELLO",
        PING => "PING",
        PONG => "PONG",
        OFFER => "OFFER",
        ANSWER => "ANSWER",
        SESSION_REQUEST => "SESSION_REQUEST",
        SESSION_ACCEPT => "SESSION_ACCEPT",
        SESSION_REJECT => "SESSION_REJECT",
        STREAM_START => "STREAM_START",
        STREAM_STOP => "STREAM_STOP",
        PRIVACY_PAUSE => "PRIVACY_PAUSE",
        PRIVACY_RESUME => "PRIVACY_RESUME",
        PLAY => "PLAY",
        PAUSE => "PAUSE",
        SEEK => "SEEK",
        VOLUME => "VOLUME",
        STATS => "STATS",
        ERROR => "ERROR",
        STOP => "STOP",
        RESUME_REQUEST => "RESUME_REQUEST",
        RESUME_RESPONSE => "RESUME_RESPONSE",
        TRANSCRIPT_BIND => "TRANSCRIPT_BIND",
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Sender = 1,
    Receiver = 2,
}

impl Role {
    pub fn from_wire(v: u64) -> Result<Self, Error> {
        match v {
            1 => Ok(Role::Sender),
            2 => Ok(Role::Receiver),
            _ => Err(Error::ValueRange),
        }
    }
    pub fn wire(self) -> u64 {
        self as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    SenderToReceiver,
    ReceiverToSender,
}

/// A decoded, schema-validated control message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Hello {
        version_major: u8,
        version_minor: u8,
        role: Role,
        identity: [u8; 32],
        name: String,
        nonce: [u8; 32],
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
        correlation_id: Option<u64>,
    },
    Offer {
        session_id: [u8; 32],
        offer: Cbor,
        dtls_fingerprint: String,
    },
    Answer {
        session_id: [u8; 32],
        sdp: Vec<u8>,
        dtls_fingerprint: String,
    },
    SessionRequest {
        session_id: [u8; 32],
        profile: String,
        video_codec: String,
        audio_codec: String,
        width: u64,
        height: u64,
        fps: u64,
        audio_enabled: bool,
        video_enabled: bool,
    },
    SessionAccept {
        session_id: [u8; 32],
    },
    SessionReject {
        session_id: [u8; 32],
        reason: String,
        error_code: u64,
    },
    StreamStart {
        session_id: [u8; 32],
    },
    StreamStop {
        session_id: [u8; 32],
    },
    PrivacyPause {
        session_id: [u8; 32],
    },
    PrivacyResume {
        session_id: [u8; 32],
    },
    Play {
        session_id: [u8; 32],
    },
    Pause {
        session_id: [u8; 32],
    },
    Seek {
        session_id: [u8; 32],
        position_ms: u64,
    },
    Volume {
        session_id: [u8; 32],
        volume: u64,
    },
    Stats {
        session_id: [u8; 32],
        stats: BTreeMap<u64, u64>,
    },
    Error {
        error_code: u64,
        reason: Option<String>,
        reason_text: Option<String>,
    },
    Stop {
        session_id: [u8; 32],
    },
    ResumeRequest {
        session_id: [u8; 32],
        resume_token: Vec<u8>,
    },
    ResumeResponse {
        session_id: [u8; 32],
        correlation_id: u64,
        error_code: u64,
    },
    TranscriptBind {
        session_id: [u8; 32],
        transcript_hash: [u8; 32],
        signature: [u8; 64],
    },
}

impl Message {
    pub fn kind(&self) -> u16 {
        match self {
            Message::Hello { .. } => HELLO,
            Message::Ping { .. } => PING,
            Message::Pong { .. } => PONG,
            Message::Offer { .. } => OFFER,
            Message::Answer { .. } => ANSWER,
            Message::SessionRequest { .. } => SESSION_REQUEST,
            Message::SessionAccept { .. } => SESSION_ACCEPT,
            Message::SessionReject { .. } => SESSION_REJECT,
            Message::StreamStart { .. } => STREAM_START,
            Message::StreamStop { .. } => STREAM_STOP,
            Message::PrivacyPause { .. } => PRIVACY_PAUSE,
            Message::PrivacyResume { .. } => PRIVACY_RESUME,
            Message::Play { .. } => PLAY,
            Message::Pause { .. } => PAUSE,
            Message::Seek { .. } => SEEK,
            Message::Volume { .. } => VOLUME,
            Message::Stats { .. } => STATS,
            Message::Error { .. } => ERROR,
            Message::Stop { .. } => STOP,
            Message::ResumeRequest { .. } => RESUME_REQUEST,
            Message::ResumeResponse { .. } => RESUME_RESPONSE,
            Message::TranscriptBind { .. } => TRANSCRIPT_BIND,
        }
    }

    pub fn critical(&self) -> bool {
        !matches!(
            self.kind(),
            PING | PONG | PLAY | PAUSE | SEEK | VOLUME | STATS
        )
    }

    pub fn decode(kind: u16, payload: &[u8]) -> Result<Message, Error> {
        let cbor = parse_cbor(payload)?;
        let map = match cbor {
            Cbor::Map(m) => m,
            _ => return Err(Error::Cbor),
        };
        Ok(match kind {
            HELLO => {
                reject_unknown(&map, &[0, 1, 2, 3, 4, 7])?;
                Message::Hello {
                    version_major: uint_range(&map, 0, 0, 255)? as u8,
                    version_minor: uint_range(&map, 1, 0, 255)? as u8,
                    role: Role::from_wire(required_uint(&map, 2)?)?,
                    identity: fixed_bytes(&map, 3, 32)?,
                    name: text_max(&map, 4, 128)?,
                    nonce: fixed_bytes(&map, 7, 32)?,
                }
            }
            PING => {
                reject_unknown(&map, &[0])?;
                Message::Ping {
                    nonce: required_uint(&map, 0)?,
                }
            }
            PONG => {
                reject_unknown(&map, &[0, 26])?;
                Message::Pong {
                    nonce: required_uint(&map, 0)?,
                    correlation_id: optional_uint(&map, 26)?,
                }
            }
            OFFER => {
                reject_unknown(&map, &[6, 9, 10])?;
                Message::Offer {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    offer: required_value(&map, 10)?.clone(),
                    dtls_fingerprint: text_max(&map, 9, 256)?,
                }
            }
            ANSWER => {
                reject_unknown(&map, &[6, 8, 9])?;
                Message::Answer {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    sdp: required_bytes(&map, 8)?.to_vec(),
                    dtls_fingerprint: text_max(&map, 9, 256)?,
                }
            }
            SESSION_REQUEST => {
                reject_unknown(&map, &[6, 11, 13, 14, 15, 16, 17, 18, 19])?;
                Message::SessionRequest {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    profile: text_max(&map, 11, 64)?,
                    video_codec: text_max(&map, 13, 64)?,
                    audio_codec: text_max(&map, 14, 64)?,
                    width: uint_range(&map, 15, 1, 16384)?,
                    height: uint_range(&map, 16, 1, 16384)?,
                    fps: uint_range(&map, 17, 1, 240)?,
                    audio_enabled: required_bool(&map, 18)?,
                    video_enabled: required_bool(&map, 19)?,
                }
            }
            SESSION_ACCEPT => {
                reject_unknown(&map, &[6])?;
                Message::SessionAccept {
                    session_id: fixed_bytes(&map, 6, 32)?,
                }
            }
            SESSION_REJECT => {
                reject_unknown(&map, &[6, 12, 27])?;
                Message::SessionReject {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    reason: text_max(&map, 12, 256)?,
                    error_code: required_uint(&map, 27)?,
                }
            }
            STREAM_START => Message::StreamStart {
                session_id: session_only(&map)?,
            },
            STREAM_STOP => Message::StreamStop {
                session_id: session_only(&map)?,
            },
            PRIVACY_PAUSE => Message::PrivacyPause {
                session_id: session_only(&map)?,
            },
            PRIVACY_RESUME => Message::PrivacyResume {
                session_id: session_only(&map)?,
            },
            PLAY => Message::Play {
                session_id: session_only_optional(&map)?,
            },
            PAUSE => Message::Pause {
                session_id: session_only_optional(&map)?,
            },
            SEEK => {
                reject_unknown(&map, &[6, 20])?;
                Message::Seek {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    position_ms: required_uint(&map, 20)?,
                }
            }
            VOLUME => {
                reject_unknown(&map, &[6, 21])?;
                Message::Volume {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    volume: uint_range(&map, 21, 0, 100)?,
                }
            }
            STATS => {
                reject_unknown(&map, &[6, 22])?;
                Message::Stats {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    stats: stats_map(&map)?,
                }
            }
            ERROR => {
                reject_unknown(&map, &[12, 27, 29])?;
                Message::Error {
                    error_code: required_uint(&map, 27)?,
                    reason: optional_text(&map, 12, 256)?,
                    reason_text: optional_text(&map, 29, 256)?,
                }
            }
            STOP => Message::Stop {
                session_id: session_only(&map)?,
            },
            RESUME_REQUEST => {
                reject_unknown(&map, &[6, 25])?;
                Message::ResumeRequest {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    resume_token: required_bytes(&map, 25)?.to_vec(),
                }
            }
            RESUME_RESPONSE => {
                reject_unknown(&map, &[6, 26, 27])?;
                Message::ResumeResponse {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    correlation_id: required_uint(&map, 26)?,
                    error_code: required_uint(&map, 27)?,
                }
            }
            TRANSCRIPT_BIND => {
                reject_unknown(&map, &[6, 23, 24])?;
                Message::TranscriptBind {
                    session_id: fixed_bytes(&map, 6, 32)?,
                    transcript_hash: fixed_bytes(&map, 23, 32)?,
                    signature: fixed_bytes_64(&map, 24)?,
                }
            }
            _ => return Err(Error::Critical),
        })
    }

    fn validate(kind: u16, payload: &[u8]) -> Result<(), Error> {
        Message::decode(kind, payload).map(|_| ())
    }

    pub fn to_frame(&self, id: u64) -> Result<Vec<u8>, Error> {
        let (kind, flags) = (self.kind(), if self.critical() { FLAG_CRITICAL } else { 0 });
        let cbor = self.to_cbor()?;
        let payload = encode_cbor(&cbor)?;
        let frame = Frame {
            kind,
            flags,
            id,
            payload: &payload,
        };
        frame.encode()
    }

    fn to_cbor(&self) -> Result<Cbor, Error> {
        let mut map = BTreeMap::new();
        match self {
            Message::Hello {
                version_major,
                version_minor,
                role,
                identity,
                name,
                nonce,
            } => {
                map.insert(0, Cbor::UInt(*version_major as u64));
                map.insert(1, Cbor::UInt(*version_minor as u64));
                map.insert(2, Cbor::UInt(role.wire()));
                map.insert(3, Cbor::Bytes(identity.to_vec()));
                map.insert(4, Cbor::Text(name.clone()));
                map.insert(7, Cbor::Bytes(nonce.to_vec()));
            }
            Message::Ping { nonce } => {
                map.insert(0, Cbor::UInt(*nonce));
            }
            Message::Pong {
                nonce,
                correlation_id,
            } => {
                map.insert(0, Cbor::UInt(*nonce));
                if let Some(c) = correlation_id {
                    map.insert(26, Cbor::UInt(*c));
                }
            }
            Message::Offer {
                session_id,
                offer,
                dtls_fingerprint,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(10, offer.clone());
                map.insert(9, Cbor::Text(dtls_fingerprint.clone()));
            }
            Message::Answer {
                session_id,
                sdp,
                dtls_fingerprint,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(8, Cbor::Bytes(sdp.clone()));
                map.insert(9, Cbor::Text(dtls_fingerprint.clone()));
            }
            Message::SessionRequest {
                session_id,
                profile,
                video_codec,
                audio_codec,
                width,
                height,
                fps,
                audio_enabled,
                video_enabled,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(11, Cbor::Text(profile.clone()));
                map.insert(13, Cbor::Text(video_codec.clone()));
                map.insert(14, Cbor::Text(audio_codec.clone()));
                map.insert(15, Cbor::UInt(*width));
                map.insert(16, Cbor::UInt(*height));
                map.insert(17, Cbor::UInt(*fps));
                map.insert(18, Cbor::Bool(*audio_enabled));
                map.insert(19, Cbor::Bool(*video_enabled));
            }
            Message::SessionAccept { session_id }
            | Message::StreamStart { session_id }
            | Message::StreamStop { session_id }
            | Message::PrivacyPause { session_id }
            | Message::PrivacyResume { session_id }
            | Message::Play { session_id }
            | Message::Pause { session_id }
            | Message::Stop { session_id } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
            }
            Message::SessionReject {
                session_id,
                reason,
                error_code,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(12, Cbor::Text(reason.clone()));
                map.insert(27, Cbor::UInt(*error_code));
            }
            Message::Seek {
                session_id,
                position_ms,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(20, Cbor::UInt(*position_ms));
            }
            Message::Volume { session_id, volume } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(21, Cbor::UInt(*volume));
            }
            Message::Stats { session_id, stats } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                let mut m = BTreeMap::new();
                for (k, v) in stats {
                    m.insert(*k, Cbor::UInt(*v));
                }
                map.insert(22, Cbor::Map(m));
            }
            Message::Error {
                error_code,
                reason,
                reason_text,
            } => {
                map.insert(27, Cbor::UInt(*error_code));
                if let Some(r) = reason {
                    map.insert(12, Cbor::Text(r.clone()));
                }
                if let Some(r) = reason_text {
                    map.insert(29, Cbor::Text(r.clone()));
                }
            }
            Message::ResumeRequest {
                session_id,
                resume_token,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(25, Cbor::Bytes(resume_token.clone()));
            }
            Message::ResumeResponse {
                session_id,
                correlation_id,
                error_code,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(26, Cbor::UInt(*correlation_id));
                map.insert(27, Cbor::UInt(*error_code));
            }
            Message::TranscriptBind {
                session_id,
                transcript_hash,
                signature,
            } => {
                map.insert(6, Cbor::Bytes(session_id.to_vec()));
                map.insert(23, Cbor::Bytes(transcript_hash.to_vec()));
                map.insert(24, Cbor::Bytes(signature.to_vec()));
            }
        }
        Ok(Cbor::Map(map))
    }
}

fn reject_unknown(map: &BTreeMap<u64, Cbor>, allowed: &[u64]) -> Result<(), Error> {
    for key in map.keys() {
        if !allowed.contains(key) {
            return Err(Error::UnknownKey);
        }
    }
    Ok(())
}

fn required_value(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<&Cbor, Error> {
    map.get(&key).ok_or(Error::MissingField)
}

fn required_uint(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<u64, Error> {
    match required_value(map, key)? {
        Cbor::UInt(v) => Ok(*v),
        _ => Err(Error::WrongType),
    }
}

fn optional_uint(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<Option<u64>, Error> {
    match map.get(&key) {
        None => Ok(None),
        Some(Cbor::UInt(v)) => Ok(Some(*v)),
        Some(_) => Err(Error::WrongType),
    }
}

fn uint_range(map: &BTreeMap<u64, Cbor>, key: u64, min: u64, max: u64) -> Result<u64, Error> {
    let v = required_uint(map, key)?;
    if v < min || v > max {
        return Err(Error::ValueRange);
    }
    Ok(v)
}

fn required_bool(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<bool, Error> {
    match required_value(map, key)? {
        Cbor::Bool(v) => Ok(*v),
        _ => Err(Error::WrongType),
    }
}

fn required_bytes(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<&[u8], Error> {
    match required_value(map, key)? {
        Cbor::Bytes(v) => Ok(v),
        _ => Err(Error::WrongType),
    }
}

fn fixed_bytes(map: &BTreeMap<u64, Cbor>, key: u64, len: usize) -> Result<[u8; 32], Error> {
    let bytes = required_bytes(map, key)?;
    let mut out = [0u8; 32];
    if bytes.len() != len {
        return Err(Error::ValueRange);
    }
    out.copy_from_slice(bytes);
    Ok(out)
}

fn fixed_bytes_64(map: &BTreeMap<u64, Cbor>, key: u64) -> Result<[u8; 64], Error> {
    let bytes = required_bytes(map, key)?;
    let mut out = [0u8; 64];
    if bytes.len() != 64 {
        return Err(Error::ValueRange);
    }
    out.copy_from_slice(bytes);
    Ok(out)
}

fn text_max(map: &BTreeMap<u64, Cbor>, key: u64, max: usize) -> Result<String, Error> {
    match required_value(map, key)? {
        Cbor::Text(s) if s.len() <= max => Ok(s.clone()),
        Cbor::Text(_) => Err(Error::ValueRange),
        _ => Err(Error::WrongType),
    }
}

fn optional_text(map: &BTreeMap<u64, Cbor>, key: u64, max: usize) -> Result<Option<String>, Error> {
    match map.get(&key) {
        None => Ok(None),
        Some(Cbor::Text(s)) if s.len() <= max => Ok(Some(s.clone())),
        Some(Cbor::Text(_)) => Err(Error::ValueRange),
        Some(_) => Err(Error::WrongType),
    }
}

fn session_only(map: &BTreeMap<u64, Cbor>) -> Result<[u8; 32], Error> {
    reject_unknown(map, &[6])?;
    fixed_bytes(map, 6, 32)
}

fn session_only_optional(map: &BTreeMap<u64, Cbor>) -> Result<[u8; 32], Error> {
    reject_unknown(map, &[6])?;
    fixed_bytes(map, 6, 32)
}

fn stats_map(map: &BTreeMap<u64, Cbor>) -> Result<BTreeMap<u64, u64>, Error> {
    match required_value(map, 22)? {
        Cbor::Map(m) => {
            let mut out = BTreeMap::new();
            for (k, v) in m {
                match v {
                    Cbor::UInt(n) => {
                        out.insert(*k, *n);
                    }
                    _ => return Err(Error::WrongType),
                }
            }
            Ok(out)
        }
        _ => Err(Error::WrongType),
    }
}

/// Per-direction message ID tracker with strict monotonicity and replay rejection.
///
/// Message IDs are scoped by direction and generation. Each direction starts at 1
/// and MUST increase by at least one for every subsequent message.
#[derive(Debug, Clone, Default)]
pub struct IdTracker {
    last: BTreeMap<u8, u64>,
}

impl IdTracker {
    pub fn new() -> Self {
        Self {
            last: BTreeMap::new(),
        }
    }

    pub fn check(&mut self, direction: Direction, id: u64) -> Result<(), Error> {
        if id == 0 {
            return Err(Error::Id);
        }
        let key = match direction {
            Direction::SenderToReceiver => 0u8,
            Direction::ReceiverToSender => 1u8,
        };
        let last = self.last.entry(key).or_insert(0);
        if id <= *last {
            return Err(Error::Id);
        }
        *last = id;
        Ok(())
    }

    pub fn last(&self, direction: Direction) -> u64 {
        let key = match direction {
            Direction::SenderToReceiver => 0u8,
            Direction::ReceiverToSender => 1u8,
        };
        self.last.get(&key).copied().unwrap_or(0)
    }

    pub fn reset(&mut self) {
        self.last.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Discovering,
    Pairing,
    Authenticating,
    Negotiating,
    Connecting,
    Streaming,
    Paused,
    Reconnecting,
    Stopping,
    Closed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Discover,
    BeginPairing,
    BeginTrusted,
    PairVerified,
    AuthVerified,
    Consented,
    TransportReady,
    PrivacyPause,
    LocalResume,
    LinkLost,
    ReauthAndConsent,
    Stop,
    Closed,
    Fail,
}

#[derive(Debug)]
pub struct Session {
    state: State,
}

impl Default for Session {
    fn default() -> Self {
        Self { state: State::Idle }
    }
}

impl Session {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn media_allowed(&self) -> bool {
        self.state == State::Streaming
    }

    pub fn apply(&mut self, event: Event) -> Result<State, Error> {
        use Event as E;
        use State as S;
        self.state = match (self.state, event) {
            (S::Idle, E::Discover) => S::Discovering,
            (S::Discovering, E::BeginPairing) => S::Pairing,
            (S::Discovering, E::BeginTrusted) => S::Authenticating,
            (S::Pairing, E::PairVerified) => S::Authenticating,
            (S::Authenticating, E::AuthVerified) => S::Negotiating,
            (S::Negotiating, E::Consented) => S::Connecting,
            (S::Connecting, E::TransportReady) => S::Streaming,
            (S::Streaming, E::PrivacyPause) => S::Paused,
            (S::Paused, E::LocalResume) => S::Streaming,
            (S::Streaming | S::Paused | S::Connecting, E::LinkLost) => S::Reconnecting,
            (S::Reconnecting, E::ReauthAndConsent) => S::Connecting,
            (S::Stopping | S::Error, E::Closed) => S::Closed,
            (S::Closed | S::Error | S::Stopping, _) => return Err(Error::Transition),
            (_, E::Stop) => S::Stopping,
            (_, E::Fail) => S::Error,
            _ => return Err(Error::Transition),
        };
        Ok(self.state)
    }
}

/// An owned, validated Ncast frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuf {
    bytes: Vec<u8>,
}

impl FrameBuf {
    pub fn from_frame(frame: &Frame<'_>) -> Result<Self, Error> {
        Ok(Self {
            bytes: frame.encode()?,
        })
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, Error> {
        Frame::decode(&bytes)?;
        Ok(Self { bytes })
    }

    pub fn decode(&self) -> Result<Frame<'_>, Error> {
        Frame::decode(&self.bytes)
    }

    pub fn message(&self) -> Result<Message, Error> {
        self.decode()?.message()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn kind(&self) -> u16 {
        u16::from_be_bytes([self.bytes[6], self.bytes[7]])
    }

    pub fn id(&self) -> u64 {
        u64::from_be_bytes(self.bytes[16..24].try_into().unwrap())
    }

    pub fn flags(&self) -> u16 {
        u16::from_be_bytes([self.bytes[8], self.bytes[9]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLDEN: &[u8] =
        b"NCST\x01\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x01\xa1\x00\x01";

    fn frame(kind: u16, flags: u16, id: u64, payload: &[u8]) -> Frame<'_> {
        Frame {
            kind,
            flags,
            id,
            payload,
        }
    }

    fn roundtrip(msg: Message, id: u64) {
        let bytes = msg.to_frame(id).unwrap();
        let parsed = Frame::decode(&bytes).unwrap().message().unwrap();
        assert_eq!(parsed, msg);
    }

    #[test]
    fn golden_ping() {
        let f = Frame::decode(GOLDEN).unwrap();
        assert_eq!(f.id, 1);
        assert_eq!(f.kind, PING);
        assert_eq!(f.encode().unwrap(), GOLDEN);
        assert_eq!(f.message().unwrap(), Message::Ping { nonce: 1 });
    }

    #[test]
    fn every_truncation_is_rejected() {
        for n in 0..GOLDEN.len() {
            assert!(Frame::decode(&GOLDEN[..n]).is_err());
        }
    }

    #[test]
    fn cbor_rejections() {
        for b in [
            &[0xa1, 0, 0x18, 1][..],      // non-minimal uint
            &[0xa2, 0, 1, 0, 2],          // duplicate key
            &[0xa1, 0, 0x61, 0xff],       // invalid utf8
            &[0xbf, 0xff],                // indefinite
            &[0xa0, 0],                   // trailing
            &[0xa1, 0, 0xc0, 0],          // tag
            &[0xa1, 0, 0xf9, 0x00, 0x00], // float
            &[0xa1, 0, 0x20],             // negative
        ] {
            assert!(parse_cbor(b).is_err(), "should reject {:02x?}", b);
        }
    }

    #[test]
    fn unknown_optional_allowed_and_unknown_critical_rejected() {
        let ok = frame(500, 0, 1, &[0xa0]).encode().unwrap();
        assert!(Frame::decode(&ok).is_ok());
        let bad = frame(500, FLAG_CRITICAL, 1, &[0xa1, 0, 1]).encode();
        assert_eq!(bad, Err(Error::Critical));
    }

    #[test]
    fn full_message_roundtrips() {
        roundtrip(
            Message::Hello {
                version_major: 1,
                version_minor: 0,
                role: Role::Sender,
                identity: [7u8; 32],
                name: "sender".into(),
                nonce: [9u8; 32],
            },
            1,
        );
        roundtrip(
            Message::Pong {
                nonce: 2,
                correlation_id: Some(3),
            },
            2,
        );
        roundtrip(
            Message::Offer {
                session_id: [1u8; 32],
                offer: Cbor::Map(BTreeMap::from([(1u64, Cbor::Text("h264".into()))])),
                dtls_fingerprint: "sha-256 AA:BB".into(),
            },
            3,
        );
        roundtrip(
            Message::Answer {
                session_id: [2u8; 32],
                sdp: b"v=0\r\n".to_vec(),
                dtls_fingerprint: "sha-256 CC:DD".into(),
            },
            4,
        );
        roundtrip(
            Message::SessionRequest {
                session_id: [3u8; 32],
                profile: "ncast.control.v1".into(),
                video_codec: "h264".into(),
                audio_codec: "opus".into(),
                width: 1280,
                height: 720,
                fps: 30,
                audio_enabled: true,
                video_enabled: true,
            },
            5,
        );
        roundtrip(
            Message::SessionAccept {
                session_id: [4u8; 32],
            },
            6,
        );
        roundtrip(
            Message::SessionReject {
                session_id: [5u8; 32],
                reason: "declined".into(),
                error_code: ERR_DECLINED,
            },
            7,
        );
        roundtrip(
            Message::Seek {
                session_id: [6u8; 32],
                position_ms: 1234,
            },
            8,
        );
        roundtrip(
            Message::Volume {
                session_id: [7u8; 32],
                volume: 80,
            },
            9,
        );
        roundtrip(
            Message::Stats {
                session_id: [8u8; 32],
                stats: BTreeMap::from([(0, 3000), (1, 30)]),
            },
            10,
        );
        roundtrip(
            Message::ResumeRequest {
                session_id: [9u8; 32],
                resume_token: vec![1, 2, 3],
            },
            11,
        );
        roundtrip(
            Message::TranscriptBind {
                session_id: [10u8; 32],
                transcript_hash: [11u8; 32],
                signature: [12u8; 64],
            },
            12,
        );
    }

    #[test]
    fn schema_negative_cases() {
        // Direct schema checks avoid fragile byte surgery.
        assert_eq!(
            Message::decode(HELLO, b"\xa5\x00\x01\x01\x00\x03\x58\x20").err(),
            Some(Error::Cbor)
        );

        fn hello_map() -> BTreeMap<u64, Cbor> {
            BTreeMap::from([
                (0, Cbor::UInt(1)),
                (1, Cbor::UInt(0)),
                (2, Cbor::UInt(1)),
                (3, Cbor::Bytes(vec![0u8; 32])),
                (4, Cbor::Text("x".into())),
                (7, Cbor::Bytes(vec![0u8; 32])),
            ])
        }

        // HELLO with role value 9 is out of range.
        let mut role_bad = hello_map();
        role_bad.insert(2, Cbor::UInt(9));
        assert_eq!(
            Message::decode(HELLO, &encode_cbor(&Cbor::Map(role_bad)).unwrap()).err(),
            Some(Error::ValueRange)
        );

        // Unknown critical key in HELLO.
        let mut unknown = hello_map();
        unknown.insert(99, Cbor::UInt(1));
        assert_eq!(
            Message::decode(HELLO, &encode_cbor(&Cbor::Map(unknown)).unwrap()).err(),
            Some(Error::UnknownKey)
        );

        // Wrong type for a required field.
        let mut wrong = hello_map();
        wrong.insert(3, Cbor::Text("not bytes".into()));
        assert_eq!(
            Message::decode(HELLO, &encode_cbor(&Cbor::Map(wrong)).unwrap()).err(),
            Some(Error::WrongType)
        );
    }

    #[test]
    fn id_tracker_is_strict_and_scoped() {
        let mut t = IdTracker::new();
        assert!(t.check(Direction::SenderToReceiver, 1).is_ok());
        assert!(t.check(Direction::ReceiverToSender, 1).is_ok());
        assert_eq!(t.check(Direction::SenderToReceiver, 1), Err(Error::Id));
        assert_eq!(t.check(Direction::SenderToReceiver, 0), Err(Error::Id));
        assert!(t.check(Direction::ReceiverToSender, 2).is_ok());
        t.reset();
        assert!(t.check(Direction::SenderToReceiver, 1).is_ok());
    }

    #[test]
    fn consent_state_machine() {
        let mut s = Session::default();
        assert_eq!(s.apply(Event::TransportReady), Err(Error::Transition));
        for e in [
            Event::Discover,
            Event::BeginTrusted,
            Event::AuthVerified,
            Event::Consented,
            Event::TransportReady,
        ] {
            s.apply(e).unwrap();
        }
        assert!(s.media_allowed());
        s.apply(Event::PrivacyPause).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::LinkLost).unwrap();
        assert_eq!(s.apply(Event::TransportReady), Err(Error::Transition));
        s.apply(Event::ReauthAndConsent).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::TransportReady).unwrap();
        s.apply(Event::Stop).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::Closed).unwrap();
        assert_eq!(s.apply(Event::Discover), Err(Error::Transition));
    }

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn arbitrary_known_hello_roundtrips(
            major in 0u8..=255, minor in 0u8..=255,
            id in 1u64..=u64::MAX,
            name in "[ -~]{0,128}",
        ) {
            let msg = Message::Hello {
                version_major: major,
                version_minor: minor,
                role: Role::Receiver,
                identity: [1u8; 32],
                name,
                nonce: [2u8; 32],
            };
            let bytes = msg.to_frame(id).unwrap();
            let parsed = Frame::decode(&bytes).unwrap().message().unwrap();
            prop_assert_eq!(parsed, msg);
        }

        #[test]
        fn no_panic_on_garbage(data in prop::collection::vec(any::<u8>(), 0..=HEADER + 64)) {
            let _ = Frame::decode(&data);
        }
    }
}
