# Release engineering — Ncast v0.2.6

## Version source of truth

`./VERSION` is exactly `v0.2.6` (with a trailing newline). `tools/check_version.py`
verifies:

- workspace and local `Cargo.lock` package versions,
- Linux RPM (Fedora-compatible) and Nuxel RPM `Version`,
- Debian/Ubuntu `control.in` version placeholder and AppStream releases,
- macOS `CFBundleShortVersionString` / `CFBundleVersion`,
- Windows NSIS `VERSION`,
- Android `versionName` and monotonically increasing `versionCode`,
- iOS `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION`.

Do not downgrade or re-bump during qualification. The current feature branch is
`cs/ncast-two-way-casting-penguin`.

## Build and publish workflows

`.github/workflows/release-build.yml` is the reusable, read-only source of truth
for release builds. It is named **Build Ncast — Linux, Windows, macOS, iOS and
Android**, exposes `workflow_call`, and runs these platform jobs:

| Job name | Runner | Artifact |
|---|---|---|
| `Validate` | ubuntu-latest | version/tag/metadata validation |
| `iOS` | macos-latest | `ncast-0.2.6-ios-arm64-unsigned.ipa`, `ncast-0.2.6-ios-xcframework.zip` |
| `macOS arm64 DMG` | macos-latest | `ncast-0.2.6-macos-arm64.dmg` |
| `macOS x86_64 DMG` | macos-26-intel | `ncast-0.2.6-macos-x86_64.dmg` |
| `Android APK` | ubuntu-latest | `ncast-0.2.6-android.apk` |
| `Linux DEB arm64` | ubuntu-24.04-arm | `ncast-0.2.6-linux-deb-arm64.deb` |
| `Linux DEB x86_64` | ubuntu-latest | `ncast-0.2.6-linux-deb-amd64.deb` |
| `Linux RPM arm64` | ubuntu-24.04-arm | `ncast-0.2.6-linux-rpm-arm64.rpm` |
| `Linux RPM x86_64` | ubuntu-latest | `ncast-0.2.6-linux-rpm-x86_64.rpm` |
| `Nuxel RPM arm64` | ubuntu-24.04-arm | `ncast-0.2.6-nuxel-arm64.rpm` |
| `Windows EXE x86_64` | windows-latest | `ncast-0.2.6-windows-x86_64-setup.exe` |
| `Verify release artifacts` | ubuntu-latest | `SHA256SUMS`, `release-manifest.json` |

`.github/workflows/release.yml` is the tag/dispatch entry point. It calls
`release-build.yml` as a reusable workflow and, only on a tag run, adds a
`Publish latest release` job with `contents: write`. That job downloads the
verified build artifacts, generates `sbom.json`, stages a draft, re-downloads
the uploaded bytes and compares them before publishing.

`ci.yml` is called as the qualification gate before any package job. It runs
`version-check`, `conformance`, `rust` (fmt, clippy, workspace tests and
independent-process native interop) and `browser-lab`.

`package-preflight.yml` calls `release-build.yml` directly through
`workflow_call` on branch pushes. It never calls the tag-only publish job, so
branch preflight remains read-only. Every platform build and the artifact
verification still run.

## Release procedure

1. All mandatory software gates pass on the exact commit.
2. Push the feature branch and merge the PR after all required checks pass.
3. Create an annotated `v0.2.6` tag on the merged `main` commit. Do not
   overwrite an existing tag.
4. Push the tag. `release.yml` calls `release-build.yml`, which validates the
   tag, `main` ancestry, version and exact checkout SHA before building.
5. Monitor all jobs with `gh run list` / `gh run view --log`.
6. Verify the draft contains all eleven binaries plus `SHA256SUMS`,
   `release-manifest.json` and `sbom.json`, and that downloaded bytes match the
   uploaded bytes.
7. Publish the verified release as **Latest** (not a prerelease) and confirm the
   GitHub release sidebar shows the `Latest` badge.

## Permissions

`ci.yml`, `release-build.yml` and `package-preflight.yml` are read-only
(`contents: read`). The only write-scoped job is `Publish latest release` in the
tag/dispatch-only `release.yml`. This keeps reusable-workflow permission
evaluation valid and prevents branch preflight from holding a write token.

## Expected assets

```
ncast-0.2.6-linux-rpm-x86_64.rpm
ncast-0.2.6-linux-rpm-arm64.rpm
ncast-0.2.6-nuxel-arm64.rpm
ncast-0.2.6-linux-deb-amd64.deb
ncast-0.2.6-linux-deb-arm64.deb
ncast-0.2.6-windows-x86_64-setup.exe
ncast-0.2.6-macos-arm64.dmg
ncast-0.2.6-macos-x86_64.dmg
ncast-0.2.6-android.apk
ncast-0.2.6-ios-arm64-unsigned.ipa
ncast-0.2.6-ios-xcframework.zip
SHA256SUMS
release-manifest.json
sbom.json
```

## Platform notes

- The Linux DEB jobs build inside a Debian trixie container so the package
  metadata can require GStreamer 1.26 or newer. `packaging/debian/build-deb.sh`
  honours `CARGO_TARGET_DIR`, which keeps the container build output outside the
  mounted source tree.
- The Linux RPM and Nuxel jobs build inside a Fedora container and emit
  `linux-rpm-*` / `nuxel-*` asset names.
- The macOS arm64 job installs Homebrew GStreamer plus the separate
  `libnice-gstreamer` formula. The x86_64 job installs the SHA256-verified
  official universal GStreamer 1.26.11 runtime and development packages and
  points `NCAST_MACOS_GSTREAMER_ROOT` at `GStreamer.framework`; this avoids
  Homebrew source builds on the Intel runner. Both paths bundle `libgstnice`,
  de-duplicate `LC_RPATH` on Frameworks/plugins, and run the packaged
  VP8/H.264 `ncast-recv --selftest` before creating the DMG.
- The iOS job builds a Rust XCFramework for device and simulator, generates the
  XcodeGen project, and packages an unsigned device IPA. The IPA must be signed
  by the user with an Apple Developer identity.
- The Android job builds the identity/pairing preview APK with development
  signing. Android media capture is still not implemented.

## Signing

- Linux RPMs: no GPG signing configured in CI.
- Debian/Ubuntu `.deb` packages: built with `dpkg-deb` but not repository-signed.
- Windows: no Authenticode certificate configured; installer is unsigned.
- macOS: ad-hoc signing (`codesign --sign -`) unless `MACOS_SIGNING_IDENTITY` is
  supplied.
- Android: debug signing unless a persistent release keystore is configured.
- iOS: the IPA is intentionally unsigned. Sign it with an Apple Developer
  identity/provisioning profile before installing on a device.

Never commit keys, tokens or signing identities.
