#!/usr/bin/env bash
# Build the Ncast macOS application bundle and DMG for one architecture.
# Usage: packaging/macos/build-dmg.sh [arm64|x86_64]
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

ARCH="${1:-arm64}"
case "$ARCH" in
  arm64) TRIPLE="aarch64-apple-darwin" ;;
  x86_64) TRIPLE="x86_64-apple-darwin" ;;
  *) echo "unsupported arch: $ARCH" >&2; exit 2 ;;
esac

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"

cargo build --release --locked -p ncast-app --target "$TRIPLE"

APP="Ncast.app"
CONTENTS="$APP/Contents"
rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"

cp "target/$TRIPLE/release/ncast-app" "$CONTENTS/MacOS/ncast-app"

# Bundle the real GStreamer runtime and plugins. No Homebrew dependency is
# required on the owner machine.
GST_PREFIX="$(brew --prefix gstreamer 2>/dev/null || true)"
if [ -z "$GST_PREFIX" ] || [ ! -d "$GST_PREFIX/lib/gstreamer-1.0" ]; then
  echo "GStreamer is not installed in the build environment" >&2
  exit 1
fi
mkdir -p "$CONTENTS/Frameworks" "$CONTENTS/Resources/gstreamer-1.0"
cp "$GST_PREFIX"/lib/gstreamer-1.0/*.dylib "$CONTENTS/Resources/gstreamer-1.0/" 2>/dev/null || true
SCANNER=""
for candidate in "$GST_PREFIX/libexec/gstreamer-1.0/gst-plugin-scanner" \
                 "$GST_PREFIX/bin/gst-plugin-scanner"; do
  if [ -x "$candidate" ]; then SCANNER="$candidate"; break; fi
done
if [ -n "$SCANNER" ]; then cp "$SCANNER" "$CONTENTS/Resources/gst-plugin-scanner"; fi

if command -v dylibbundler >/dev/null 2>&1; then
  dylibbundler -od -of -b -x "$CONTENTS/MacOS/ncast-app" \
    -d "$CONTENTS/Frameworks" -p "@executable_path/../Frameworks" >/dev/null
  if [ -d "$CONTENTS/Resources/gstreamer-1.0" ]; then
    for plugin in "$CONTENTS/Resources/gstreamer-1.0/"*.dylib; do
      [ -e "$plugin" ] || continue
      dylibbundler -od -of -b -x "$plugin" \
        -d "$CONTENTS/Frameworks" -p "@loader_path/../../Frameworks" >/dev/null || true
    done
  fi
else
  echo "dylibbundler is required to bundle GStreamer" >&2
  exit 1
fi

# Fail closed if the produced executable is not the requested architecture.
ACTUAL="$(file -b "$CONTENTS/MacOS/ncast-app")"
case "$ARCH" in
  arm64) echo "$ACTUAL" | grep -q "arm64" || { echo "arm64 binary expected: $ACTUAL" >&2; exit 1; } ;;
  x86_64) echo "$ACTUAL" | grep -q "x86_64" || { echo "x86_64 binary expected: $ACTUAL" >&2; exit 1; } ;;
esac

cp packaging/macos/Info.plist "$CONTENTS/Info.plist"
cp packaging/macos/Ncast.icns "$CONTENTS/Resources/Ncast.icns"
cp LICENSE "$CONTENTS/Resources/LICENSE"

# Ad-hoc signing keeps the bundle locally runnable without Developer ID
# credentials. A real Developer ID/notarization path is documented in
# docs/SIGNING.md and is applied when the corresponding secrets are present.
if [ -n "${MACOS_SIGNING_IDENTITY:-}" ]; then
  codesign --force --options runtime --entitlements packaging/macos/entitlements.plist \
    --sign "$MACOS_SIGNING_IDENTITY" "$APP"
else
  codesign --force --deep --sign - "$APP"
fi
codesign --verify --deep --strict "$APP"

OUT="$REPO_ROOT/dist"
mkdir -p "$OUT"
DMG="$OUT/ncast-${VERSION}-macos-${ARCH}.dmg"
rm -f "$DMG"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "Ncast" -srcfolder "$STAGE" -ov -format UDZO "$DMG"

echo "Built: $DMG"
