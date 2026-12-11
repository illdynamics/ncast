# Build — iOS preview

The iOS target is a preview with the same scope as the Android preview: it uses
the shared Rust identity/pairing core from `ncast-ios`, but it does not yet link
a WebRTC media backend. It can create an identity, show its fingerprint, create
pairing tokens and parse pairing tokens.

## Requirements

- macOS with Xcode and the iOS SDK.
- Rust targets `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
- `xcodegen` (`brew install xcodegen`).

## Build

```sh
packaging/ios/build-ios.sh
```

The script:

1. Builds `ncast-ios` as a static library for device and simulator.
2. Creates `ios/NcastCore.xcframework`.
3. Generates `ios/Ncast.xcodeproj` from `ios/project.yml`.
4. Builds `Ncast.app` for `iphoneos` arm64 with code signing disabled.
5. Packages `dist/ncast-0.2.4-ios-arm64-unsigned.ipa`.
6. Packages `dist/ncast-0.2.4-ios-xcframework.zip` for app developers.

## Signing and installation

CI has no Apple provisioning profile, so the IPA is unsigned. Sign it with your
own Developer identity/provisioning profile before installing:

```sh
# Illustrative; use Xcode's signing UI or your normal signing pipeline.
codesign --force --sign "Apple Development: ..." Payload/Ncast.app
```

## Scope and next steps

The preview intentionally does not claim casting. A functional iOS receiver or
sender needs a native WebRTC/GStreamer media backend, screen/broadcast capture
and the same authenticated `ncast-session` handshake. The XCFramework already
provides the shared identity/pairing primitives on which that work builds.
