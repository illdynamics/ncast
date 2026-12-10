# Ncast Security

## Properties

- Discovery data is untrusted and never grants authorization.
- Unknown devices cannot begin capture or receive screen contents.
- Unauthenticated peers are rejected before media or control.
- Capture is permission-gated by the operating system; there is no silent capture.
- No hardcoded credentials, ZeroTier addresses/network IDs, or private keys are committed.
- TLS verification is never disabled.
- No mandatory cloud dependency is introduced.

## Identities, pairing and trust

- Ed25519 device identities; private keys are stored as raw 32-byte seeds with `0600` permissions (Unix) and atomic writes.
- Pairing uses a 256-bit single-use token with a 5-attempt, 300-second window; proofs are HMAC-SHA256 over a domain-separated message binding both identities.
- Trust records are persisted atomically and can be revoked.

## Transport

- Control frames are length-bounded (64 KiB payload), depth/item-limited CBOR, and strictly schema-validated with per-direction message-ID replay guards.
- Media uses WebRTC (DTLS-SRTP); the transcript hash binds roles, identities, nonces, session id, SDP and DTLS fingerprints before media is accepted.

## Known residual risks

- WebRTC signaling TLS and end-to-end transcript binding are implemented as primitives but not yet wired end-to-end in the running app.
- The native two-peer receive decode path is blocked in this sandbox.
- The legacy `reference/tcp-v0.1` implementation is wire-incompatible, experimental, and must not be exposed to untrusted networks.
- Packaging/signing: see `docs/SIGNING.md`.

## Supply chain

- `Cargo.lock` is committed. CI runs `--locked`. Dependency auditing and SBOM generation are in place; continuous `cargo audit` is a recommended follow-up.
