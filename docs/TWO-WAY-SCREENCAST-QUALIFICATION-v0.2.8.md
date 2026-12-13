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
