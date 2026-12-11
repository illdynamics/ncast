#!/usr/bin/env bash
# Build the Ncast Fedora RPM from the current repository tree.
# Usage: packaging/fedora/build-rpm.sh [output-dir]
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

VERSION_TAG="$(cat VERSION)"
VERSION="${VERSION_TAG#v}"
ARCH="${1:-$(uname -m)}"

TOP="$(mktemp -d)"
trap 'rm -rf "$TOP"' EXIT
mkdir -p "$TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

# Reproducible source archive from tracked files only. Untracked local cruft
# (target/, .codeseeq/, caches) is never packaged.
# `safe.directory` is required when the repository is mounted in a
# container under a different owner (GitHub Actions docker build).
git -c safe.directory="$REPO_ROOT" archive --format=tar --prefix="ncast-${VERSION}/" HEAD | gzip -9 > "$TOP/SOURCES/ncast-${VERSION}.tar.gz"
cp packaging/fedora/ncast.spec "$TOP/SPECS/ncast.spec"

rpmbuild \
  --define "_topdir $TOP" \
  --define "dist .fc" \
  -bb "$TOP/SPECS/ncast.spec"

OUT="${2:-$REPO_ROOT/dist}"
mkdir -p "$OUT"
SRC="$(find "$TOP/RPMS" -name "ncast-${VERSION}-*.rpm" \
  ! -name '*debuginfo*' ! -name '*debugsource*' ! -name '*src.rpm' | head -n1)"
if [ -z "$SRC" ]; then
  echo "rpmbuild produced no main package" >&2
  exit 1
fi
DEST="$OUT/ncast-${VERSION}-fedora-${ARCH}.rpm"
cp -v "$SRC" "$DEST"
echo "Built: $DEST"
