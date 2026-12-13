<p align="center">
  <img src="./ncast-logo.png" alt="Ncast" width="240">
</p>

<h1 align="center">Ncast</h1>

<p align="center">
  Independent casting. Any network. Any supported device.
</p>

<p align="center">
  <a href="https://github.com/illdynamics/ncast/actions/workflows/ci.yml"><img src="https://github.com/illdynamics/ncast/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/illdynamics/ncast/releases/latest"><img src="https://img.shields.io/github/v/release/illdynamics/ncast?label=release" alt="Release"></a>
</p>

**Version: `v0.2.7` — ultimate two-way Penguin casting.** macOS ↔ Nuxel two-way
casting is qualified at 720p30 over ZeroTier with authenticated DTLS-SRTP
transport, using the test-pattern video source plus native system playback
audio; the owner confirmed audible audio and visible video in both directions.
Nuxel full-output capture uses wlroots screencopy (SHM) with an optional DMA-BUF
export path (`NCAST_SCREEN_DMABUF=1`) at the capture boundary. End-to-end
zero-copy encode/render and the ScreenCaptureKit **screen** backend are
**deferred to v0.2.8** (both need more work than a patch on stock Nuxel / macOS);
the zero-copy GPU import is currently blocked by the Nuxel graphics profile,
which disables the GStreamer OpenGL plugin and V4L2 hardware codecs. Linux
RPM/DEB casting is implemented and qualified in automated tests. Windows, Android
and iOS packaging builds are produced by CI but were not physically cast-tested
in this qualification. See the honest status matrix below and
[docs/TWO-WAY-CASTING-QUALIFICATION-v0.2.7.md](docs/TWO-WAY-CASTING-QUALIFICATION-v0.2.7.md)
for the v0.2.8 backlog.

Ncast is an independent, local-first casting system. It owns device identity,
pairing, authenticated session negotiation and media transport, and it carries
real video and audio over DTLS-SRTP. It does **not** require Google Cast,
AirPlay, Miracast, a Google account, Google Play Services, or any mandatory cloud
service.

## What actually works in v0.2.4

- **Real native sender and receiver.** A send-only GStreamer `webrtcbin`
  pipeline encodes VP8 or H.264 video plus Opus audio; an independent
  receive-only pipeline depayloads, decodes and renders the result.
- **Real decoded media, not status text.** Automated tests require at least 100
  decoded video buffers, at least 10 genuinely pixel-changing frames and
  decoded Opus audio buffers at the receiver. The pixel-change hash ignores
  timing metadata, so a static image cannot fake motion.
- **Mutual authentication and pairing.** Fresh Ed25519-signed transcripts bind
  both identities, roles, version, session nonce, SDP and both DTLS
  fingerprints. First use requires a single-use 256-bit out-of-band pairing
  proof. Wrong secrets, untrusted identities, wrong fingerprints and explicit
  consent denial are rejected before media.
- **Functional Cast, Receive, Stop and consent controls.** The desktop GUI is
  wired to the same session engine as the CLI.
- **Linux RPM and Debian/Ubuntu `.deb` with the real engine.** Both packages
  install the complete native binary set and run the real receiver self-test:
  `ncast-recv --selftest --codec vp8` and `--codec h264`.
- **Ethernet/Wi-Fi/routed IP.** Connections are ordinary IPv4, IPv6 or hostname
  TCP endpoints; no broadcast, subnet or interface name is hardcoded.

## Maturity at a glance

| Area | Status | Evidence / limitation |
|---|---|---|
| VP8 + Opus native send/receive | **RUNTIME_PASS** | Independent processes decode ≥100 changing frames and Opus audio |
| H.264 + Opus native send/receive | **RUNTIME_PASS** | Same gate with `openh264enc`/`x264enc`/`avenc_h264` fallback |
| Video-only VP8 session | **RUNTIME_PASS** | Automated interop case |
| Pairing, mutual signatures, transcript binding | **RUNTIME_PASS** | Positive and negative automated cases |
| Consent denial / wrong token / wrong fingerprint | **RUNTIME_PASS** | Automated rejection cases |
| GUI Cast/Receive/Stop and live decoded video | **IMPLEMENTED / TESTED** | AppSink RGBA delivery test; GUI compiles and uses the real engine |
| Linux RPM x86_64 | **PACKAGE_BUILT / INSTALL_TESTED** | Extracted package passes native media self-test |
| Linux RPM arm64 / Nuxel RPM arm64 | **PACKAGE_BUILT in CI** | Physical device test `NEEDS_OWNER_TEST` |
| Linux DEB amd64 / arm64 | **PACKAGE_BUILT in CI** | Built in a Debian trixie container; physical test `NEEDS_OWNER_TEST` |
| Windows x86_64 installer | **PACKAGE_BUILT in CI** | GStreamer runtime bundling implemented; physical test `NEEDS_OWNER_TEST` |
| macOS arm64 / x86_64 DMG | **PACKAGE_BUILT in CI** | GStreamer and libnice bundling implemented; physical test `NEEDS_OWNER_TEST` |
| Android casting | **BLOCKED** | The current APK exposes identity/pairing preview only; no MediaProjection/WebRTC media engine yet |
| iOS preview | **PACKAGE_BUILT in CI** | Unsigned IPA/XCFramework expose identity and pairing only; no iOS media engine yet |
| Real screen capture | **NEEDS_OWNER_TEST** | PipeWire/X11 and Windows/macOS backends are selected at runtime; no display in CI |
| Native-to-browser receiver | **NOT IMPLEMENTED** | Browser lab exists but is not the production authenticated receiver |
| Adaptive bitrate / automatic reconnect | **NOT IMPLEMENTED** | Fixed bitrate; a new session can be started manually |
| ZeroTier / routed physical test | **NEEDS_OWNER_TEST** | No overlay peers available in the build environment |

`READY_FOR_OWNER_BETA_TEST` is claimed for the **Linux native casting core**, not
for every package. Android/iOS media, and physical Windows/macOS/Nuxel
qualification, are still incomplete.

The reusable build workflow **Build Ncast — Linux, Windows, macOS, iOS and Android** (`release-build.yml`) builds and verifies all targets in one run: Linux RPM x86_64/arm64, Linux DEB x86_64/arm64, Nuxel RPM arm64, Windows EXE x86_64, macOS arm64/x86_64 DMG, Android APK and iOS IPA/XCFramework. The tag-only `release.yml` workflow reuses that build and publishes the verified assets.

## Install (v0.2.7)

```sh
# Linux RPM x86_64 (Fedora and compatible)
sudo dnf install ./ncast-0.2.7-linux-rpm-x86_64.rpm

# Linux RPM arm64 (Fedora and compatible)
sudo dnf install ./ncast-0.2.7-linux-rpm-arm64.rpm

# Nuxel RPM arm64
sudo rpm -Uvh ./ncast-0.2.7-nuxel-arm64.rpm

# Linux DEB amd64 (Debian/Ubuntu)
sudo apt install ./ncast-0.2.7-linux-deb-amd64.deb

# Linux DEB arm64 (Debian/Ubuntu)
sudo apt install ./ncast-0.2.7-linux-deb-arm64.deb
```

Windows: run `ncast-0.2.7-windows-x86_64-setup.exe`.
macOS: open the matching `.dmg` and drag `Ncast.app` to Applications.
Android: `adb install ncast-0.2.7-android.apk` — **preview only**, casting is not
yet implemented.
iOS: `ncast-0.2.7-ios-arm64-unsigned.ipa` is an **unsigned preview**; sign it
with your own Apple Developer identity before installing. The reusable Rust core
is also shipped as `ncast-0.2.7-ios-xcframework.zip`.

`ncast-0.2.7-linux-rpm-x86_64.rpm` depends on the real GStreamer runtime:
`gstreamer1`, `gstreamer1-plugins-base`, `gstreamer1-plugins-good`,
`gstreamer1-plugins-bad-free`, `gstreamer1-plugin-openh264`,
`libnice-gstreamer1` and `pipewire-gstreamer` on RPM distributions; the
Debian/Ubuntu equivalents are declared in the package metadata.

The Linux DEB packages require a distribution with GStreamer 1.26 or newer
(Debian 13 trixie, Ubuntu 25.10 or newer). `ncast-0.2.7-linux-deb-amd64.deb` /
`ncast-0.2.7-linux-deb-arm64.deb` depend on
`gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`,
`gstreamer1.0-plugins-bad`, `gstreamer1.0-libav`, `gstreamer1.0-nice` and
`gstreamer1.0-pipewire`.

## First cast

On the receiver (Linux example):

```sh
ncast-app
# Receive tab → Start listening → copy the ncast://pair?... token
```

On the sender:

```sh
ncast-send --connect 192.168.1.20:47878 \
  --token 'ncast://pair?...' \
  --codec vp8 --audio test --seconds 30
```

The in-window GUI performs the same operation: paste the token, choose the
source (test pattern or screen), codec and audio, and press **Cast**. The
receiver shows a consent prompt; no SDP is exchanged until you accept.

Use `--audio test` for qualification and `--audio mic` for real microphone
audio. Use `--source screen` for real screen capture (requires PipeWire/X11 on
Linux, Graphics Capture on Windows, or ScreenCaptureKit support on macOS).

**There is no system-wide cast icon in this release.** Ncast is not registered
as a Chromecast/AirPlay target, and the cast button inside YouTube, VLC or a
browser video player speaks a different protocol. Start the Ncast receiver, then
press Cast in the Ncast app (or run `ncast-send`). You do not need to press both
Send and Receive on the same machine: one device casts and the other receives.

## Verify the native media path

```sh
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

A pass prints at least `video_buffers=100`, genuinely changing frames and audio
buffers.

## Security and privacy

- Ed25519 device identities persist in an OS-private directory with atomic
  `0600` writes (Unix) and app-private storage (Android/iOS).
- Pairing uses a 256-bit single-use secret, fresh challenges from both parties
  and an HMAC proof bound to both identities. Identity possession is proven by
  a separate Ed25519 signature.
- The final transcript binds both identities, roles, version, session, offer,
  answer and both DTLS fingerprints before a session is declared ready.
- Media is encrypted with DTLS-SRTP.
- **Known limitation:** the TCP signaling stream itself is authenticated and
  replay-protected but is not yet wrapped in TLS. An on-path observer can see
  SDP/ICE metadata, but cannot forge, replay or alter signaling without failing
  the Ed25519 transcript checks. TLS transport hardening remains a release
  gate for non-beta use.

See [docs/SECURITY.md](docs/SECURITY.md) and
[docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

## Architecture

The shared Rust core is `ncast-core`, `ncast-security`, `ncast-discovery`,
`ncast-transport`, `ncast-media` and `ncast-session`. `ncast-app` is the desktop
control plane, `ncast-send`/`ncast-recv` are the native CLI sender/receiver,
`ncast-android` is the Android JNI bridge and `ncast-ios` is the iOS C FFI
bridge. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Building and testing

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build -p ncast-recv -p ncast-send
python3 tools/native_interop.py
```

The interop harness launches two independent processes, performs the
authenticated handshake, and requires real decoded video/audio. It also proves
that wrong pairing secrets, untrusted identities, wrong fingerprints and
consent denial are rejected.

Per-platform instructions: [Linux RPM/DEB](docs/BUILD-LINUX.md) ·
[Nuxel](docs/BUILD-NUXEL.md) · [Windows](docs/BUILD-WINDOWS.md) ·
[macOS](docs/BUILD-MACOS.md) · [Android](docs/BUILD-ANDROID.md) ·
[iOS](docs/BUILD-IOS.md).

## Documentation

- [Full test plan and maturity assessment](testing.md)
- [Central documentation](docs/DOCUMENTATION.md)
- [Owner test guide](docs/OWNER-TEST-v0.2.4.md)
- [Architecture and diagrams](docs/ARCHITECTURE.md)
- [Installation](docs/INSTALLATION.md)
- [Interoperability matrix](docs/INTEROPERABILITY-MATRIX.md)
- [Release engineering](docs/RELEASE-ENGINEERING.md)
- [Security](docs/SECURITY.md) · [Threat model](docs/THREAT-MODEL.md)
- [Signing](docs/SIGNING.md) · [Troubleshooting](docs/TROUBLESHOOTING.md)
- [First-cast audit](docs/FIRST-CAST-AUDIT.md) · [Issue log](docs/FIRST-CAST-ISSUES.md)

## Known limitations

- Android media capture/WebRTC and iOS media capture/WebRTC are not implemented.
- Screen capture, microphone capture and physical multi-device interoperability
  require owner hardware testing; the build environment has no display.
- Windows/macOS runtime bundling is implemented and self-tested in CI but not
  physically tested on every OS version.
- The browser receiver and adaptive-bitrate/automatic-reconnect features are not
  complete.
- Packages are self-signed, development-signed or ad-hoc signed unless release
  signing credentials are supplied; Gatekeeper/SmartScreen may warn. The iOS
  IPA is unsigned by design and must be signed by the user.

## License

Ncast is distributed under a proprietary, all-rights-reserved license
(`UNLICENSED`). See [LICENSE](LICENSE). Third-party dependencies retain their own
licenses.
