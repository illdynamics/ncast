# Build — Fedora Linux (x86_64 / aarch64)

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

## RPM

```sh
packaging/fedora/build-rpm.sh x86_64
# or on ARM64:
packaging/fedora/build-rpm.sh aarch64
```

The script archives the committed tree, builds in `rpmbuild`, selects the newly
built main package, and writes
`dist/ncast-0.2.1-fedora-<arch>.rpm`.

## Screen capture

- Wayland/PipeWire: install `pipewire-gstreamer`; optionally set
  `NCAST_PIPEWIRE_NODE=<id>`.
- X11 fallback: ensure `DISPLAY` is set and `ximagesrc` is installed.
- Test pattern: `NCAST_CAPTURE=test` or `--source test`.

Real capture requires OS-level screen capture permission and a display; it is
an owner-hardware test.
