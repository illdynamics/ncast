# OPERATION PENGUIN FIRST CAST — v0.2.1 FINAL BETA


> **Historical brief.** This was the v0.2.1 mission. The current release is **v0.2.4**; use the current release-engineering documentation.

Repository: https://github.com/illdynamics/ncast

Feature branch: `cs/ncast-first-cast-v0.2.0`

Final target version: **v0.2.1**

## STARTING POSITION

Read these files completely:

- `./NCAST-FIRST-CAST-MISSION.md`
- `./docs/OFFLINE-FIRST-CAST-FIXES.md`
- `./docs/RELEASE-REPAIR-v0.2.1.md`

The repository has already been version-bumped to v0.2.1.

The previous Rust formatting failures have been fixed and a successful CI run has confirmed formatting, Clippy, workspace tests, conformance and browser WebRTC tests.

Release orchestration, package preflight and dependency installation resilience have also been improved.

Do not reapply previous patches.

Do not downgrade or bump the version again.

Inspect the latest GitHub Actions results and fix any remaining CI or package-preflight failures before proceeding.

## PRIMARY MISSION

Execute the complete first-cast mission from Stage 00 through Stage 08.

Deliver a genuinely functional Ncast v0.2.1 beta that is ready for physical testing by me.

The entire purpose of this mission is to make actual casting work.

Complete:

- Native WebRTC sender and receiver.
- Fix all native receive-decode blockers.
- Actual H.264, VP8 and Opus transmission and decoding.
- Secure authenticated network signaling.
- Real device discovery and pairing.
- Manual IPv4, IPv6 and hostname connections.
- Persistent trusted device identities.
- Functional Cast, Receive and Stop buttons.
- Real screen capture.
- Real audio transmission.
- Real video rendering and audio playback.
- Native Fedora and Nuxel casting.
- Native Windows casting.
- Native macOS Silicon and Intel casting.
- Native Android casting.
- Native-to-browser casting.
- Ethernet and Wi-Fi interoperability.
- Routed private-network and ZeroTier compatibility.
- Adaptive streaming and reconnection.
- Explicit consent and privacy protection.

Do not introduce mandatory proprietary casting services, Google Play Services, mandatory cloud dependencies or Android userspace dependencies on Nuxel.

## MANDATORY SOFTWARE QUALIFICATION

Prove that actual encrypted video and audio travel between two independent Ncast processes.

Prove that the receiver decodes and displays real changing video frames.

Prove that the GUI controls invoke the actual media engine.

Prove that pairing performs real authentication instead of simply parsing a token.

Prove that unauthorized devices cannot start or receive sessions.

Run real capture tests wherever the environment supports them.

Never substitute synthetic GUI status messages, encoder-only tests or successful compilation for functional casting.

Complete all possible automated testing and CI qualification before handing over the release.

Only genuine physical hardware-dependent tests may remain for the repository owner.

## TRIPLE FINAL AUDIT

Perform three independent full-repository issue-fixing sweeps:

1. Implementation correctness, functionality and stability.
2. Security, privacy, permissions and resource management.
3. Packaging, documentation, CI/CD and release integrity.

Fix every critical and high-severity issue.

Record all findings, fixes and verification evidence.

## VERSION AND DOCUMENTATION

Keep `./VERSION` at exactly `v0.2.1`.

Verify all application and package metadata matches this version.

Update and finalize:

- README.md
- CHANGELOG.md
- docs/DOCUMENTATION.md
- docs/ARCHITECTURE.md
- All platform build guides
- Installation instructions
- Security documentation
- Interoperability matrix
- Release engineering documentation
- Mermaid architecture diagrams

Preserve `./ncast-logo.png` in the README.

Create:

`./docs/OWNER-TEST-v0.2.1.md`

Include exact installation instructions, pairing procedures, casting instructions and troubleshooting steps for all supported platforms.

## FINAL GIT AND RELEASE PROCEDURE

After all mandatory functional acceptance criteria pass:

1. Git add all intended changes.
2. Commit everything.
3. Push to `cs/ncast-first-cast-v0.2.0`.
4. Create or update the PR targeting main.
5. Monitor every required CI check.
6. Fix all failures.
7. Merge the PR into main after successful qualification.
8. Verify the merged main commit.
9. Create the annotated `v0.2.1` tag.
10. Push the tag.
11. Verify that the release workflow has actually triggered.
12. Monitor every release build until completion.
13. Investigate and fix any failures.
14. Verify all seven installers.
15. Verify package architectures, versions, runtime dependencies, signatures and SHA256 checksums.
16. Publish the verified GitHub prerelease.

Expected mandatory assets:

- ncast-0.2.1-linux-rpm-x86_64.rpm
- ncast-0.2.1-linux-rpm-arm64.rpm
- ncast-0.2.1-nuxel-arm64.rpm
- ncast-0.2.1-windows-x86_64-setup.exe
- ncast-0.2.1-macos-arm64.dmg
- ncast-0.2.1-macos-x86_64.dmg
- ncast-0.2.1-android.apk
- SHA256SUMS
- release-manifest.json
- sbom.json

Do not overwrite existing published tags.

Do not bypass failing CI.

Do not stop after merging.

Do not stop after triggering the release.

Do not stop while mandatory release builds are running.

Do not report working casting if actual media transmission remains broken.

## FINAL DEFINITION OF DONE

Ncast v0.2.1 must be classified as:

**READY_FOR_OWNER_BETA_TEST**

Only use this classification when mandatory functional software tests pass, actual casting is implemented and every required installer has been successfully built, published and verified.

Create the final `NCAST-FIRST-CAST-REPORT.md` containing test results, release URLs, download links, signing status, known limitations and remaining physical hardware tests.

If genuinely blocked, document the blocker rather than fabricating success.

ONE PROTOCOL.

REAL CASTING.

ALL SUPPORTED PLATFORMS.

PENGUIN HAPPINESS.

NO BS.

START NOW.
