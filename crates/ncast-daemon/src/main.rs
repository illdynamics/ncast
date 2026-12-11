//! `ncastd` — local authority for Ncast identity, pairing and trust records.
//!
//! Exposes a stable, versioned, newline-delimited JSON protocol on a local
//! Unix socket. Secrets never appear in process arguments or logs.
#![forbid(unsafe_code)]

use ncast_security::{
    public_key_fingerprint, Identity, PairingSecret, PairingToken, SecurityError, TrustStore,
    TrustedPeer,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const PROTOCOL_VERSION: u32 = 1;
const MAX_LINE: usize = 65536;

#[derive(Debug, thiserror::Error)]
enum DaemonError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Security(#[from] SecurityError),
    #[error("{0}")]
    Message(String),
}

fn default_home() -> PathBuf {
    if let Some(home) = std::env::var_os("NCAST_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(home);
    }
    if let Ok(home) = std::env::var("HOME") {
        if cfg!(target_os = "macos") {
            PathBuf::from(home).join("Library/Application Support/Ncast")
        } else {
            PathBuf::from(home).join(".ncast")
        }
    } else {
        PathBuf::from("ncast-data")
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let home = args.get(1).map(PathBuf::from).unwrap_or_else(default_home);
    if let Err(err) = run(home) {
        eprintln!("ncastd: {err}");
        std::process::exit(1);
    }
}

fn run(home: PathBuf) -> Result<(), DaemonError> {
    fs::create_dir_all(&home)?;
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;

    let identity = Identity::load_or_create(&home.join("identity.key"))?;
    let store = TrustStore::open(home.join("peers.json"))?;

    let socket_path = home.join("ncastd.sock");
    if socket_path.exists() {
        fs::remove_file(&socket_path)?;
    }
    let listener = UnixListener::bind(&socket_path)?;
    fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600))?;

    let mut state = State {
        identity,
        store,
        pairing: None,
    };

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(err) = handle_connection(stream, &mut state) {
                    eprintln!("ncastd: connection error: {err}");
                }
            }
            Err(err) => eprintln!("ncastd: accept error: {err}"),
        }
    }
    Ok(())
}

struct State {
    identity: Identity,
    store: TrustStore,
    pairing: Option<PairingSecret>,
}

#[derive(Serialize, Deserialize)]
struct Request {
    v: u32,
    id: u64,
    method: String,
    params: BTreeMap<String, serde_json::Value>,
}

#[derive(Serialize)]
struct Response {
    v: u32,
    id: u64,
    ok: bool,
    result: Option<serde_json::Value>,
    error: Option<String>,
}

fn handle_connection(mut stream: UnixStream, state: &mut State) -> Result<(), DaemonError> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    loop {
        line.clear();
        // Bound allocation before reading untrusted IPC input.
        let n = reader
            .by_ref()
            .take((MAX_LINE + 1) as u64)
            .read_line(&mut line)?;
        if n == 0 {
            break;
        }
        if line.len() > MAX_LINE || !line.ends_with('\n') {
            write_response(&mut stream, err_resp(0, "line too long or unterminated"))?;
            break;
        }
        let req: Request = match serde_json::from_str(line.trim()) {
            Ok(req) => req,
            Err(err) => {
                write_response(&mut stream, err_resp(0, &err.to_string()))?;
                continue;
            }
        };
        if req.v != PROTOCOL_VERSION {
            write_response(
                &mut stream,
                err_resp(req.id, "unsupported protocol version"),
            )?;
            continue;
        }
        let resp = dispatch(req.id, &req.method, req.params, state);
        write_response(&mut stream, resp)?;
    }
    Ok(())
}

fn write_response(stream: &mut UnixStream, resp: Response) -> Result<(), DaemonError> {
    serde_json::to_writer(&mut *stream, &resp).map_err(|e| DaemonError::Message(e.to_string()))?;
    stream.write_all(b"\n")?;
    Ok(())
}

fn dispatch(
    id: u64,
    method: &str,
    params: BTreeMap<String, serde_json::Value>,
    state: &mut State,
) -> Response {
    match method {
        "ping" => ok(id, serde_json::json!({"pong": true})),
        "status" => ok(
            id,
            serde_json::json!({
                "protocol": PROTOCOL_VERSION,
                "identity_fingerprint": hex::encode(state.identity.fingerprint()),
                "identity_public": hex::encode(state.identity.public_key()),
            }),
        ),
        "identity_public" => ok(
            id,
            serde_json::json!(hex::encode(state.identity.public_key())),
        ),
        "pair_begin" => pair_begin(id, params, state),
        "pair_verify" => pair_verify(id, params, state),
        "peer_list" => ok(
            id,
            serde_json::json!(state.store.keys().cloned().collect::<Vec<_>>()),
        ),
        "peer_revoke" => {
            let key = params.get("key").and_then(|v| v.as_str()).unwrap_or("");
            match state.store.revoke(key) {
                Ok(found) => ok(id, serde_json::json!({"revoked": found})),
                Err(e) => err_resp(id, &e.to_string()),
            }
        }
        _ => err_resp(id, &format!("unknown method: {method}")),
    }
}

fn pair_begin(id: u64, params: BTreeMap<String, serde_json::Value>, state: &mut State) -> Response {
    let secret = PairingSecret::generate();
    let fingerprint = state.identity.fingerprint();
    let host = params
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("127.0.0.1")
        .to_owned();
    let port = match params.get("port") {
        None => 47878,
        Some(value) => match value.as_u64().and_then(|p| u16::try_from(p).ok()) {
            Some(p) if p != 0 => p,
            _ => return err_resp(id, "invalid port"),
        },
    };
    let token = PairingToken::new(fingerprint, *secret.secret_bytes(), host, port);
    state.pairing = Some(secret);
    ok(id, serde_json::json!({"token": token.encode()}))
}

fn pair_verify(
    id: u64,
    params: BTreeMap<String, serde_json::Value>,
    state: &mut State,
) -> Response {
    let secret = match state.pairing.as_mut() {
        Some(s) => s,
        None => return err_resp(id, "pairing not started"),
    };
    let args = match parse_hex_args(&params) {
        Ok(a) => a,
        Err(e) => return err_resp(id, &e),
    };
    if args.identity_receiver != state.identity.public_key() {
        return err_resp(id, "receiver identity mismatch");
    }
    match secret.verify_proof(
        &args.nonce_receiver,
        &args.identity_receiver,
        &args.identity_sender,
        &args.proof,
    ) {
        Ok(()) => {
            // The canonical trust-store key is the full SHA-256 fingerprint,
            // matching TrustStore::trust_identity used by the live session
            // service. Truncating to 8 bytes made daemon-created trust records
            // diverging from network-created ones and could collide.
            let key = hex::encode(public_key_fingerprint(&args.identity_sender));
            let peer = TrustedPeer {
                name: params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("paired-sender")
                    .to_owned(),
                identity_pub: hex::encode(args.identity_sender),
                fingerprint: hex::encode(public_key_fingerprint(&args.identity_sender)),
                added_at_unix: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
                revoked: false,
            };
            match state.store.upsert(&key, peer) {
                Ok(()) => {
                    state.pairing = None;
                    ok(id, serde_json::json!({"paired": true, "peer": key}))
                }
                Err(e) => err_resp(id, &e.to_string()),
            }
        }
        Err(e) => err_resp(id, &e.to_string()),
    }
}

fn ok(id: u64, result: serde_json::Value) -> Response {
    Response {
        v: PROTOCOL_VERSION,
        id,
        ok: true,
        result: Some(result),
        error: None,
    }
}

fn err_resp(id: u64, message: &str) -> Response {
    Response {
        v: PROTOCOL_VERSION,
        id,
        ok: false,
        result: None,
        error: Some(message.to_string()),
    }
}

struct HexArgs {
    nonce_receiver: [u8; 32],
    identity_receiver: [u8; 32],
    identity_sender: [u8; 32],
    proof: Vec<u8>,
}

fn parse_hex_args(params: &BTreeMap<String, serde_json::Value>) -> Result<HexArgs, String> {
    fn bytes(params: &BTreeMap<String, serde_json::Value>, key: &str) -> Result<Vec<u8>, String> {
        let s = params
            .get(key)
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("missing {key}"))?;
        hex::decode(s).map_err(|e| e.to_string())
    }
    let nonce_receiver = bytes(params, "nonce_receiver")?;
    let identity_receiver = bytes(params, "identity_receiver")?;
    let identity_sender = bytes(params, "identity_sender")?;
    let proof = bytes(params, "proof")?;
    let mut out = HexArgs {
        nonce_receiver: [0; 32],
        identity_receiver: [0; 32],
        identity_sender: [0; 32],
        proof,
    };
    if nonce_receiver.len() != 32 || identity_receiver.len() != 32 || identity_sender.len() != 32 {
        return Err("identity/nonce fields must be 32 bytes".into());
    }
    out.nonce_receiver.copy_from_slice(&nonce_receiver);
    out.identity_receiver.copy_from_slice(&identity_receiver);
    out.identity_sender.copy_from_slice(&identity_sender);
    Ok(out)
}
