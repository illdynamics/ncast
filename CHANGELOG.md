# Changelog

All notable changes to Ncast are recorded here. The authoritative version lives in `./VERSION`.

## v0.2.1 (unreleased)

- Correct Rust formatting failures reported by feature-branch CI; retain all validation gates.
- Synchronize VERSION, Rust workspace/lockfile, RPM, NSIS, macOS and Android metadata (versionCode 3).
- Prepare native receive sink, pairing validation, trust consistency, identity persistence, IPC bounds and signing hardening. Full native receive, network authentication and real capture remain unqualified.
- Add release packaging preflight and update the first-cast mission to target v0.2.1.

## v0.1.0 (2026-12-10)

First cross-platform release milestone.

- Authoritative `./VERSION` file (`v0.1.0`) with an automated CI version-consistency gate.
- Portable Rust foundation: `ncast-core`, `ncast-security`, `ncast-transport`, `ncast-discovery`.
- `ncast-security` made portable across Unix and Windows/macOS via `#[cfg(unix)]` filesystem-permission gating.
- New `ncast-app` desktop GUI (Rust `eframe`/`egui`) with cast/receive modes, device identity, discovery, manual address entry, pairing, trusted-device management, status, and build information.
- Fedora Linux RPM packaging (`ncast-0.1.0-fedora-x86_64.rpm`, `ncast-0.1.0-fedora-aarch64.rpm`) with desktop entry, icons, and AppStream metadata.
- Nuxel ARM64 RPM packaging (`ncast-0.1.0-nuxel-aarch64.rpm`) using Nuxel launcher conventions.
- Windows x86_64 NSIS installer (`ncast-0.1.0-windows-x86_64-setup.exe`).
- macOS Apple Silicon and Intel DMG packaging (`ncast-0.1.0-macos-arm64.dmg`, `ncast-0.1.0-macos-x86_64.dmg`).
- Android APK project (`ncast-0.1.0-android.apk`) with ABI support for arm64-v8a and optional armeabi-v7a/x86_64.
- GitHub Actions CI plus per-platform build workflows and a central release orchestration workflow.
- Comprehensive documentation, architecture diagrams, interoperability matrix, security, signing, and release engineering documents.

### Protocol foundation (carried from `0.1.0-alpha.0`)

- Complete `ncast.control.v1` wire registry/schemas, deterministic CBOR subset, session state and replay guards.
- Ed25519 identity, atomic trust store, single-use pairing tokens, domain-separated transcript.
- Interface enumeration, candidate filtering, endpoint parsing, DNS-SD advertisement wrapper.
- Bounded control channel and message-ID replay guard.
- GStreamer `webrtcbin` sender/receiver scaffolding and sender encode path.
- `ncastd`/`ncastctl` local Unix-socket IPC and `ncast-recv` self-test.
- Python/JS conformance vectors and CI jobs.

## 0.1.0-alpha.0 (2026-12-10)

- Rust workspace: ncast-core, ncast-security, ncast-discovery, ncast-transport, ncast-media, ncast-daemon, ncast-cli, ncast-recv.
- Complete `ncast.control.v1` wire registry/schemas, deterministic CBOR subset, session state and replay guards.
- Ed25519 identity, atomic trust store, single-use pairing tokens, domain-separated transcript.
- Interface enumeration, candidate filtering, endpoint parsing, DNS-SD advertisement wrapper.
- Bounded control channel and message-ID replay guard.
- GStreamer `webrtcbin` sender/receiver scaffolding and sender encode path.
- `ncastd`/`ncastctl` local Unix-socket IPC and `ncast-recv` self-test.
- Python/JS conformance vectors and CI jobs.
- Known blockers recorded in `docs/STATUS.md`.
