#!/usr/bin/env bash
# Build the Ncast iOS XCFramework and an unsigned device IPA.
#
# The iOS app is intentionally a preview with the same scope as the Android
# preview: it uses the shared Rust identity/pairing core but does not yet link a
# WebRTC media backend.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"
OUT="$REPO_ROOT/dist"
mkdir -p "$OUT"

for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  rustup target add "$target" >/dev/null 2>&1 || true
done

cargo build --release --locked -p ncast-ios --target aarch64-apple-ios
cargo build --release --locked -p ncast-ios --target aarch64-apple-ios-sim

XCFRAMEWORK="$REPO_ROOT/ios/NcastCore.xcframework"
rm -rf "$XCFRAMEWORK"
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libncast_ios.a -headers ios/NcastCore \
  -library target/aarch64-apple-ios-sim/release/libncast_ios.a -headers ios/NcastCore \
  -output "$XCFRAMEWORK"

# Generate the icon from the repository logo when sips is available.
if command -v sips >/dev/null 2>&1; then
  sips -z 1024 1024 ncast-logo.png \
    --out ios/Ncast/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png >/dev/null
fi

# Generate a project from the checked-in project.yml. XcodeGen keeps the
# project file reproducible instead of committing a generated pbxproj.
if ! command -v xcodegen >/dev/null 2>&1; then
  echo "xcodegen is required to build the iOS project" >&2
  exit 1
fi
(cd ios && xcodegen generate)

BUILD_DIR="$REPO_ROOT/build/ios"
rm -rf "$BUILD_DIR"
xcodebuild \
  -project ios/Ncast.xcodeproj \
  -scheme Ncast \
  -configuration Release \
  -sdk iphoneos \
  -arch arm64 \
  -derivedDataPath "$BUILD_DIR" \
  CODE_SIGNING_ALLOWED=NO \
  CODE_SIGNING_REQUIRED=NO \
  DEVELOPMENT_TEAM="" \
  build

APP="$BUILD_DIR/Build/Products/Release-iphoneos/Ncast.app"
if [ ! -d "$APP" ]; then
  echo "iOS app bundle was not produced at $APP" >&2
  exit 1
fi
file "$APP/Ncast" | grep -q "arm64" || {
  echo "iOS app binary is not arm64: $(file "$APP/Ncast")" >&2
  exit 1
}
plutil -lint "$APP/Info.plist" >/dev/null

# Package a standard unsigned IPA. Consumers must sign it with their own Apple
# Developer identity because CI has no provisioning profile.
PAYLOAD="$BUILD_DIR/Payload"
rm -rf "$PAYLOAD"
mkdir -p "$PAYLOAD"
cp -R "$APP" "$PAYLOAD/"
IPA="$OUT/ncast-${VERSION}-ios-arm64-unsigned.ipa"
rm -f "$IPA"
(cd "$BUILD_DIR" && zip -qry "$IPA" Payload)

# Publish the reusable XCFramework for app developers as well.
XCF_ZIP="$OUT/ncast-${VERSION}-ios-xcframework.zip"
rm -f "$XCF_ZIP"
(cd ios && zip -qry "$XCF_ZIP" NcastCore.xcframework)

plutil -lint "$APP/Info.plist"
echo "Built: $IPA"
echo "Built: $XCF_ZIP"
