# Two-way casting status

Mission incomplete. Physical qualification paused for Nuxel recovery after
its compositor entered a kernel RCU wait during input-device cleanup.
Owner normal restart requested. No cross-device acceptance passed.

Automated: installed VP8/H.264 self-tests pass on both devices; Rust workspace
suite passes with current playback changes; formatting passes. Full final
regression, interoperability and packaging qualification remain pending.
Visual: phone Ncast GUI and requested logo confirmed before compositor stall;
Mac GUI confirmed. Audio: digital phone monitor capture probe succeeds;
no received-audio or owner auditory confirmation yet.

See ../../docs/TWO-WAY-CASTING-QUALIFICATION.md for evidence and limitations.

## Interim acceptance matrix

Runtime PASS covers installed codec self-tests and observed GUI startup before
the compositor stall; repaired RPM packaging is still pending. Connectivity PASS
covers SSH, routing and UDP echo, not negotiated media-path qualification.
Authentication PASS refers to automated workspace tests only.

| Test | Result |
|---|---|
| macOS packaged runtime | PASS |
| Nuxel packaged runtime | PASS |
| ZeroTier bidirectional connectivity | PASS |
| Nuxel → Mac test pattern | BLOCKED |
| Nuxel → Mac live full-screen capture | BLOCKED |
| Nuxel → Mac actual playback audio | BLOCKED |
| Nuxel → Mac VP8 720p30 | BLOCKED |
| Nuxel → Mac H.264 720p30 | BLOCKED |
| Nuxel → Mac VP8 1080p30 | BLOCKED |
| Nuxel → Mac H.264 1080p30 | BLOCKED |
| Nuxel → Mac 10-minute stability | BLOCKED |
| Mac → Nuxel test pattern | NOT TESTED |
| Mac → Nuxel live full-screen capture | NOT TESTED |
| Mac → Nuxel actual playback audio | NOT TESTED |
| Mac → Nuxel VP8 720p30 | NOT TESTED |
| Mac → Nuxel H.264 720p30 | NOT TESTED |
| Mac → Nuxel VP8 1080p30 | NOT TESTED |
| Mac → Nuxel H.264 1080p30 | NOT TESTED |
| Mac → Nuxel 10-minute stability | NOT TESTED |
| Sender Stop | NOT TESTED |
| Receiver Stop | NOT TESTED |
| Repeated reconnection | NOT TESTED |
| Role switching | NOT TESTED |
| Authentication regression tests | PASS |
| Resource cleanup | NOT TESTED |
| Release workflow assertion fix | NOT TESTED |
| Full automated regression suite | NOT TESTED |
