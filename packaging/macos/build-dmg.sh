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

cargo build --release --locked \
  -p ncast-app -p ncast-recv -p ncast-send -p ncast-daemon -p ncast-cli \
  --target "$TRIPLE"

APP="Ncast.app"
CONTENTS="$APP/Contents"
rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"

for bin in ncast-app ncast-recv ncast-send ncastd ncastctl; do
  cp "target/$TRIPLE/release/$bin" "$CONTENTS/MacOS/$bin"
done

# Bundle the real GStreamer runtime and plugins. Homebrew's gstreamer formula
# is a monorepo that contains all plugin sets; older/alternate layouts may put
# parts under separate prefixes, so collect every prefix we can find. The
# previous script only copied plugin dylibs and forgot the core libraries in
# `lib/`, which made dylibbundler loop forever asking for libgstaudio.
BREW_PREFIX="$(brew --prefix)"
GST_PREFIX="$(brew --prefix gstreamer 2>/dev/null || true)"
if [ -z "$GST_PREFIX" ] || [ ! -d "$GST_PREFIX/lib/gstreamer-1.0" ]; then
  echo "GStreamer is not installed in the build environment" >&2
  exit 1
fi

PREFIXES=("$BREW_PREFIX")
for formula in gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav libnice libnice-gstreamer opus libvpx x264 openh264; do
  p="$(brew --prefix "$formula" 2>/dev/null || true)"
  if [ -n "$p" ] && [ -d "$p" ]; then
    PREFIXES+=("$p")
  fi
done

mkdir -p "$CONTENTS/Frameworks" "$CONTENTS/Resources/gstreamer-1.0"
COPIED=0
for p in "${PREFIXES[@]}"; do
  if [ -d "$p/lib/gstreamer-1.0" ]; then
    cp -f "$p"/lib/gstreamer-1.0/*.dylib "$CONTENTS/Resources/gstreamer-1.0/" 2>/dev/null || true
    COPIED=1
  fi
done
if [ "$COPIED" -ne 1 ]; then
  echo "no GStreamer plugin dylibs found in Homebrew prefixes" >&2
  exit 1
fi

# Fail early if the plugin set cannot actually perform the Ncast media path.
for required in libgstwebrtc libgstnice libgstvpx libgstopus libgstcoreelements; do
  if ! ls "$CONTENTS/Resources/gstreamer-1.0/${required}"*.dylib >/dev/null 2>&1; then
    echo "required GStreamer plugin missing: ${required}" >&2
    exit 1
  fi
done
if ! ls "$CONTENTS/Resources/gstreamer-1.0/"libgst*openh264*.dylib >/dev/null 2>&1 && \
   ! ls "$CONTENTS/Resources/gstreamer-1.0/"libgstx264*.dylib >/dev/null 2>&1 && \
   ! ls "$CONTENTS/Resources/gstreamer-1.0/"libgstlibav*.dylib >/dev/null 2>&1; then
  echo "no H.264 encoder plugin found in bundle (openh264/x264/libav)" >&2
  exit 1
fi

SCANNER=""
for candidate in \
  "$BREW_PREFIX/libexec/gstreamer-1.0/gst-plugin-scanner" \
  "$GST_PREFIX/libexec/gstreamer-1.0/gst-plugin-scanner" \
  "$BREW_PREFIX/bin/gst-plugin-scanner" \
  "$GST_PREFIX/bin/gst-plugin-scanner"; do
  if [ -x "$candidate" ]; then SCANNER="$candidate"; break; fi
done
if [ -z "$SCANNER" ]; then
  echo "gst-plugin-scanner was not found" >&2
  exit 1
fi
cp "$SCANNER" "$CONTENTS/Resources/gst-plugin-scanner"

if ! command -v dylibbundler >/dev/null 2>&1; then
  echo "dylibbundler is required to bundle GStreamer" >&2
  exit 1
fi

# Give dylibbundler every library directory that can satisfy a dependency.
# Without these search paths it prompts interactively for a missing dylib and
# spins forever on EOF in CI (the old libgstaudio hang).
SEARCH_ARGS=()
for p in "${PREFIXES[@]}"; do
  [ -d "$p/lib" ] && SEARCH_ARGS+=("-s" "$p/lib")
  [ -d "$p/lib/gstreamer-1.0" ] && SEARCH_ARGS+=("-s" "$p/lib/gstreamer-1.0")
done

run_bundler() {
  local target="$1" install_path="$2"
  echo "Bundling $(basename "$target")"
  # 180 seconds is ample; the alarm guarantees a missing dependency fails the
  # build instead of hanging a macOS runner indefinitely.
  perl -e 'alarm shift; exec @ARGV' 180 \
    dylibbundler -of -b -x "$target" -d "$CONTENTS/Frameworks" \
    -p "$install_path" "${SEARCH_ARGS[@]}" </dev/null
}

for bin in ncast-app ncast-recv ncast-send ncastd ncastctl; do
  run_bundler "$CONTENTS/MacOS/$bin" "@executable_path/../Frameworks"
done
for plugin in "$CONTENTS/Resources/gstreamer-1.0/"*.dylib; do
  [ -e "$plugin" ] || continue
  run_bundler "$plugin" "@executable_path/../Frameworks"
done
run_bundler "$CONTENTS/Resources/gst-plugin-scanner" "@executable_path/../Frameworks"


# dylibbundler may add the same LC_RPATH more than once. Modern dyld refuses
# to load a dylib whose LC_RPATH list contains duplicates, which silently
# removes required GStreamer plugins. Normalize every bundled Mach-O file.
dedupe_rpaths() {
  local file="$1" path count
  while IFS= read -r path; do
    [ -n "$path" ] || continue
    count=$(otool -l "$file" | awk '/LC_RPATH/{getline; getline; sub(/^ *path /,""); sub(/ \(offset.*/,""); print}' | grep -Fxc "$path" || true)
    if [ "$count" -gt 1 ]; then
      while [ "$count" -gt 0 ]; do
        install_name_tool -delete_rpath "$path" "$file" >/dev/null 2>&1 || break
        count=$(otool -l "$file" | awk '/LC_RPATH/{getline; getline; sub(/^ *path /,""); sub(/ \(offset.*/,""); print}' | grep -Fxc "$path" || true)
      done
      install_name_tool -add_rpath "$path" "$file"
    fi
  done < <(otool -l "$file" | awk '/LC_RPATH/{getline; getline; sub(/^ *path /,""); sub(/ \(offset.*/,""); print}')
}

for binary in "$CONTENTS/MacOS/"*; do
  dedupe_rpaths "$binary"
done
for library in "$CONTENTS/Frameworks/"*.dylib; do
  [ -e "$library" ] || continue
  dedupe_rpaths "$library"
done
for plugin in "$CONTENTS/Resources/gstreamer-1.0/"*.dylib; do
  [ -e "$plugin" ] || continue
  dedupe_rpaths "$plugin"
done
dedupe_rpaths "$CONTENTS/Resources/gst-plugin-scanner"

# Normalize each plugin's install name. dylibbundler rewrites dependencies but
# leaves the target plugin's own LC_ID_DYLIB pointing at the Homebrew plugin
# directory, which the residual check (and a clean user machine) would flag.
# GStreamer dlopens these files by path, so the install name is informational;
# pointing it at @loader_path keeps the bundle self-contained.
for plugin in "$CONTENTS/Resources/gstreamer-1.0/"*.dylib; do
  [ -e "$plugin" ] || continue
  install_name_tool -id "@loader_path/$(basename "$plugin")" "$plugin"
done

# Fail closed if the executable layer still references Homebrew. Plugin dylibs
# are intentionally checked through the packaged self-tests below instead: some
# optional GStreamer plugins (for example the Python bindings) pull in Homebrew
# frameworks that Ncast never loads, and GStreamer skips unloadable plugins
# gracefully. What matters is that the Ncast binaries, the plugin scanner and
# the Frameworks directory are self-contained.
RESIDUAL="$(otool -L "$CONTENTS/MacOS/"* "$CONTENTS/Frameworks/"*.dylib \
  "$CONTENTS/Resources/gst-plugin-scanner" 2>/dev/null |
  grep -E '(/opt/homebrew|/usr/local/(opt|Cellar|lib))' || true)"
if [ -n "$RESIDUAL" ]; then
  echo "unbundled Homebrew dependencies remain:" >&2
  echo "$RESIDUAL" >&2
  exit 1
fi

# Fail closed if the produced executable is not the requested architecture.
for binary in "$CONTENTS/MacOS/"*; do
  ACTUAL="$(file -b "$binary")"
  case "$ARCH" in
    arm64) echo "$ACTUAL" | grep -q "arm64" || { echo "arm64 binary expected: $binary: $ACTUAL" >&2; exit 1; } ;;
    x86_64) echo "$ACTUAL" | grep -q "x86_64" || { echo "x86_64 binary expected: $binary: $ACTUAL" >&2; exit 1; } ;;
  esac
done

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

# Prove the packaged runtime really decodes media before shipping the DMG.
"$CONTENTS/MacOS/ncast-recv" --selftest --codec vp8 --timeout 40
"$CONTENTS/MacOS/ncast-recv" --selftest --codec h264 --timeout 40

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
