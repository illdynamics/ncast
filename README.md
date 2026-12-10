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

**Development version: `v0.2.1`** — first-cast beta candidate, not yet released or functionally qualified. **Latest published release: `v0.1.0`** — build-qualified only. See [release repair status](docs/RELEASE-REPAIR-v0.2.1.md).

Ncast is an independent, local-first casting protocol and application suite. It owns device identity, discovery, pairing, session negotiation and control, and it carries media over standard encrypted transports. It does **not** require Google Cast, AirPlay, Miracast, a Google account, or any mandatory cloud service.

> **Download:** <https://github.com/illdynamics/ncast/releases/latest>

## What Ncast is

- **One shared protocol** across Linux, Windows, macOS and Android (`ncast.control.v1`, deterministic CBOR, WebRTC media transport).
- **Local-first networking** over Ethernet, Wi-Fi, routed private networks and ZeroTier. IPv4 and IPv6.
- **Secure by default** — Ed25519 device identities, single-use pairing tokens, persistent trust records, explicit receiver consent, and permission-gated capture. Discovery is never treated as authentication.
- **No mandatory cloud.** Ncast talks device-to-device on your own networks.

## Current implementation status

| Area | Status |
|---|---|
| Wire protocol, deterministic CBOR, session state machine | Implemented and tested |
| Device identity, pairing, trust store | Implemented and tested |
| Discovery (interface enumeration, DNS-SD) | Implemented; active mDNS browsing is a roadmap item |
| Desktop GUI (`ncast-app`) | Implemented on Linux/Windows/macOS: cast/receive configuration, identity, token preview/validation, trusted-device management, status |
| Native media sender path (GStreamer `webrtcbin`) | Implemented and self-tested |
| Native two-peer WebRTC receive decode | Blocked in this sandbox (see `docs/STATUS.md`) |
| Screen/microphone/system-audio capture | Permission-gated platform backends are the next milestone; **not yet wired** in this build |
| Physical LAN/WLAN/ZeroTier/browser interoperability | `NEEDS_OWNER_TEST` |

Never treat compilation or packaging as proof of working screen mirroring. The exact qualification status of every platform is recorded in `docs/INTEROPERABILITY-MATRIX.md`.

## Platform package targets (v0.1.0 build evidence)

| Platform | Architecture | Package | Qualification |
|---|---|---|---|
| Fedora Linux | x86_64 | `.rpm` | Package built and verified locally |
| Fedora Linux | aarch64 | `.rpm` | Built in CI (ARM runner) |
| Nuxel (native mobile Linux) | aarch64 | `.rpm` | Dedicated package, built in CI |
| Microsoft Windows | x86_64 | `.exe` (NSIS installer) | Built in CI |
| Apple macOS | Apple Silicon (arm64) | `.dmg` | Built in CI |
| Apple macOS | Intel (x86_64) | `.dmg` | Built in CI |
| Android | arm64-v8a (+ armv7/x86_64) | `.apk` | Development-signed APK built in CI |

These are v0.1.0 build results, not v0.2.1 installation or runtime results. v0.2.1 packages must pass fresh CI and functional qualification.

## Install

See [docs/INSTALLATION.md](docs/INSTALLATION.md). These example filenames refer to the published v0.1.0 artifacts until v0.2.1 is released.

- **Fedora x86_64:** `sudo dnf install ./ncast-0.1.0-fedora-x86_64.rpm`
- **Fedora ARM64:** `sudo dnf install ./ncast-0.1.0-fedora-aarch64.rpm`
- **Nuxel:** `sudo rpm -Uvh ./ncast-0.1.0-nuxel-aarch64.rpm`
- **Windows:** run `ncast-0.1.0-windows-x86_64-setup.exe`
- **macOS:** open `ncast-0.1.0-macos-arm64.dmg` or `ncast-0.1.0-macos-x86_64.dmg`, drag `Ncast.app` to Applications
- **Android:** install `ncast-0.1.0-android.apk` (development signing; see `docs/SIGNING.md`)

## Current GUI preview (not a casting session)

1. Install the package for your platform.
2. Launch **Ncast**.
3. Choose **Cast** (sender) or **Receive** (receiver).
4. On the receiver, generate a pairing token and share it out-of-band with the sender.
5. On the v0.2.1 sender, validate the token format under **Devices**. No network authentication occurs yet and no trust is granted.
6. Review and revoke trusted devices any time under **Devices**.

The GUI is not yet connected to a network/media session. Real casting and OS-consented capture are mandatory gates for the upcoming beta.

## Security and privacy

Ncast never silently captures the screen, microphone, or system audio. Discovery data is untrusted. Unauthenticated peers cannot receive screen contents. No hardcoded credentials, ZeroTier addresses, or private keys exist in the repository. See [docs/SECURITY.md](docs/SECURITY.md) and [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

## Architecture

A shared Rust protocol core (`ncast-core`, `ncast-security`, `ncast-transport`, `ncast-discovery`) is reused by every platform. The desktop application (`ncast-app`) and the Android JNI bridge (`ncast-android`) sit on top of that core. Platform-specific capture, media, permission, and packaging backends are kept separate. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Documentation

- [Central documentation](docs/DOCUMENTATION.md)
- [Architecture and diagrams](docs/ARCHITECTURE.md)
- [Cross-platform architecture](docs/CROSS-PLATFORM-ARCHITECTURE.md)
- [Installation](docs/INSTALLATION.md)
- [Interoperability matrix](docs/INTEROPERABILITY-MATRIX.md)
- [Release engineering](docs/RELEASE-ENGINEERING.md)
- [Security](docs/SECURITY.md) · [Threat model](docs/THREAT-MODEL.md)
- [Signing](docs/SIGNING.md) · [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Build: Linux](docs/BUILD-LINUX.md) · [Nuxel](docs/BUILD-NUXEL.md) · [Windows](docs/BUILD-WINDOWS.md) · [macOS](docs/BUILD-MACOS.md) · [Android](docs/BUILD-ANDROID.md)
- [Wire specification](spec/ncast-wire-v1.0.md)

## Building from source

Prerequisites: Rust stable, Python 3.10+, Node 20, and (for the native media path) GStreamer 1.26 with `webrtcbin`/`libnice`.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release -p ncast-app
```

Per-platform build instructions are in `docs/BUILD-*.md`.

## Contributing

Ncast is a small, independent project. Open an issue or pull request; keep the shared protocol interoperable, keep capture permission-gated, and do not introduce mandatory cloud or proprietary casting dependencies.

## License

Ncast is distributed under a proprietary, all-rights-reserved license (`UNLICENSED`). See [LICENSE](LICENSE). Third-party dependencies retain their own licenses; redistributable runtime notices are documented in [docs/RELEASE-ENGINEERING.md](docs/RELEASE-ENGINEERING.md).

## Known limitations

- Screen/microphone capture backends are not yet wired in this cross-platform beta.
- Native two-peer WebRTC receive decode is blocked in this environment.
- No Apple Developer ID, Windows Authenticode, or Android release key is configured, so packages are unsigned/development-signed and Gatekeeper/SmartScreen may warn.
- Android TV is not yet qualified as a separate layout/remote-control target.
- See [docs/STATUS.md](docs/STATUS.md) and [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).
