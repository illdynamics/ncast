# Ncast Documentation

This is the central technical and operational reference for the Ncast ecosystem. It reflects the `v0.2.1` development candidate based on the published v0.1.0 foundation and clearly distinguishes implemented, tested, experimental, planned, and blocked functionality.

**Qualification notice:** v0.2.1 is unreleased; full native receive, authenticated signaling and capture remain mandatory gates. See [release repair status](RELEASE-REPAIR-v0.2.1.md).

## Project overview

Ncast is an independent, local-first casting system. It owns device identity, discovery, pairing, session negotiation and control, and carries media over standard encrypted transports. It does not require Google Cast, AirPlay, Miracast, or a mandatory cloud service.

Terminology: a **sender** originates a cast; a **receiver** displays it. **Pairing** is designed to establish trust after authenticated proof of possession; current native GUI only validates token format and cannot create trusted peers. **Session** is one authorized casting connection.

### Status vocabulary

- `IMPLEMENTED` — code exists.
- `TESTED` — automated tests pass.
- `EXPERIMENTAL` — present but not production-verified.
- `PLANNED` — designed but not implemented.
- `BLOCKED` — a known blocker prevents completion.

## Protocol

Normative reference: `spec/ncast-wire-v1.0.md`.

- Wire format: a 24-byte `NCST` envelope (magic, major/minor version, kind, flags, reserved, payload length, message id) followed by a deterministic CBOR payload.
- Deterministic CBOR subset: canonical integer keys, sorted map keys, shortest-form integers, no indefinite lengths, no floats/tags. Depth ≤ 16, ≤ 4096 items, payload ≤ 64 KiB.
- Message registry: 22 stable control messages (`HELLO`, `PING`/`PONG`, `OFFER`/`ANSWER`, `SESSION_REQUEST`/`ACCEPT`/`REJECT`, `STREAM_START`/`STOP`, `PRIVACY_PAUSE`/`RESUME`, `PLAY`/`PAUSE`/`SEEK`/`VOLUME`, `STATS`, `ERROR`, `STOP`, `RESUME_REQUEST`/`RESPONSE`, `TRANSCRIPT_BIND`).
- Session state machine: `Idle → Pairing → Trusted → Negotiating → Streaming → Paused/Reconnecting → Idle`. See `docs/ARCHITECTURE.md`.
- Capability negotiation: `HELLO` carries version and role; `SESSION_REQUEST` carries profile, codecs, dimensions, fps and audio/video enablement.
- Transport abstraction: the control channel is abstracted (`ncast-transport`); the production transport is WebRTC (GStreamer `webrtcbin`); an experimental TLS/TCP reference is retained separately and is not wire-compatible; QUIC is a future transport.

## Networking

- Ethernet and Wi-Fi use the same protocol with no subnet or interface hardcoding.
- IPv4 and IPv6 are supported by endpoint parsing and interface enumeration.
- mDNS/DNS-SD advertisement is implemented (`_ncast._tcp.local.`); active browsing is planned.
- Manual IP/hostname connection is implemented.
- Routed private networks and ZeroTier work because Ncast is plain IP and does not require broadcast/mDNS.
- Firewall requirements: the receiver listens on a chosen TCP/UDP port (default 47878); WebRTC requires ICE/DTLS-SRTP ports.
- Reconnection: the control layer defines `RESUME_REQUEST`/`RESUME_RESPONSE`; fresh receiver consent is required on reconnect.
- Congestion/adaptation: WebRTC/GStreamer provide congestion feedback; adaptive quality configuration is a planned app feature.

## Security

See `docs/SECURITY.md` and `docs/THREAT-MODEL.md`.

- Device identities: Ed25519 keypairs; fingerprint = SHA-256 of the public key.
- Pairing: single-use 256-bit token, 5 attempts, 300-second window, HMAC-SHA256 proof over a domain-separated message binding both identities.
- Persistent trust: atomic JSON trust store, `0600` on Unix, revocable.
- Encryption: WebRTC DTLS-SRTP; the transcript hash binds roles/identities/nonces/session/SDP/DTLS fingerprints.
- Receiver consent and capture permissions are explicit and local.
- Threat model: untrusted discovery, first-use MITM, SDP/DTLS substitution, replay, malformed frames, session hijack, resource exhaustion, and token leakage.

## Multimedia

- Screen capture, audio capture, encode/decode, H.264/VP8/Opus, GStreamer integration, hardware acceleration, software fallback, DMA-BUF, V4L2, A/V sync, and bitrate adaptation.
- Implemented/tested: GStreamer sender encode path (`vp8enc`/`openh264enc` + Opus) and loopback scaffolding.
- Blocked: native two-peer receive decode in this sandbox.
- Planned/not wired: real screen/mic/system-audio capture on every OS; hardware encode/decode; DMA-BUF zero-copy (only claimed when the full pipeline is verified).

## Platform documentation

- **Fedora Linux x86_64** — RPM built and verified locally; `ncast-app` binary is a valid stripped x86_64 ELF with no missing shared libraries. Capture via XDG Desktop Portal + PipeWire is planned.
- **Fedora Linux ARM64** — same package, built on the ARM runner in CI.
- **Nuxel ARM64** — dedicated RPM using Nuxel launcher conventions; S10+ (Linux 4.14), G7 Power (Linux 6.x mainline) and Pixel targets documented; no Android userspace; hardware encode/DMA-BUF gated behind verification; physical qualification `NOT_TESTED`.
- **Windows x86_64** — NSIS installer built in CI; Windows Graphics Capture + WASAPI planned; unsigned without Authenticode.
- **macOS Silicon/Intel** — `.app` + DMG built in CI; ScreenCaptureKit + Core Audio planned; minimum macOS 13.0; unsigned/ad-hoc without Developer ID.
- **Android** — JNI bridge to the shared Rust core; APK built in CI for arm64-v8a (+ armv7/x86_64); MediaProjection/MediaCodec planned; development-signed.
- **Browser receiver** — the `web-receiver/lab` page is an experimental lab, not yet wire-compatible with the native WebRTC profile.

Each platform's install/configuration/permissions/limitations are documented in the corresponding `docs/BUILD-*.md`, `docs/INSTALLATION.md`, and `docs/INTEROPERABILITY-MATRIX.md`.

## Development and operations

- Repository structure: `crates/` (Rust workspace), `android/` (Gradle), `packaging/`, `.github/workflows/`, `spec/`, `reference/`, `tests/`, `conformance/`, `tools/`, `web-receiver/`.
- Build: `cargo build --release -p ncast-app`; tests: `cargo test --workspace --locked`; lint: `cargo clippy --workspace --all-targets -- -D warnings`; format: `cargo fmt --all --check`.
- Versioning: authoritative `VERSION` (`v0.2.1`) with `tools/check_version.py`.
- CI/CD: `ci.yml` plus per-platform build workflows and `release.yml`. See `docs/RELEASE-ENGINEERING.md`.
- Artifact verification: `tools/release_manifest.py` and `tools/gen_sbom.py`.

## Compatibility and roadmap

- Current interoperability matrix: `docs/INTEROPERABILITY-MATRIX.md`.
- Hardware qualification matrix: recorded in `docs/INTEROPERABILITY-MATRIX.md` and `docs/CROSS-PLATFORM-AUDIT.md`.
- Roadmap: real capture backends, receive-decode fix, active mDNS browsing, QUIC transport, Smart TV, hardware acceleration verification, and production signing.
