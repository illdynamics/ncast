# Interoperability matrix — v0.2.2

This matrix separates implemented software paths from physical qualification.
A blank or owner-test cell is not a software pass. The full test plan is
[../testing.md](../testing.md).

| Sender → Receiver | Signaling/auth | Video | Audio | Package | Evidence |
|---|---|---|---|---|---|
| Linux x86_64 → Linux x86_64 | PASS | VP8 / H.264 | Opus | RPM/DEB | `tools/native_interop.py` |
| Linux → Linux (video only) | PASS | VP8 | none | RPM/DEB | `tools/native_interop.py` |
| Linux → Linux (GUI) | PASS | Decoded RGBA in GUI | system sink | RPM/DEB | AppSink test + GUI wiring |
| Linux arm64 → Linux arm64 | same code path | same engine | same engine | CI RPM/DEB | NEEDS_OWNER_TEST |
| Nuxel arm64 → Nuxel/Linux | same code path | same engine | same engine | CI Nuxel RPM | NEEDS_OWNER_TEST |
| Windows x86_64 → Linux | same engine; D3D capture | VP8/H.264 | WASAPI | EXE bundle | NEEDS_OWNER_TEST |
| macOS arm64 / Intel → Linux | same engine; ScreenCaptureKit | VP8/H.264 | OS audio | DMG bundle | bundled self-test + NEEDS_OWNER_TEST |
| Android → Linux | JNI identity only | none | none | APK | BLOCKED |
| Linux → Android | - | - | - | APK | BLOCKED |
| iOS → Linux | C FFI identity only | none | none | IPA/XCFramework | NOT IMPLEMENTED |
| Linux → iOS | - | - | - | IPA/XCFramework | NOT IMPLEMENTED |
| Linux → browser | NOT IMPLEMENTED | - | - | - | same-browser lab only |
| Linux → Linux over routed namespace | PASS design (plain IP) | VP8/H.264 | Opus | RPM/DEB | NEEDS_OWNER_TEST / routed emulation not run |
| Linux → Linux over ZeroTier | plain IP | VP8/H.264 | Opus | RPM/DEB | NEEDS_OWNER_TEST |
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
