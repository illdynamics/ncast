#!/usr/bin/env bash
# Build the Ncast Debian/Ubuntu .deb from the current repository tree.
#
# Usage: packaging/debian/build-deb.sh [amd64|arm64|x86_64|aarch64]
# Run inside a Debian/Ubuntu userspace with the Rust and GStreamer development
# packages installed (the CI workflow uses the rust:1-bookworm container).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"

case "${1:-$(uname -m)}" in
  x86_64|amd64) DEB_ARCH=amd64 ;;
  aarch64|arm64) DEB_ARCH=arm64 ;;
  *)
    echo "Unsupported Debian architecture: ${1:-$(uname -m)} (expected amd64 or arm64)" >&2
    exit 1
    ;;
esac

# Build the same complete desktop/native binary set as the RPM packages.
cargo build --release --locked \
  -p ncast-app -p ncast-daemon -p ncast-cli -p ncast-recv -p ncast-send

# Respect CARGO_TARGET_DIR when CI builds inside a container with a
# throw-away target directory outside the mounted source tree.
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
PKG="$STAGE/ncast"

install -d \
  "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/metainfo" \
  "$PKG/usr/share/icons/hicolor/512x512/apps" \
  "$PKG/usr/share/icons/hicolor/256x256/apps" \
  "$PKG/usr/share/icons/hicolor/128x128/apps" \
  "$PKG/usr/share/icons/hicolor/64x64/apps" \
  "$PKG/usr/share/doc/ncast"

for bin in ncast-app ncastd ncastctl ncast-recv ncast-send; do
  install -m 0755 "$TARGET_DIR/release/$bin" "$PKG/usr/bin/$bin"
done

install -m 0644 packaging/debian/ncast.desktop "$PKG/usr/share/applications/ncast.desktop"
install -m 0644 packaging/debian/org.ncast.Ncast.metainfo.xml "$PKG/usr/share/metainfo/org.ncast.Ncast.metainfo.xml"
install -m 0644 assets/icons/hicolor/512x512/apps/ncast.png "$PKG/usr/share/icons/hicolor/512x512/apps/ncast.png"
install -m 0644 assets/icons/hicolor/256x256/apps/ncast.png "$PKG/usr/share/icons/hicolor/256x256/apps/ncast.png"
install -m 0644 assets/icons/hicolor/128x128/apps/ncast.png "$PKG/usr/share/icons/hicolor/128x128/apps/ncast.png"
install -m 0644 assets/icons/hicolor/64x64/apps/ncast.png "$PKG/usr/share/icons/hicolor/64x64/apps/ncast.png"
install -m 0644 packaging/debian/copyright "$PKG/usr/share/doc/ncast/copyright"

mkdir -p "$REPO_ROOT/dist"
INSTALLED_SIZE="$(du -sk "$PKG" | cut -f1)"
sed \
  -e "s/@VERSION@/$VERSION/g" \
  -e "s/@ARCH@/$DEB_ARCH/g" \
  -e "s/@INSTALLED_SIZE@/$INSTALLED_SIZE/g" \
  packaging/debian/control.in > "$PKG/DEBIAN/control"

# Reproducible ownership metadata: all package files are owned by root.
# SOURCE_DATE_EPOCH is respected by dpkg-deb when it is set by CI or the caller.
dpkg-deb --root-owner-group --build "$PKG" \
  "$REPO_ROOT/dist/ncast-${VERSION}-linux-deb-${DEB_ARCH}.deb"

echo "Built: $REPO_ROOT/dist/ncast-${VERSION}-linux-deb-${DEB_ARCH}.deb"
