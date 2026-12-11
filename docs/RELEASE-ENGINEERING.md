# Release engineering — Ncast v0.2.1

## Version source of truth

`./VERSION` is exactly `v0.2.1` (with a trailing newline). `tools/check_version.py`
verifies:

- workspace and local `Cargo.lock` package versions,
- Fedora/Nuxel RPM `Version`,
- macOS `CFBundleShortVersionString` / `CFBundleVersion`,
- Windows NSIS `VERSION`,
- Android `versionName` and monotonically increasing `versionCode`.

Do not downgrade or re-bump during qualification. Keep the feature branch name
`cs/ncast-first-cast-v0.2.0`; the branch name is historical.

## CI gates

`.github/workflows/ci.yml`:

- `version-check`
- `conformance` (Python control/session tests, JS vectors, TCP reference)
- `rust` (fmt, clippy, workspace tests, independent-process native interop)
- `browser-lab` (same-browser WebRTC laboratory)

The `rust` job installs the real GStreamer runtime plugins and runs
`tools/native_interop.py`. A green compile without decoded media is not enough.

## Package workflows

| Workflow | Artifact |
|---|---|
| `build-fedora.yml` | `ncast-0.2.1-fedora-x86_64.rpm`, `ncast-0.2.1-fedora-aarch64.rpm` |
| `build-nuxel.yml` | `ncast-0.2.1-nuxel-aarch64.rpm` |
| `build-windows.yml` | `ncast-0.2.1-windows-x86_64-setup.exe` |
| `build-macos.yml` | `ncast-0.2.1-macos-arm64.dmg`, `ncast-0.2.1-macos-x86_64.dmg` |
| `build-android.yml` | `ncast-0.2.1-android.apk` |

`package-preflight.yml` runs qualification and all seven package builds without
publishing. `release.yml` reuses CI, builds all packages, stages a draft
prerelease, downloads and compares the uploaded bytes, verifies `SHA256SUMS`,
and only then publishes the prerelease.

## Signing

- Fedora/Nuxel RPMs: no GPG signing configured in CI.
- Windows: no Authenticode certificate configured; installer is unsigned.
- macOS: ad-hoc signing (`codesign --sign -`) unless `MACOS_SIGNING_IDENTITY` is
  supplied.
- Android: debug signing unless a persistent release keystore is configured.
  The debug signature differs from v0.1.0; reinstalling over v0.1.0 may require
  uninstalling and can lose app-private data.

Never commit keys or tokens.

## Release procedure

1. All mandatory software gates pass on the exact commit.
2. Push the feature branch and merge the PR after all required checks pass.
3. Create an annotated `v0.2.1` tag on the merged `main` commit. Do not
   overwrite an existing tag.
4. Push the tag. `release.yml` validates the tag, branch ancestry, version and
   exact checkout SHA.
5. Monitor all jobs with `gh run list` / `gh run view --log`.
6. Verify the draft contains all ten assets and that downloaded bytes match.
7. Publish the verified prerelease.

## Expected assets

```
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

## Current release blockers

`release.yml` requires all seven package jobs. At the time of writing:

- The Android APK lacks a media engine; publishing it as a functional casting
  package would be misleading.
- Windows/macOS GStreamer bundling is implemented in CI but not physically
  verified.
- The production browser receiver, TLS signaling and adaptive reconnect are not
  complete.

Do not publish a release that claims all-platform functional readiness until
these are resolved. A Linux/Fedora owner-test prerelease can be published with
explicit limitations only if the release notes state them clearly.
