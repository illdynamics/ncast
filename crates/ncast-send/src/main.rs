//! `ncast-send` — authenticated native Ncast sender.
//!
//! Performs a real Ed25519 pairing/authentication handshake, then a real
//! VP8/H.264 + Opus DTLS-SRTP media session with an independent receiver.
#![forbid(unsafe_code)]

use clap::{Parser, ValueEnum};
use ncast_discovery::Endpoint;
use ncast_media::{AudioSourceKind, DisplayMode, MediaConfig, VideoCodec, VideoSourceKind};
use ncast_security::{decode_fingerprint, Identity, PairingToken};
use ncast_session::{SenderParams, Session};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "ncast-send",
    version,
    about = "Authenticated native Ncast sender"
)]
struct Cli {
    /// Receiver address (`IPv4:port`, `[IPv6]:port`, or `hostname:port`).
    #[arg(long)]
    connect: Option<String>,
    /// Out-of-band `ncast://pair?...` token (recommended for first use).
    #[arg(long)]
    token: Option<String>,
    /// Read one out-of-band pairing token from standard input until EOF.
    #[arg(long, conflicts_with = "token")]
    token_stdin: bool,
    /// Expected receiver fingerprint (hex) for a previously trusted receiver.
    #[arg(long)]
    expect: Option<String>,
    #[arg(long, value_enum, default_value_t = CodecArg::Vp8)]
    codec: CodecArg,
    #[arg(long, value_enum, default_value_t = SourceArg::Test)]
    source: SourceArg,
    #[arg(long, value_enum, default_value_t = AudioArg::Test)]
    audio: AudioArg,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    #[arg(long, default_value_t = 30)]
    fps: u32,
    #[arg(long, default_value_t = 2500)]
    bitrate: u32,
    /// Run for this many seconds after the session is established.
    #[arg(long, default_value_t = 20)]
    seconds: u64,
    #[arg(long)]
    home: Option<PathBuf>,
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum CodecArg {
    Vp8,
    H264,
}
#[derive(Clone, Copy, ValueEnum)]
enum SourceArg {
    Test,
    Screen,
}
#[derive(Clone, Copy, ValueEnum)]
enum AudioArg {
    Test,
    Mic,
    None,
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
    ncast_media::prepare_bundled_runtime();
    let cli = Cli::parse();
    if let Err(error) = run(&cli) {
        eprintln!("ncast-send: {error}");
        std::process::exit(1);
    }
}

#[allow(unused_assignments)]
fn run(cli: &Cli) -> Result<(), String> {
    let home = cli.home.clone().unwrap_or_else(default_home);
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let identity = Identity::load_or_create(&home.join("identity.key"))
        .map_err(|e| format!("identity: {e}"))?;

    let input_token = if cli.token_stdin {
        let mut input = String::new();
        std::io::stdin()
            .lock()
            .take(2051)
            .read_to_string(&mut input)
            .map_err(|e| format!("read pairing token: {e}"))?;
        if input.len() > 2050 || input.trim().len() > 2048 {
            return Err("pairing token is too long".into());
        }
        Some(input)
    } else {
        None
    };
    let token = input_token
        .as_deref()
        .map(str::trim)
        .or(cli.token.as_deref())
        .map(PairingToken::parse)
        .transpose()
        .map_err(|e| format!("invalid pairing token: {e}"))?;

    let (endpoint, expected, secret) = match (&cli.connect, &token, &cli.expect) {
        (Some(connect), token, expect) => {
            let endpoint = Endpoint::parse(connect).map_err(|e| e.to_string())?;
            let expected = match expect {
                Some(expect) => decode_fingerprint(expect).map_err(|e| e.to_string())?,
                None => match token {
                    Some(token) => token.fingerprint,
                    None => return Err("provide --token or --expect <receiver-fingerprint>".into()),
                },
            };
            (endpoint, expected, token.as_ref().map(|t| t.secret))
        }
        (None, Some(token), expect) => {
            let host = if token.host.contains(':') {
                format!("[{}]:{}", token.host, token.port)
            } else {
                format!("{}:{}", token.host, token.port)
            };
            (
                Endpoint::parse(&host).map_err(|e| e.to_string())?,
                match expect {
                    Some(expect) => decode_fingerprint(expect).map_err(|e| e.to_string())?,
                    None => token.fingerprint,
                },
                Some(token.secret),
            )
        }
        (None, None, _) => return Err("provide --connect or --token".into()),
    };

    let addrs = endpoint.resolve().map_err(|e| e.to_string())?;
    let addr = *addrs.first().ok_or("receiver did not resolve")?;

    let mut media = MediaConfig::sender(
        match cli.codec {
            CodecArg::Vp8 => VideoCodec::Vp8,
            CodecArg::H264 => VideoCodec::H264,
        },
        match cli.source {
            SourceArg::Test => VideoSourceKind::TestPattern,
            SourceArg::Screen => VideoSourceKind::Screen,
        },
    );
    media.audio_source = match cli.audio {
        AudioArg::Test => AudioSourceKind::Test,
        AudioArg::Mic => AudioSourceKind::Microphone,
        AudioArg::None => AudioSourceKind::None,
    };
    media.width = cli.width;
    media.height = cli.height;
    media.fps = cli.fps;
    media.bitrate_kbps = cli.bitrate;
    media.display = DisplayMode::Headless;

    let mut params = SenderParams::new(identity, home.join("peers.json"), media);
    params.display_name = hostname();
    let session = Session::connect(addr, params, expected, secret)
        .map_err(|e| format!("connect/authenticate: {e}"))?;

    let started = std::time::Instant::now();
    let mut last = session.stats();
    while started.elapsed() < Duration::from_secs(cli.seconds) {
        last = session.stats();
        if let Some(error) = &last.error {
            session.stop();
            return Err(error.clone());
        }
        if last.transcript_verified && last.media.connection_state == "Connected" {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Keep media flowing for the requested observation window.
    let remaining = Duration::from_secs(cli.seconds).saturating_sub(started.elapsed());
    std::thread::sleep(remaining);
    last = session.stats();
    if cli.json {
        println!(
            "RESULT {}",
            serde_json::to_string(&last).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "sender: state={} transcript_verified={} peer={} media={:?}",
            last.state, last.transcript_verified, last.peer_fingerprint, last.media
        );
    }
    session.stop();
    if !last.transcript_verified {
        return Err("transcript binding was not verified".into());
    }
    if let Some(error) = last.error.as_ref().or(last.media.error.as_ref()) {
        return Err(error.clone());
    }
    if last.media.failed {
        return Err("media pipeline failed".into());
    }
    if last.media.connection_state != "Connected" {
        return Err(format!(
            "media never connected (state={}, ice={})",
            last.media.connection_state, last.media.ice_connection_state
        ));
    }
    Ok(())
}

fn hostname() -> String {
    std::env::var("NCAST_DEVICE_NAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| "ncast-sender".into())
}
