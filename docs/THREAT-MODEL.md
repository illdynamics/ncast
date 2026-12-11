# Ncast threat model — v0.2.3

Scope: native Ncast sender/receiver, authenticated session service, local
identity/trust store, WebRTC media and the GUI/CLI. No independent
cryptographic audit has been performed.

## Trust boundaries

1. Untrusted network and discovery data.
2. Local identity and trust store.
3. Authenticated signaling channel.
4. DTLS-SRTP media.
5. Local user consent and OS capture permission.
6. Platform capture, encoder, decoder and renderer.

## Threats and controls

| Threat | Control | Current evidence |
|---|---|---|
| Discovery spoof / malicious endpoint | Discovery is only a hint; manual endpoint is explicit; no auto-pair; no redirects | Endpoint parser tests; discovery never grants trust |
| First-use MITM / identity substitution | Out-of-band token pins receiver fingerprint and 256-bit secret; sender verifies ServerHello fingerprint; Ed25519 signatures both ways | Positive and negative interop tests |
| Pairing replay / guessing | Fresh 256-bit nonces, single-use secret, 300 s expiry, max 5 attempts | `ncast-security` tests + interop rejection |
| SDP/DTLS substitution / unknown-key share | Signed transcript binds roles, identities, version, session, nonces, offer+answer digest and both DTLS fingerprints | `ncast-session` Bind verification |
| Unauthorized media / silent capture | Receiver consent before SDP; Cast is explicit local action; permission-gated capture | Consent denial test; GUI prompt |
| Malformed signaling / resource exhaustion | 1 MiB frame cap, typed JSON, bounded handshake/consent timeouts, bounded leaky media queues, thread join/shutdown | Code review + tests |
| Session hijack | Session nonce + random session ID + transcript signatures; peer DTLS fingerprint checked against its SDP | Interop negative cases |
| Trust-store compromise | OS-private directory, atomic 0600 writes, key↔fingerprint consistency check, revocation | `ncast-security` tests |
| Token/log leakage | Token contains a secret; docs warn; daemon avoids secret process args; no secret logging | Code review |
| Revoked peer | Revoked records are not returned by trust lookup; peer must re-pair | Trust store tests |
| Downgrade / relay abuse | No mandatory STUN/TURN; profile/version checked; no TLS fallback claim | Code review |
| Supply chain | `Cargo.lock`, deterministic CBOR vectors, SBOM generation workflow, no committed keys | CI workflows |

## Residual risks (open)

1. **Signaling confidentiality:** the TCP signaling stream is authenticated but
   not TLS-wrapped. Metadata (SDP/ICE) is visible to an on-path observer. Media
   remains DTLS-SRTP encrypted and signaling cannot be forged.
2. **Android:** no media engine exists, so Android cannot be evaluated as a
   casting peer.
3. **Browser:** no production authenticated browser receiver.
4. **Physical capture:** screen/microphone permission and capture behavior are
   not verified in the build environment.
5. **Adaptive/reconnect:** fixed bitrate and manual reconnect only.
6. **No independent audit:** the cryptographic design and implementation have
   not been externally reviewed.

Do not deploy Ncast as a production service or expose the signaling listener to
untrusted networks until TLS transport and an external review are complete.
