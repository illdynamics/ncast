# Changelog

All notable changes to Ncast are recorded here. The authoritative version lives in `./VERSION`.

## v0.2.2 (2026-12-11) — Linux split, macOS bundling fix, iOS preview

### Release matrix
- Replace the Fedora/Nuxel release shape with explicit targets:
  Linux RPM x86_64, Linux RPM arm64, Linux DEB amd64, Linux DEB arm64 and the
  dedicated Nuxel arm64 RPM. The Desktop Linux packages use the generic
  `linux-rpm-*` / `linux-deb-*` artifact names.
- Add a Debian package builder with desktop entry, AppStream metadata, icons,
  license and runtime dependencies. Both DEB architectures run the packaged
  native VP8 and H.264 self-tests in CI.
- Add an unsigned iOS preview IPA and an XCFramework built from the shared
  identity/pairing core (`ncast-ios`). iOS media capture remains future work,
  matching the Android preview scope.

### macOS packaging
- Fix the dylibbundler hang reported as
  `libgstaudio-1.0.0.dylib does not exist. Try again`. The bundler now receives
  every Homebrew `lib/` and `lib/gstreamer-1.0/` search path, bundles the
  plugin scanner, and uses a watchdog so a missing dependency fails fast instead
  of prompting forever.
- Copy all GStreamer plugin sets, verify required plugins
  (`webrtcbin`, VP8, Opus, H.264 encoder), reject residual Homebrew paths, and
  run the packaged `ncast-recv --selftest` for VP8 and H.264 before creating the
  DMG.
- Bundle the CLI tools in `Ncast.app/Contents/MacOS` so the packaged self-test
  and CLI quickstarts work without a Homebrew install.
- Add Homebrew download caching and skip auto-update to reduce source-build time
  on the Intel runner.

### Media and correctness
- Fix the pixel-change statistic: the frame hash no longer mixes PTS/timing
  metadata, so a static image cannot be counted as motion. Add a regression
  test.
- Add an H.264 encoder fallback chain: `openh264enc` → `x264enc` →
  `avenc_h264`. This keeps H.264 working on macOS and Windows GStreamer bundles
  that do not ship OpenH264.
- Share the bundled-runtime setup between the GUI and CLI binaries on macOS and
  Windows.
- Fix the daemon trust key: `ncastd` now stores peers by full fingerprint
  instead of an 8-byte truncation.

### Documentation
- Add the root-level [testing.md](testing.md) owner test plan with per-test
  quickstarts, including the cast-icon question and send/receive roles.
- Refresh README, installation, release engineering, platform build guides,
  qualification, status, interoperability and troubleshooting documentation for
  v0.2.2.

## v0.2.1 (2026-12-11) — first-cast beta

### Real native media
- Fix the native receive-decode blocker: `webrtcbin` source pads are now linked
  to `decodebin` synchronously in the pad-added callback instead of through a
  racing main-context invoke. This removes the `nicesrc ... not-linked` failure.
- Rebuild the media crate as genuine send-only and receive-only pipelines with
  VP8 or H.264 video and Opus audio.
- Add real decode statistics: decoded buffer counts, pixel-change detection,
  audio buffer/byte counts, resolution, PTS, ICE/DTLS states and pipeline state.
- Gate the sender's offer on media readiness so audio caps cannot race the
  offer and produce an audio-less session.
- Add real video sinks (`autovideosink`) and audio playback (`autoaudiosink`)
  for production, plus an AppSink path that delivers decoded RGBA frames to the
  GUI and a headless counter path for CI.
- Support test-pattern and real screen sources; Linux uses PipeWire with X11
  fallback, Windows uses Graphics Capture, macOS uses `avfvideosrc` screen
  capture. Real capture remains owner-hardware tested.

### Authenticated networking
- Add `ncast-session`: mutual Ed25519 handshake with fresh nonces, single-use
  HMAC pairing proof, explicit receiver consent, trusted-identity persistence
  and signed SDP/DTLS transcript binding.
- Add bounded length-prefixed signaling framing with strict size limits and
  per-frame JSON validation.
- Add `ncast-send` and authenticated `ncast-recv --listen` modes with pairing
  tokens, manual IPv4/IPv6/hostname endpoints, `--expect` fingerprint pinning,
  consent prompts and measured JSON results.
- Reject wrong pairing secrets, untrusted identities, wrong receiver
  fingerprints, malformed tokens and consent denial before media negotiation.
- Persist trusted peer identities through the atomic trust store keyed by full
  fingerprints.

### Applications
- Wire the GUI Cast, Receive, Stop and consent controls to the real session
  engine. The receiver renders live decoded remote video and plays audio.
- Show real negotiated codec, connection/ICE/pipeline state and decoded media
  statistics; remove the previous "session intent" placeholders.
- Add `ncast-send` to the Fedora and Nuxel packages and require the real
  GStreamer WebRTC/VP8/Opus/PipeWire runtime packages.
- Bundle the GStreamer runtime for the Windows installer and macOS app bundle
  (CI-build path; physical validation remains owner testing).

### Qualification
- Add mandatory independent-process native interop tests for VP8+Opus,
  H.264+Opus, video-only, wrong pairing secret, untrusted identity, wrong
  fingerprint and consent denial.
- Add an AppSink test proving decoded RGBA frames reach the GUI path.
- Add native runtime plugins to the Rust CI job and invoke the interop harness
  after workspace tests.
- Fix stale RPM artifact selection and disable debug subpackages.

### Known gaps at this version
- The Android APK still exposes identity/pairing preview only; MediaProjection
  and WebRTC media are not implemented.
- The browser receiver, adaptive bitrate and automatic reconnection are not
  complete.
- TCP signaling is authenticated and replay-protected but not yet TLS-wrapped.
- Physical screen/microphone capture, Windows/macOS runtime bundles, Nuxel and
  multi-device routed/ZeroTier tests remain owner hardware tests.

### Earlier candidate work
- Correct Rust formatting failures reported by feature-branch CI.
- Synchronize VERSION, Rust workspace/lockfile, RPM, NSIS, macOS and Android
  metadata (versionCode 3).
- Harden identity persistence, IPC bounds, trust consistency and signing.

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
