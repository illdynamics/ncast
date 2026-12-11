# Build — macOS ARM64 / Intel

## Prerequisites

- Rust stable with the target architecture.
- Apple Silicon: Homebrew packages
  `gstreamer libnice libnice-gstreamer pkg-config dylibbundler`.
- Intel / deterministic CI: the official universal GStreamer
  `1.26.11` runtime and development `.pkg` files, plus Homebrew
  `pkg-config dylibbundler`. Point
  `NCAST_MACOS_GSTREAMER_ROOT` at
  `/Library/Frameworks/GStreamer.framework/Versions/1.0`; the universal
  framework contains the WebRTC, libnice, VP8, Opus and H.264 plugins.

## Build

```sh
rustup target add aarch64-apple-darwin   # Apple Silicon
rustup target add x86_64-apple-darwin    # Intel
packaging/macos/build-dmg.sh arm64
# Intel with the official universal framework (works on either host):
NCAST_MACOS_GSTREAMER_ROOT=/Library/Frameworks/GStreamer.framework/Versions/1.0 \
  packaging/macos/build-dmg.sh x86_64
```

Homebrew GStreamer dylibs are architecture-specific, so Homebrew mode must run
on a matching host. The official universal framework mode can cross-build the
x86_64 DMG on an Apple Silicon host. CI uses `macos-latest` (arm64, Homebrew)
and `macos-26-intel` (x86_64, SHA256-verified official universal framework) so
the Intel build does not depend on a Homebrew source build.

## Bundling

`build-dmg.sh`:

1. Builds `Ncast.app` with the GUI, sender, receiver, daemon and control CLI.
2. Copies GStreamer plugin dylibs into `Contents/Resources/gstreamer-1.0`.
3. Copies `gst-plugin-scanner` and verifies that WebRTC, libnice, VP8, Opus and
   an H.264 encoder plugin are present.
4. Runs `dylibbundler` on every executable, plugin and the scanner, placing
   dependencies in `Contents/Frameworks`.
5. Removes duplicate `LC_RPATH` entries from executables, plugins, the scanner
   and Frameworks dylibs, then normalizes plugin install names.
6. Ad-hoc signs the bundle (or uses `MACOS_SIGNING_IDENTITY` when supplied).
7. Runs the packaged VP8 and H.264 self-tests.
8. Creates the DMG.

The GUI and CLI tools set `GST_PLUGIN_PATH` and `GST_PLUGIN_SCANNER` relative to
the bundle before initializing GStreamer.

## Permissions

Add Screen Recording and Microphone permissions in System Settings → Privacy &
Security. The app declares usage strings in `Info.plist`.

Physical install and capture is an owner test. The CI build is display-less, but
the bundled headless self-test still exercises the real WebRTC/VP8/H.264/Opus
decode path.
