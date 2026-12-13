#!/usr/bin/env bash
# Build the dedicated Nuxel ARM64 RPM. This produces the same shared Ncast
# binary as the Fedora aarch64 package but under the Nuxel-specific launcher
# and package metadata. It contains no Android userspace dependencies.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

# Keep Cargo's verified dependency cache outside rpmbuild's temporary tree.
# Rebuilds after a device fix should not discard every compiled dependency.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target/nuxel-rpm}"

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"

TOP="$(mktemp -d)"
trap 'rm -rf "$TOP"' EXIT
mkdir -p "$TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

# `safe.directory` is required when the repository is mounted in a
# container under a different owner (GitHub Actions docker build).
git -c safe.directory="$REPO_ROOT" archive --format=tar --prefix="ncast-${VERSION}/" HEAD | gzip -9 > "$TOP/SOURCES/ncast-${VERSION}.tar.gz"
cp packaging/nuxel/ncast-nuxel.spec "$TOP/SPECS/ncast-nuxel.spec"

rpmbuild \
  --define "_topdir $TOP" \
  --define "dist .nuxel" \
  -bb "$TOP/SPECS/ncast-nuxel.spec"

OUT="$REPO_ROOT/dist"
mkdir -p "$OUT"
SRC="$(find "$TOP/RPMS" -name "ncast-${VERSION}-*.rpm" \
  ! -name '*debuginfo*' ! -name '*debugsource*' ! -name '*src.rpm' -print -quit)"
if [ -z "$SRC" ]; then
  echo "rpmbuild produced no main package" >&2
  exit 1
fi
DEST="$OUT/ncast-${VERSION}-nuxel-arm64.rpm"
cp -v "$SRC" "$DEST"
echo "Built: $DEST"
