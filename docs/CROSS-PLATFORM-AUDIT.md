# Ncast Cross-Platform Audit

Date: 2026-12-10
Branch: `cs/ncast-cross-platform-release`
Base commit: `d54efc0421a2c112dcbff489352ad9e767d6d169`
Upstream `main`: `0c6fa02a561bb9b56a806e34556b781c40ae76d4`
Environment: Fedora 43 x86_64, Rust 1.100.1 (rustup stable), Python 3.11.8, Node 20, GStreamer 1.26.11, FFmpeg 7.1.5.

## Purpose

This audit records the exact state of the repository before cross-platform packaging and release work began, the baseline test results, the gaps between the existing protocol foundation and the seven mandatory platform targets, and the platform-specific constraints discovered from the Nuxel reference repository and GitHub runner availability.

## Git state at start

- `origin/main` = `0c6fa02` (repository bootstrap only).
- `origin/cs/ncast-protocol-foundation` = `d54efc0` (full protocol foundation, not yet merged to `main`).
- The repository default branch was misconfigured to `cs/ncast-protocol-foundation`; it was corrected back to `main` before this work.
- Feature branch `cs/ncast-cross-platform-release` was created from `d54efc0` so the PR to `main` carries both the protocol foundation and the cross-platform milestone.

## Baseline test results (all run before code changes)

| Check | Result |
|---|---|
| Python control/session conformance (`tests/`) | PASS 9/9 |
| TCP reference unit tests (`reference/tcp-v0.1/tests/`) | PASS 22/22 |
| TCP separate-process smoke (`tools/tcp_smoke.py`) | PASS (H.264 640x360, pair + reconnect) |
| JavaScript wire oracle (`conformance/validate_js.mjs`) | PASS 15/15 vectors |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace --locked` | PASS (core 10, security 7, transport 3, discovery 5, media 1, plus doc-tests) |
| Native WebRTC two-peer receive decode | BLOCKED in sandbox (ICE/DTLS connect, decoded buffers not emitted) |
| Real screen/audio capture | NOT IMPLEMENTED |
| Physical LAN/WLAN/ZeroTier/browser interop | NOT TESTED |

## Existing implementation inventory

Implemented and tested:

- `ncast-core` — dependency-free `ncast.control.v1` wire codec, deterministic CBOR subset, 22-message registry, schema validation, session state guard, per-direction message-ID replay guard.
- `ncast-security` — Ed25519 identity, atomic 0600 trust store, single-use 256-bit pairing tokens, HMAC pairing proofs, domain-separated transcript hash.
- `ncast-discovery` — interface enumeration, candidate filtering, IPv4/bracketed-IPv6 endpoint parsing, DNS-SD advertisement wrapper.
- `ncast-transport` — bounded FIFO control channel, strict message-ID/replay guard.
- `ncast-media` — GStreamer `webrtcbin` sender/receiver scaffolding and verified sender encode path.
- `ncast-daemon` (`ncastd`) / `ncast-cli` (`ncastctl`) — versioned local Unix-socket IPC for identity/pairing/trust.
- `ncast-recv` — receiver media self-test binary.
- `reference/tcp-v0.1` — legacy TLS/TCP experimental reference, intentionally wire-incompatible with the WebRTC profile, retained untouched.
- `spec/` — normative wire specification and draft.
- `conformance/`, `tests/`, `tools/` — Python/JS cross-language vectors and smoke tooling.

Missing or incomplete for the cross-platform milestone:

- No graphical application (GUI) for any platform.
- No real screen capture, microphone capture, or system-audio loopback on any platform.
- No Windows, macOS, Android, or Nuxel application code.
- No installer/packaging for any platform.
- No platform build or release GitHub Actions workflows.
- `ncast-daemon`/`ncast-cli` are Unix-socket only and cannot run on Windows as-is.
- `ncast-security` used Unix-only filesystem mode APIs (fixed in this branch with `#[cfg(unix)]` gating).
- `ncast-discovery` uses `getifaddrs` (Unix-only) and `mdns-sd`; Windows/macOS backends are needed.

## Cross-platform blockers identified

1. **Unix-only crates.** `ncast-security` (fixed), `ncast-daemon`, `ncast-cli`, and `ncast-discovery` contained unconditional Unix-specific code. The workspace must compile on Windows and macOS, so these need conditional compilation or platform backends.
2. **No GUI framework.** No existing frontend to extend except the `web-receiver/lab` HTML page. A shared Rust GUI (`eframe`/`egui`) is the most portable single-codebase choice for the desktop targets.
3. **Capture backends are absent.** Each OS needs its own permission-aware capture path (XDG ScreenCast + PipeWire on Linux/Nuxel, Windows Graphics Capture + WASAPI, ScreenCaptureKit + Core Audio on macOS, MediaProjection + MediaCodec on Android). These cannot be shared code.
4. **Media receive decode is blocked in this sandbox.** The native WebRTC receiver connects but does not emit decoded buffers. This is a genuine software gate that must not be misrepresented as a working cast.
5. **No signing credentials.** No Apple Developer ID, Windows Authenticode, or Android release keystore is available in this environment. Builds must be honestly labelled unsigned/development.
6. **No physical devices.** Galaxy S10+, Moto G7 Power, Pixel, and Android hardware are not accessible. Physical qualification is out of scope for this environment and is recorded as `NEEDS_OWNER_TEST`.

## Nuxel reference findings

Repository: `illdynamics/nuxel` (public, main = `v0.9.70-beta`).

- Nuxel is a postmarketOS-derived native mobile Linux distribution, **not** Android. It uses `APKBUILD`/`deviceinfo` (Alpine-style) plus RPM specs for apps that target both Nuxel and Fedora.
- Application convention: GTK4 apps with `org.nuxel.*` reverse-DNS app IDs, `.desktop` entries, AppStream `metainfo.xml`, hicolor PNG icons, and RPM `%install` sections that place launcher scripts in `%{_bindir}` and assets under `%{_datadir}`.
- Compositor target: Phoc/wlroots (Wayland). PipeWire is the audio/media bus, still in bring-up on some devices.
- Device targets confirmed in `deviceinfo`:
  - Galaxy S10+ (`beyond2lte`): aarch64, Exynos 9820, Mali-G76 MP12 (libmali vendor userspace), downstream Linux 4.14.253, Broadcom `bcmdhd` Wi-Fi.
  - Moto G7 Power (`ocean`): aarch64, Snapdragon 632, Adreno 506 (freedreno), mainline `linux-postmarketos-qcom-msm8953` (Linux 6.x path).
  - Pixel 10 Pro XL: future mainline Linux 6.x target.
- A mandatory Linux 6.x dependency would break the current S10+ (4.14) target; hardware encode/decode and DMA-BUF zero-copy must remain gated behind a verified pipeline with a software fallback.

## GitHub Actions runner availability

- `ubuntu-latest` (x86_64) — available and used for CI.
- `ubuntu-24.04-arm` — ARM64 Linux public-preview runner; the appropriate native builder for Fedora ARM64 and Nuxel RPMs. If unavailable, a verified cross-compile + container strategy is required.
- `windows-latest` (x86_64) — available.
- `macos-latest` (Apple Silicon ARM64) — available.
- `macos-13` (Intel x86_64) — available; required for the Intel DMG.
- Repository permissions: public, GitHub CLI authenticated with write/admin scopes; PR, merge, tag, and release publication are possible. Signing secrets are absent.

## Conclusion

The protocol foundation is genuine and fully tested. The cross-platform milestone requires: portable compilation fixes, a real GUI application, per-OS capture backends, per-OS packaging, and a complete CI/CD release pipeline. The remaining work is implementation and packaging, not protocol research. Physical and production-signing qualification are genuinely out of scope for this environment and are reported separately from build qualification.
