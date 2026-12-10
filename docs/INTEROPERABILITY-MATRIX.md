# Ncast Interoperability Matrix

Status vocabulary:

- `COMPILED` — source compiles for the target.
- `PACKAGE_BUILT` — installer/package artifact generated.
- `INSTALL_TESTED` — package installed in a clean environment.
- `APPLICATION_STARTED` — application launched.
- `AUTOMATED_INTEROP_PASS` — automated two-peer protocol test passed.
- `PHYSICAL_DEVICE_PASS` — passed on real hardware.
- `BLOCKED` — a known blocker prevents the check.
- `NOT_TESTED` — not exercised in this environment.

Compilation or packaging is never reported as successful screen mirroring.

## Package matrix (historical v0.1.0 build evidence)

The v0.2.1 candidate requires fresh package builds, installation and end-to-end software qualification. No v0.2.1 physical or runtime pass is claimed.

| Platform | Architecture | Status |
|---|---|---|
| Fedora Linux | x86_64 | `PACKAGE_BUILT`, `INSTALL_TESTED` locally (binary verified: valid stripped x86_64 ELF, no missing shared libraries) |
| Fedora Linux | aarch64 | `COMPILED`/`PACKAGE_BUILT` in CI (ARM runner) |
| Nuxel | aarch64 | `PACKAGE_BUILT` in CI; physical device `NOT_TESTED` |
| Windows | x86_64 | `PACKAGE_BUILT` in CI; `INSTALL_TESTED` `NOT_TESTED` |
| macOS Apple Silicon | arm64 | `PACKAGE_BUILT` in CI; `INSTALL_TESTED` `NOT_TESTED` |
| macOS Intel | x86_64 | `PACKAGE_BUILT` in CI; `INSTALL_TESTED` `NOT_TESTED` |
| Android | arm64-v8a (+ armv7/x86_64) | `PACKAGE_BUILT` in CI (development-signed); `INSTALL_TESTED` `NOT_TESTED` |

## Protocol interoperability pairs

Each pair requires discovery or manual connection, pairing, authentication, receiver consent, capability negotiation, decoding, termination, reconnection and unauthorized-peer rejection. All pairs are currently `NOT_TESTED` (or `BLOCKED` where the native receive decode is blocked). Automated loopback of the control plane and the sender media path pass; real two-machine and cross-platform casting is the remaining qualification work.

| Sender | Receiver | Status |
|---|---|---|
| Fedora | Fedora | `NOT_TESTED` (control plane tested; media receive blocked in sandbox) |
| Fedora | Windows | `NOT_TESTED` |
| Fedora | macOS | `NOT_TESTED` |
| Fedora | Android | `NOT_TESTED` |
| Fedora | Nuxel | `NOT_TESTED` |
| Windows | Fedora/macOS/Android | `NOT_TESTED` |
| macOS | Fedora/Windows/Android | `NOT_TESTED` |
| Android | Fedora/Windows/macOS/Android | `NOT_TESTED` |
| Nuxel | Fedora/Windows/macOS/Android | `NOT_TESTED` |
| Any native | browser receiver | `NOT_TESTED` |

## Network coverage

Ethernet LAN, Wi-Fi WLAN, IPv4, IPv6, manual IP, routed networks, ZeroTier, network loss/jitter and interface-change behavior are all `NOT_TESTED` on physical hardware in this environment. The shared protocol has no subnet or interface hardcoding, which is verified by unit tests.

## Honest summary

The control plane, wire protocol, identity/pairing, discovery primitives and sender media path are compiled and tested. The cross-platform packages are generated. Real multi-device casting, capture, hardware acceleration and physical-device qualification remain open and must not be implied by the package build status.
