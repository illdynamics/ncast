# Verification status — foundation handoff

Version `0.1.0-alpha.0` (chosen for development foundation; not a release). Report date 2026-12-10.

## Executed locally

| Check | Result |
|---|---|
| Uploaded TCP reference before changes | PASS, 20/20 unittest cases |
| Hardened TCP reference | PASS, 22/22 unittest cases (2 new regressions) |
| New Python control and state suite | PASS, 9/9 unittest cases |
| Golden and negative vectors | PASS, 15 vectors inside the suite |
| Deterministic mutated frame corpus | PASS, 5,000 cases inside the suite |
| Separate-process TCP smoke | PASS, first pairing and reconnect, each H.264 640×360 with 30 decoded frames at configured 30fps |
| Rust compilation / unit tests | NOT RUN: no rustc/cargo in this environment |
| Chromium WebRTC lab | BLOCKED: page navigation returned `net::ERR_BLOCKED_BY_ADMINISTRATOR` for localhost; no frames or media results measured |
| GitHub write | BLOCKED: repo size 0, no branches; first README commit returned 403 `Resource not accessible by integration` despite repository metadata reporting push permission |
| Real screen/audio, two-machine LAN/WLAN, ZeroTier, devices, browser interoperability | NOT RUN |

Test environment: Python 3.13 (check interpreter if reproducing), cryptography 46.0.4, FFmpeg/ffprobe with libx264, Chromium 144. Local loopback tests do not establish remote connectivity, latency, throughput, hardware acceleration or production security. CI configuration is included but has not run on GitHub.

## Changes to imported reference

- First-pair `cast()` requires a valid out-of-band pin before opening a socket.
- Application receiver challenge key must match the TLS certificate's Ed25519 key.
- Two regression tests, README warning, and spec addendum added; historical research report retained verbatim.
- Remaining issues: output overwrite, one connection at a time, no keepalive, no IPv6 receiver qualification, token CLI argument exposure, unbounded disk usage, incomplete key-store permission/atomicity checks, no live playback, subprocess stderr handling may stall, no full channel-bound transcript or independent audit. Do not deploy as production service.

## Delivery

Local Git history: `main` contains a minimal bootstrap README; `cs/ncast-protocol-foundation` contains the foundation commit. Neither remote ref was created by this session. The Git bundle preserves both commits. Restore with `git clone -b cs/ncast-protocol-foundation <bundle>`, add real `origin`, verify remote state, then push without force. If remote main now exists, cherry-pick the foundation commit onto a new branch from origin/main instead of overwriting history. See mission.
