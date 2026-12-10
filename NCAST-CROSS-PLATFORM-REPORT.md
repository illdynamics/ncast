# Ncast Cross-Platform Release Report — v0.1.0

## Summary

| Field | Value |
|---|---|
| Previous version | `0.1.0-alpha.0` |
| Final version | `v0.1.0` |
| Feature branch | `cs/ncast-cross-platform-release` |
| Corrective branches | `cs/ncast-release-fix` |
| Pull requests | [#2](https://github.com/illdynamics/ncast/pull/2), [#3](https://github.com/illdynamics/ncast/pull/3), [#4](https://github.com/illdynamics/ncast/pull/4) |
| Final main commit SHA | `d992f50f3571f8d7828fe91bd341ec2d92bcb533` |
| Release tag | `v0.1.0` (annotated, on `d992f50`) |
| GitHub Release | https://github.com/illdynamics/ncast/releases/tag/v0.1.0 |
| Final result | **BUILD-QUALIFIED BETA** |

The `v0.1.0` tag was re-created once after the initial release attempt failed on GitHub runner constraints; no GitHub Release had been published for the first tag, so this was a transparent correction, not a silent replacement of a published release.

## Workflow runs

| Workflow | Run | Conclusion |
|---|---|---|
| Ncast CI (PR #2) | https://github.com/illdynamics/ncast/actions/runs/48629673343 | success |
| Ncast CI (push, feature branch) | https://github.com/illdynamics/ncast/actions/runs/48629641739 | success |
| Ncast CI (PR #3) | https://github.com/illdynamics/ncast/actions/runs/48638112430 | success |
| Ncast CI (PR #4) | https://github.com/illdynamics/ncast/actions/runs/48640002157 | success |
| Ncast release (first attempt) | https://github.com/illdynamics/ncast/actions/runs/48630322027 | failure (diagnosed and fixed) |
| Ncast release (second attempt) | https://github.com/illdynamics/ncast/actions/runs/48638884736 | cancelled (superseded by fix) |
| Ncast release (final) | https://github.com/illdynamics/ncast/actions/runs/48641490820 | success |

Final release job matrix (run `48641490820`):

- `validate` ✓
- `fedora-x86_64` ✓ (7m8s)
- `fedora-aarch64` ✓ (5m21s)
- `nuxel-aarch64` ✓ (7m9s)
- `windows-x86_64` ✓ (3m37s)
- `macos-arm64` ✓ (2m21s)
- `macos-x86_64` ✓ (2m21s, cross-compiled from Apple Silicon)
- `android` ✓ (2m33s)
- `publish` ✓ (18s, release created and asset presence verified)

## Tests

| Suite | Result |
|---|---|
| Python control/session conformance | 9/9 pass |
| TCP reference unit tests | 22/22 pass |
| TCP separate-process smoke | pass (H.264 640x360, pair + reconnect) |
| JavaScript wire oracle | 15/15 vectors pass |
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace --locked` | pass (core 10, security 7, transport 3, discovery 5, media 1 + doc-tests) |
| Version-consistency check (`tools/check_version.py`) | pass |
| Native WebRTC two-peer receive decode | blocked (documented in `docs/STATUS.md`) |

## Security audit

- Discovery remains untrusted; authentication is never derived from discovery data.
- Ed25519 identity, single-use pairing tokens, persistent trust records and permission-gated capture are implemented and tested.
- No hardcoded credentials, ZeroTier addresses/network IDs, private keys, or signing secrets are committed.
- The accidentally committed `.codeseeq` agent-state directory (SQLite databases, logs, `installation_id`) was removed from tracking and added to `.gitignore`.
- `LICENSE` (proprietary/`UNLICENSED`) was added to match the existing Cargo metadata.
- No TLS verification bypass, firewall disabling, or OS security bypass exists.

## Three-sweep issue statistics

- Sweep 1 (implementation correctness): 4 findings fixed (portable `ncast-security`, `ncast-app` compile defects, `ncast-android` `no_mangle`, RPM artifact selection).
- Sweep 2 (security/production readiness): 4 findings fixed (committed agent state removed, LICENSE added, secret scan clean, unsigned/development status documented).
- Sweep 3 (release qualification): 4 findings fixed (version sync, unique artifact names, tag-triggered orchestration, runner labels).
- Full record: `CROSS-PLATFORM-ISSUES.md`.

## Signing and notarization status

| Platform | Status |
|---|---|
| Fedora RPM | unsigned |
| Nuxel RPM | unsigned |
| Windows EXE | unsigned (SmartScreen will warn) |
| macOS DMG (arm64/x86_64) | ad-hoc signed, not Developer ID/notarized (Gatekeeper will warn) |
| Android APK | development/debug-signed (not Play Store; upgrades need a stable key) |

No fake publisher credentials were generated and no SmartScreen/notarization approval is claimed. Production signing is documented in `docs/SIGNING.md`.

## Physical device qualification

`NOT_TESTED` — no Galaxy S10+, Moto G7 Power, Pixel, Windows machine, Mac, or Android device was available in this environment. Package generation and architecture verification are reported separately from hardware qualification and must not be read as proof of working screen mirroring.

## Known limitations

- Screen/microphone/system-audio capture backends are not yet wired in this beta; capture never starts silently.
- Native two-peer WebRTC receive decode is blocked in this environment.
- Active mDNS browsing is a roadmap item; manual connection works.
- Android TV is not qualified as a separate layout/remote-control target.
- Physical LAN/WLAN/ZeroTier/browser interoperability is `NEEDS_OWNER_TEST`.

## Remaining blockers

- Production signing credentials (Apple Developer ID, Windows Authenticode, Android release keystore).
- Physical device access for hardware/capture/interoperability qualification.
- The WebRTC receive-decode software gate.

## Platform table

| Platform | Architecture | Package | Build | Install | Runtime | Signing | Download |
|----------|--------------|---------|-------|---------|---------|---------|----------|
| Fedora | x86_64 | `.rpm` | PASS | PASS (local binary verified) | NOT_TESTED | unsigned | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-fedora-x86_64.rpm) |
| Fedora | aarch64 | `.rpm` | PASS | NOT_TESTED | NOT_TESTED | unsigned | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-fedora-aarch64.rpm) |
| Nuxel | aarch64 | `.rpm` | PASS | NOT_TESTED | NOT_TESTED | unsigned | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-nuxel-aarch64.rpm) |
| Windows | x86_64 | `.exe` (NSIS) | PASS | NOT_TESTED | NOT_TESTED | unsigned | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-windows-x86_64-setup.exe) |
| macOS | arm64 | `.dmg` | PASS | NOT_TESTED | NOT_TESTED | ad-hoc | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-macos-arm64.dmg) |
| macOS | x86_64 | `.dmg` | PASS | NOT_TESTED | NOT_TESTED | ad-hoc | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-macos-x86_64.dmg) |
| Android | arm64-v8a (+armv7/x86_64) | `.apk` | PASS | NOT_TESTED | NOT_TESTED | dev-signed | [download](https://github.com/illdynamics/ncast/releases/download/v0.1.0/ncast-0.1.0-android.apk) |

## Published assets (all present and SHA256-verified)

- `ncast-0.1.0-fedora-x86_64.rpm` (x86_64, `ncast 0.1.0`)
- `ncast-0.1.0-fedora-aarch64.rpm` (aarch64, `ncast 0.1.0`)
- `ncast-0.1.0-nuxel-aarch64.rpm` (aarch64, `ncast 0.1.0`)
- `ncast-0.1.0-windows-x86_64-setup.exe` (NSIS 3; embedded `ncast-app.exe` is PE32+ x86-64)
- `ncast-0.1.0-macos-arm64.dmg` (Mach-O 64-bit arm64)
- `ncast-0.1.0-macos-x86_64.dmg` (Mach-O 64-bit x86_64)
- `ncast-0.1.0-android.apk` (arm64-v8a, armeabi-v7a, x86_64 native libs)
- `SHA256SUMS` (all checksums verified OK)
- `release-manifest.json`
- `sbom.json`

## Final result

**BUILD-QUALIFIED BETA.** The shared protocol remains functional and fully tested; every mandatory platform package was genuinely generated in CI, published to GitHub Releases, and independently verified for version, architecture, checksums and contents. Production signing and physical hardware qualification remain outstanding and are reported honestly rather than implied.
