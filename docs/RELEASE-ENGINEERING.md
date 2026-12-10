# Ncast Release Engineering

## Versioning

The authoritative version is the repository-root `VERSION` file (`v0.2.1`). Every platform representation derives from it:

| Representation | Value |
|---|---|
| Cargo workspace | `0.2.1` |
| RPM `Version` | `0.2.1` |
| Windows NSIS `VERSION` | `0.2.1` |
| macOS `CFBundleShortVersionString`/`CFBundleVersion` | `0.2.1` |
| Android `versionName` / `versionCode` | `0.2.1` / `3` |

`tools/check_version.py` fails CI when any representation diverges.

## Release pipeline

Before tagging, run `package-preflight.yml` on the feature branch. Its artifacts are build checks only and are not published as a release. Actual casting qualification remains mandatory in the agent mission.

1. Feature branch → pull request → `ci.yml` qualification.
2. Merge to `main`.
3. Push an annotated tag matching `VERSION` (`v0.2.1`).
4. `release.yml` triggers on the tag and calls every reusable platform build workflow.
5. The `publish` job waits for all seven package targets, downloads artifacts, verifies them, generates `SHA256SUMS`, `release-manifest.json`, and `sbom.json`, then stages a draft prerelease, verifies downloaded artifacts against checksums and publishes only after verification.
6. A required platform failure prevents publication; `continue-on-error` is not used for required builds.

## Artifact names

```text
ncast-0.2.1-fedora-x86_64.rpm
ncast-0.2.1-fedora-aarch64.rpm
ncast-0.2.1-nuxel-aarch64.rpm
ncast-0.2.1-windows-x86_64-setup.exe
ncast-0.2.1-macos-arm64.dmg
ncast-0.2.1-macos-x86_64.dmg
ncast-0.2.1-android.apk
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
- `macos-latest` — macOS Intel cross-build from Apple Silicon (verify Intel runtime architecture).

Third-party actions are pinned to release tags (`@v4`, `@v5`). Pinning to verified commit SHAs is recommended hardening and can be applied without changing behavior.

## Dependency and licensing notices

The repository pins its Rust dependencies in `Cargo.lock`. `tools/gen_sbom.py` emits a minimal SPDX-lite SBOM from `Cargo.lock`. GStreamer/FFmpeg redistribution is subject to their licenses (LGPL-2.1+/GPL depending on components); no commercial redistribution rights beyond those terms are claimed.
