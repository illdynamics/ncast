# First-Cast Issue Log — v0.2.1

> **Historical record.** This document describes the v0.2.1 candidate. The current release is **v0.2.3**; see [README.md](../README.md) and [STATUS.md](STATUS.md) for current status.


Severity: Critical / High / Medium / Low. Status: Fixed / Open / Blocked.

| # | Severity | Area | Issue | Status | Evidence |
|---|---|---|---|---|---|
| 1 | Critical | Media | Native receiver decoded no buffers; `nicesrc` not-linked because pad linking was deferred through the main context | Fixed | VP8/H.264 selftests and interop decode 100+ frames |
| 2 | Critical | Media | Audio m-line missing when the offer raced audio caps | Fixed | Offers now contain `m=audio`; interop decodes Opus |
| 3 | Critical | Media test | Loopback forwarded Answer to the receiver instead of sender | Fixed | Interop passes |
| 4 | Critical | GUI | Cast/Receive/Stop did not invoke the media engine | Fixed | GUI uses `ncast-session`; AppSink test delivers RGBA |
| 5 | Critical | Security | Pairing only parsed a token; no proof of possession | Fixed | Mutual Ed25519 + HMAC handshake |
| 6 | High | Security | No consent gate before SDP/media | Fixed | Manual consent; denial test |
| 7 | High | Security | No SDP/DTLS transcript binding | Fixed | Bind signatures verified; tests |
| 8 | High | Security | Unauthorized identities could proceed | Fixed | Wrong token/identity/fingerprint tests reject |
| 9 | High | Packaging | RPM copied a stale artifact into the v0.2.1 filename | Fixed | Build script selects only the new main RPM |
| 10 | High | Packaging | RPM lacked `ncast-send` and GStreamer runtime deps | Fixed | RPM file/require inspection |
| 11 | High | Media | Peer Stop reported as an error | Fixed | Clean stop stats |
| 12 | Medium | Media | Negotiated codec mislabeled | Fixed | SDP codec detection |
| 13 | Medium | GUI | Live video was not rendered | Fixed | AppSink RGBA + egui texture |
| 14 | Medium | Docs | README/docs claimed no media/receive support | Fixed | Updated docs |
| 15 | Medium | Packaging | Debug subpackages polluted release assets | Fixed | `%define debug_package %{nil}` |
| 16 | High | Android | No MediaProjection/WebRTC media engine; APK is preview-only | **Blocked** | `docs/BUILD-ANDROID.md`, README matrix |
| 17 | High | Security | TCP signaling authenticated but not TLS-wrapped | **Open** | `docs/SECURITY.md` |
| 18 | High | Browser | No production authenticated browser receiver | **Open** | Browser lab is same-browser only |
| 19 | High | Streaming | No adaptive bitrate or automatic reconnect | **Open** | Documented |
| 20 | High | Packaging | Windows/macOS GStreamer bundles not physically verified | **Open** | CI build path added; owner test required |
| 21 | Medium | Capture | Real screen/microphone capture unverified | **Open** | No display/audio device in build environment |
| 22 | Medium | Transport | Routed namespace/ZeroTier not physically tested | **Open** | No overlay peers |
| 23 | Medium | Endurance | No 30-minute endurance run | **Open** | Owner test guide |
| 24 | Low | Docs | Stale v0.1.0 status text | Fixed | README/CHANGELOG/docs updated |

## Verification for fixed critical/high items

- `tools/native_interop.py` (3 positive, 4 negative cases) — PASS.
- `cargo test -p ncast-session` — 4 tests including real media and GUI AppSink.
- `ncast-recv --selftest` for VP8 and H.264 — PASS.
- Fedora RPM extracted and self-tested — PASS.
- `cargo fmt`, Clippy, workspace tests — PASS.

## Release-blocking items

Items 16–19 and 20 are release blockers for an all-platform
`READY_FOR_OWNER_BETA_TEST` claim. Item 16 is a hard software blocker. A
Linux/Fedora owner-test prerelease may be published only with these limitations
stated explicitly.
