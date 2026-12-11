# First-Cast Audit — v0.2.1

> **Historical record.** This document describes the v0.2.1 candidate. The current release is **v0.2.3**; see [README.md](../README.md) and [STATUS.md](STATUS.md) for current status.


Date: 2026-12-11. Branch: `cs/ncast-first-cast-v0.2.0`. Audited commits: the
v0.2.1 candidate plus the first-cast implementation commits.

## Baseline

- `VERSION` = `v0.2.1` (newline preserved).
- Prior green CI: rustfmt, Clippy, workspace tests, conformance, browser lab.
- Prior package preflight: all seven jobs green after the apt fallback fix.
- Native receive decode was still documented as blocked; the GUI had no media
  wiring and pairing only parsed a token.

## Environment

| Item | Value |
|---|---|
| CPU/OS | x86_64 Fedora 43 |
| Rust | 1.100.1 (rustup stable) |
| GStreamer | 1.26.11: `webrtcbin`, libnice, VP8, Opus, OpenH264, PipeWire |
| Display | none |
| Second machine | none |
| Network | loopback only |

## Commands and results

```sh
cargo fmt --all --check                         # PASS
cargo clippy --workspace --all-targets -D warnings  # PASS
cargo test --workspace --locked                 # PASS
ncast-recv --selftest --codec vp8               # PASS 100/99/160+
ncast-recv --selftest --codec h264              # PASS 100/99/160+
python3 tools/native_interop.py                 # PASS 3 positive + 4 negative
packaging/fedora/build-rpm.sh x86_64            # PASS
rpm2cpio ... | cpio -idm && ncast-recv --selftest --codec vp8  # PASS
```

## Root causes found and fixed

### 1. Native receive pipeline emitted no decoded buffers

`webrtcbin` source pads were linked through `glib::MainContext::invoke`, which
raced the first RTP buffers. `nicesrc` reported `not-linked` and `decodebin`
never received caps. Fix: link synchronously in the pad-added callback, add the
decodebin to the pipeline, link before syncing state.

### 2. Audio m-line missing from the offer

With the pipeline paused, the audio transceiver had no negotiated kind when the
offer was created. Fix: start the pipeline in PLAYING and wait briefly after
`Start` so audio caps are ready before creating the offer.

### 3. In-process loopback answer routed to itself

The relay forwarded `Answer` back to the receiver. Fix: forward to the sender.
This was a test-harness bug that masked the real media path.

### 4. GUI did not invoke the media engine

The GUI only printed session intent and validated token syntax. Fix: add
`ncast-session`, real Cast/Receive workers, consent prompts, Stop, stats and
AppSink RGBA rendering.

### 5. Pairing did not prove possession

The GUI/daemon parsed tokens without verifying a key. Fix: mutual Ed25519
handshake, single-use HMAC proof, fresh nonces, transcript binding, trust
persistence and negative tests.

### 6. RPM could rename a stale artifact

The build script searched the shared `dist/` directory and could move an old
RPM into the v0.2.1 filename. Fix: select only the newly built main package from
the private rpmbuild tree, disable debug subpackages, and copy rather than
search `dist/`.

### 7. Peer Stop was reported as an error

A clean receiver stop wrote an error into the sender's stats. Fix: treat a peer
Stop as a clean stop.

### 8. Negotiated codec was mislabeled

The receiver displayed its configured codec rather than the negotiated one. Fix:
detect VP8/H.264 from the SDP and override the stats label.

## Security review

- Fingerprints are never used as public keys; trust records are validated.
- Pairing secrets are single-use, expiring and attempt-limited.
- Transcripts bind identities, roles, version, session, nonces, SDP and DTLS.
- Consent is required before SDP.
- Wrong secret, untrusted identity, wrong fingerprint, revocation and denial are
  tested negative paths.
- Signaling frames are bounded and typed.
- Resource threads are joined and sockets shut down on stop.

Open security gaps:

- TCP signaling is authenticated but not TLS-wrapped.
- Android media is absent, so Android cannot be security-qualified as a peer.
- Browser receiver authentication is absent.

## Packaging review

- Fedora RPM contains the real engine and `ncast-send`.
- Windows installer bundles GStreamer (CI path, physical test pending).
- macOS bundle uses `dylibbundler` (CI path, physical test pending).
- Android APK is preview-only and must not be described as functional casting.

## Residual risk

1. Physical screen/microphone capture and audio playback are unverified.
2. Windows/macOS runtime bundles are unverified on hardware.
3. Nuxel runtime package availability is unverified.
4. ZeroTier/routed physical routing is unverified.
5. Adaptive bitrate and automatic reconnect are not implemented.
6. Android media is a hard blocker for all-platform readiness.
