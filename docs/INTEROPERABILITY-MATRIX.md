# Interoperability matrix — v0.2.3

This matrix separates implemented software paths from physical qualification.
A blank or owner-test cell is not a software pass. The full test plan is
[../testing.md](../testing.md).

| Sender → Receiver | Signaling/auth | Video | Audio | Package | Evidence |
|---|---|---|---|---|---|
| Fedora x86_64 → Fedora x86_64 | PASS | VP8 / H.264 | Opus | RPM | `tools/native_interop.py` |
| Fedora → Fedora (video only) | PASS | VP8 | none | RPM | `tools/native_interop.py` |
| Fedora → Fedora (GUI) | PASS | Decoded RGBA in GUI | system sink | RPM | AppSink test + GUI wiring |
| Fedora aarch64 → Fedora aarch64 | same code path | same engine | same engine | CI RPM | NEEDS_OWNER_TEST |
| Debian/Ubuntu amd64 → Debian/Ubuntu amd64 | same code path | same engine | same engine | CI DEB | NEEDS_OWNER_TEST |
| Debian/Ubuntu arm64 → Debian/Ubuntu arm64 | same code path | same engine | same engine | CI DEB | NEEDS_OWNER_TEST |
| Nuxel ARM64 → Nuxel/Fedora | same code path | same engine | same engine | CI RPM | NEEDS_OWNER_TEST |
| Windows x86_64 → Fedora | same engine; D3D capture | VP8/H.264 | WASAPI | EXE bundle | NEEDS_OWNER_TEST |
| macOS ARM64 / Intel → Fedora | same engine; ScreenCaptureKit | VP8/H.264 | OS audio | DMG bundle | NEEDS_OWNER_TEST |
| Android → Fedora | JNI identity only | none | none | APK | BLOCKED |
| Fedora → Android | - | - | - | APK | BLOCKED |
| Fedora → browser | NOT IMPLEMENTED | - | - | - | same-browser lab only |
| Fedora → Fedora over routed namespace | PASS design (plain IP) | VP8/H.264 | Opus | RPM | NEEDS_OWNER_TEST / routed emulation not run |
| Fedora → Fedora over ZeroTier | plain IP | VP8/H.264 | Opus | RPM | NEEDS_OWNER_TEST |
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
