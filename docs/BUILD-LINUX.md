# Build — Linux desktop (RPM and DEB, x86_64 / arm64)

Ncast ships two desktop Linux package formats. Both use the same native engine
and the same five binaries (`ncast-app`, `ncastd`, `ncastctl`, `ncast-recv`,
`ncast-send`). The Nuxel package is separate; see [BUILD-NUXEL.md](BUILD-NUXEL.md).

## Dependencies (Fedora RPM build)

```sh
sudo dnf install git rust cargo gcc-c++ make rpm-build \
  libX11-devel libXcursor-devel libXrandr-devel libXinerama-devel \
  libXi-devel libxkbcommon-devel wayland-devel \
  mesa-libGL-devel mesa-libEGL-devel \
  glib2-devel gstreamer1-devel gstreamer1-plugins-base-devel \
  gstreamer1-plugins-bad-free-devel pkgconf-pkg-config \
  gstreamer1-plugins-good gstreamer1-plugins-bad-free \
  gstreamer1-plugin-openh264 libnice-gstreamer1 pipewire-gstreamer
```

## Dependencies (Debian/Ubuntu DEB build)

```sh
sudo apt install build-essential pkg-config \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  libgstreamer-plugins-extra1.0-dev libgstreamer-plugins-bad1.0-dev \
  libnice-dev libxkbcommon-dev libx11-dev libxrandr-dev libxinerama-dev \
  libxcursor-dev libxi-dev libgl1-mesa-dev libwayland-dev \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-nice \
  gstreamer1.0-tools gstreamer1.0-libav
```

## Build and test

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release -p ncast-app -p ncast-send -p ncast-recv -p ncast-daemon -p ncast-cli
./target/release/ncast-recv --selftest --codec vp8 --timeout 40
./target/release/ncast-recv --selftest --codec h264 --timeout 40
python3 tools/native_interop.py
```

`tools/native_interop.py` uses `target/debug` by default. Build debug binaries or
set `NCAST_BIN_DIR=target/release`.

## RPM

```sh
packaging/linux/rpm/build-rpm.sh x86_64
# or on ARM64:
packaging/linux/rpm/build-rpm.sh arm64
```

The script archives the committed tree, builds in `rpmbuild`, selects the newly
built main package, and writes
`dist/ncast-0.2.2-linux-rpm-<x86_64|arm64>.rpm`.

## DEB

```sh
packaging/linux/deb/build-deb.sh x86_64
# or on ARM64:
packaging/linux/deb/build-deb.sh arm64
```

The script builds the release binaries, stages a Debian root, generates
`DEBIAN/control`, and writes
`dist/ncast-0.2.2-linux-deb-<amd64|arm64>.deb`. It validates the package with
`dpkg-deb --info` and `dpkg-deb --contents`.

## Screen capture

- Wayland/PipeWire: install `pipewire-gstreamer` (RPM) or
  `gstreamer1.0-pipewire` (DEB); optionally set `NCAST_PIPEWIRE_NODE=<id>`.
- X11 fallback: ensure `DISPLAY` is set and `ximagesrc` is installed.
- Test pattern: `NCAST_CAPTURE=test` or `--source test`.

Real capture requires OS-level screen capture permission and a display; it is
an owner-hardware test.
