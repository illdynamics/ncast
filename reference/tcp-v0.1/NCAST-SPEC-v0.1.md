# Ncast Protocol Specification v0.1 (implemented subset)

Status: draft, matches `ncast.py` in this directory. Normative keywords follow RFC 2119.
This document describes exactly what the reference implementation does. Anything not
described here is out of scope for v0.1 and MUST NOT be assumed.

## 1. Scope

Ncast v0.1 defines authenticated, encrypted casting of one H.264 video stream from a
sender to a receiver over any IP path that connects them (LAN, Wi-Fi, USB Ethernet,
hotspot, or an overlay such as ZeroTier). It defines:

- device identity and pinning,
- a one-time out-of-band pairing token,
- a challenge-response handshake,
- session consent and media carriage.

Not in v0.1: discovery (mDNS/DNS-SD), audio, remote input, multiple simultaneous
sessions, keepalive, QUIC/WebRTC transports, browser receivers, resumption, and multiroom.

## 2. Terms

- **Sender**: the device that encodes and transmits media. Initiates connections.
- **Receiver**: the device that listens, authenticates senders, asks the user for consent
  and presents media. Accepts connections; never sends media unsolicited.
- **Device key**: an Ed25519 key pair (RFC 8032). Public key = 32 raw bytes, hex-encoded.
- **TLS pin**: SHA-256 over the DER SubjectPublicKeyInfo of the receiver's TLS certificate.

## 3. Transport

- TLS 1.3 only (`minimum_version = TLSv1_3`), over TCP. Default port 47878.
- Each device uses a self-signed certificate whose key is its device key.
- Peers MUST NOT rely on the TLS certificate chain. They MUST check the TLS pin
  (when known) and the application-layer signatures in section 6. Certificate
  validation via a CA is not used.

## 4. Framing

Each frame is a 5-byte header followed by a payload:

| Field  | Size | Encoding                              |
|--------|------|---------------------------------------|
| type   | 1    | `0` = control (UTF-8 JSON), `1` = media |
| length | 4    | unsigned big-endian payload length    |

Limits (receivers MUST enforce before allocating):

- control payload ≤ 65 536 bytes; media payload ≤ 1 048 576 bytes.
- Any other type value is a protocol error.
- Before authentication, a receiver MUST accept only control frames (media frames are
  refused without reading their payload).

Control messages are JSON objects with a string `type` field, serialized with sorted
keys and no whitespace. JSON was chosen for v0.1 for debuggability. CBOR is the planned
v0.2 canonical encoding, because the v0.1 framing is independent of the payload encoding.

## 5. Pairing token

A receiver in pairing mode generates a 256-bit secret and displays:

```
ncast://pair?v=1&fp=<64 hex TLS pin>&s=<RFC 4648 base32 of the secret, no padding>&h=<host>:<port>
```

- The token MUST be transferred out of band (QR code, typed text). It MUST NOT be sent
  over the network.
- The window is valid for 300 seconds, accepts at most 5 failed proofs, and is consumed
  by the first successful pairing (single use).
- Because the secret has 256 bits of entropy, the proof in section 6.2 cannot be
  brute-forced offline. Short human codes (for example 6 digits) MUST NOT be used
  with this construction; they would need a PAKE such as SPAKE2.

## 6. Handshake

```
Sender                                          Receiver
  |-- TLS 1.3 handshake -------------------------->|
  |   (sender checks TLS pin if known)            |
  |<-- challenge {pub_r, nonce_r} ----------------|
  |-- hello {pub_s, nonce_s, sig, [pair]} ------->|
  |<-- welcome {pub_r, sig_r, paired} or error ---|
  |-- open {mode, codec, w, h, fps, title} ------>|
  |<-- accept | reject ----------------------------|  (user consent)
  |== media frames (type 1) ====================>|
  |-- control {type: stop} ---------------------->|
```

### 6.1 challenge (receiver → sender)

`{"type":"challenge","v":1,"pub":"<hex32>","name":"...","nonce":"<hex32>"}`

`nonce_r` MUST be 32 fresh random bytes per connection.

### 6.2 hello (sender → receiver)

`{"type":"hello","v":1,"pub":"<hex32 pub_s>","name":"...","nonce":"<hex32 nonce_s>","sig":"<hex64>"}`

- `sig` = Ed25519 signature over `"ncast/v1/hello" ‖ nonce_r ‖ pub_r ‖ pub_s`.
- If pairing, the hello also carries `"pair":"<hex32>"` where the value is
  `HMAC-SHA256(secret, "ncast/v1/pair" ‖ nonce_r ‖ pub_r ‖ pub_s)`.

The receiver MUST verify `sig` against `pub_s`, MUST verify `pair` with a constant-time
comparison when present, and MUST refuse a hello whose signature was not produced over
the nonce it issued in this connection. This is the replay defence.

### 6.3 welcome (receiver → sender)

`{"type":"welcome","v":1,"pub":"<hex32>","name":"...","sig":"<hex64>","paired":bool}`

`sig` = Ed25519 over `"ncast/v1/welcome" ‖ nonce_s ‖ pub_s ‖ pub_r`. The sender MUST verify it
against `pub_r` from the challenge. Only then is the receiver authenticated.

On a successful pairing the receiver adds `pub_s` to its trust store. On a successful
pairing the sender adds `pub_r`, its name, and the TLS pin to its trust store. Pairing
proofs MUST NOT be accepted in any other context.

### 6.4 Refusals

`{"type":"error","reason":"..."}` with one of: `malformed`, `bad-signature`,
`bad-pairing-token`, `pairing-closed`, `untrusted`, `expected-open`. The connection is
then closed. Reasons are informational and do not need to be secret.

## 7. Session and consent

`open` carries `mode` (must be `media`), `codec` (must be `h264`), `width`, `height`,
`fps`, and a `title` of at most 128 characters. The receiver MUST obtain explicit
consent. The reference receiver prompts on its console; an unattended `--accept-all`
flag exists for testing and MUST NOT be used on a shared device. A refusal is
`{"type":"reject","reason":"unsupported"|"declined"}`.

On `accept`, the sender streams type-1 frames. Each frame is a chunk of MPEG-TS bytes
(≤ 12 032 bytes in the reference). The sender ends the session with
`{"type":"stop"}`. The receiver MUST stop accepting media after `stop`, MUST close the
connection, and MUST NOT retain a session.

The receiver MUST show a visible state while casting (the reference prints a banner
and keeps the console open) and MUST stop when the user presses Ctrl+C.

## 8. Media

- Codec: H.264, profile Constrained Baseline (`-profile:v baseline`), yuv420p. Chosen
  because it is the most widely decodable profile on existing hardware.
- Container: MPEG-TS, so the receiver needs no timing knowledge to store or decode.
- Rate control in the reference: 3 Mbps CBR-like (`-b:v 3M -maxrate 3M -bufsize 6M`),
  GOP = 2 seconds.
- Audio: not in v0.1.

## 9. Security considerations

- **Passive eavesdropping**: prevented by TLS 1.3.
- **Active MITM at first contact**: prevented if the token is obtained over an
  authentic channel. A MITM that substitutes a certificate fails the pin check before any
  application data is sent (tested).
- **MITM with a valid token captured by the attacker**: out of scope; the token is a
  bearer secret for one pairing and MUST be treated as a credential.
- **Replay**: prevented by per-connection nonces (tested with stale signatures and with a
  stale pairing proof).
- **Unsolicited media**: impossible. The receiver accepts media only after a trusted hello
  and an explicit consent.
- **Online pairing guessing**: limited to 5 attempts per window, then the window closes.
- **Denial of service**: a single-threaded receiver handles one connection at a time with
  a 15-second timeout per handshake. A slow client can delay others by up to that time.
  This is a known v0.1 limitation.
- **Trust storage**: `peers.json` is plaintext. The device key file is created with mode
  0600. Compromise of the device account compromises the device identity.
- **ZeroTier and VPNs**: overlay membership is not authentication. Ncast checks run inside
  any overlay.

## 10. Versioning and extensions

`v` is carried in every handshake message. A receiver MUST refuse a version it does not
implement with `malformed`. Unknown control `type` values during media are protocol errors
in v0.1. Future versions will define an extension negotiation list in the hello.

## 11. Known gaps (v0.1)

- No keepalive or liveness detection. A silently dead peer is detected only by socket
  errors or the 60-second media timeout.
- No discovery; the token carries the address.
- No congestion control beyond TCP. A slow receiver stalls the sender.
- One session at a time; no queueing.
- No revocation UI; the receiver can only delete entries from `peers.json`.

## Foundation import hardening addendum

First pairing MUST supply the out-of-band TLS pin before any connection. The Ed25519
public key in the receiver challenge MUST equal the public key in the actual TLS
certificate. No new transport interoperability is implied. This is a separate
experimental reference; the draft WebRTC control envelope is in `../../spec/`.
