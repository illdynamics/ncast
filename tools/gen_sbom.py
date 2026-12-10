#!/usr/bin/env python3
"""Emit a minimal SPDX-lite SBOM from Cargo.lock."""
import json
import sys
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parent.parent
lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))

packages = []
for p in lock.get("package", []):
    packages.append({
        "name": p.get("name"),
        "version": p.get("version"),
        "source": p.get("source", "local"),
        "checksum": p.get("checksum", ""),
    })

sbom = {
    "bomFormat": "SPDX",
    "specVersion": "SPDX-2.3",
    "name": "ncast",
    "documentNamespace": "https://github.com/illdynamics/ncast",
    "packages": packages,
}
out = root / "dist" / "sbom.json"
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(sbom, indent=2) + "\n", encoding="utf-8")
print(f"SBOM written: {out} ({len(packages)} packages)")
