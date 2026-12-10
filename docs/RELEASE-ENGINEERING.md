# Ncast Release Engineering

## Versioning

The authoritative version is the repository-root `VERSION` file (`v0.1.0`). Every platform representation derives from it:

| Representation | Value |
|---|---|
| Cargo workspace | `0.1.0` |
| RPM `Version` | `0.1.0` |
| Windows NSIS `VERSION` | `0.1.0` |
| macOS `CFBundleShortVersionString`/`CFBundleVersion` | `0.1.0` |
| Android `versionName` / `versionCode` | `0.1.0` / `1` |

`tools/check_version.py` fails CI when any representation diverges.

## Release pipeline

1. Feature branch → pull request → `ci.yml` qualification.
2. Merge to `main`.
3. Push an annotated tag matching `VERSION` (`v0.1.0`).
4. `release.yml` triggers on the tag and calls every reusable platform build workflow.
5. The `publish` job waits for all seven package targets, downloads artifacts, verifies them, generates `SHA256SUMS`, `release-manifest.json`, and `sbom.json`, then creates the GitHub Release and verifies every asset is downloadable.
6. A required platform failure prevents publication; `continue-on-error` is not used for required builds.

## Artifact names

```text
ncast-0.1.0-fedora-x86_64.rpm
ncast-0.1.0-fedora-aarch64.rpm
ncast-0.1.0-nuxel-aarch64.rpm
ncast-0.1.0-windows-x86_64-setup.exe
ncast-0.1.0-macos-arm64.dmg
ncast-0.1.0-macos-x86_64.dmg
ncast-0.1.0-android.apk
SHA256SUMS
release-manifest.json
sbom.json
```

Each platform workflow uploads a uniquely named artifact so one architecture cannot overwrite another.

## Runner labels

- `ubuntu-latest` — CI, Android, Fedora x86_64 container build.
- `ubuntu-24.04-arm` — Fedora ARM64 and Nuxel ARM64 (native ARM container build).
- `windows-latest` — Windows x86_64.
- `macos-latest` — macOS Apple Silicon.
- `macos-13` — macOS Intel.

Third-party actions are pinned to release tags (`@v4`, `@v5`). Pinning to verified commit SHAs is recommended hardening and can be applied without changing behavior.

## Dependency and licensing notices

The repository pins its Rust dependencies in `Cargo.lock`. `tools/gen_sbom.py` emits a minimal SPDX-lite SBOM from `Cargo.lock`. GStreamer/FFmpeg redistribution is subject to their licenses (LGPL-2.1+/GPL depending on components); no commercial redistribution rights beyond those terms are claimed.
