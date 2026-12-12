# Installation — Ncast v0.2.6

The v0.2.6 artifacts are built by the release workflow and published from the `v0.2.6` tag. Two-way casting between macOS and Nuxel is documented in [TWO-WAY-CASTING-QUALIFICATION.md](TWO-WAY-CASTING-QUALIFICATION.md); install the matching package for each platform.

All release artifacts are built by the reusable
**Build Ncast — Linux, Windows, macOS, iOS and Android** workflow
(`release-build.yml`) and published from the tag-only `release.yml` workflow.
Every download is covered by `SHA256SUMS` and `release-manifest.json`.

## Requirements

- Linux casting: a distribution with GStreamer 1.26 or newer.
  Debian 13 (trixie) / Ubuntu 25.10 or newer is recommended for the DEB
  packages; use a Fedora release or compatible distribution providing GStreamer 1.26+ for RPM packages.
- A LAN, Wi-Fi, routed private network or ZeroTier path between the sender and
  receiver. No cloud account is required.
- The receiver must be able to open the chosen TCP signaling port (default
  `47878`) and the negotiated UDP media ports.

## Linux RPM (x86_64 / arm64)

```sh
# x86_64
sudo dnf install ./ncast-0.2.6-linux-rpm-x86_64.rpm

# arm64
sudo dnf install ./ncast-0.2.6-linux-rpm-arm64.rpm
```

The RPM pulls the real GStreamer runtime:
`gstreamer1`, `gstreamer1-plugins-base`, `gstreamer1-plugins-good`,
`gstreamer1-plugins-bad-free`, `gstreamer1-plugin-openh264`,
`libnice-gstreamer1` and `pipewire-gstreamer`.

The current RPM declares an OpenH264 package dependency; enable the appropriate
repository before installation. The media engine may select other H.264
encoders where supported, but this does not remove the RPM dependency.

## Linux DEB (amd64 / arm64)

```sh
# amd64 / x86_64
sudo apt install ./ncast-0.2.6-linux-deb-amd64.deb

# arm64
sudo apt install ./ncast-0.2.6-linux-deb-arm64.deb
```

The packages target Debian 13 (trixie), Ubuntu 25.10 or newer, or another
Debian-based distribution with GStreamer 1.26 or newer. They declare
`libgstreamer1.0-0`, `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`,
`gstreamer1.0-plugins-bad`, `gstreamer1.0-libav`, `gstreamer1.0-nice`,
`gstreamer1.0-tools` and the GUI/Wayland/X11 libraries. `gstreamer1.0-pipewire`
is recommended rather than required.

## Nuxel RPM arm64

```sh
sudo rpm -Uvh ./ncast-0.2.6-nuxel-arm64.rpm
```

The Nuxel package contains the same native engine and does not require Android
userspace components. Runtime GStreamer package names depend on the Nuxel image;
verify them on the device. This is the only package aimed at the mobile Nuxel
OS; the other Linux packages are desktop packages.

## Installed binaries

All Linux packages install:

- `ncast-app` — desktop GUI
- `ncast-send` — native sender
- `ncast-recv` — native receiver / self-test
- `ncastd` — optional local identity/pairing daemon
- `ncastctl` — daemon control client

Launch the GUI from the application menu or `ncast-app`.

## Windows x86_64

Run `ncast-0.2.6-windows-x86_64-setup.exe`. The installer bundles the GStreamer
runtime and plugins. It installs to `%PROGRAMFILES64%\Ncast`.

Windows may show a SmartScreen warning because the installer is not
Authenticode-signed unless release signing credentials are supplied.

## macOS arm64 / x86_64

Open `ncast-0.2.6-macos-arm64.dmg` or `ncast-0.2.6-macos-x86_64.dmg`, drag
`Ncast.app` to Applications, then launch it and grant Screen Recording and
Microphone permissions when prompted. The bundle includes the GStreamer runtime,
plugins, the `libnice` plugin and the CLI tools already; Homebrew is **not**
required on the target machine.

The app is ad-hoc signed unless a Developer ID is supplied. Right-click → Open
may be required the first time.

## Android APK (preview)

```sh
adb install ncast-0.2.6-android.apk
```

**The current APK is a preview**: it exposes persistent identity and pairing
token preview, but MediaProjection/WebRTC casting is not implemented. Do not
rely on it for casting.

## iOS (preview)

`ncast-0.2.6-ios-arm64-unsigned.ipa` is an unsigned preview build. Sign it with
your own Apple Developer identity and provisioning profile, then install with
Xcode, Apple Configurator or your MDM. The IPA uses the shared Rust
identity/pairing core; native iOS WebRTC media capture is not implemented yet.
Developers can integrate `ncast-0.2.6-ios-xcframework.zip` directly.

## Verify the installation

```sh
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

Expected: both commands exit successfully and report decoded video/audio buffer
counts. The packaged self-tests exercise the same GStreamer runtime that the GUI
and CLI use.

## Pair and cast

On the receiver:

```sh
ncast-app
# Receive tab → Start listening → copy the ncast://pair?... token
```

On the sender:

```sh
ncast-send --connect RECEIVER:47878 --token 'ncast://pair?...' \
  --codec vp8 --audio test --seconds 30
```

See [OWNER-TEST-v0.2.4.md](OWNER-TEST-v0.2.4.md) for the full physical test
procedure and [TROUBLESHOOTING.md](TROUBLESHOOTING.md) for common failures.
