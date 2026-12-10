# Ncast Installation

The commands below refer to the published v0.1.0 artifacts. v0.2.1 is an unreleased candidate; after qualification use the v0.2.1 filenames and the owner-test guide. Do not treat package availability as working casting.

Release artifacts are published at <https://github.com/illdynamics/ncast/releases/latest>.

## Fedora Linux

```sh
# x86_64
sudo dnf install ./ncast-0.1.0-fedora-x86_64.rpm

# ARM64
sudo dnf install ./ncast-0.1.0-fedora-aarch64.rpm
```

Launch with `ncast-app` (or the application menu entry). Uninstall with `sudo dnf remove ncast`.

## Nuxel

```sh
sudo rpm -Uvh ./ncast-0.1.0-nuxel-aarch64.rpm
```

Launch from the Nuxel launcher. Uninstall with `sudo rpm -e ncast`.

## Windows

Run `ncast-0.1.0-windows-x86_64-setup.exe`. The installer adds a Start Menu shortcut, an optional desktop shortcut, and an uninstall entry. If SmartScreen warns, that is expected for an unsigned installer; see `docs/SIGNING.md`.

## macOS

Open `ncast-0.1.0-macos-arm64.dmg` (Apple Silicon) or `ncast-0.1.0-macos-x86_64.dmg` (Intel), drag `Ncast.app` into Applications, then open it. Gatekeeper will warn for an unsigned/ad-hoc-signed build; see `docs/SIGNING.md`.

## Android

Install `ncast-0.1.0-android.apk` with `adb install` or by opening the APK and allowing "install unknown apps". This is a development-signed build; see `docs/SIGNING.md`.
