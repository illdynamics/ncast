# Build — macOS ARM64 / Intel

## Prerequisites

- Rust stable with the target architecture.
- Homebrew GStreamer (`gstreamer`), `libnice`, `pkg-config` and `dylibbundler`.

## Build

```sh
rustup target add aarch64-apple-darwin   # Apple Silicon
rustup target add x86_64-apple-darwin    # Intel
packaging/macos/build-dmg.sh arm64
# or on an Intel host:
packaging/macos/build-dmg.sh x86_64
```

The build must run on a matching architecture because the Homebrew GStreamer
dylibs are architecture-specific. CI uses `macos-latest` (arm64) and
`macos-26-intel` (Intel).

## Bundling

`build-dmg.sh`:

1. Builds `ncast-app`, `ncast-recv`, `ncast-send`, `ncastd` and `ncastctl` for
   the requested target.
2. Copies every GStreamer plugin dylib it can find into
   `Contents/Resources/gstreamer-1.0` and the plugin scanner into
   `Contents/Resources`.
3. Runs `dylibbundler` with `-s` for every Homebrew `lib/` and
   `lib/gstreamer-1.0/` directory. This is what fixes the old
   `libgstaudio-1.0.0.dylib does not exist. Try again` prompt loop.
4. Fails if required plugins (`webrtcbin`, VP8, Opus, H.264 encoder) are
   missing, or if any Homebrew path remains in `otool -L` output.
5. Ad-hoc signs the bundle (or uses `MACOS_SIGNING_IDENTITY` when supplied).
6. Runs `Ncast.app/Contents/MacOS/ncast-recv --selftest --codec vp8` and
   `--codec h264` against the bundled runtime.
7. Creates the DMG.

The app sets `GST_PLUGIN_PATH` and `GST_PLUGIN_SCANNER` relative to the bundle.
The CLI binaries use the same helper.

## H.264

Ncast prefers `openh264enc`, then `x264enc`, then `avenc_h264`. Homebrew's
GStreamer monorepo usually provides x264 or libav, so H.264 works even when the
OpenH264 plugin is absent.

## Permissions

Add Screen Recording and Microphone permissions in System Settings → Privacy &
Security. The app declares usage strings in `Info.plist`.

Physical install and capture is an owner test. The CI build is display-less, but
the bundled headless self-test still exercises the real WebRTC/VP8/H.264/Opus
decode path.
