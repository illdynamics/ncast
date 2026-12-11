# Installation — Ncast v0.2.3

## Fedora x86_64 / aarch64

```sh
sudo dnf install ./ncast-0.2.3-fedora-x86_64.rpm
```

The package pulls the real GStreamer runtime:
`gstreamer1`, `gstreamer1-plugins-base`, `gstreamer1-plugins-good`,
`gstreamer1-plugins-bad-free`, `gstreamer1-plugin-openh264`,
`libnice-gstreamer1` and `pipewire-gstreamer`.

On distributions where `gstreamer1-plugin-openh264` is not enabled, VP8 works
without it; H.264 requires the OpenH264 GStreamer plugin.

Installed binaries:

- `ncast-app` — desktop GUI
- `ncast-send` — native sender
- `ncast-recv` — native receiver / self-test
- `ncastd` — optional local identity/pairing daemon
- `ncastctl` — daemon control client

Launch the GUI from the application menu or `ncast-app`.

## Debian / Ubuntu (amd64 / arm64)

```sh
sudo apt install ./ncast-0.2.3-debian-amd64.deb
# or on ARM64:
sudo apt install ./ncast-0.2.3-debian-arm64.deb
```

The package targets Debian 13 (trixie), Ubuntu 25.10 or newer, or another
Debian-based distribution with GStreamer 1.26 or newer. It pulls the real
GStreamer runtime: `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`,
`gstreamer1.0-plugins-bad`, `gstreamer1.0-libav`, `gstreamer1.0-nice` and
`gstreamer1.0-pipewire`. H.264 encoding/decoding requires the OpenH264/Libav
GStreamer plugins available through those packages; VP8 works without them.

The `.deb` installs the same binaries as the Fedora RPM:

- `ncast-app` — desktop GUI
- `ncast-send` — native sender
- `ncast-recv` — native receiver / self-test
- `ncastd` — optional local identity/pairing daemon
- `ncastctl` — daemon control client

## Nuxel ARM64

```sh
sudo rpm -Uvh ./ncast-0.2.3-nuxel-aarch64.rpm
```

The Nuxel package contains the same native engine and does not require Android
userspace components. Runtime GStreamer package names depend on the Nuxel image;
verify them on the device.

## Windows x86_64

Run `ncast-0.2.3-windows-x86_64-setup.exe`. The installer bundles the GStreamer
runtime and plugins. It installs to `%PROGRAMFILES64%\Ncast`.

Windows may show a SmartScreen warning because the installer is not
Authenticode-signed unless release signing credentials are supplied.

## macOS ARM64 / Intel

Open `ncast-0.2.3-macos-arm64.dmg` or `ncast-0.2.3-macos-x86_64.dmg`, drag
`Ncast.app` to Applications, then launch it and grant Screen Recording and
Microphone permissions when prompted.

The app is ad-hoc signed unless a Developer ID is supplied. Right-click → Open
may be required the first time.

## Android

```sh
adb install ncast-0.2.3-android.apk
```

**The current APK is a preview**: it exposes persistent identity and pairing
token preview, but MediaProjection/WebRTC casting is not implemented. Do not
rely on it for casting.

## Verify the installation

```sh
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

Expected: `selftest ok` with at least 100 decoded video buffers, pixel-changing
frames and audio buffers.

## First pairing

Receiver:

```sh
ncast-app
# Receive → Start listening → copy the ncast://pair?... token
```

Sender:

```sh
ncast-send --connect RECEIVER_IP:47878 --token 'ncast://pair?...' \
  --codec vp8 --audio test --seconds 30
```

The receiver must accept the consent request before media is negotiated. The
sender's identity is stored after the first successful pairing; later sessions
can use `--expect <receiver-fingerprint>` without a token.

## Uninstall / rollback

Fedora:

```sh
sudo dnf remove ncast
```

Debian/Ubuntu:

```sh
sudo apt remove ncast
```

Windows: Settings → Apps → Ncast → Uninstall.
macOS: move `Ncast.app` to Trash.
Android: uninstall the app. Identity data is in app-private storage and is
removed with the app unless the platform preserves it.

User data lives in `~/.ncast` on Linux, `~/Library/Application Support/Ncast`
on macOS, `%APPDATA%\Ncast` on Windows, and app-private storage on Android.
Removing that directory resets identity and trust. Pairing must be repeated
after identity reset.
