# Build — Nuxel ARM64

Nuxel is native mobile Linux. The Ncast Nuxel package must not contain Android
userspace components, Google Play Services or a Linux 6.x-only requirement. This
is the only Ncast package aimed at the mobile Nuxel OS; the `linux-rpm-*` and
`linux-deb-*` packages are desktop packages.

## Build

Build on an ARM64 Linux host/container with the same dependencies as Fedora:

```sh
dnf install git rust cargo gcc-c++ make rpm-build \
  gstreamer1-devel gstreamer1-plugins-base-devel \
  gstreamer1-plugins-bad-free-devel pkgconf-pkg-config \
  gstreamer1-plugins-good gstreamer1-plugins-bad-free \
  gstreamer1-plugin-openh264 libnice-gstreamer1 pipewire-gstreamer

packaging/nuxel/build-nuxel-rpm.sh
```

The output is `dist/ncast-0.2.3-nuxel-aarch64.rpm`.

## Runtime prerequisites on the device

The device image must provide:

- GStreamer 1.22+ with `webrtcbin`, VP8/Opus and libnice.
- PipeWire or the available Wayland screen-capture path.
- Audio playback (PulseAudio/PipeWire).
- A display server compatible with the GUI toolkit.

Verify:

```sh
gst-inspect-1.0 webrtcbin
gst-inspect-1.0 vp8enc
gst-inspect-1.0 nicesrc
ncast-recv --selftest --codec vp8
```

Real S10+ capture, touch layout, lock/unlock and hardware encoder support remain
owner-hardware tests. The build environment cannot verify Nuxel's package
repository or portal implementation.
