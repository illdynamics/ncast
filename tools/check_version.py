#!/usr/bin/env python3
"""Ncast authoritative version consistency check.

The single source of truth is the repository-root `VERSION` file (for example
`v0.1.0`). Every platform metadata representation must match the semver
component `0.1.0`. Exits non-zero on the first mismatch.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def fail(msg: str) -> None:
    print(f"VERSION CHECK FAILED: {msg}", file=sys.stderr)
    sys.exit(1)


def main() -> int:
    version_file = ROOT / "VERSION"
    if not version_file.exists():
        fail("VERSION file is missing")

    raw = read(version_file).strip()
    if not re.fullmatch(r"v\d+\.\d+\.\d+", raw):
        fail(f"VERSION must match `v<major>.<minor>.<patch>` (got {raw!r})")

    semver = raw[1:]
    print(f"Authoritative version: {raw} (semver {semver})")

    # Rust workspace.
    cargo = read(ROOT / "Cargo.toml")
    m = re.search(r'^version = "([^"]+)"', cargo, flags=re.MULTILINE)
    if not m or m.group(1) != semver:
        fail(f"Cargo.toml workspace version is {m.group(1) if m else 'missing'}, expected {semver}")

    # RPM specs (Fedora + Nuxel).
    for spec in ["packaging/fedora/ncast.spec", "packaging/nuxel/ncast-nuxel.spec"]:
        p = ROOT / spec
        if not p.exists():
            fail(f"missing {spec}")
        m = re.search(r'^Version:\s*(\S+)', read(p), flags=re.MULTILINE)
        if not m or m.group(1) != semver:
            fail(f"{spec} Version is {m.group(1) if m else 'missing'}, expected {semver}")

    # macOS bundle.
    plist = ROOT / "packaging/macos/Info.plist"
    if not plist.exists():
        fail("missing packaging/macos/Info.plist")
    pl = read(plist)
    if f"<string>{semver}</string>" not in pl:
        fail("macOS Info.plist does not contain the expected CFBundleShortVersionString")

    # Windows NSIS installer.
    nsi = ROOT / "packaging/windows/ncast.nsi"
    if not nsi.exists():
        fail("missing packaging/windows/ncast.nsi")
    if f'!define VERSION "{semver}"' not in read(nsi):
        fail("Windows ncast.nsi does not define the expected VERSION")

    # Android versionName / versionCode.
    gradle = ROOT / "android/app/build.gradle"
    if not gradle.exists():
        fail("missing android/app/build.gradle")
    g = read(gradle)
    if f'versionName "{semver}"' not in g:
        fail("Android versionName does not match")
    m = re.search(r"versionCode\s+(\d+)", g)
    if not m:
        fail("Android versionCode is missing")

    print("All platform version metadata is consistent.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
