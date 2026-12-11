# Build — Linux (Fedora and Debian/Ubuntu, x86_64 / aarch64)

## Dependencies (Fedora)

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

## Debian / Ubuntu packages

Build inside a Debian 13+ or Ubuntu 25.10+ userspace with GStreamer 1.26+
(CI uses the `rust:1-trixie` container):

```sh
sudo apt install git pkg-config build-essential dpkg-dev \
  libglib2.0-dev libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev libgstreamer-plugins-bad1.0-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxinerama-dev libxi-dev \
  libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev libegl1-mesa-dev
packaging/debian/build-deb.sh amd64
# or on ARM64:
packaging/debian/build-deb.sh arm64
```

The script builds the complete desktop/native binary set and writes
`dist/ncast-0.2.3-debian-<arch>.deb`. The resulting package can be inspected
with `dpkg-deb -I` / `dpkg-deb -c` and installed with `sudo apt install ./…`.

## RPM

```sh
packaging/fedora/build-rpm.sh x86_64
# or on ARM64:
packaging/fedora/build-rpm.sh aarch64
```

The script archives the committed tree, builds in `rpmbuild`, selects the newly
built main package, and writes
`dist/ncast-0.2.3-fedora-<arch>.rpm`.

## Screen capture

- Wayland/PipeWire: install `pipewire-gstreamer`; optionally set
  `NCAST_PIPEWIRE_NODE=<id>`.
- X11 fallback: ensure `DISPLAY` is set and `ximagesrc` is installed.
- Test pattern: `NCAST_CAPTURE=test` or `--source test`.

Real capture requires OS-level screen capture permission and a display; it is
an owner-hardware test.
