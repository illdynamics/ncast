# Release engineering — Ncast v0.2.2

## Version source of truth

`./VERSION` is exactly `v0.2.2` (with a trailing newline). `tools/check_version.py`
verifies:

- workspace and local `Cargo.lock` package versions,
- Linux RPM and Nuxel RPM `Version`,
- macOS `CFBundleShortVersionString` / `CFBundleVersion`,
- Windows NSIS `VERSION`,
- Android `versionName` and monotonically increasing `versionCode`,
- iOS `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION`.

Do not re-bump during qualification.

## CI gates

`.github/workflows/ci.yml`:

- `version-check`
- `conformance` (Python control/session tests, JS vectors, TCP reference)
- `rust` (fmt, clippy, workspace tests, independent-process native interop)
- `browser-lab` (same-browser WebRTC laboratory)

The `rust` job installs the real GStreamer runtime plugins and runs
`tools/native_interop.py`. A green compile without decoded media is not enough.

## Package workflows

| Workflow | Jobs | Artifacts |
|---|---|---|
| `build-linux.yml` | `linux-rpm-x86_64`, `linux-rpm-arm64`, `linux-deb-x86_64`, `linux-deb-arm64` | `ncast-0.2.2-linux-rpm-x86_64.rpm`, `ncast-0.2.2-linux-rpm-arm64.rpm`, `ncast-0.2.2-linux-deb-amd64.deb`, `ncast-0.2.2-linux-deb-arm64.deb` |
| `build-nuxel.yml` | `nuxel-arm64` | `ncast-0.2.2-nuxel-arm64.rpm` |
| `build-windows.yml` | `windows-x86_64` | `ncast-0.2.2-windows-x86_64-setup.exe` |
| `build-macos.yml` | `macos-arm64`, `macos-x86_64` | `ncast-0.2.2-macos-arm64.dmg`, `ncast-0.2.2-macos-x86_64.dmg` |
| `build-android.yml` | `android` | `ncast-0.2.2-android.apk` |
| `build-ios.yml` | `ios-arm64` | `ncast-0.2.2-ios-arm64-unsigned.ipa`, `ncast-0.2.2-ios-xcframework.zip` |

The four Linux desktop jobs all use the same shared engine. The Nuxel job is the
only package intended for the mobile Nuxel Fedora-based OS. Android and iOS are
identity/pairing previews; their media engines are not complete.

`package-preflight.yml` runs qualification and all package builds without
publishing. `release.yml` reuses CI, builds all packages, stages a draft
prerelease, downloads and compares the uploaded bytes, verifies `SHA256SUMS`,
and only then publishes the prerelease.

The Debian jobs run the packaged `ncast-recv --selftest` for VP8 and H.264. The
macOS script also runs the bundled self-test before creating the DMG, which is
the guard against a regression of the `libgstaudio` bundling hang.

## Signing

- Linux RPM/DEB: no GPG signing configured in CI.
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
3. Create an annotated `v0.2.2` tag on the merged `main` commit.
4. Push the tag. `release.yml` validates the tag, branch ancestry, version and
   exact checkout SHA.
5. Monitor all jobs with `gh run list` / `gh run view --log`.
6. Verify the draft contains all assets and that downloaded bytes match.
7. Publish the verified prerelease.

## Expected assets

```
ncast-0.2.2-linux-rpm-x86_64.rpm
ncast-0.2.2-linux-rpm-arm64.rpm
ncast-0.2.2-linux-deb-amd64.deb
ncast-0.2.2-linux-deb-arm64.deb
ncast-0.2.2-nuxel-arm64.rpm
ncast-0.2.2-windows-x86_64-setup.exe
ncast-0.2.2-macos-arm64.dmg
ncast-0.2.2-macos-x86_64.dmg
ncast-0.2.2-android.apk
ncast-0.2.2-ios-arm64-unsigned.ipa
ncast-0.2.2-ios-xcframework.zip
SHA256SUMS
release-manifest.json
sbom.json
```

## Current release blockers

- Android MediaProjection/WebRTC media is not implemented; the APK is a preview.
- iOS has the shared identity/pairing core but no media backend yet.
- The production browser receiver, TLS signaling and adaptive reconnect are not
  complete.
- Physical Windows/macOS/Nuxel and cross-device tests remain owner gates.

The release workflow is allowed to publish a **prerelease** with explicit
limitations. Do not publish a non-prerelease build that claims all-platform
functional readiness.
