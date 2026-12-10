# Ncast threat model — foundation

Scope: future WebRTC application protocol and separate imported TCP experiment. No independent audit has been performed. Trust boundaries: untrusted network/discovery, local device identity store, authenticated signaling, encrypted media transport, local user permission/UI, platform capture service and decoder.

| Threat | Required control | Current evidence |
|---|---|---|
| Discovery spoof / malicious URLs | Discovery only a hint; no auto-pair; destination allowlist and redirect policy | Planned |
| First-use MITM / certificate substitution | OOB pin or CA + verified identity transcript; pin before proof | TCP pin regression tested; WebRTC bootstrap missing |
| SDP/DTLS substitution, unknown-key share, reflection | Bind roles, identities, version, nonces, session, SDP hashes and DTLS fingerprints to signed transcript | Planned |
| Pairing replay / guessing | Random single-use token, bounded lifetime/attempts, fresh challenges; reviewed PAKE only for short codes | TCP original tests; WebRTC missing |
| Malformed frames / CBOR exhaustion | 64 KiB limit; depth/item limits; strict schema and flags; reject critical unknown | Python tests; Rust uncompiled |
| Session hijack / unauthorized media | Local authenticated and consent gates; no media before both parties accept; fresh consent on reconnect | Python policy tests; not connected to media |
| Screen lock / call / mic leak | Fail closed; disable actual capture/queues, neutral frame, separate audio consent | Planned; no real screen capture here |
| Resource exhaustion | Handshake deadlines, bounded queues, connection/rate limits, cancellation, safe decoder | Partial envelope limits only |
| Trust store compromise | OS-protected private keys, atomic writes, permission checks, revocation | Legacy reference incomplete |
| Token/log leakage | QR/secure input, never log secrets or include them in normal process args | Legacy CLI exposes token argument; production fix required |
| Network downgrade / relay abuse | Explicit signed profile selection, no silent fallback, no mandatory external servers | Planned |
| File overwrite / disk exhaustion | Opt-in recording, unique names, quotas, close on error | Legacy reference still overwrites output |
| Supply chain / patent distribution | Dependency lock/audit, SBOM, signed artifacts, legal review of encoder distribution | Planned |

Do not deploy the experimental receiver on public/untrusted networks. It handles one connection at a time; it does not implement keepalive, revocation, per-session disk quotas, production privacy UI, or full protection against resource exhaustion. The reference's certificate verification uses application pinning rather than public CA chains, which is not an acceptable shortcut for browser HTTPS. The reference's token proof does not implement the future WebRTC transcript. Keep these profiles separate.
