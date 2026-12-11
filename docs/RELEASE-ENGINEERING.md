# Release engineering — Ncast v0.2.3

## Version source of truth

`./VERSION` is exactly `v0.2.3` (with a trailing newline). `tools/check_version.py`
verifies:

- workspace and local `Cargo.lock` package versions,
- Fedora/Nuxel RPM `Version`,
- Debian/Ubuntu `control.in` version placeholder and AppStream releases,
- macOS `CFBundleShortVersionString` / `CFBundleVersion`,
- Windows NSIS `VERSION`,
- Android `versionName` and monotonically increasing `versionCode`,
- iOS `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION`.

Do not downgrade or re-bump during qualification. The current feature branch is
`cs/v0.2.3-add-debian-release`.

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
| `build-fedora.yml` | `ncast-0.2.3-fedora-x86_64.rpm`, `ncast-0.2.3-fedora-aarch64.rpm` |
| `build-nuxel.yml` | `ncast-0.2.3-nuxel-aarch64.rpm` |
| `build-debian.yml` | `ncast-0.2.3-debian-amd64.deb`, `ncast-0.2.3-debian-arm64.deb` |
| `build-windows.yml` | `ncast-0.2.3-windows-x86_64-setup.exe` |
| `build-macos.yml` | `ncast-0.2.3-macos-arm64.dmg`, `ncast-0.2.3-macos-x86_64.dmg` |
| `build-android.yml` | `ncast-0.2.3-android.apk` |

`package-preflight.yml` runs qualification and all nine package jobs without
publishing. `release.yml` reuses CI, builds all packages, stages a draft
release, downloads and compares the uploaded bytes, verifies `SHA256SUMS`, and
only then publishes a verified, non-prerelease release marked as **Latest**.

The Debian jobs run the packaged `ncast-recv --selftest` for VP8 and H.264. The
macOS script also runs the bundled self-test before creating the DMG, which is
the guard against a regression of the `libgstaudio` bundling hang.

## Signing

- Fedora/Nuxel RPMs: no GPG signing configured in CI.
- Debian/Ubuntu `.deb` packages: built with `dpkg-deb` but not repository-signed.
- Windows: no Authenticode certificate configured; installer is unsigned.
- macOS: ad-hoc signing (`codesign --sign -`) unless `MACOS_SIGNING_IDENTITY` is
  supplied.
- Android: debug signing unless a persistent release keystore is configured.
  The debug signature differs from v0.1.0; reinstalling over v0.1.0 may require
  uninstalling and can lose app-private data.
- iOS: the IPA is intentionally unsigned. Sign it with an Apple Developer
  identity/provisioning profile before installing on a device.

Never commit keys, tokens or signing identities.

## Release procedure

1. All mandatory software gates pass on the exact commit.
2. Push the feature branch and merge the PR after all required checks pass.
3. Create an annotated `v0.2.3` tag on the merged `main` commit. Do not
   overwrite an existing tag.
4. Push the tag. `release.yml` validates the tag, branch ancestry, version and
   exact checkout SHA.
5. Monitor all jobs with `gh run list` / `gh run view --log`.
6. Verify the draft contains all twelve assets and that downloaded bytes match.
7. Publish the verified release as **Latest** (not a prerelease) and confirm the
   GitHub release sidebar shows the `Latest` badge.

## Expected assets

```
ncast-0.2.3-fedora-x86_64.rpm
ncast-0.2.3-fedora-aarch64.rpm
ncast-0.2.3-nuxel-aarch64.rpm
ncast-0.2.3-debian-amd64.deb
ncast-0.2.3-debian-arm64.deb
ncast-0.2.3-windows-x86_64-setup.exe
ncast-0.2.3-macos-arm64.dmg
ncast-0.2.3-macos-x86_64.dmg
ncast-0.2.3-android.apk
SHA256SUMS
release-manifest.json
sbom.json
```

## Current release blockers

`release.yml` requires all nine package jobs (Fedora x86_64/aarch64, Nuxel,
Debian amd64/arm64, Windows, macOS arm64/x86_64 and Android). At the time of
writing:

- The Android APK lacks a media engine; publishing it as a functional casting
  package would be misleading.
- Windows/macOS GStreamer bundling and the Debian packages are built in CI but
  not physically verified.
- The production browser receiver, TLS signaling and adaptive reconnect are not
  complete.
- Physical Windows/macOS/Nuxel and cross-device tests remain owner gates.

Do not publish a release that claims all-platform functional readiness until
these are resolved. A Linux desktop owner-test release can be published with
explicit limitations only if the release notes state them clearly.
