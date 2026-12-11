//! Length-prefixed JSON signaling frames for authenticated Ncast sessions.
//!
//! Signaling carries SDP, trickled ICE candidates and transcript bindings —
//! never media and never the pairing secret. Media itself is DTLS-SRTP.

use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

/// Hard upper bound for one signaling frame (1 MiB).
pub const MAX_FRAME: usize = 1_048_576;
/// Wire protocol major version.
pub const WIRE_VERSION: u32 = 1;
/// Canonical profile label.
pub const PROFILE: &str = "ncast.webrtc.v1";
/// Signer role byte for the sender (offerer).
pub const ROLE_SENDER: u8 = 0;
/// Signer role byte for the receiver (answerer).
pub const ROLE_RECEIVER: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WireMsg {
    ClientHello {
        v: u32,
        identity: String,
        nonce: String,
        profile: String,
        capability: String,
        name: String,
    },
    ServerHello {
        v: u32,
        identity: String,
        nonce: String,
        session_id: String,
        trusted: bool,
        pairing_required: bool,
    },
    PairProof {
        proof: String,
    },
    ClientAuth {
        signature: String,
    },
    ServerAuth {
        signature: String,
    },
    Accept,
    Reject {
        code: u64,
        reason: String,
    },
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
    Bind {
        signature: String,
        dtls_fingerprint: String,
    },
    Stop {
        reason: String,
    },
    Error {
        code: u64,
        message: String,
    },
}

pub fn write_msg<W: Write>(writer: &mut W, msg: &WireMsg) -> io::Result<()> {
    let body = serde_json::to_vec(msg)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    if body.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "signaling frame too large",
        ));
    }
    writer.write_all(&(body.len() as u32).to_be_bytes())?;
    writer.write_all(&body)?;
    writer.flush()
}

pub fn read_msg<R: Read>(reader: &mut R) -> io::Result<WireMsg> {
    let mut len = [0u8; 4];
    reader.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid signaling frame length",
        ));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}
