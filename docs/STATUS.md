# Verification status — v0.2.4 first-cast beta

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
| `cargo test --workspace --locked` | PASS (core 10, security 9, discovery 5, transport 3, media 3, session 4) |
| `ncast-recv --selftest --codec vp8` | PASS: 100 video buffers, 99 changed, 160+ audio buffers |
| `ncast-recv --selftest --codec h264` | PASS: 100 video buffers, 99 changed, 160+ audio buffers |
| `python3 tools/native_interop.py` | PASS: 3 positive and 4 negative independent-process cases |
| Linux RPM x86_64 build | PASS |
| Linux DEB amd64 build | PASS (Debian trixie container; extracted VP8 and H.264 self-tests) |
| Packaged `ncast-recv --selftest --codec vp8` | PASS from extracted RPM |
| Python conformance / TCP reference | PASS (pre-existing vector suite) |
| Browser WebRTC lab | PASS (same-browser lab; not the production receiver) |
| iOS IPA/XCFramework | PASS (CI-built unsigned preview) |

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

- `ncast-0.2.4-linux-rpm-x86_64.rpm` built locally and extracted. It contains
  `ncast-app`, `ncastd`, `ncastctl`, `ncast-recv` and `ncast-send`.
- The extracted `ncast-recv --selftest --codec vp8` decoded 100 changed frames
  and 161 audio buffers.
- `ncast-0.2.4-linux-deb-amd64.deb` is built in a Debian trixie container. It
  contains `ncast-app`, `ncastd`, `ncastctl`, `ncast-recv` and `ncast-send`.
- The extracted Debian package passed `ncast-recv --selftest --codec vp8` and
  `--codec h264` in a clean Debian trixie runtime (`100` video buffers, changing
  frames and audio buffers in both cases).
- The Debian package requires `gstreamer1.0-plugins-base`,
  `gstreamer1.0-plugins-good`, `gstreamer1.0-plugins-bad`,
  `gstreamer1.0-libav`, `gstreamer1.0-nice` and `gstreamer1.0-pipewire`.
- RPM requires `gstreamer1`, `gstreamer1-plugins-base`,
  `gstreamer1-plugins-good`, `gstreamer1-plugins-bad-free`,
  `gstreamer1-plugin-openh264`, `libnice-gstreamer1` and `pipewire-gstreamer`.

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
