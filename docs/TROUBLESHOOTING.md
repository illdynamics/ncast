# Ncast Troubleshooting

## Build: missing X11/Wayland development libraries

Install the GUI development packages listed in `docs/BUILD-LINUX.md`.

## RPM build: "Failed build dependencies"

Install the listed `BuildRequires` (Rust, C++, X11/Wayland/EGL `-devel` packages) or use the provided containerized CI workflow.

## macOS Gatekeeper warning

The DMG is ad-hoc signed because no Apple Developer ID is configured. Right-click → Open the first time, or follow `docs/SIGNING.md` to sign and notarize.

## Windows SmartScreen warning

The installer is unsigned. Click "More info" → "Run anyway", or sign the binaries (`docs/SIGNING.md`).

## Android install blocked

Enable "install unknown apps" for the browser/file manager. The APK is development-signed; do not expect Play Protect approval.

## Application starts but no devices appear

Active mDNS browsing is not yet wired in this release. Use manual IP/host entry for now, and confirm both devices are on the same reachable network (or ZeroTier).

## Media self-test / receive decode

The native sender encode path is verified. The two-peer WebRTC receive decode is blocked in this sandbox; see `docs/STATUS.md` for the exact reproduction.
