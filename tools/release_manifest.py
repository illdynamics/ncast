#!/usr/bin/env python3
"""Generate SHA256SUMS and release-manifest.json for Ncast release artifacts.

Usage: tools/release_manifest.py <version-tag> <artifact-dir>
"""
import hashlib
import json
import sys
from pathlib import Path

EXPECTED = [
    ("rpm", "linux-rpm-x86_64"),
    ("rpm", "linux-rpm-arm64"),
    ("rpm", "nuxel-arm64"),
    ("deb", "linux-deb-amd64"),
    ("deb", "linux-deb-arm64"),
    ("exe", "windows-x86_64-setup"),
    ("dmg", "macos-arm64"),
    ("dmg", "macos-x86_64"),
    ("apk", "android"),
    ("ipa", "ios-arm64-unsigned"),
    ("zip", "ios-xcframework"),
]

EXTENSIONS = {
    "rpm": "rpm",
    "deb": "deb",
    "exe": "exe",
    "dmg": "dmg",
    "apk": "apk",
    "ipa": "ipa",
    "zip": "zip",
}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    tag = sys.argv[1].lstrip("v")
    artifact_dir = Path(sys.argv[2])

    missing = []
    entries = []
    for kind, suffix in EXPECTED:
        ext = EXTENSIONS[kind]
        name = f"ncast-{tag}-{suffix}.{ext}"
        path = artifact_dir / name
        if not path.exists() or path.stat().st_size == 0:
            missing.append(name)
            continue
        entries.append({
            "name": name,
            "kind": kind,
            "platform": suffix,
            "sha256": sha256(path),
            "size": path.stat().st_size,
        })

    if missing:
        print(f"Missing/empty release artifacts: {', '.join(missing)}", file=sys.stderr)
        return 1

    (artifact_dir / "SHA256SUMS").write_text(
        "".join(f"{e['sha256']}  {e['name']}\n" for e in entries), encoding="utf-8"
    )

    manifest = {
        "name": "Ncast",
        "version": tag,
        "artifacts": entries,
    }
    (artifact_dir / "release-manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )

    for e in entries:
        print(f"verified {e['name']} ({e['size']} bytes) sha256={e['sha256'][:16]}...")
    return 0


if __name__ == "__main__":
    sys.exit(main())
