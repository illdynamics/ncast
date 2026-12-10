# Verification status — protocol foundation + native media skeleton

Historical foundation report (`0.1.0-alpha.0`, 2026-12-10). Current development version: `v0.2.1`; no new runtime pass is claimed. See [release repair status](RELEASE-REPAIR-v0.2.1.md) and the first-cast mission. This is NOT a finished product.

## Executed in this environment

| Check | Result |
|---|---|
| Python control/session conformance | PASS, 9/9 |
| TCP reference unit tests | PASS, 22/22 |
| TCP separate-process smoke (loopback, synthetic H.264) | PASS |
| Rust workspace build | PASS, all 8 crates + 3 binaries |
| Rust unit tests | PASS, core 10, security 7, transport 3, discovery 5, media 1 |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace --locked` | PASS |
| JavaScript oracle (`conformance/validate_js.mjs`) | PASS, 15 vectors |
| Native video encoder path (vp8enc) | PASS, real encoded buffers |
| Native two-peer WebRTC receive decode | BLOCKED in sandbox: signaling/ICE/DTLS connect, but decoded buffers are not emitted; exact reproduction in `tools/ncast-media-probe` pending owner hardware/plugin validation |
| Real screen/audio capture (Nuxel/PipeWire) | NOT RUN / NEEDS_OWNER_TEST |
| Two-machine LAN/WLAN/IPv6/hotspot/USB Ethernet | NOT RUN / NEEDS_OWNER_TEST |
| ZeroTier two-peer route | NOT RUN / NEEDS_OWNER_TEST |
| Browser receiver on a separate physical machine | NOT RUN / NEEDS_OWNER_TEST |
| Galaxy S10+/Moto G7 Power/Pixel native Linux encode | NOT RUN / NEEDS_OWNER_TEST |

Environment: Fedora 43 x86_64, Python 3.11.8, FFmpeg 7.1.5 with libx264, GStreamer 1.26.11 with webrtcbin/libnice, Rust 1.100.1 (rustup toolchain), Node 20. Loopback tests do not establish remote connectivity, latency, throughput, hardware acceleration or production security.

## What the Rust workspace actually contains

- `ncast-core`: complete `ncast.control.v1` envelope, deterministic CBOR subset, stable 22-message registry, schema validation, session state guard, per-direction ID tracker, golden/negative/property tests.
- `ncast-security`: Ed25519 native identity, atomic 0600 trust store, single-use 256-bit pairing tokens, HMAC pairing proofs, domain-separated transcript, tests.
- `ncast-discovery`: interface/route enumeration, candidate filtering, IPv4/bracketed-IPv6 endpoints, DNS-SD advertisement wrapper, tests.
- `ncast-transport`: bounded FIFO control channel, strict message-ID/replay guard, tests.
- `ncast-media`: GStreamer `webrtcbin` sender/receiver scaffolding, SDP offer/answer/ICE signaling, sender encode pipeline; native video encode verified, two-peer receive decode blocked (above).
- `ncast-daemon` (`ncastd`), `ncast-cli` (`ncastctl`), `ncast-recv`: versioned local Unix-socket IPC, CLI, receiver selftest binary.

## Known blockers

1. Native two-peer WebRTC receive decode is not emitting decoded buffers in this sandbox even though `webrtcbin` reaches DTLS/ICE connected and validates remote SSRCs. This is a real software gate, not a hardware gate.
2. No real Nuxel screen capture, no physical device, LAN/WLAN/ZeroTier/browser interop, no hardware encode. These are `NEEDS_OWNER_TEST`.
3. Legacy TLS/TCP reference still has its documented limitations and remains disabled-by-default experimental.

Do not promote this as a finished MVP. Next step is to fix blocker 1 on owner hardware with GStreamer debug logs, then qualify capture and transport on devices.
