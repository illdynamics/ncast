# Ncast 🐧

Independent, local-first casting across ordinary IP networks. No required proprietary casting ecosystem or Ncast cloud. **Foundation / v0.1.0-alpha.0 — not a finished product.**

Ncast owns discovery, identity, pairing, session policy and control. The target production profile uses Rust and GStreamer/WebRTC; QUIC is future native optimization. The supplied Python TLS/TCP experiment is retained separately and is not wire-compatible with the new WebRTC profile.

## Start here

- [Draft control specification](spec/ncast-v0.1-draft.md) — implemented frame/CBOR subset and future architecture.
- [Verification status](docs/STATUS.md) — evidence and explicit blockers.
- [Threat model](docs/THREAT-MODEL.md) — security gates and legacy risks.
- [Agent mission](NCAST-AGENT-MISSION.md) — complete the MVP, qualify, then merge.
- [TCP experiment](reference/tcp-v0.1/README.md) — working, local synthetic H.264 proof.
- `crates/ncast-core`: dependency-free Rust frame validation and session policy; compilation pending.
- `conformance/`, `tests/`: executable Python oracle, golden/negative vectors, deterministic mutation and policy tests.
- `web-receiver/lab/`: same-page WebRTC synthetic-media experiment, not a network receiver.
- `docs/research-*`: uploaded research reports preserved verbatim as historical inputs, not normative. Their original citations/download links may not resolve in this repository. Where they conflict, the draft and mission control scope.

## Development and local verification

Python 3.10+; FFmpeg/ffprobe with libx264; Rust stable; Chromium and Playwright for the optional transport lab. Use an isolated virtual environment.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r requirements-reference.txt
python -m unittest discover -s tests -v
(cd reference/tcp-v0.1 && python -m unittest discover -s tests -v)
python tools/tcp_smoke.py
cargo test --workspace --locked
# Browser lab (install a supported Chromium build first):
python -m pip install -r requirements-browser.txt
python -m playwright install chromium
python tools/browser_probe.py
```

The TCP smoke test starts independent local processes, pairs with an ephemeral token, casts synthetic 640×360 H.264 at 30 fps, reconnects without a token and independently counts frames via ffprobe. It uses `--accept-all` only on loopback with temporary identities and output. Never expose the reference to untrusted networks or enable unattended acceptance in a real device.

Browser lab can be opened from a localhost static server in an ordinary developer environment (`python -m http.server 8080 --bind 127.0.0.1 --directory web-receiver/lab`). It does not capture the actual screen, authenticate a remote peer or provide a network receiver. For production browser deployment, trusted HTTPS and browser permissions are mandatory.

## Compatibility

Linux/Nuxel first. Ethernet, Wi-Fi, USB Ethernet and ZeroTier are intended routes, not physically qualified today. A browser, app or HDMI adapter is necessary on existing receivers; unmodified Chromecast/AirPlay/Miracast sinks do not understand Ncast. Hardware acceleration and 720p30 physical tests are gates, not shipped capabilities.

No codec binaries are bundled. Owner must select and record source license and verify rights to redistribute imported material and codec dependencies before public release; no license or patent grant is implied by this foundation.
