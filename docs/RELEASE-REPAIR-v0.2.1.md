# Release repair — v0.2.1 candidate (2026-12-10)

> **Historical record.** This document describes the v0.2.1 candidate. The current release is **v0.2.4**; see [README.md](../README.md) and [STATUS.md](STATUS.md) for current status.


- Failed run: https://github.com/illdynamics/ncast/actions/runs/48656411917 (feature-branch Ncast CI, not a release workflow). Job 149545313685 stopped at `cargo fmt --all --check`; conformance, version-check and browser-lab passed. Clippy and Rust tests did not execute on that run.
- Applied all eight reported formatting hunks in five Rust files. Version metadata and Cargo.lock updated in commit 2df5c6a97c8f8974ef2b2ba8966802cc2144a37a. Android versionCode raised from 1 to 3; no downgrade or tag rewrite.
- Package preflight uses the same seven platform build jobs without release publication. The release workflow reuses CI and verifies staged downloads before publishing a prerelease.
- Published v0.1.0 remains intact; no v0.2.1 tag or release has been created. Candidate status is NOT READY FOR OWNER TEST until full functional gates pass. CI and package preflight must be checked on the current exact commit; do not infer success from a push.
- Continue on cs/ncast-first-cast-v0.2.0 and follow NCAST-FIRST-CAST-MISSION.md (target v0.2.1). Fix any remaining compiler, runtime, packaging or workflow failures. Real independent native WebRTC decode, authenticated signaling, actual GUI media sessions and capture are still mandatory. Do not publish a merely build-qualified beta as working.

## Follow-up CI evidence

- https://github.com/illdynamics/ncast/actions/runs/48657971031 completed successfully: Rust fmt, Clippy, locked tests, version, conformance and browser lab all passed on commit 2df5c6a9.
- https://github.com/illdynamics/ncast/actions/runs/48658410718 failed before package builds in qualification / rust: Ubuntu apt only refreshed the Microsoft repository and could not locate GStreamer and GUI development packages (exit 100). This is an infrastructure/dependency acquisition failure, not a Rust compilation failure. Added a bounded, signature-verified apt retry and official Ubuntu archive fallback. Fresh preflight is required; no package pass is claimed yet.
