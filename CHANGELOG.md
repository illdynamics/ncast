# Changelog

## 0.1.0-alpha.0 (2026-12-10)

- Rust workspace: ncast-core, ncast-security, ncast-discovery, ncast-transport, ncast-media, ncast-daemon, ncast-cli, ncast-recv.
- Complete `ncast.control.v1` wire registry/schemas, deterministic CBOR subset, session state and replay guards.
- Ed25519 identity, atomic trust store, single-use pairing tokens, domain-separated transcript.
- Interface enumeration, candidate filtering, endpoint parsing, DNS-SD advertisement wrapper.
- Bounded control channel and message-ID replay guard.
- GStreamer `webrtcbin` sender/receiver scaffolding and sender encode path.
- `ncastd`/`ncastctl` local Unix-socket IPC and `ncast-recv` self-test.
- Python/JS conformance vectors and CI jobs.
- Known blockers recorded in `docs/STATUS.md`.
