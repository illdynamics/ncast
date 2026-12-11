# Verification status — v0.2.2 first-cast beta

Date: 2026-12-11. Environment: Linux x86_64, Rust stable, GStreamer 1.26+ with
`webrtcbin`, libnice and an H.264 encoder, Python 3.12, no display server and no
second physical machine unless noted.

This document records **measured** results. It does not treat compilation as
proof of casting. The full owner test plan is [../testing.md](../testing.md).

## Automated results (Linux native engine)

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace --locked` | PASS (core, security, discovery, transport, media, session) |
| `ncast-recv --selftest --codec vp8` | PASS: ≥100 video buffers, genuinely changing frames, audio buffers |
| `ncast-recv --selftest --codec h264` | PASS: same gate with `openh264enc`/`x264enc`/`avenc_h264` |
| `python3 tools/native_interop.py` | PASS: positive and negative independent-process cases |
| Linux RPM x86_64 build | PASS |
| Linux RPM arm64 build | CI build |
| Linux DEB amd64 build + packaged self-test | CI build + self-test |
| Linux DEB arm64 build + packaged self-test | CI build + self-test |
| Nuxel arm64 RPM build | CI build |
| Python conformance / TCP reference | PASS (pre-existing vector suite) |
| Browser WebRTC lab | PASS (same-browser lab; not the production receiver) |

## Independent-process interop evidence

Each positive case launches one `ncast-recv --listen` process and one
`ncast-send --connect` process with separate home directories and a real
single-use pairing token.

| Case | Receiver result |
|---|---|
| VP8 + Opus | ≥100 decoded video buffers, ≥10 changed frames, audio buffers, transcript verified |
| H.264 + Opus | ≥100 decoded video buffers, ≥10 changed frames, audio buffers, transcript verified |
| VP8 video-only | ≥100 decoded video buffers, no audio (expected) |
| Wrong pairing secret | sender exit 1, receiver exit 1 |
| Untrusted identity without token | sender exit 1, receiver exit 1 |
| Wrong receiver fingerprint | sender exit 1, receiver exit 1 |
| Consent denial | sender exit 1, receiver exit 1 |

## Package evidence

- `ncast-0.2.2-linux-rpm-x86_64.rpm` and `ncast-0.2.2-linux-rpm-arm64.rpm`
  contain `ncast-app`, `ncastd`, `ncastctl`, `ncast-recv` and `ncast-send`.
- `ncast-0.2.2-linux-deb-amd64.deb` and `ncast-0.2.2-linux-deb-arm64.deb`
  contain the same binaries plus desktop/AppStream metadata and icons.
- `ncast-0.2.2-nuxel-arm64.rpm` is the dedicated mobile Nuxel package.
- macOS DMGs run the bundled `ncast-recv --selftest` before being created.
- Android and iOS artifacts are identity/pairing previews, not casting builds.

## Not executed here (owner hardware / environment)

| Check | Status |
|---|---|
| Real PipeWire/X11 screen capture with a controlled display | NEEDS_OWNER_TEST (no display in build environment) |
| Real microphone/system audio capture | NEEDS_OWNER_TEST |
| Windows install/launch/capture | NEEDS_OWNER_TEST |
| macOS install/launch/ScreenCaptureKit capture | NEEDS_OWNER_TEST |
| Android casting | BLOCKED: APK has identity/pairing preview only |
| iOS casting | NOT IMPLEMENTED: preview IPA/XCFramework only |
| Nuxel S10+ casting | NEEDS_OWNER_TEST (same Linux engine; runtime packages unverified on Nuxel) |
| Native-to-browser receiver | NOT IMPLEMENTED |
| ZeroTier / routed private network | NEEDS_OWNER_TEST (no overlay peers) |
| Adaptive bitrate / automatic reconnect | NOT IMPLEMENTED |
| TLS-wrapped signaling | NOT IMPLEMENTED (authenticated TCP signaling; DTLS-SRTP media) |

## Classification

**PARTIAL — Linux desktop casting core ready for owner physical testing; not
READY_FOR_OWNER_BETA_TEST across all platforms.** The remaining blockers are
software gaps (Android/iOS media, production browser receiver, TLS signaling,
adaptive reconnect) and physical hardware tests, not Linux media-engine failures.
