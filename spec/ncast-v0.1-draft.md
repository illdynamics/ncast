# Ncast control profile v0.1 — draft 0

Status: experimental foundation, not a complete interoperable standard. The WebRTC-first target is normative only for future profile implementation. `reference/tcp-v0.1` has a different wire format and is not compatible with this profile. No security, platform or media claim may be derived from parsing a control frame alone.

## Transport and envelope

The target control channel is an ordered, reliable, binary WebRTC DataChannel named `ncast.control.v1`. One binary message contains exactly one frame; no concatenation or fragmentation at the Ncast layer. Media is separate RTP/RTCP, protected by DTLS-SRTP. Future transports require a separately negotiated profile. TCP reference uses an independent legacy JSON/MPEG-TS wire format. Do not silently downgrade.

All multibyte header values are big-endian. Total header is 24 bytes.

| Offset | Bytes | Field | Value |
|---:|---:|---|---|
| 0 | 4 | Magic | ASCII NCST |
| 4 | 1 | Major | 1 |
| 5 | 1 | Minor | 0 |
| 6 | 2 | Message type | registry below |
| 8 | 2 | Flags | bit 0 = critical; all others zero |
| 10 | 2 | Reserved | zero |
| 12 | 4 | Payload length | maximum 65536 |
| 16 | 8 | Message ID | unsigned, nonzero |
| 24 | length | Payload | restricted deterministic CBOR map |

Reject incorrect magic/version, reserved bits, flags, lengths, zero ID, malformed CBOR, and unknown critical messages. Unknown noncritical messages may be skipped only after envelope validation. Implementations must not interpret them as commands or grant permission. For negotiated live sessions, enforce message ID uniqueness/replay rules and cap queue/pending count; these connection-level rules are not implemented yet. Decode the length before allocating. Limit unprocessed messages/bytes and apply backpressure in transport code. Never allow a remote message to directly assert local authentication or consent.

### CBOR subset (foundation decision)

RFC 8949 deterministic encoding: definite lengths, shortest unsigned integer/length encoding, unsigned integer map keys in increasing numerical order (also deterministic encoded order for unsigned integers), no duplicate keys. Values may be uint64, bytes, valid UTF-8 text, arrays, maps, false, true or null. No floats, negative ints, tags, indefinite lengths or trailing data. Maximum nesting depth 16 (root depth 0), maximum 4096 CBOR items including keys and containers, maximum 64 KiB payload. This is intentionally a small subset; any extension needs versioned schema and vectors.

### Initial message registry

| Type | Name | Exact payload | Meaning |
|---:|---|---|---|
| 2 | PING | `{0: uint64}` | Echo nonce for conformance/keepalive groundwork |
| 3 | PONG | `{0: uint64}` | Echo same nonce; correlation semantics to be finalized |

All other values are unassigned in this implementation. The research requires HELLO, authenticated capability exchange, session start/accept/reject, stream start, privacy pause/resume, play/pause/seek/volume, stats, errors, stop, resumption; agent must assign and document numeric types and exact schemas before implementing them. Do not use PING/PONG as authentication. Message IDs in a real session are scoped to direction and session; define response correlation explicitly before network exposure. The loopback lab uses a fixed demonstration ID/nonce only.

Golden PING from research, ID 1, payload `{0:1}`:

```
4e4353540100000200000000000000030000000000000001a10001
```

## Local session policy

Idle -> Discovering -> Pairing (new peers) or Authenticating (known peers); PairVerified -> Authenticating -> AuthVerified -> Negotiating -> Consented -> Connecting -> TransportReady -> Streaming. Streaming <-> Paused via local privacy pause/resume. Link loss from Streaming, Paused or Connecting -> Reconnecting; only fresh authentication and consent may return to Connecting. Stop -> Stopping -> Closed; failure -> Error -> Closed. Media is allowed only in Streaming. Local state events are assertions from trusted, separately verified adapters, not wire messages. Closing/failing/pausing must actually stop or neutralize media in the real capture/presentation layer. No production transport currently uses this policy.

## Future authenticated bootstrap

Use long-lived Ed25519 native identities, TLS 1.3 bootstrap with CA validation or securely provisioned pin, QR/high-entropy token binding both identities and fresh session transcript. Sign canonical domain-separated transcript with version/profile, roles, session ID, nonces, exact SDP offer/answer hashes and DTLS fingerprints. Specify transcript encoding, expiry, key confirmation, replay/role/downgrade prevention, trust revocation and tests before implementation. Never send a short code as a secret or hash a short code directly; a later typed-code option needs a reviewed PAKE. Browser pairing needs trusted HTTPS and explicit identity verification; do not suppress TLS warnings or browser permissions. Native app/OS trust storage must be least privilege. No cloud required; do not ship public STUN/TURN as mandatory defaults.

## Discovery and media targets

Untrusted `_ncast._tcp.local.` DNS-SD hint for TLS bootstrap; manual hostname/IP, cached trusted peers and QR must work without multicast. Route through allowed OS interfaces including IPv4, IPv6 and ZeroTier; never hardcode addresses or network IDs. No implicit trust based on network membership. Prefer H.264 Constrained Baseline and Opus; negotiate VP8 fallback, not an unverified universal codec claim. Start at software encoding, 720p30 target; use PipeWire/portal on Linux with explicit consent and SHM fallback, DMA-BUF/V4L2 only with measured full-path support. Separate media URL casting, screen mirror and remote input permissions; remote input out of v0.1 scope.

## Status and conformance

`crates/ncast-core` implements only this envelope, restricted CBOR validation and state guard; `conformance/control.py` is an independently executable Python oracle. `conformance/vectors.json` gives valid/invalid vectors. Browser lab is a synthetic same-page probe, not authenticated production receiver. All security/interop/platform claims require separate evidence. See `docs/STATUS.md`, `docs/THREAT-MODEL.md`, and `NCAST-AGENT-MISSION.md`.
