#!/usr/bin/env python3
"""Ncast authoritative version consistency check.

The single source of truth is the repository-root `VERSION` file (for example
`v0.1.0`). Every platform metadata representation must match the semver
component `0.1.0`. Exits non-zero on the first mismatch.
"""
import re
import plistlib
import tomllib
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

    workspace = tomllib.loads(cargo)["workspace"]
    for name, dep in workspace["dependencies"].items():
        if name.startswith("ncast-") and dep.get("version") != semver:
            fail(f"workspace dependency {name} has wrong version")
    expected_packages = set()
    for member in workspace["members"]:
        package = tomllib.loads(read(ROOT / member / "Cargo.toml"))["package"]
        version = package.get("version")
        if version != {"workspace": True} and version != semver:
            fail(f"{member} package version does not match VERSION")
        expected_packages.add(package["name"])
    lock = tomllib.loads(read(ROOT / "Cargo.lock"))
    local = [p for p in lock["package"] if p["name"].startswith("ncast-") and "source" not in p]
    if {p["name"] for p in local} != expected_packages or any(p["version"] != semver for p in local):
        fail("local Cargo.lock package versions differ from VERSION")

    # RPM specs (Fedora/Linux + Nuxel).
    for spec in ["packaging/fedora/ncast.spec", "packaging/nuxel/ncast-nuxel.spec"]:
        p = ROOT / spec
        if not p.exists():
            fail(f"missing {spec}")
        m = re.search(r'^Version:\s*(\S+)', read(p), flags=re.MULTILINE)
        if not m or m.group(1) != semver:
            fail(f"{spec} Version is {m.group(1) if m else 'missing'}, expected {semver}")

    # Debian/Ubuntu control template.
    deb_control = ROOT / "packaging/debian/control.in"
    if not deb_control.exists():
        fail("missing packaging/debian/control.in")
    m = re.search(r'^Version:\s*(\S+)', read(deb_control), flags=re.MULTILINE)
    if not m or m.group(1) != "@VERSION@":
        fail("packaging/debian/control.in must use Version: @VERSION@")

    # AppStream metadata release versions.
    for meta in [
        "packaging/fedora/org.ncast.Ncast.metainfo.xml",
        "packaging/nuxel/org.ncast.Ncast.metainfo.xml",
        "packaging/debian/org.ncast.Ncast.metainfo.xml",
    ]:
        meta_path = ROOT / meta
        if not meta_path.exists():
            fail(f"missing {meta}")
        if f'<release version="{semver}"' not in read(meta_path):
            fail(f"{meta} does not list release {semver}")

    # macOS bundle.
    plist = ROOT / "packaging/macos/Info.plist"
    if not plist.exists():
        fail("missing packaging/macos/Info.plist")
    pl = plistlib.loads(plist.read_bytes())
    for key in ("CFBundleShortVersionString", "CFBundleVersion"):
        if pl.get(key) != semver:
            fail(f"macOS {key} does not match VERSION")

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
    if not m or int(m.group(1)) < 6:
        fail("Android versionCode must be at least 6 for this and later releases")

    # iOS XcodeGen project metadata.
    project = ROOT / "ios/project.yml"
    if not project.exists():
        fail("missing ios/project.yml")
    project_text = read(project)
    if f'MARKETING_VERSION: "{semver}"' not in project_text:
        fail("iOS MARKETING_VERSION does not match VERSION")
    ios_build = re.search(r'CURRENT_PROJECT_VERSION:\s*"([0-9]+)"', project_text)
    if not ios_build or int(ios_build.group(1)) < 6:
        fail("iOS CURRENT_PROJECT_VERSION must be at least 6")
    if int(ios_build.group(1)) != int(m.group(1)):
        fail("iOS and Android build numbers differ")

    print("All platform version metadata is consistent.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
