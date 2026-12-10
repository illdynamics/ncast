# Qualification — alpha foundation

## Reproduction (this environment)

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
cargo run -p ncast-recv -- --selftest
```

## Software results

- Python conformance 9/9 PASS; TCP reference 22/22 PASS; TCP smoke PASS.
- JS oracle 15/15 PASS.
- Rust fmt/clippy/test PASS (core 10, security 7, transport 3, discovery 5, media 1).
- Native video encoder path PASS; two-peer WebRTC receive decode BLOCKED (see STATUS).

## Owner device/transport commands (NEEDS_OWNER_TEST)

These are exact commands for owner hardware; they are NOT run here.

```sh
# Two Linux machines, same LAN. Receiver:
python3 reference/tcp-v0.1/ncast.py --home ~/.ncast-rx receive --bind <LAN_IP> --port 47878 --pair --advertise <LAN_IP> --out ~/Videos/cast.ts
# Sender, using the printed ncast://pair token:
python3 reference/tcp-v0.1/ncast.py --home ~/.ncast-tx send --token 'ncast://pair?...' --source test

# Nuxel capture probe:
ls /dev/video*; ffmpeg -encoders | grep -E 'h264|v4l2'; python3 -c "import cryptography"
```

## Physical matrix

| Test | Result |
|---|---|
| Two-machine IPv4 Ethernet | NEEDS_OWNER_TEST |
| Wi-Fi / IPv6 / hotspot / USB Ethernet | NEEDS_OWNER_TEST |
| ZeroTier two-peer routed path | NEEDS_OWNER_TEST |
| 30-minute 720p30 native receiver | NEEDS_OWNER_TEST |
| Browser/native interop on second machine | NEEDS_OWNER_TEST |
| Nuxel ScreenCast/PipeWire capture | NEEDS_OWNER_TEST |
| S10+/Moto G7 Power/Pixel native Linux encode | NEEDS_OWNER_TEST |
