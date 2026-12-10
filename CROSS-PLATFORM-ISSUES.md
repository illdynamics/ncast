# Ncast Cross-Platform Issue Sweeps

Three independent repository audits were performed against the `v0.1.0` cross-platform milestone. Findings, fixes, and verification outcomes are recorded below.

## Sweep 1 — Implementation correctness

Findings and fixes:

1. `ncast-security` used unconditional Unix-only filesystem APIs (`PermissionsExt`, `OpenOptionsExt::mode`), which would break Windows/macOS compilation. Fixed with `#[cfg(unix)]` gating; the Unix permission behavior is unchanged and still tested.
2. `ncast-app` (new GUI) had multiple first-compile defects: a missing `getifaddrs` reference, a borrow-check conflict in the trusted-devices list, a non-tail semicolon, and clippy `needless_return`. All fixed; `cargo clippy -p ncast-app --all-targets -- -D warnings` passes.
3. `ncast-android` JNI crate failed with `forbid(unsafe_code)` against the now-unsafe `#[no_mangle]` attribute. Fixed using `#[unsafe(no_mangle)]` and removing the over-broad forbid; the JNI functions themselves remain safe.
4. `build-rpm.sh` selected the first `ncast-*.rpm`, which could be `ncast-debuginfo`, and renamed it as the release artifact. Fixed to exclude `ncast-debug*` and source RPMs; the Fedora x86_64 RPM was rebuilt and the packaged `ncast-app` verified as a valid stripped x86_64 ELF with no missing shared libraries.

Verification: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, Python/JS conformance, TCP reference tests, and the local Fedora RPM build all pass.

## Sweep 2 — Security and production readiness

Findings and fixes:

1. The `.codeseeq` agent-state directory (SQLite databases, bridge logs, `installation_id`, temporary wrappers) had been committed to the repository by a prior session. Removed from tracking and added to `.gitignore`. This removes agent runtime state and any accidental token/log material from the project history going forward.
2. `LICENSE` was missing while `Cargo.toml` declared `UNLICENSED`. Added a `LICENSE` file documenting the proprietary, all-rights-reserved terms without changing the existing license declaration.
3. Confirmed: no hardcoded credentials, ZeroTier addresses/network IDs, private keys, TLS-verification bypasses, or production signing secrets exist in the repository or the new packaging/CI files.
4. All new packaging is unsigned/development-signed by design (no signing credentials), and this status is documented in `docs/SIGNING.md` and the README.

Verification: `git diff --cached` review confirmed only intended files; `git ls-files .codeseeq` is empty; secret-scanning surfaces nothing beyond the expected public placeholder values.

## Sweep 3 — Release qualification

Findings and fixes:

1. Version representations were aligned to the authoritative `VERSION` (`v0.1.0`): Cargo workspace `0.1.0`, RPM `Version: 0.1.0`, Windows NSIS `!define VERSION "0.1.0"`, macOS Info.plist `0.1.0`, Android `versionName "0.1.0"`/`versionCode 1`. `tools/check_version.py` passes.
2. Artifact naming now matches the required matrix and uses unique upload-artifact names so no architecture overwrites another.
3. `release.yml` uses a single tag-triggered orchestration that calls reusable platform workflows, waits for all seven targets, verifies artifacts, generates `SHA256SUMS`/`release-manifest.json`/`sbom.json`, publishes the GitHub Release, and re-verifies every asset. Required build failures cannot be hidden by `continue-on-error`.
4. Runner labels were checked: `ubuntu-latest`, `ubuntu-24.04-arm`, `windows-latest`, `macos-latest`, `macos-13`.

Verification: full local CI equivalent passes; the Fedora x86_64 package is built and verified; the remaining platform builds are qualified in GitHub Actions after the branch is pushed.
