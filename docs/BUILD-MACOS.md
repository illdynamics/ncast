# Building Ncast on macOS

Build instructions for the v0.2.1 development candidate. The filenames are expected outputs; successful packaging and runtime qualification must be verified separately.

## Prerequisites

- macOS with the Rust target for your architecture:
  - Apple Silicon: `aarch64-apple-darwin`
  - Intel: `x86_64-apple-darwin`

## Build

```sh
./packaging/macos/build-dmg.sh arm64     # or x86_64
```

The script builds `ncast-app`, assembles `Ncast.app` with `Info.plist`, the `Ncast.icns` icon, and privacy usage descriptions, ad-hoc signs the bundle when no Developer ID is present, and creates a DMG with an Applications folder shortcut.

Artifacts: `dist/ncast-0.2.1-macos-arm64.dmg` and `dist/ncast-0.2.1-macos-x86_64.dmg`.

Minimum supported macOS for this build is 13.0 (declared in `Info.plist`). Intel builds target `macos-13` runners and do not claim support for every historical Intel Mac.

## Signing and notarization

See `docs/SIGNING.md`. Without Apple credentials the DMG is ad-hoc/unsigned and Gatekeeper will warn.
