# Ncast 🐧

Independent, local-first casting across ordinary IP networks. No required proprietary casting ecosystem or Ncast cloud. **`0.1.0-alpha.0` — protocol foundation and native media skeleton, not a finished product.**

Ncast owns identity, pairing, discovery, session policy and control. The production profile uses Rust and GStreamer/WebRTC. The supplied Python TLS/TCP experiment is retained separately and is not wire-compatible with the new WebRTC profile.

## Start here

- [Wire control specification](spec/ncast-wire-v1.0.md) — normative envelope, CBOR subset, message registry, schemas and state machine.
- [Verification status](docs/STATUS.md) — exact pass/fail evidence and explicit blockers.
- [Qualification plan and owner commands](docs/QUALIFICATION.md).
- [Threat model](docs/THREAT-MODEL.md).
- [Final audit](docs/FINAL-AUDIT.md).
- [Agent mission](NCAST-AGENT-MISSION.md).

## Implemented crates

- `ncast-core`: dependency-free `ncast.control.v1` wire codec, deterministic CBOR, full message registry/schemas, session state, replay guards.
- `ncast-security`: Ed25519 identity, atomic trust records, single-use pairing tokens, domain-separated transcripts.
- `ncast-discovery`: interface/route enumeration, candidate filtering, endpoint parsing, DNS-SD advertisement.
- `ncast-transport`: bounded control channel and message-ID/replay guards.
- `ncast-media`: GStreamer `webrtcbin` sender/receiver scaffolding and sender encode pipeline.
- `ncast-daemon` / `ncast-cli` / `ncast-recv`: local Unix-socket IPC daemon, CLI, receiver self-test binary.

## Development and local verification

Python 3.10+; FFmpeg/ffprobe with libx264; Rust stable (1.96+); Node 20; GStreamer 1.26 with `webrtcbin` and `libnice-gstreamer1`.

```sh
python3 -m venv .venv && . .venv/bin/activate
python -m pip install -r requirements-reference.txt
python -m unittest discover -s tests -v
(cd reference/tcp-v0.1 && python -m unittest discover -s tests -v)
python tools/tcp_smoke.py
node conformance/validate_js.mjs
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
# Native media sender path self-test:
cargo run -p ncast-recv -- --selftest
```

The TCP smoke test starts independent local processes, pairs with an ephemeral token, casts synthetic 640×360 H.264 and reconnects without a token. `--accept-all` is only for loopback tests.

## Current status and blockers

The wire protocol, identity/pairing, discovery, transport, IPC and sender encode path compile and are tested. Native two-peer WebRTC receive decode is **blocked in this sandbox** (signaling/ICE/DTLS connect but decoded buffers are not emitted); physical device, LAN/WLAN/ZeroTier, Nuxel capture and browser interop are **NEEDS_OWNER_TEST**. See `docs/STATUS.md`. Do not treat this alpha as a finished MVP.
