# Changelog

All notable changes to Ncast are recorded here. The authoritative version lives in `./VERSION`.

## Unreleased

- Fix the Windows release build gate: same-host qualification bound ICE to
  `127.0.0.1`, which libnice cannot gather a host candidate for on Windows, so
  `ncast-recv --selftest` failed with `cannot bind ICE to 127.0.0.1`. Both media
  roles now normalize loopback to `::1` on Windows (`local_ice_binding`), and
  the Windows workflow gate stages the CLI tools it runs into the isolated
  runtime directory.

## v0.2.7 (2026-12-13) — ultimate two-way Penguin casting

- Native Wayland full-output capture on Nuxel/Phoc via `zwlr_screencopy_manager_v1`
  (new `ncast-screen` crate), plus a DMA-BUF export capture path
  (`zwlr_export_dmabuf_manager_v1`) that obtains the compositor GPU scanout
  buffer directly as LINEAR DMA-BUF FDs instead of copying through `wl_shm`
  (opt-in via `NCAST_SCREEN_DMABUF=1`).
- Native macOS system playback audio capture via ScreenCaptureKit (new
  `ncast-macos-audio` crate), bridging timestamped S16LE PCM into the existing
  Opus/WebRTC pipeline without a virtual audio driver.
- Nuxel system playback audio capture via the PulseAudio sink monitor.
- Sender status now tracks the real connection/pipeline state instead of
  reporting a stale "Media starting…" after ICE completes.
- Receiver exposes the selected ICE candidate pair in media statistics.
- Harden receiver lifecycle so malformed/disconnected signaling cannot kill the
  listener.
- Document the two-way casting qualification and DMA-BUF/GPU findings under
  `docs/TWO-WAY-CASTING-QUALIFICATION-v0.2.7.md`.
- Bump the authoritative version and every platform metadata representation to
  `v0.2.7`, including the Rust workspace/lockfile, RPM specs, AppStream,
  macOS bundle, Windows installer, Android `versionName`/`versionCode` (8) and
  iOS `MARKETING_VERSION`/`CURRENT_PROJECT_VERSION` (8).
- Fix the Linux CI `rust` job: `ncast-macos-audio` now exports the same
  `SystemAudioCapture` API on every host (a stub returning `Error::Unavailable`
  off macOS) instead of cfg-ing the crate out, and `build.rs` keys off the
  target OS. The macOS-only examples therefore build under workspace
  `--all-targets` checks on Linux (E0433/E0601 fixed).
- **Deferred to v0.2.8:** end-to-end DMA-BUF zero-copy encode/render and the
  ScreenCaptureKit screen-capture backend. v0.2.7 ships the owner-verified
  two-way test-pattern casting (macOS ↔ Nuxel over ZeroTier, video + system
  audio). The DMA-BUF capture boundary is present but optional; the zero-copy
  gate is blocked on the stock Nuxel graphics profile. See
  `docs/TWO-WAY-CASTING-QUALIFICATION-v0.2.7.md`.


## v0.2.6 (2026-12-12) — two-way casting (macOS ↔ Nuxel)

- Achieve bidirectional live screen casting between macOS and Nuxel, with the
  fixes from the two-way casting qualification (session consent isolation,
  sender media-error propagation, macOS bind/resume handling and media engine
  changes) merged from `cs/ncast-two-way-casting-penguin`.
- Nuxel packaging: launcher script, desktop file and spec updates so the app
  starts correctly from the desktop entry.
- Record two-way casting qualification evidence and logs under
  `qualification/two-way-casting/`.
- Bump the authoritative version and every platform metadata representation to
  `v0.2.6`, including the Rust workspace/lockfile, RPM specs, AppStream,
  macOS bundle, Windows installer, Android `versionName`/`versionCode` (7) and
  iOS `MARKETING_VERSION`/`CURRENT_PROJECT_VERSION` (7).


- Isolate receiver consent decisions per request; cancel pending consent on Stop.
- Reject sender media errors in diagnostic exit status.
- Serialize Android JNI token parsing results with serde_json and validate preview token format.
- Add a stdin token path for diagnostics without putting pairing secrets in command arguments.
- Prepare all platform version metadata (build number 6 for Android and iOS).

Android media integration and cross-device qualification remain outstanding.

## v0.2.4 (2026-12-11) — unified release matrix and iOS

### Release workflow
- Replace the separate platform workflows with one combined workflow:
  **Build Ncast — Linux, Windows, macOS, iOS and Android**.
- Publish the exact check names requested for the release matrix:
  `Linux RPM arm64`, `Linux RPM x86_64`, `Linux DEB arm64`,
  `Linux DEB x86_64`, `Nuxel RPM arm64`, `Windows EXE x86_64`,
  `macOS arm64 DMG`, `macOS x86_64 DMG`, `Android APK` and `iOS`.
- Add `Verify release artifacts` and gate publication on a byte-for-byte
  comparison of the uploaded release assets and `SHA256SUMS`.
- Rename the Fedora/Debian package outputs to the generic Linux names
  `ncast-0.2.4-linux-rpm-*` and `ncast-0.2.4-linux-deb-*`.

### iOS
- Add the iOS IPA/XCFramework to the release matrix and manifest.
- Keep the unsigned IPA workflow: users must sign it with their own Apple
  Developer identity before installing on a device.
- Bump the XcodeGen `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION`.

### Packaging and qualification
- Fix the Debian builder to honour `CARGO_TARGET_DIR` when CI builds inside a
  Debian trixie container.
- Install Homebrew `libnice-gstreamer`, bundle `libgstnice`, require it during
  macOS qualification, and de-duplicate `LC_RPATH` on Frameworks dylibs.
- Preserve the v0.2.2/v0.2.3 media, daemon, Windows, macOS and Debian fixes
  while integrating the v0.2.3 Debian/Fedora packaging split into `main`.
- Bump every platform metadata representation to `v0.2.4`, including the Rust
  workspace/lockfile, RPM specs, AppStream metadata, macOS bundle, Windows
  installer, Android `versionName`/`versionCode` and iOS project metadata.

## v0.2.3 (2026-12-11) — Debian/Ubuntu release

### Linux packaging
- Add a complete Debian/Ubuntu `.deb` build for amd64 and arm64, producing
  `ncast-0.2.3-debian-amd64.deb` and `ncast-0.2.3-debian-arm64.deb`.
- Ship the full native binary set in the `.deb`: `ncast-app`, `ncastd`,
  `ncastctl`, `ncast-send` and `ncast-recv`, plus desktop entry, AppStream
  metadata, icons and Debian copyright metadata.
- Add Debian runtime dependencies for GStreamer WebRTC, VP8/Opus, H.264,
  PipeWire and the GUI toolkit stack.
- Add `build-debian.yml` CI jobs on native amd64 and arm64 runners using the
  Debian bookworm container, and wire Debian packages into package preflight,
  release manifest generation and release publication.

### Runtime and packaging hardening
- Add a shared bundled-runtime initializer so `ncast-recv` and `ncast-send`
  locate the packaged GStreamer plugins and scanner exactly like the GUI.
- Bundle all native CLI tools in the macOS app and normalize duplicate
  `LC_RPATH` entries on bundled Mach-O files, which dyld otherwise rejects.
- Run packaged VP8 and H.264 self-tests inside the macOS bundle before creating
  the DMG.

### Release automation
- The release workflow now publishes a verified, non-prerelease release and
  marks it **Latest**; it verifies every uploaded byte and `SHA256SUMS` before
  publication.
- Publish twelve release assets across Fedora, Debian/Ubuntu, Nuxel, Windows,
  macOS and Android.

### Version bump
- Bump the authoritative version and every platform metadata representation to
  `v0.2.3`, including the Rust workspace/lockfile, RPM specs, AppStream,
  macOS bundle, Windows installer, Android `versionName`/`versionCode` and all
  current documentation.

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
