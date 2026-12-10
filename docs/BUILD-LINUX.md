# Building Ncast on Linux (Fedora)

Build instructions for the v0.2.1 development candidate. The filenames are expected outputs; successful packaging and runtime qualification must be verified separately.

## Prerequisites

Fedora (x86_64 or aarch64):

```sh
sudo dnf install -y rust cargo gcc-c++ make git rpm-build \
  libX11-devel libXcursor-devel libXrandr-devel libXinerama-devel \
  libXi-devel libxkbcommon-devel wayland-devel mesa-libGL-devel mesa-libEGL-devel
```

For the optional GStreamer media path also install `gstreamer1-devel` and its plugins packages.

## Build and test

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release -p ncast-app
```

## Build the RPM

```sh
./packaging/fedora/build-rpm.sh x86_64     # or aarch64
```

The RPM lands in `dist/ncast-0.2.1-fedora-<arch>.rpm`.

The build runs `cargo build --release --locked` inside `rpmbuild`, then installs `ncast-app`, `ncastd`, `ncastctl`, `ncast-recv`, the desktop entry, AppStream metadata, icons, and the license file.
