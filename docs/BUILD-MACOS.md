# Build — macOS ARM64 / Intel

## Prerequisites

- Rust stable with the target architecture.
- Homebrew packages:
  `gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav pkg-config dylibbundler`.

## Build

```sh
rustup target add aarch64-apple-darwin   # Apple Silicon
rustup target add x86_64-apple-darwin    # Intel
cargo build --release --locked -p ncast-app --target aarch64-apple-darwin
packaging/macos/build-dmg.sh arm64
```

On an Intel host, use `x86_64` and `build-dmg.sh x86_64`. The build must run on
a matching architecture because the GStreamer dylibs are architecture-specific.

## Bundling

`build-dmg.sh`:

1. Builds `Ncast.app`.
2. Copies GStreamer plugin dylibs into `Contents/Resources/gstreamer-1.0`.
3. Copies `gst-plugin-scanner`.
4. Runs `dylibbundler` on the executable and plugins, placing dependencies in
   `Contents/Frameworks`.
5. Ad-hoc signs the bundle (or uses `MACOS_SIGNING_IDENTITY` when supplied).
6. Creates the DMG.

The app sets `GST_PLUGIN_PATH` and `GST_PLUGIN_SCANNER` relative to the bundle.

## Permissions

Add Screen Recording and Microphone permissions in System Settings → Privacy &
Security. The app declares usage strings in `Info.plist`.

Physical packet capture/install is an owner test. The build environment cannot
run macOS.
