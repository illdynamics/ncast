# Two-way screencast qualification — v0.2.8

Mission log (sanitized) for the v0.2.8 "Two-Way Screenguin Casting N' Chill"
work. Historical reports: `docs/TWO-WAY-CASTING-QUALIFICATION-v0.2.7.md`
(diagnostic two-way casting + DMA-BUF findings) and
`docs/V0.2.8-PREPARATION-AUDIT.md` (prepared offline source changes).

## Session start — 2026-12-13

- Baseline main `45239c8948fb8ab93ab46e289056133ab9a10f83` (v0.2.7 merged).
- Branch `cs/ncast-v0.2.8-two-way-screenguin` head
  `be2d5600546efb97d36bc1b6133079ae5ed1154b`.
- Repository version remains `0.2.7` pending physical acceptance.
- `cargo build --workspace --locked`, `cargo test --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` all pass on
  the baseline branch.

## Native ScreenCaptureKit screen-capture backend — VERIFIED (first frames)

- `crates/ncast-macos-audio` builds the `macos_screen_video.m` ScreenCaptureKit
  helper for the video path (alongside the existing `macos_system_audio.m`).
- Added `examples/screen_video.rs` smoke test (also required by the mission).
- On the physical Mac (Apple silicon, macOS 15.7.9, built-in display 3024x1964
  Retina), the smoke test captured 72 frames over 4s at 1108x720 BGRA
  (~30 fps). 1108x720 is the aspect-preserved downscale of the 3024x1964
  display into the 1280x720 ceiling; frame bytes match `stride(1108*4) * 720`.
- This replaces the v0.2.7 `avfvideosrc capture-screen=true` path, which timed
  out inside the WebRTC sender.

## Integrated WebRTC pipeline verification — screen + system audio

- Localhost signaling (`127.0.0.1`) with the real ZeroTier ICE candidate pair.
  (macOS does not route TCP to its own ZeroTier IP, so a same-host loopback on
  the ZeroTier address is not possible; the media path still negotiated the
  ZeroTier address candidates.)
- Sender `--source screen --audio system` (VP8 1280x720 30fps 2500kbps) while a
  harmless 440 Hz tone played through the system default device.
- Receiver decoded: `video_buffers=100`, `changed_frames=74`,
  `audio_buffers=246`, `audio_bytes=944640`, `resolution=1280x720`,
  `connection=Connected`, `ice=Completed`, transcript verified.
- `changed_frames=74` proves real changing desktop content (not a static test
  pattern) flowed through the authenticated DTLS-SRTP pipeline. Audio buffers
  prove the ScreenCaptureKit system-playback capture (not microphone, not a
  synthetic source) was encoded and decoded.
- The sender CLI reported a false negative (`state=stopped` after the receiver
  reached its decode threshold and stopped the session); the receiver decode
  counters above are the authoritative proof that media flowed. This is the
  known sender-status reporting issue, to be fixed for GUI status accuracy.

## Next

- Fix sender/gui status reporting false negative (media flowed but sender
  reported stopped).
- Build branch-derived macOS DMG and Nuxel RPM candidates; physical Test A and
  Test B.

## Progress — candidate packages and integrated verification (2026-12-13)

- Added `crates/ncast-macos-audio/examples/screen_video.rs` smoke test; on the
  physical Mac it captured 72 BGRA frames/4s at 1108x720 (~30 fps), proving the
  native ScreenCaptureKit display path (aspect-preserved downscale of 3024x1964).
- Integrated pipeline (src screen + system audio, VP8 1280x720, from a freshly
  built and signed Ncast.app candidate): the receiver decoded
  `video_buffers=100`, `changed_frames=34`, `audio_buffers=344`,
  `resolution=1280x720`, `ice=Completed`, transcript verified. `changed_frames`
  proves changing desktop content; audio buffers prove system-playback capture
  (a harmless 440 Hz tone via the default device), not a synthetic source.
- Built the macOS ARM64 DMG (`ncast-0.2.7-macos-arm64.dmg`); both bundled VP8
  (56 changed frames) and H.264 (31 changed frames) self-tests pass. The
  `videorate` plugin is included in the allowlist and the bundle.
- Installed the signed candidate to `/Applications/Ncast.app` (backed up the
  prior 0.2.6 bundle); `codesign --verify --deep --strict` passes and the app
  launches.
- Generated and committed properly sized 512/256/128/64 px hicolor icon PNGs
  (Lanczos-resampled from `ncast-logo.png`, alpha preserved); updated the
  Nuxel/Fedora spec and the Debian script to install them instead of copying the
  1254x1254 source into every size slot. The Nuxel desktop entry keeps the
  absolute `Icon=/usr/share/pixmaps/ncast.png` path.
- Nuxel ARM64 RPM build from committed branch head (`9dddf35`) is in progress;
  the device build needed reduced parallelism and a root-filesystem tempdir to
  avoid the Android lowmemorykiller / tmpfs exhaustion seen on earlier attempts.

## Next

- Install and verify the Nuxel RPM (launcher icon, desktop entry, version).
- Physical Test A (Nuxel -> Mac) and Test B (Mac -> Nuxel): real full screen +
  digital system playback audio over ZeroTier, foreground.
- Remembered-receiver + discovery acceptance and negative tests.

## Security and regression recheck — 2026-12-13

Starting revision for this recheck: `d0cfb14706edd8b8a95cd784953f6c4ee41dee83`.
Version remains 0.2.7. Existing uncommitted atomic-write hardening and a
revocation regression were preserved and reviewed.

- Reproduced tokenless reconnect accepting a receiver revoked while manual
  consent was pending. The sender then recreated trust. Both handshake sides
  now reload trust after consent; tokenless sender reconnects do not write
  trust. Regression covers sender-side revocation, receiver-side revocation,
  and successful reconnect when neither side revoked trust.
- Private atomic writes use exclusive same-directory temporary files and
  replacement instead of a predictable temporary path. Tests passed for
  concurrent complete-record writes and resistance to a legacy temporary-path
  symlink. This does not establish cross-process transactional trust updates
  or Windows ACL qualification; those remain outstanding.
- PASS: formatting, strict locked workspace Clippy, version consistency,
  9 Python conformance tests, 15 JavaScript vectors, actionlint, security tests,
  targeted revocation regression, and independent-process native interop.
- FAIL: full locked workspace tests timed out in
  `app_sink_delivers_decoded_rgba_frames`. That test passed in isolation.
  A separate security/session test run timed out in both decoded-media tests
  and emitted GLib bad-file-descriptor warnings. Root cause remains unresolved;
  the full suite is not qualified. Diagnostic interop is regression evidence
  only, not physical full-screen/audio acceptance.
- Existing package preflight failed Windows bundled VP8 ICE binding to
  loopback; see the platform report. No successful complete artifact matrix.
- Nuxel SSH connectivity was checked with strict known-host verification;
  its installed package reports 0.2.7. No physical GUI, audible playback,
  launcher reboot, or ten-minute acceptance was performed in this recheck.
- No version bump, main merge, tag or release publication. Mobile media remains
  unimplemented. These are outstanding engineering/qualification gates, not
  evidence of an OS limitation. DMA-BUF remains deferred.

Earlier audio buffer counts establish decode activity, not measured audibility
or owner audio confirmation. Earlier candidate claims are historical records
and have not been independently requalified by this recheck.
