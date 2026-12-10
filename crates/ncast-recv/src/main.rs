//! `ncast-recv` — native Ncast receiver.
//!
//! Current verified mode is `--selftest`, which runs a real in-process
//! `webrtcbin` sender/receiver exchange and counts decoded video/audio buffers.
//! A separate network signaling receiver is documented in `docs/STATUS.md`.
#![forbid(unsafe_code)]

use clap::{Parser, ValueEnum};
use ncast_media::{run_loopback, VideoCodec};
use std::time::Duration;

#[derive(Parser)]
#[command(name = "ncast-recv", version, about = "Native Ncast WebRTC receiver")]
struct Cli {
    /// Run the loopback media self-test and exit.
    #[arg(long)]
    selftest: bool,
    /// Video codec for the self-test.
    #[arg(long, value_enum, default_value_t = CodecArg::Vp8)]
    codec: CodecArg,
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

fn main() {
    let cli = Cli::parse();
    if !cli.selftest {
        eprintln!("ncast-recv: use --selftest to verify the native media path, or see docs/STATUS.md for network receiver status.");
        std::process::exit(2);
    }
    match run_loopback(cli.codec.into(), Duration::from_secs(cli.timeout)) {
        Ok(stats) => {
            println!(
                "selftest ok: video_buffers={} audio_buffers={}",
                stats.video_buffers, stats.audio_buffers
            );
        }
        Err(err) => {
            eprintln!("selftest failed: {err}");
            std::process::exit(1);
        }
    }
}
