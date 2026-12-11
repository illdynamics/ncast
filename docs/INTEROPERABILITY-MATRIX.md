# Interoperability matrix — v0.2.4

This matrix separates implemented software paths from physical qualification.
A blank or owner-test cell is not a software pass. The full test plan is
[../testing.md](../testing.md).

| Sender → Receiver | Signaling/auth | Video | Audio | Package | Evidence |
|---|---|---|---|---|---|
| Linux RPM x86_64 → Linux RPM x86_64 | PASS | VP8 / H.264 | Opus | RPM | `tools/native_interop.py` |
| Linux RPM → Linux RPM (video only) | PASS | VP8 | none | RPM | `tools/native_interop.py` |
| Linux RPM → Linux RPM (GUI) | PASS | Decoded RGBA in GUI | system sink | RPM | AppSink test + GUI wiring |
| Linux RPM arm64 → Linux RPM arm64 | same code path | same engine | same engine | CI RPM | NEEDS_OWNER_TEST |
| Linux DEB amd64 → Linux DEB amd64 | same code path | same engine | same engine | CI DEB | NEEDS_OWNER_TEST |
| Linux DEB arm64 → Linux DEB arm64 | same code path | same engine | same engine | CI DEB | NEEDS_OWNER_TEST |
| Nuxel RPM arm64 → Nuxel/Linux RPM | same code path | same engine | same engine | CI RPM | NEEDS_OWNER_TEST |
| Windows x86_64 → Linux RPM | same engine; D3D capture | VP8/H.264 | WASAPI | EXE bundle | NEEDS_OWNER_TEST |
| macOS arm64 / x86_64 → Linux RPM | same engine; ScreenCaptureKit | VP8/H.264 | OS audio | DMG bundle | NEEDS_OWNER_TEST |
| Android → Linux RPM | JNI identity only | none | none | APK | BLOCKED |
| iOS → Linux RPM | FFI identity/pairing only | none | none | IPA | BLOCKED (preview only) |
| Linux RPM → Android | - | - | - | APK | BLOCKED |
| Linux RPM → browser | NOT IMPLEMENTED | - | - | - | same-browser lab only |
| Linux RPM → Linux RPM over routed namespace | PASS design (plain IP) | VP8/H.264 | Opus | RPM | NEEDS_OWNER_TEST / routed emulation not run |
| Linux RPM → Linux RPM over ZeroTier | plain IP | VP8/H.264 | Opus | RPM | NEEDS_OWNER_TEST |
| IPv4 / bracketed IPv6 / hostname endpoints | PASS | - | - | - | endpoint tests + CLI |

## Authentication interoperability

All Ncast native peers use the same `ncast-session` handshake:

- Ed25519 identity and fresh nonces.
- Single-use HMAC pairing proof for first use.
- Receiver consent before SDP.
- Signed transcript binding both identities, roles, version, session, SDP and
  DTLS fingerprints.
- Persistent trust keyed by full fingerprint.

Only native Ncast peers implement this handshake today. Browser WebRTC itself
is standard, but the production browser receiver (including the Ncast
authentication handshake) is not implemented. Android and iOS currently exercise
the identity/pairing primitives only.
