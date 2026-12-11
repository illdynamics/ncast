//! `ncastctl` — command-line client for `ncastd`.
#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "ncastctl", version, about = "Control the Ncast daemon")]
struct Cli {
    /// Ncast home directory (must match the daemon).
    #[arg(long)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check daemon liveness.
    Ping,
    /// Show daemon/identity status.
    Status,
    /// Print this device's public identity key.
    IdentityPublic,
    /// Start pairing and print a single-use out-of-band token.
    PairBegin {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 47878)]
        port: u16,
    },
    /// Verify a sender pairing proof.
    PairVerify {
        #[arg(long)]
        nonce_receiver: String,
        #[arg(long)]
        identity_receiver: String,
        #[arg(long)]
        identity_sender: String,
        #[arg(long)]
        proof: String,
        #[arg(long, default_value = "paired-sender")]
        name: String,
    },
    /// List trusted peer keys.
    PeerList,
    /// Revoke a trusted peer.
    PeerRevoke {
        #[arg(long)]
        key: String,
    },
}

fn main() {
    let cli = Cli::parse();
    let home = cli
        .home
        .or_else(|| {
            std::env::var_os("NCAST_HOME")
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| {
            if let Ok(home) = std::env::var("HOME") {
                if cfg!(target_os = "macos") {
                    PathBuf::from(home).join("Library/Application Support/Ncast")
                } else {
                    PathBuf::from(home).join(".ncast")
                }
            } else {
                PathBuf::from("ncast-data")
            }
        });
    let socket = home.join("ncastd.sock");
    if let Err(err) = run(socket, cli.command) {
        eprintln!("ncastctl: {err}");
        std::process::exit(1);
    }
}

fn run(socket: PathBuf, command: Command) -> Result<(), String> {
    let (method, params) = match command {
        Command::Ping => ("ping", BTreeMap::new()),
        Command::Status => ("status", BTreeMap::new()),
        Command::IdentityPublic => ("identity_public", BTreeMap::new()),
        Command::PairBegin { host, port } => {
            let mut p = BTreeMap::new();
            p.insert("host".into(), serde_json::json!(host));
            p.insert("port".into(), serde_json::json!(port));
            ("pair_begin", p)
        }
        Command::PairVerify {
            nonce_receiver,
            identity_receiver,
            identity_sender,
            proof,
            name,
        } => {
            let mut p = BTreeMap::new();
            p.insert("nonce_receiver".into(), serde_json::json!(nonce_receiver));
            p.insert(
                "identity_receiver".into(),
                serde_json::json!(identity_receiver),
            );
            p.insert("identity_sender".into(), serde_json::json!(identity_sender));
            p.insert("proof".into(), serde_json::json!(proof));
            p.insert("name".into(), serde_json::json!(name));
            ("pair_verify", p)
        }
        Command::PeerList => ("peer_list", BTreeMap::new()),
        Command::PeerRevoke { key } => {
            let mut p = BTreeMap::new();
            p.insert("key".into(), serde_json::json!(key));
            ("peer_revoke", p)
        }
    };

    let mut stream =
        UnixStream::connect(&socket).map_err(|e| format!("connect {}: {e}", socket.display()))?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(std::time::Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;

    let req = Request {
        v: 1,
        id: 1,
        method: method.into(),
        params,
    };
    serde_json::to_writer(&mut stream, &req).map_err(|e| e.to_string())?;
    stream.write_all(b"\n").map_err(|e| e.to_string())?;

    let mut line = String::new();
    BufReader::new(stream.try_clone().map_err(|e| e.to_string())?)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let resp: Response = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
    if !resp.ok {
        return Err(resp
            .error
            .unwrap_or_else(|| "daemon returned failure".into()));
    }
    if let Some(result) = resp.result {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
        );
    }
    Ok(())
}

#[derive(Serialize)]
struct Request {
    v: u32,
    id: u64,
    method: String,
    params: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Response {
    ok: bool,
    result: Option<serde_json::Value>,
    error: Option<String>,
}
