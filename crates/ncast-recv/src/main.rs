//! `ncast-recv` — native Ncast receiver.
//!
//! Modes:
//! * `--selftest` runs a real in-process sender/receiver decode qualification.
//! * `--listen` runs a real authenticated network listener that accepts one
//!   consented peer, decodes its media and prints measured statistics.
#![forbid(unsafe_code)]

use clap::{Parser, ValueEnum};
use ncast_discovery::CandidatePolicy;
use ncast_media::{run_loopback, DisplayMode, MediaConfig, VideoCodec};
use ncast_security::Identity;
use ncast_session::{Consent, Receiver, ReceiverParams, SessionStats};
use std::io::BufRead;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "ncast-recv", version, about = "Native Ncast WebRTC receiver")]
struct Cli {
    /// Run the loopback media self-test and exit.
    #[arg(long)]
    selftest: bool,
    /// Listen for one authenticated sender on this address.
    #[arg(long)]
    listen: Option<String>,
    /// Video codec used for the self-test / advertised preference.
    #[arg(long, value_enum, default_value_t = CodecArg::Vp8)]
    codec: CodecArg,
    /// Automatically accept an authenticated peer (automation/testing).
    #[arg(long)]
    accept: bool,
    /// Reject every peer (negative test).
    #[arg(long)]
    deny: bool,
    /// Run for this many seconds after the session is established.
    #[arg(long, default_value_t = 20)]
    seconds: u64,
    /// After minimum decode qualification, wait for the sender's orderly stop.
    #[arg(long)]
    wait_for_sender_stop: bool,
    /// Do not require decoded audio (video-only qualification).
    #[arg(long)]
    no_require_audio: bool,
    /// Render with real GStreamer video/audio sinks instead of headless counting.
    #[arg(long)]
    render: bool,
    #[arg(long)]
    home: Option<PathBuf>,
    /// Host advertised inside the pairing token.
    #[arg(long)]
    token_host: Option<String>,
    /// Do not open a pairing window (tests trusted-identity rejection).
    #[arg(long)]
    no_pairing: bool,
    #[arg(long)]
    json: bool,
    /// Self-test timeout in seconds.
    #[arg(long, default_value_t = 30)]
    timeout: u64,
}

#[derive(Clone, Copy, ValueEnum)]
enum CodecArg {
    Vp8,
    H264,
}

impl From<CodecArg> for VideoCodec {
    fn from(c: CodecArg) -> Self {
        match c {
            CodecArg::Vp8 => VideoCodec::Vp8,
            CodecArg::H264 => VideoCodec::H264,
        }
    }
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
    if cli.selftest {
        run_selftest(&cli);
        return;
    }
    if let Some(listen) = &cli.listen {
        if let Err(error) = run_listener(&cli, listen) {
            eprintln!("ncast-recv: {error}");
            std::process::exit(1);
        }
        return;
    }
    eprintln!("ncast-recv: use --selftest or --listen <addr>");
    std::process::exit(2);
}

fn run_selftest(cli: &Cli) {
    match run_loopback(cli.codec.into(), Duration::from_secs(cli.timeout)) {
        Ok(stats) => {
            println!(
                "selftest ok: video_buffers={} audio_buffers={} changed_frames={} width={} height={}",
                stats.video_buffers,
                stats.audio_buffers,
                stats.changed_frames,
                stats.width,
                stats.height
            );
        }
        Err(err) => {
            eprintln!("selftest failed: {err}");
            std::process::exit(1);
        }
    }
}

fn run_listener(cli: &Cli, listen: &str) -> Result<(), String> {
    let addr: SocketAddr = listen
        .parse()
        .map_err(|_| format!("invalid listen address: {listen}"))?;
    let home = cli.home.clone().unwrap_or_else(default_home);
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let identity = Identity::load_or_create(&home.join("identity.key"))
        .map_err(|e| format!("identity: {e}"))?;
    let identity_fingerprint = hex::encode(identity.fingerprint());

    let mut media = MediaConfig::receiver(if cli.render {
        DisplayMode::AutoSink
    } else {
        DisplayMode::Headless
    });
    media.codec = cli.codec.into();

    let (consent, manual) = if cli.accept {
        (Consent::Accept, None)
    } else if cli.deny {
        (Consent::Deny, None)
    } else {
        let (consent, handle) = Consent::manual();
        (consent, Some(handle))
    };

    let receiver = Receiver::bind(
        addr,
        ReceiverParams::new(identity, home.join("peers.json"), media),
        consent,
    )
    .map_err(|e| e.to_string())?;
    let bound = receiver.local_addr().map_err(|e| e.to_string())?;
    println!("LISTEN {bound}");

    println!("IDENTITY {identity_fingerprint}");
    if !cli.no_pairing {
        let token_host = cli
            .token_host
            .clone()
            .unwrap_or_else(|| advertised_host(bound));
        let token = receiver
            .begin_pairing(&token_host)
            .map_err(|e| e.to_string())?;
        println!("TOKEN {}", token.encode());
    } else {
        println!("NO_PAIRING");
    }

    let session = if let Some(handle) = manual {
        accept_interactive(receiver, handle)?
    } else {
        receiver.accept().map_err(|e| e.to_string())?
    };
    println!("ACCEPTED peer={}", session.stats().peer_fingerprint);

    let require_audio = !cli.no_require_audio;
    let min_audio = if require_audio { 1 } else { 0 };
    let stats = match session.wait_ready(100, 10, min_audio, Duration::from_secs(cli.seconds)) {
        Ok(stats) => stats,
        Err(error) => {
            let snapshot = session.stats();
            print_result(cli, &snapshot);
            session.stop();
            return Err(format!("media qualification failed: {error}"));
        }
    };
    if cli.wait_for_sender_stop {
        let deadline = std::time::Instant::now() + Duration::from_secs(cli.seconds);
        loop {
            let snapshot = session.stats();
            if snapshot.error.is_some() || snapshot.media.failed {
                print_result(cli, &snapshot);
                session.stop();
                return Err("media or signaling failed during observation".into());
            }
            if snapshot.state == "stopped" {
                break;
            }
            if std::time::Instant::now() >= deadline {
                session.stop();
                return Err("sender did not stop within observation timeout".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let snapshot = session.stats();
    print_result(cli, &snapshot);
    session.stop();

    if stats.failed {
        return Err(stats
            .error
            .unwrap_or_else(|| "media pipeline failed".into()));
    }
    if stats.video_buffers < 100 || stats.changed_frames < 10 {
        return Err(format!(
            "insufficient decoded video: buffers={} changed={}",
            stats.video_buffers, stats.changed_frames
        ));
    }
    if require_audio && stats.audio_buffers == 0 {
        return Err("no decoded audio buffers".into());
    }
    Ok(())
}

fn accept_interactive(
    receiver: Receiver,
    handle: ncast_session::ConsentHandle,
) -> Result<ncast_session::Session, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = receiver.accept();
        let _ = tx.send(result);
    });
    let stdin = std::io::stdin();
    loop {
        if let Some(peer) = handle.pending() {
            println!(
                "CONSENT_REQUEST peer={} fingerprint={} address={}",
                peer.name, peer.fingerprint, peer.address
            );
            eprintln!("Type 'accept' or 'deny' and press Enter:");
            let mut line = String::new();
            let _ = stdin.lock().read_line(&mut line);
            let accept = matches!(
                line.trim().to_ascii_lowercase().as_str(),
                "y" | "yes" | "accept"
            );
            handle.decide(accept);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result.map_err(|e| e.to_string()),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("accept thread disconnected".into())
            }
        }
    }
}

fn print_result(cli: &Cli, stats: &SessionStats) {
    if cli.json {
        if let Ok(json) = serde_json::to_string(stats) {
            println!("RESULT {json}");
        }
    } else {
        println!(
            "receiver: state={} peer={} transcript_verified={} video_buffers={} changed_frames={} audio_buffers={} audio_bytes={} resolution={}x{} connection={} ice={} error={:?}",
            stats.state,
            stats.peer_fingerprint,
            stats.transcript_verified,
            stats.media.video_buffers,
            stats.media.changed_frames,
            stats.media.audio_buffers,
            stats.media.audio_bytes,
            stats.media.width,
            stats.media.height,
            stats.media.connection_state,
            stats.media.ice_connection_state,
            stats.error
        );
    }
}

fn advertised_host(bound: SocketAddr) -> String {
    if !bound.ip().is_unspecified() {
        return bound.ip().to_string();
    }
    ncast_discovery::candidate_ips(CandidatePolicy {
        allow_loopback: true,
        allow_link_local: false,
        allow_unspecified: false,
    })
    .ok()
    .and_then(|ips| {
        let first = ips.first().copied();
        ips.into_iter()
            .find(|ip| !ip.is_loopback())
            .or(first)
            .map(|ip| ip.to_string())
    })
    .unwrap_or_else(|| "127.0.0.1".into())
}
