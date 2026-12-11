# Ncast Documentation

Central technical and operational reference for **Ncast v0.2.2** (first-cast
beta). This revision reflects measured results, not planned functionality.
Unqualified areas are labelled explicitly.

Unqualified areas are labelled explicitly. The canonical owner test plan and
maturity assessment is [../testing.md](../testing.md).

## Overview

Ncast is an independent, local-first casting system. A **sender** originates a
cast; a **receiver** displays it. Ncast owns identity, pairing, session
negotiation and media transport. It does not require Google Cast, AirPlay,
Miracast, a Google account, Google Play Services, or a mandatory cloud service.

Status vocabulary:

- `RUNTIME_PASS` — measured in this repository's automated tests.
- `IMPLEMENTED` — code exists and compiles.
- `PACKAGE_BUILT` — a package artifact was produced by the build.
- `INSTALL_TESTED` — the packaged binary was extracted/installed and run.
- `NEEDS_OWNER_TEST` — requires physical hardware, a display, audio device or
  another machine.
- `NOT IMPLEMENTED` — no functional code yet.
- `BLOCKED` — a software dependency prevents completion.

## Components

| Crate / binary | Purpose |
|---|---|
| `ncast-core` | `ncast.control.v1` envelope, deterministic CBOR, message registry, session state, replay guards |
| `ncast-security` | Ed25519 identity, atomic trust store, pairing tokens/secrets, transcript hashing, signature verification |
| `ncast-discovery` | Interface enumeration, candidate filtering, IPv4/IPv6/hostname endpoint parsing, DNS-SD advertisement |
| `ncast-transport` | Bounded control queue and per-direction replay guards |
| `ncast-media` | Real GStreamer WebRTC send/receive pipelines, capture selection, decode statistics, AppSink RGBA frames |
| `ncast-session` | Mutual authentication, pairing proof, consent, SDP/DTLS transcript binding, session thread orchestration |
| `ncast-app` | Desktop GUI: Cast, Receive, consent, trusted devices, live remote video |
| `ncast-send` | Native CLI sender |
| `ncast-recv` | Native CLI receiver, listener and media self-test |
| `ncast-daemon` (`ncastd`) | Local identity/pairing authority over a Unix socket |
| `ncast-cli` (`ncastctl`) | Control client for `ncastd` |
| `ncast-android` | Android JNI bridge for identity/pairing; media is not implemented |
| `ncast-ios` | iOS C FFI bridge for identity/pairing; media is not implemented |
| `web-receiver/lab` | Same-browser WebRTC laboratory, not a production receiver |
| `reference/tcp-v0.1` | Historical TLS/TCP reference, not wire-compatible |

## Native media

`ncast-media` creates independent sender and receiver sessions:

- **Sender:** `videotestsrc`/screen source → `videoconvert`/`videoscale` →
  VP8 (`vp8enc`) or H.264 (`openh264enc`, falling back to `x264enc` or
  `avenc_h264`, then `h264parse`) → `rtpvp8pay`/`rtph264pay` → `webrtcbin`;
  optional audio source → `opusenc` → `rtpopuspay`.
- **Receiver:** `webrtcbin` source pad → `decodebin` → `videoconvert` →
  `autovideosink`/AppSink/fakesink; audio → `audioconvert` → `audioresample` →
  `autoaudiosink`/fakesink.
- Source pads are linked synchronously in the pad-added callback. Deferring the
  link through the GLib main context raced the first RTP buffers and caused
  `not-linked` failures.
- The sender waits for media readiness before creating its offer so Opus caps
  are negotiated and the audio m-line is present.
- Decoded buffer counters and pixel-change hashes are recorded on the decoded
  pads. The hash intentionally ignores PTS/timing metadata, so a static image
  cannot satisfy the motion gate. The receiver must produce at least 100 video
  buffers and 10 genuinely changing frames in qualification.

### Source selection

| Platform | Screen source | Audio source |
|---|---|---|
| Linux | `pipewiresrc` (optionally `NCAST_PIPEWIRE_NODE`), X11 `ximagesrc` fallback | `autoaudiosrc` / PulseAudio / ALSA |
| Windows | `d3d11screencapturesrc`, `gdiscreencapsrc` fallback | `wasapisrc` |
| macOS | `avfvideosrc capture-screen=true` | `osxaudiosrc` |

`NCAST_CAPTURE=test` forces the moving test pattern on Linux. The test pattern
is the only capture path exercised in CI; real screen capture needs owner
hardware and OS permission.

## Authenticated session protocol

1. **ClientHello** — sender identity public key, fresh 256-bit nonce, profile,
   capability and display name.
2. **ServerHello** — receiver identity, fresh nonce, random session ID, whether
   the sender is already trusted, and whether pairing is required.
3. **PairProof** — for first use, HMAC-SHA256 over the receiver nonce and both
   identities using the single-use 256-bit pairing secret.
4. **ClientAuth / ServerAuth** — detached Ed25519 signatures over a canonical
   domain-separated transcript containing both identities, signer role,
   version, profile, session ID and both nonces.
5. **Consent** — the receiver accepts or denies before any SDP is exchanged.
6. **Offer / Answer / ICE** — SDP and trickled ICE over a bounded,
   length-prefixed JSON stream.
7. **Bind** — after SDP/ICE, each side signs the final transcript containing
   the SHA-256 of the offer+answer and both DTLS fingerprints. A session is not
   reported ready until the peer's binding verifies.
8. **Media** — encrypted DTLS-SRTP video/audio.
9. **Stop** — either side terminates; sockets and pipelines are torn down.

Signaling frames are limited to 1 MiB and are parsed as typed JSON. No secret is
written to logs or command-line arguments (pairing tokens contain a secret, so
treat them as sensitive).

### Security properties and limitation

- Identity possession is proven by Ed25519 signatures; a fingerprint is never
  treated as a public key.
- Pairing secrets are single-use, expire after five minutes and allow at most
  five attempts.
- Replay is prevented by fresh challenges and session-bound signatures.
- Identity substitution, wrong fingerprints, revoked peers, stale tokens and
  consent denial are rejected before media negotiation.
- **Limitation:** the TCP signaling stream is authenticated but not yet wrapped
  in TLS. On-path observers can read SDP/ICE metadata; they cannot forge,
  replay or alter signaling without failing Ed25519 transcript verification.
  Media confidentiality is provided by DTLS-SRTP. TLS transport hardening is a
  release gate for non-beta use.

## Discovery and connection

- Manual endpoints accept `IPv4:port`, `[IPv6]:port` and `hostname:port`.
- `ncast-discovery` advertises `_ncast._tcp.local.` with the real listening
  port; advertisement never grants trust.
- Ordinary OS routing is used. No interface names or overlay addresses are
  hardcoded.
- Ethernet, Wi-Fi, routed private networks and ZeroTier share the same path.
  Physical ZeroTier testing requires owner peers.

## GUI

The GUI uses the same `ncast-session` engine as the CLI:

- **Cast:** token or manual endpoint + fingerprint, source, resolution, FPS,
  bitrate, codec and audio. Pressing Cast starts real authentication and media.
- **Receive:** starts a listener, displays the single-use token, shows a consent
  request with the peer name/fingerprint/address, accepts or denies, renders
  decoded remote video in the window and plays audio.
- **Devices:** lists persistent trusted peers and revokes them.
- **Stop:** tears down the socket, media session and worker threads.

## Qualification

Automated gates:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build -p ncast-recv -p ncast-send
python3 tools/native_interop.py
```

The interop harness starts two independent processes and exercises VP8+Opus,
H.264+Opus, video-only, wrong pairing secret, untrusted identity, wrong
fingerprint and consent denial.

## Packages

- Desktop Linux: `linux-rpm-x86_64`, `linux-rpm-arm64`, `linux-deb-amd64`,
  `linux-deb-arm64`.
- Mobile Nuxel: `nuxel-arm64` RPM only.
- Windows: x86_64 NSIS installer; macOS: arm64 and x86_64 DMGs.
- Android: APK identity/pairing preview; iOS: unsigned IPA + XCFramework
  identity/pairing preview.

## Known gaps

- Android MediaProjection/WebRTC casting and iOS media capture are not
  implemented.
- The production browser receiver is not implemented.
- Adaptive bitrate and automatic reconnection are not implemented.
- TCP signaling is not TLS-wrapped.
- Real screen/microphone capture and physical Windows/macOS/Nuxel/multi-device
  tests are owner-hardware gates.
