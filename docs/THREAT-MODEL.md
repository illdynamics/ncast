# Ncast threat model — alpha foundation

Scope: Rust WebRTC application protocol, local identity/pairing services and the separate imported TCP experiment. No independent cryptographic audit has been performed.

Trust boundaries: untrusted network/discovery, local device identity store, authenticated signaling, encrypted media transport, local user permission/UI, platform capture service and decoder.

| Threat | Required control | Current evidence |
|---|---|---|
| Discovery spoof / malicious URLs | Discovery only a hint; no auto-pair; destination allowlist and redirect policy | Rust endpoint parsing/candidate filtering; discovery is untrusted |
| First-use MITM / certificate substitution | OOB pin or CA + verified identity transcript; pin before proof | Pairing token binds receiver identity; TLS bootstrap still open for WebRTC profile |
| SDP/DTLS substitution, unknown-key share, reflection | Bind roles, identities, version, nonces, session, SDP hashes and DTLS fingerprints to signed transcript | Transcript implemented; not yet wired end-to-end into WebRTC session |
| Pairing replay / guessing | Random single-use token, bounded lifetime/attempts, fresh challenges | Rust `PairingSecret` single-use/5-attempt/300s tests |
| Malformed frames / CBOR exhaustion | 64 KiB limit; depth/item limits; strict schema and flags; reject critical unknown | Rust + Python + JS vectors, mutation/property tests |
| Session hijack / unauthorized media | Local authenticated and consent gates; no media before both parties accept; fresh consent on reconnect | Rust session state guard; not yet connected to media |
| Screen lock / call / mic leak | Fail closed; disable capture/queues, neutral frame, separate audio consent | Not implemented (no real capture) |
| Resource exhaustion | Handshake deadlines, bounded queues, connection/rate limits, cancellation, safe decoder | Bounded transport queue; media queue work remains |
| Trust store compromise | OS-protected private keys, atomic writes, permission checks, revocation | Rust identity/trust store 0600/atomic tests |
| Token/log leakage | QR/secure input, never log secrets or include them in normal process args | Pairing token API; daemon avoids secret args/logs |
| Network downgrade / relay abuse | Explicit signed profile selection, no silent fallback, no mandatory external servers | No mandatory STUN/TURN; profile field defined |
| File overwrite / disk exhaustion | Opt-in recording, unique names, quotas, close on error | Legacy reference still overwrites output; production recording not implemented |
| Supply chain / patent distribution | Dependency lock/audit, SBOM, signed artifacts, legal review of encoder distribution | Cargo.lock committed; SBOM/audit not complete |

Residual risks: WebRTC signaling TLS, transcript integration and receive decode are incomplete. The legacy TCP receiver must not be exposed to untrusted networks. Do not deploy as a production service.
