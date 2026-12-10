# Ncast Control Wire Specification — v1.0 (normative)

Status: finalized for implementation. This document is the single authoritative wire
definition for the `ncast.control.v1` DataChannel profile. It supersedes
`spec/ncast-v0.1-draft.md` (retained as the historical draft). Product version and wire
version are distinct: a product may be `0.1.0-alpha.0` while speaking wire
major=1 / minor=0.

## 1. Transport

The control channel is an ordered, reliable WebRTC DataChannel named `ncast.control.v1`
(`ordered=true`). Each logical message is sent as exactly one SCTP message; the Ncast
layer carries exactly one frame per message. Media travels over RTP/RTCP protected by
DTLS-SRTP and is never multiplexed into the control channel. The legacy TLS/TCP reference
(`reference/tcp-v0.1`) uses an unrelated JSON/MPEG-TS wire format and is not this profile.

## 2. Envelope (24 bytes, big-endian)

| Offset | Bytes | Field      | Value                                    |
|-------:|------:|------------|------------------------------------------|
| 0      | 4     | magic      | ASCII `NCST`                             |
| 4      | 1     | major      | 1                                        |
| 5      | 1     | minor      | 0                                        |
| 6      | 2     | message    | type from registry (§5)                  |
| 8      | 2     | flags      | bit 0 = critical; all other bits reserved (must be 0) |
| 10     | 2     | reserved   | must be 0                                |
| 12     | 4     | length     | payload length, 1..=65536                |
| 16     | 8     | message_id | unsigned, nonzero, direction-scoped (§7) |

Reject: wrong magic, wrong major/minor, nonzero reserved, reserved flag bits, zero
`message_id`, length 0 or >65536, length not equal to remaining bytes.

## 3. CBOR subset (deterministic)

RFC 8949 deterministic: definite lengths only; shortest-form integers and lengths; map
keys are unsigned integers in strictly increasing numerical order (no duplicate keys).
Allowed value types: unsigned integer, byte string, UTF-8 text string, array, map,
`false`, `true`, `null`. Forbidden: negative integers, floats, tags (major 6), indefinite
lengths (0x1F), and any trailing data after the root value.

Limits: max nesting depth 16 (root = 0); max 4096 total CBOR items (keys and containers
count); max payload 65536 bytes. The root value of every Ncast message is a map
(major type 5).

## 4. Field keys (stable)

Unsigned integer keys used inside message payloads:

| Key | Field                | Type / constraints                                  |
|----:|----------------------|-----------------------------------------------------|
| 0   | version_major        | uint, currently 1                                   |
| 1   | version_minor        | uint, currently 0                                   |
| 2   | role                 | uint: 1=sender, 2=receiver                          |
| 3   | identity_pub         | bytes, 32 (Ed25519 public key)                      |
| 4   | name                 | text, <=128 UTF-8 bytes                             |
| 5   | capabilities         | array of text (codec/feature ids)                   |
| 6   | session_id           | bytes, 32 (random)                                  |
| 7   | nonce                | bytes, 32 (fresh random per session/connection)     |
| 8   | sdp                  | text or bytes (binary SDP; see §6)                  |
| 9   | dtls_fingerprint     | text, "sha-256 AA:BB:.."                            |
| 10  | offer                | map (media/codec offer)                             |
| 11  | profile              | text                                                |
| 12  | reason               | text, <=256 UTF-8 bytes                             |
| 13  | video_codec          | text                                                |
| 14  | audio_codec          | text                                                |
| 15  | width                | uint                                                |
| 16  | height               | uint                                                |
| 17  | fps                  | uint                                                |
| 18  | audio_enabled        | bool                                                |
| 19  | video_enabled        | bool                                                |
| 20  | position_ms          | uint (seek position)                                |
| 21  | volume               | uint, 0..=100                                       |
| 22  | stats                | map of text -> uint                                 |
| 23  | transcript_hash      | bytes (SHA-256 of domain-separated transcript)      |
| 24  | signature            | bytes (Ed25519 signature over transcript)           |
| 25  | resume_token         | bytes (opaque, bound to identities)                 |
| 26  | correlation_id       | uint (message_id being responded to)                |
| 27  | error_code           | uint (machine-readable; see §9)                     |
| 28  | retry_after_ms       | uint                                                |
| 29  | reason_text          | text                                                |

Keys not listed here are reserved and MUST be rejected in critical messages (§8).

## 5. Message registry (stable)

| Type | Name              | Direction        | Critical | Payload keys (minimum required)                 |
|-----:|-------------------|------------------|:--------:|--------------------------------------------------|
| 1    | HELLO             | both             | yes      | 0,1,2,3,4,7                                      |
| 2    | PING              | both             | no       | 0 (nonce uint; note: envelope does not carry this) |
| 3    | PONG              | both             | no       | 0 (nonce uint) + 26 (correlation_id)             |
| 4    | OFFER             | sender->receiver | yes      | 6,10,9                                            |
| 5    | ANSWER            | receiver->sender | yes      | 6,8,9                                             |
| 6    | SESSION_REQUEST   | sender->receiver | yes      | 6,11,13,14,15,16,17,18,19                         |
| 7    | SESSION_ACCEPT    | receiver->sender | yes      | 6                                                  |
| 8    | SESSION_REJECT    | receiver->sender | yes      | 6,12,27                                            |
| 9    | STREAM_START      | sender->receiver | yes      | 6                                                  |
| 10   | STREAM_STOP       | both             | yes      | 6                                                  |
| 11   | PRIVACY_PAUSE     | sender->receiver | yes      | 6                                                  |
| 12   | PRIVACY_RESUME    | sender->receiver | yes      | 6                                                  |
| 13   | PLAY              | receiver->sender | no       | 6                                                  |
| 14   | PAUSE             | receiver->sender | no       | 6                                                  |
| 15   | SEEK              | receiver->sender | no       | 6,20                                               |
| 16   | VOLUME            | receiver->sender | no       | 6,21                                               |
| 17   | STATS             | both             | no       | 6,22                                               |
| 18   | ERROR             | both             | yes      | 27 (optional 12 or 29)                             |
| 19   | STOP              | both             | yes      | 6                                                  |
| 20   | RESUME_REQUEST    | sender->receiver | yes      | 6,25                                               |
| 21   | RESUME_RESPONSE   | receiver->sender | yes      | 6,26,27                                            |
| 22   | TRANSCRIPT_BIND   | both             | yes      | 6,23,24                                            |

`PING`/`PONG` are keepalive/conformance probes only and MUST NOT be used for
authentication (§10). Type 0 is invalid; type values 23..=65535 are unassigned.

## 6. SDP / fingerprint handling

SDP offers/answers are carried as deterministic-CBOR byte strings (binary SDP, UTF-8
bytes) in a dedicated key. DTLS fingerprint is carried separately (`key 9`) as a
`sha-256` SPKI/CERThash string. The validated transcript (§10) binds the *exact* SDP
bytes and the DTLS fingerprint. A fingerprint substitution, SDP modification, or
downgrade therefore invalidates the transcript signature before any media is accepted.

## 7. Message ID semantics

`message_id` is a 64-bit nonzero unsigned. Within one session it is scoped by direction:
sender-originated IDs and receiver-originated IDs are independent monotonic sequences.
A peer MUST reject a message whose ID equals a previously seen ID for the same direction
(replay); a peer MUST reject a message whose ID is less than the highest seen for that
direction within the same connection generation (ordering), except a small bounded
allowance is not permitted (strict monotonic). Responses set `correlation_id` (key 26)
to the original message's ID. `message_id` starts at 1 per connection generation;
resumption (§11) continues the same pairwise sequence after a verified resume.

## 8. Unknown message handling

After envelope validation only: an unknown message with the critical flag set is a
protocol error (connection closed). An unknown message with the critical flag clear MAY
be skipped, but MUST NOT change any policy, grant permission, or be interpreted as a
command. Unknown payload keys inside a known critical message are a protocol error.
Unknown fields inside a non-critical known message are ignored.

## 9. Error codes (key 27)

| Code | Meaning |
|-----:|---------|
| 1    | malformed (envelope/CBOR/schema) |
| 2    | version_unsupported |
| 3    | authentication_failed |
| 4    | untrusted_peer |
| 5    | pairing_closed |
| 6    | pairing_expired |
| 7    | token_reused |
| 8    | capability_mismatch |
| 9    | declined (local consent) |
| 10   | unsupported |
| 11   | busy |
| 12   | resource_exhausted |
| 13   | state_conflict |
| 14   | internal |

## 10. Authentication / consent boundary

No message received from a peer may be treated as a local consent or authentication
event. LOCAL consent is asserted only by a trusted local adapter (user gesture,
platform permission result). The wire `SESSION_ACCEPT`/`privacy`/PING/PONG messages
never assert local permission. A canonical domain-separated transcript binds: roles,
both identities, negotiated version/profile, session ID, nonces, exact SDP bytes,
DTLS fingerprints, and media capability. Both parties verify the transcript signature
before accepting media or control. Media MUST NOT be transmitted before authentication,
negotiated capability selection, and consent on both ends.

## 11. Resumption

`RESUME_REQUEST` carries an opaque `resume_token` (key 25) bound (via keyed derivation)
to the two identities and the prior session IDs. It is sent only after re-authentication
of the transport. The receiver answers `RESUME_RESPONSE` with `correlation_id` and an
`error_code` (0 = accepted). A resumed session still requires fresh local consent before
media; resumption shortens negotiation, never bypasses consent.

## 12. State machine (reference)

Idle -> Discovering -> Pairing (new) or Authenticating (known) -> Authenticating
(PairVerified) -> AuthVerified -> Negotiating -> Connecting -> TransportReady ->
Streaming <-> Paused (privacy). Link loss from Streaming/Paused/Connecting ->
Reconnecting -> (fresh auth+consent) -> Connecting. Stop -> Stopping -> Closed.
Any fatal condition -> Error -> Closed. Media is allowed ONLY in Streaming.
