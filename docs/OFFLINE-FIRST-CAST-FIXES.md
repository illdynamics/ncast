# v0.2.0 preflight source fixes

> **Historical record.** This document describes the v0.2.1 candidate. The current release is **v0.2.3**; see [README.md](../README.md) and [STATUS.md](STATUS.md) for current status.


Base: 44f408abdc0fdb657c319010eaffbeea44a1f87e. Branch: cs/ncast-first-cast-v0.2.0.

Source-level changes only; not compiled in assistant environment. Do not claim native receiver working. The native receive path still needs full SDP/ICE sequencing, lifecycle, real network and playback integration. New regression tests cover two decoded-buffer qualification sinks, malformed and IPv6 pairing tokens, and invalid legacy trust records. GUI no longer creates trusted records from token parsing. Identity state paths are persistent and Android uses app-private storage; old ephemeral identities may require re-pairing. Daemon IPC input limits, port validation and receiver identity checks are hardened. Release tag must match the checkout and be on main ancestry; macOS signing failures are no longer suppressed. Agent must run cargo fmt, clippy, tests, native WebRTC receive selftests and Android builds, fix failures, and address remaining gaps (including actual proof of possession, fresh nonce generation, safe concurrent trust-store writes, JNI serialization, platform runtime libraries, and GUI media wiring). Do not apply the previous offline applicator again to this branch; it overlaps these edits. Review the actual diff and port only missing fixes. The candidate version is now v0.2.1; it must not be tagged or published until functional acceptance is reached.
