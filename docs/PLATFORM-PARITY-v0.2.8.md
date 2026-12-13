# Platform parity — v0.2.8

Truthful capability matrix for the v0.2.8 release. Each OS/architecture lists
real backend/API, and each capability is marked by *verification status*:

- **IMPLEMENTED** — source path exists and builds on the target.
- **BUILD TESTED** — the target artifact compiled and packaged (CI or local).
- **INTEROP TESTED** — media actually exchanged between processes/targets.
- **PHYSICAL PASS** — real device foreground test completed with evidence.
- **OS LIMITATION** — the platform cannot do this (genuine restriction).
- **BLOCKED** — implementation path exists but runtime/device access is not
  available in this environment.
- **NOT RUN** — no authorized host/device was available to exercise it.

This documents *verification status* separately from *implementation status*,
because a green build is not feature parity and a preview UI is not a cast.

## Shared protocol and state machine

Desktop platforms share the authenticated session and GStreamer media engine.
Android and iOS currently reuse only core/security identity and token code;
they do not yet implement authenticated network sessions or native media.
Mobile session, transport, capture, playback and discovery are implementation
gaps that block the v0.2.8 release, not OS limitations.

| Capability | macOS ARM64 | macOS Intel | Nuxel ARM64 | Linux x86_64 | Linux ARM64 | Windows x86_64 | Android | iOS |
|---|---|---|---|---|---|---|---|---|
| Cast (screen) | IMPLEMENTED/INTEROP | IMPLEMENTED/BUILD | IMPLEMENTED/INTEROP (live) | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED/NOT RUN | NOT IMPLEMENTED | NOT IMPLEMENTED |
| Receive (render + audio) | IMPLEMENTED/INTEROP (live) | IMPLEMENTED/BUILD | IMPLEMENTED/INTEROP (live) | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED/NOT RUN | NOT IMPLEMENTED | NOT IMPLEMENTED |
| System playback capture | ScreenCaptureKit | ScreenCaptureKit | Pulse monitor | PipeWire/ALSA | PipeWire/ALSA | WASAPI loopback | NOT IMPLEMENTED | NOT IMPLEMENTED |
| Microphone (distinct) | osxaudio | osxaudio | Pulse | Pulse | Pulse | WASAPI | BLOCKED | BLOCKED |
| VP8 / H.264 | both | both | both | both | both | both | BLOCKED | BLOCKED |
| Opus | yes | yes | yes | yes | yes | yes | BLOCKED | BLOCKED |
| Auth + consent | yes | yes | yes | yes | yes | yes | identity only | identity only |
| Trust + revocation | yes | yes | yes | yes | yes | yes | identity only | identity only |
| Remembered peers | yes | yes | yes | yes | yes | yes | not wired | not wired |
| Discovery (mDNS) | yes | yes | yes | yes | yes | yes (scoped) | BLOCKED (NSD) | BLOCKED (Bonjour) |
| Manual IP / IPv6 | yes | yes | yes | yes | yes | yes | partial | partial |
| Stop / reconnect | yes | yes | yes | yes | yes | yes | BLOCKED | BLOCKED |

## Honest notes

- **Android and iOS remain pairing/token previews** on this candidate branch.
  This is a release-blocking implementation gap. Their
  `MainActivity.kt` / `ContentView.swift` and the `ncast-android` /
  `ncast-ios` FFI crates only implement identity + single-use pairing-token
  generation/parsing. Real sender/receiver requires a native WebRTC media
  engine (libwebrtc or a GStreamer mobile port), MediaProjection /
  ReplayKit capture, MediaCodec / VideoToolbox, NSD / Bonjour discovery, and
  platform signing/provisioning. These are substantial, and are not completed
  in this session. They are not mislabeled as casting.
- **Windows** shares the desktop engine, capture backends, and the
  preliminary Windows-specific discovery/interop CI (`be2d560`), but no
  authorized Windows host was available in this session to run the packaged
  runtime/interoperability gates or a physical interactive test. The Windows
  source and installer/CI steps are implemented; runtime verification is
  NOT RUN.
- **DMA-BUF / zero-copy** is explicitly DEFERRED by owner decision; the
  existing `ncast-screen` SHM capture and experimental DMA-BUF export code are
  preserved (see v0.2.7 notes).

## Physical two-way casting (macOS <-> Nuxel over ZeroTier)

Tracked in `docs/TWO-WAY-SCREENCAST-QUALIFICATION-v0.2.8.md`. The ScreenCaptureKit
video backend and the integrated screen + system-audio WebRTC pipeline are
verified via same-host interop (real ZeroTier ICE candidate pair, real screen
and system audio). Physical cross-device foreground acceptance over ZeroTier is
still pending at the time of this write: v0.2.7 shipped physical two-way
test-pattern casting (see its qualification doc); v0.2.8 targets real full
screen + digital system audio in both directions.

## Recheck — 2026-12-13

[Package preflight run 49120273733](https://github.com/illdynamics/ncast/actions/runs/49120273733)
completed the Linux, Nuxel, macOS, Android and iOS build jobs, but failed the
Windows isolated runtime gate: the bundled VP8 self-test reported
`cannot bind ICE to 127.0.0.1`. Installer smoke and final artifact verification
were not established. Successful mobile builds do not supply missing media
functionality. No interactive Windows test was performed.

### Fix — loopback ICE gathering on Windows

Root cause: `run_loopback` pinned both engines to `127.0.0.1`, but libnice only
emits host candidates for addresses it is given or discovers, and its Windows
interface enumeration does not surface `127.0.0.1`. With `add-local-ip-address`
set, automatic discovery is disabled, so gathering produced no candidates and
the engines were reported as unable to bind ICE. The add call itself succeeded;
the failure surfaced when ICE was requested.

The fix (`crates/ncast-media/src/engine.rs`, `local_ice_binding`) normalizes any
loopback address to `::1` on Windows and to `127.0.0.1` elsewhere, so both
sender and receiver bind one loopback family that exists on the platform. LAN
and ZeroTier addresses are unchanged. The workflow gate now also stages the CLI
tools it executes into the isolated runtime directory instead of relying on
`PATH` lookup, and keeps host `ncast-*.exe` directories off `PATH`. A local
macOS self-test and independent-process authenticated interop pass with the
change; the Windows gate must be re-run by package preflight. Until that run and
an interactive Windows session succeed, Windows parity remains unverified.

Physical cross-device acceptance remains pending. Earlier matrix cells marked
INTEROP refer to historical or same-host tests and must not be interpreted as
v0.2.8 physical acceptance. This report does not authorize release.
