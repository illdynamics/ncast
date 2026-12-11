#!/usr/bin/env bash
# Build the Ncast Debian/Ubuntu package from the current repository tree.
# Usage: packaging/linux/deb/build-deb.sh [amd64|arm64|x86_64|aarch64]
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$REPO_ROOT"

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"
ARCH="${1:-$(dpkg --print-architecture 2>/dev/null || uname -m)}"
case "$ARCH" in
  x86_64) ARCH=amd64 ;;
  aarch64|arm64) ARCH=arm64 ;;
  amd64) ARCH=amd64 ;;
  *) echo "unsupported Debian architecture: $ARCH" >&2; exit 2 ;;
esac

if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "dpkg-deb is required (run this on Debian/Ubuntu or install dpkg)" >&2
  exit 1
fi

cargo build --release --locked \
  -p ncast-app -p ncast-daemon -p ncast-cli -p ncast-recv -p ncast-send

ROOT="$(mktemp -d)"
trap 'rm -rf "$ROOT"' EXIT
mkdir -p "$ROOT/DEBIAN" \
  "$ROOT/usr/bin" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/metainfo" \
  "$ROOT/usr/share/icons/hicolor/512x512/apps" \
  "$ROOT/usr/share/icons/hicolor/256x256/apps" \
  "$ROOT/usr/share/doc/ncast"

install -m 0755 target/release/ncast-app "$ROOT/usr/bin/ncast-app"
install -m 0755 target/release/ncastd "$ROOT/usr/bin/ncastd"
install -m 0755 target/release/ncastctl "$ROOT/usr/bin/ncastctl"
install -m 0755 target/release/ncast-recv "$ROOT/usr/bin/ncast-recv"
install -m 0755 target/release/ncast-send "$ROOT/usr/bin/ncast-send"

install -m 0644 packaging/linux/deb/ncast.desktop "$ROOT/usr/share/applications/ncast.desktop"
install -m 0644 packaging/linux/deb/org.ncast.Ncast.metainfo.xml "$ROOT/usr/share/metainfo/org.ncast.Ncast.metainfo.xml"
install -m 0644 ncast-logo.png "$ROOT/usr/share/icons/hicolor/512x512/apps/ncast.png"
install -m 0644 ncast-logo.png "$ROOT/usr/share/icons/hicolor/256x256/apps/ncast.png"
install -m 0644 LICENSE "$ROOT/usr/share/doc/ncast/copyright"

INSTALLED_KB="$(du -sk "$ROOT" | cut -f1)"
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: ncast
Version: ${VERSION}
Section: video
Priority: optional
Architecture: ${ARCH}
Maintainer: Ncast contributors <net.rvp@gmail.com>
Installed-Size: ${INSTALLED_KB}
Depends: libgstreamer1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad, gstreamer1.0-libav, gstreamer1.0-nice, gstreamer1.0-tools, libxkbcommon0, libgl1, libegl1, libx11-6, libxcursor1, libxrandr2, libxinerama1, libxi6, libwayland-client0
Recommends: gstreamer1.0-pipewire, pipewire
Description: Independent, local-first casting for ordinary IP networks
 Ncast is an independent casting system that runs over ordinary IP networks
 without a mandatory proprietary casting ecosystem or cloud service. This
 package contains the desktop application, local daemon, control client and
 native authenticated sender/receiver.
CONTROL

OUT="$REPO_ROOT/dist"
mkdir -p "$OUT"
DEST="$OUT/ncast-${VERSION}-linux-deb-${ARCH}.deb"
rm -f "$DEST"
dpkg-deb --build --root-owner-group "$ROOT" "$DEST"
dpkg-deb --info "$DEST" >/dev/null
dpkg-deb --contents "$DEST" >/dev/null
echo "Built: $DEST"
