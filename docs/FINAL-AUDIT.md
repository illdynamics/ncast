# Final audit — alpha foundation

Three sweeps were performed; fixes and evidence are recorded below.

## Sweep 1: protocol/security/permissions/resource bounds

- Full message registry/schemas implemented in `ncast-core` with positive/negative/property tests.
- CBOR deterministic subset enforced in Rust, Python and JS; 15 cross-language vectors pass.
- Strict message-ID/replay guard and bounded FIFO implemented in `ncast-transport`.
- Pairing token single-use/expiry/attempt limits tested; identity/trust store 0600/atomic tested.
- Residual: WebRTC signaling TLS and transcript binding are implemented as primitives but not yet wired end-to-end.

## Sweep 2: capture/media/network failure and compatibility

- Native video encoder path verified with GStreamer.
- Native two-peer WebRTC receive decode BLOCKED in this sandbox: ICE/DTLS connect and remote SSRCs validate, but decoded buffers are not emitted. Recorded as blocker, not a pass.
- Real capture, LAN/WLAN/ZeroTier and browser interop are NEEDS_OWNER_TEST.

## Sweep 3: build/packaging/docs/CI

- Workspace builds with all 8 crates and 3 binaries; fmt/clippy/test green.
- CI covers Python conformance, JS oracle, TCP reference/smoke, Rust fmt/clippy/test, and browser lab.
- No secret, key, capture or temporary data is tracked; `.gitignore` covers target/venv/media.
- Packaging: Fedora/Ubuntu packages and Nuxel integration are documented as remaining, not built here.

## Conclusion

Software gates that pass: wire protocol, identity/pairing, discovery, transport, IPC, sender encode path, build/lint/test. Essential receive-media and physical qualification remain open; the version is retained at `0.1.0-alpha.0` and the PR is not merged.
