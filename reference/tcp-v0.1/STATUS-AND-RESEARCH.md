# Ncast v0.1: status, verification and research conclusions

## 1. Bottom line

Ncast v0.1 is a working, tested reference for an authenticated, encrypted, consent-based
H.264 casting session over any IP path. It runs as two processes and streams real video.
It is NOT yet a product that runs out of the box on your phones or TVs. The gap is
platform work, not protocol work. Section 4 lists exactly what it runs on today.

## 2. What was verified (in this sandbox, Linux x86_64)

Verified by the 20-test suite (`python3 -m unittest discover -s tests -v`, all passing):

- Frame framing: round trip, size limits, unknown types, truncated streams, invalid JSON,
  media refused before authentication.
- Pairing token: parsing, rejection of malformed tokens.
- TLS 1.3 negotiated on every connection.
- Wrong TLS pin: refused before any application message (MITM substitution case).
- Pairing with a valid token; pairing token is single use.
- Wrong token attempts; lockout after 5 failures.
- Reconnect without token using the stored record; refused locally without a record.
- Unpaired sender refused with `untrusted` by the receiver.
- Replay: hello signed over a stale nonce refused; pairing proof bound to a stale nonce refused.
- Consent: a declining receiver blocks the session.
- Media: a 2-second 320×240 @25 fps stream decodes with ffprobe as H.264 at the right size,
  with ≥ 40 frames (50 expected).
- Encoder failure is reported to the sender.

Verified by a real two-process run (`receive --pair` + `send --token` + `send --peer`):
pairing, a 640×360 @30 fps 3-second cast, and a token-free reconnect. The receiver decoded
30 frames from the 1-second reconnect file. The first session's file was overwritten by
design (see gaps).

## 3. What was NOT verified

- No physical devices. I have no access to the Galaxy S10+, Moto G7 Power, or Pixel
  10 Pro XL. Nothing here has run on them.
- No cross-machine test on a real LAN, Wi-Fi, USB Ethernet, hotspot, or ZeroTier. All
  tests use 127.0.0.1. The code is address-agnostic, but that is not proof.
- No screen capture. The `x11` source is implemented but untested (there is no X server
  here). Wayland/PipeWire/DMA-BUF capture is not implemented.
- No performance measurements. I did not measure latency, CPU, or bandwidth on any device.
  The 80 ms and 45% figures in the attached prompt are arithmetic models, not measurements.
- No security audit. The design has been reasoned through and tested for the listed
  attacks, but not reviewed by an independent cryptographer.
- No repository access. In this session I did not open the GitHub repository. Claims about
  its contents in the attachments are unverified.

## 4. Does it work on existing devices out of the box?

| Device / platform | Runs v0.1 today? | What is needed |
|---|---|---|
| Linux desktop or laptop with Python 3.10+, `cryptography`, ffmpeg+libx264 | Yes (tested here on Linux) | Install dependencies |
| Raspberry Pi / other ARM64 Linux with the same dependencies | Probably; not tested | Verify ffmpeg+libx264 and Python |
| Nuxel S10+ (postmarketOS-style Linux userspace) | Unknown | Verify Python, cryptography, and an H.264 encoder on the device; capture backend absent |
| Android phone or tablet | No | Native app (MediaProjection + MediaCodec) speaking the same protocol |
| iPhone / iPad | No | Native app; screen capture restricted |
| Windows / macOS | No | Port; the protocol is portable, the capture and packaging are not |
| Smart TV / Chromecast / Fire TV / Roku | No | Receiver app per platform, or an HDMI receiver box |
| Any browser | No | See section 6 (browser receiver) |

So "out of the box on existing devices" is not met by v0.1. It is met for Linux machines
that have Python and ffmpeg.

## 5. Research answers (the 27 questions in the attached prompt, condensed)

1. **What is Ncast?** An application-level casting protocol: identity, pairing, consent, and
   media over an authenticated, encrypted stream. Spec: NCAST-SPEC-v0.1.md.
2. **What makes it independent?** Its own handshake and consent model over standard
   primitives (TLS 1.3, Ed25519, HMAC-SHA256). No vendor account, cloud service, or SDK.
3. **Transport?** TLS 1.3 over TCP for v0.1. Chosen for simplicity and because it is in
   every standard library. Known cost: TCP head-of-line blocking hurts live video under
   loss. QUIC (RFC 9000 with RFC 9001 for TLS) is the planned v0.2 media path.
4. **Mandatory codec?** H.264 Constrained Baseline. It has the widest existing hardware
   decode support. Licensing notes in section 6.
5. **Security model?** Pinned receiver TLS certificate from an out-of-band token. Ed25519
   identities with per-connection signed challenges. HMAC pairing proofs bound to fresh
   nonces. No unsolicited media. Consent on every session.
6. **Discovery?** Not in v0.1. The token carries the address. mDNS/DNS-SD is planned, and
   discovery results must be treated as untrusted until the peer authenticates.
7. **Language and libraries?** Python with `cryptography` and an ffmpeg binary. Chosen
   so the reference is short and verifiable now. A production core should be Rust or C
   with the same wire format, shared via golden test vectors.
8. **Ethernet, Wi-Fi, ZeroTier?** Address-agnostic TCP, so it should work on all of them.
   ZeroTier membership is not authorization, which the design already respects. Remote
   use needs real testing.
9. **Browser secure receive?** Not solved in v0.1. See section 6.
10. **Nuxel Wayland capture?** Not implemented. The attached repo notes say the portal
    configuration omits ScreenCast because of a PipeWire access issue. That must be
    resolved first.
11. **DMA-BUF without destabilizing the compositor?** Open research question. Not started.
12. **Devices that can realistically hardware-encode?** Unknown until probed on device.
    A GPU existing does not mean a working encoder exists. Verification steps are in section 7.
13. **Native receivers?** Linux is the only platform the reference runs on. Others need ports.
14. **Adapters?** Chromecast, AirPlay, and Miracast devices do not speak Ncast. They need
    a gateway or are unsupported.
15. **MVP?** Pairing, encrypted control, consent, and H.264 over TCP between two Linux
    machines. That is what v0.1 contains.
16. **Postponed?** Discovery, audio, screen capture on Nuxel, QUIC, browser receiver,
    remote input, keepalive, multiroom, and TV receivers.
17. **Largest risks?** Capture on Nuxel's graphics stack, hardware encoder availability,
    browser security restrictions, TCP latency under loss, and the absence of a security
    audit.
18. **Fastest credible path to a real screen cast?** An X11 or Wayland desktop source on a
    Linux laptop, using the existing `x11` source hook and then PipeWire.
19. **Remaining uncertainty?** Everything on device. See section 7.

## 6. Browser receiver and licensing constraints (checked this session)

- **Chrome Local Network Access.** Chrome requires a user permission for requests from a
  public origin to local or loopback addresses. It applies only from secure contexts, so a
  plain-HTTP page cannot request it. A self-signed HTTPS page would still need a trusted
  origin. So a zero-setup browser receiver is not feasible without a trusted certificate
  the user installs. The Chrome team's own LNA guidance says WebSockets, WebTransport,
  and WebRTC are not gated in the first milestone, but that could change, so do not
  design around it.
- **H.264 licensing.** Ncast does not bundle a codec. It calls an external ffmpeg binary.
  Patent exposure sits with whoever distributes an encoder or decoder, or streams
  commercially. Via LA changed AVC streaming fees in 2026 for new unlicensed implementers
  (tiered, with a cap only for small or nascent platforms). This is not legal advice.
  Review it before shipping a commercial product. The libx264 encoder itself is GPL-2.0,
  which is compatible with invoking it as a separate program.

## 7. Next experiments, with decision criteria

1. **Device probe.** On the S10+ and other devices, run:
   `python3 -c "import cryptography"`, `ffmpeg -encoders | grep -E "h264|v4l2"`, and
   `ls /dev/video*`. GO if Python and an H.264 encoder are present. Hardware encode only
   counts once it is measured on the device. NO-GO for on-device encoding if neither
   libx264 nor a V4L2 encoder works.
2. **Two-machine LAN test.** Run `receive --bind <LAN IP>` on one machine and `send` from
   another. GO if the same video decodes on the receiver.
3. **ZeroTier test.** Pair over the ZeroTier address. GO if it works and the token's host
   is that address. Measure throughput and frame loss.
4. **Loss and latency test.** Use `tc netem` on Linux with 2% loss and 100 ms delay. Compare
   capture-to-display latency with a timestamped source. GO if latency stays bounded at
   the cost of dropped frames. NO-GO if latency grows without limit.
5. **Security review.** Independent review of the handshake and pinning code.

## 8. Go / conditional go / no-go (v0.1)

| Capability | Verdict | Reason |
|---|---|---|
| Authenticated, encrypted pairing and reconnect (Linux↔Linux, loopback) | GO | Tested |
| Same across a real LAN | CONDITIONAL GO | Address-agnostic code; not run across machines |
| Remote casting over ZeroTier | CONDITIONAL GO | Not run |
| H.264 media from a file or test source | GO | Tested with ffprobe |
| Screen mirror from X11 on Linux | CONDITIONAL GO | Hook exists, not run |
| Screen capture on Nuxel (Wayland/PipeWire/DMA-BUF) | NO-GO for v0.1 | Not started; portal issue open |
| On-device hardware encode on S10+ / Moto / Pixel | UNKNOWN | Needs device probe |
| Zero-setup browser receiver | NO-GO | LNA and secure-context constraints |
| Android / iOS / Windows / macOS / TV apps | NO-GO for v0.1 | Not built |
| Audio casting | NO-GO for v0.1 | Not built |
| Discovery (mDNS/DNS-SD) | NO-GO for v0.1 | Not built |
| Remote input | NO-GO | Deferred by design |

## 9. Review of the attached prompts

- Two versions of the same prompt were attached. The first has ChatGPT tracking parameters
  on its links and leftover citation artifacts such as "rfc-editor.org+3". The second is
  clean. I used the second as the authoritative version.
- The prompt asks for 20 research documents, 27 sections, and a 9-stage plan in a single
  research pass. That is too much to verify in one pass, so I narrowed it to what can be
  built and tested.
- Its arithmetic is correct: 3.98 Gbps raw RGBA at 1080p60, 1.49 Gbps NV12, 12 Mbps is
  about 332× smaller, and 45% link utilization is 12 × 1.12 ÷ 30. Its latency breakdown
  sums to about 80 ms. These are models, not measurements.
- It asks for a SAS or PAKE pairing. I chose a 256-bit out-of-band token instead. A
  6-digit code combined with an HMAC proof can be brute-forced offline by a MITM who
  captured the proof, so a short code without a PAKE is unsafe.
- Claims about the repository (24,983 entries, specific files, a hardcoded ZeroTier address
  in WayVNC) and about the S10+, Moto G7 Power, and Pixel 10 Pro XL hardware are unverified.
  I did not check them in this session.

## 10. Known bugs and limitations (v0.1)

- `--out` is overwritten on every session. Use a different path per session.
- The receiver handles one connection at a time. A slow client can delay others for up to 15 s.
- No keepalive. A silently dead peer is detected only by socket errors or a 60 s media timeout.
- The receiver prompts on the console. There is no GUI, no QR rendering, and no notification.
- `peers.json` is plaintext. Revocation means deleting the entry by hand.
- There is no congestion control beyond TCP.
