# Security — Ncast v0.2.3

## Identity

- Each installation generates an Ed25519 key pair on first use.
- The private seed is stored in an OS-private directory with atomic writes
  (`0600` on Unix, app-private storage on Android).
- A fingerprint is SHA-256 of the raw public key. A fingerprint is never
  accepted as a public key.
- Trust records are stored atomically and validated for internal consistency
  (public key ↔ fingerprint) before use.

## Pairing

- `ncast://pair?...` tokens carry the receiver fingerprint, a 256-bit
  single-use secret, host and port.
- Tokens are sensitive: anyone who obtains an unused token during its lifetime
  may attempt pairing. Share only out-of-band.
- The receiver's secret expires after five minutes and is consumed on success.
- At most five failed attempts are accepted per secret.
- The sender computes an HMAC-SHA256 proof over the receiver's fresh nonce and
  both identities.
- The sender separately signs a canonical transcript with its Ed25519 key, so
  knowing the HMAC secret alone is insufficient: possession of the identity key
  is also required.
- The receiver verifies both and then persists the sender identity. Discovery
  never grants trust.

## Session authentication

The transcript binds:

- signer role (sender/receiver),
- both Ed25519 identities,
- wire major/minor version,
- profile,
- random session ID,
- both fresh nonces,
- SHA-256 of offer+answer,
- DTLS fingerprint(s),
- media capability.

Both parties sign after SDP/ICE. The session is not reported ready until the
peer's binding verifies and its DTLS fingerprint matches its SDP. This prevents
identity substitution, role swapping, SDP substitution and replay.

Receiver consent is required before SDP is exchanged unless the operator
explicitly runs `--accept` in automation.

## Media

Media uses DTLS-SRTP through GStreamer `webrtcbin`. Video is VP8 or H.264;
audio is Opus. RTP and RTCP are encrypted by DTLS-SRTP.

## Known limitation: signaling transport

The TCP signaling stream is authenticated and replay-protected by the
handshake and transcript signatures, but it is **not yet wrapped in TLS**. An
on-path observer can see SDP/ICE metadata (IP addresses, codecs, SSRCs). They
cannot forge, alter or replay signaling without failing the Ed25519 checks, and
they cannot decrypt media. TLS wrapping is a release gate for non-beta use.

## Resource bounds and abuse resistance

- Signaling frames are length-prefixed and capped at 1 MiB.
- Handshake and consent phases have bounded timeouts.
- Trust writes are atomic and roll back on failure.
- Media queues are bounded and leaky toward downstream.
- Receiver consent can be denied; denied peers see no SDP.
- Revoked peers fail the trust check and require a new pairing.

## Reporting

Do not publish pairing tokens, private keys or unredacted logs containing them.
Report security issues privately to the repository owner before public
disclosure.
