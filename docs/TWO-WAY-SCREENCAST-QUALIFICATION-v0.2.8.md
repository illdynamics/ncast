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

## Physical-session resume — 2026-12-13 (in progress)

- Resumed the existing branch at `1ac43ddf010f337bc04717517cb3ecf0bd74fb40`;
  fetched origin/tags without changing the branch or official version metadata.
- Candidate `0e18ec4` adds the missing Nuxel Home web-launcher icon asset to
  the RPM. The physical Home tile was blank even though its desktop PNG
  existed: the device registry referenced `assets/app-icons/128/ncast-appicon.png`.
  The package now supplies that file from the existing 128 px logo. Visual
  verification after installation is still pending.
- The RPM build now retains Cargo's dependency cache outside its temporary
  build tree; installation uses the same target directory. Existing compilation
  work was preserved when switching to the committed packaging fix.
- Built using `bash packaging/macos/build-dmg.sh arm64`, mounted the resulting
  DMG read-only, verified its bundle signature, backed up the prior installation,
  installed to `/Applications/Ncast.app`, verified again and opened the GUI.
  The version string remains 0.2.7; the source commit identifies the candidate.
- macOS ARM64 DMG SHA-256:
  `0e15a0ac062137b52c552ad55110ef5f1aab82249b6a45ccd6333077ca78dee6`.
  Installed `ncast-app` SHA-256:
  `7ab3a67ba0117ee6851429124176dedf31defc03a1ae6401ca8c36be90ca9d5e`.
- PASS (targeted regression only): 12 security tests, consent-time revocation
  recheck, playback-monitor/microphone selection test, native callback test,
  shell syntax and whitespace checks. The DMG builder's bundled VP8/H.264
  checks passed. None establishes physical screen or audible audio acceptance.
- Nuxel preflight: ARM64 RPM/Phoc confirmed; graphical app user is non-root;
  supported screencopy and virtual-pointer protocols are present. The active
  PipeWire/Pulse source is a digital output monitor. Both device routes use
  the intended overlay interfaces. Existing firewall rules already permit the
  overlay; no firewall changes were made. SELinux was already permissive:
  enforcing-policy qualification is not established by this session.
- Private logs, screenshots, device addressing and owner handoff remain outside
  Git. Physical stream, sound, duration and reconnect gates remain pending.

## Physical two-way casting — completed 2026-12-13

Owner-observed cross-device session between the physical MacBook Pro (Apple
silicon) and the physical Nuxel (Galaxy S10+, native ARM64 Linux, Phoc/
Wayland), both running the branch-derived candidate from the real installed
GUI package. Version metadata still reads 0.2.7; commit and checksums identify
the candidate. No merge, tag or release was performed.

### Candidates deployed

- Mac: branch DMG, installed `/Applications/Ncast.app`, `ncast-app` SHA-256
  `7ab3a67ba0117ee6851429124176dedf31defc03a1ae6401ca8c36be90ca9d5e`.
- Nuxel: ARM64 RPM `ncast-0.2.7-1.nuxel.aarch64`, rebuilt from committed
  packaging (`734a9f8`), installed with the package manager, `rpm -V` clean.
  Reporting `rpm -V` clean for the installed package.

### Direction 1 — Nuxel -> Mac (real screen + real system audio): PASS

- Nuxel sender: source `Screen capture` (wlroots `zwlr_screencopy_manager_v1`),
  audio `System playback audio` (PipeWire sink monitor
  `alsa_output.hw_0_1.monitor`, active Record Stream on the digital monitor,
  not the microphone), VP8 720p30 2500 kbps.
- Mac receiver: authenticated=true, transcript verified, media_ready,
  `Connection Connected · ICE Completed · pipeline Playing`.
- Selected ICE pair both ends on the ZeroTier overlay, UDP
  (`10.11.12.88:50359/udp` <-> `10.11.12.99:48548/udp`); signaling TCP over
  ZeroTier `10.11.12.88:47878`.
- Status line decoded 1280x720 VP8 with monotonically rising
  video/audio decode counters and changing-frame counters.
- Live screen proved by interacting on Nuxel and seeing the Mac mirror change;
  a tab change moved the Mac receive-video region and OCR of the mirrored frame
  read the Nuxel app text.
- Audio proved digital and audible: a 440 Hz tone played through a normal
  Nuxel app was captured at 438 Hz / 0.35 peak in the Nuxel sink monitor (the
  exact stream the sender reads), decoded by the Mac receiver, and heard at the
  Mac speakers (measured from the Mac built-in microphone at ~436 Hz with the
  expected 440 Hz energy peak during playback; output volume temporarily raised
  for the measurement and restored).
- Ten continuous minutes: decode counters advanced steadily (~30 fps), ICE
  pair stable on ZeroTier UDP, receiver RSS flat. PASS.

### Direction 2 — Mac -> Nuxel (real screen + real system audio): PASS

- Mac sender: source `Screen capture` via ScreenCaptureKit
  (`ScreenCaptureKit.framework` loaded in the running app;
  `CoreMediaIO`/`AudioToolbox` present), audio `System playback audio`
  (native system-audio monitor), VP8 720p30 2500 kbps.
- Nuxel receiver: peer authenticated, transcript verified, media_ready,
  `Connection Connected · ICE Completed · pipeline Playing`; decoded
  1280x720 VP8 with rising decode/changed/audio counters.
- Selected ICE pair both ends on the ZeroTier overlay, UDP
  (`10.11.12.99:60837/udp` <-> `10.11.12.88:56445/udp`); signaling TCP over
  ZeroTier `10.11.12.88:56701 -> 10.11.12.99:47878`.
- Live screen proved by scrolling the Mac terminal: the Nuxel receive-video
  region changed ~34% between two frames; the mirrored Mac desktop text was
  visible in the phone OCR.
- Audio proved digital and audible via the Nuxel sink monitor: a 440 Hz tone at
  0.30 amplitude played by a normal Mac app was captured at 440.0 Hz with 0.304
  peak and identical L/R (correlation 1.0) on the phone's physical sink
  monitor, i.e. the actual system playback, not silence or a microphone.
- Ten continuous minutes: decode counters advanced steadily (~30 fps), ICE
  pair stable on ZeroTier UDP, Nuxel process RSS flat (no leak). PASS.

### Remembered receiver / trusted reconnect — PASS

- First pairing each direction used a single-use token; `Remember authenticated
  receiver` was set.
- After stopping and reopening the apps, both directions reconnected with **no
  new token** using the remembered endpoint + verified fingerprint, and each
  session still required an explicit receiver consent (fresh `Accept`).
- Stored trust records contain only public identity/fingerprint (and a local
  identity key), never a reusable pairing secret. Nuxel
  `~/.ncast/remembered-receiver.json` holds only endpoint + fingerprint; Mac
  `peers.json` is owner-only (`0600`). Verified no `secret`/single-use token
  field is persisted.

### Nuxel Home launcher icon + tap-to-open — PASS

Two device-side launcher defects blocked the Home tile; both fixed in the
package:

1. Blank tile. Home resolves a native app's artwork through the bridge by
   registry id (`org.ncast.Ncast`), reading `Icon=` from `<app-id>.desktop`.
   The package only installed `ncast.desktop`, so the bridge icon lookup
   returned 404 and the tile rendered a blank well. The spec now also installs
   the same entry as `org.ncast.Ncast.desktop`; Home lists from the registry,
   not by scanning `applications/`, so no duplicate tile appears. The bridge
   icon endpoint then returns the 128 px logo and the tile renders it.
2. Launch crash. The Home bridge injects `LIBGL_ALWAYS_SOFTWARE=1` for native
   apps whose graphics profile sets no `GSK_RENDERER`. For Ncast's validated
   kbase/panfrost profile that forced EGL onto the broken llvmpipe/dri2 path
   and the app died with `NoGlutinConfigs` before mapping a window.
   `ncast-launch` now unsets `LIBGL_ALWAYS_SOFTWARE` once the accelerated
   profile is active, so a launcher launch uses the same GPU path as a direct
   launch.

After the package reinstall and a normal Home restart, the Ncast tile shows the
real logo (matching the shipped artwork, non-blank), and tapping it launches
`/usr/bin/ncast-app` as the `nuxel` user with `kbase screen up` (no
`NoGlutinConfigs`). Casting from that launcher-launched app was re-verified in
both directions as above.

### Stop / cleanup / scope

- Sessions stopped from both sender and receiver; listener stopped; no
  lingering overlay connections. No remote access to captured data before
  consent. No firewall, SELinux, compositor, kernel or DMA-BUF changes; the
  accelerated GUI and experimental capture code were preserved.
- Windows packaged ICE binding, Android/iOS and wider Linux parity, and
  DMA-BUF/zero-copy remain deferred to the separate phases; this session makes
  no claim about them.
