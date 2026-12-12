# Two-way casting qualification

Mission in progress. No cross-device audiovisual acceptance has passed yet.

## Baseline — 2026-12-12

- Resumed existing `cs/ncast-two-way-casting-penguin`, equal to fetched
  `origin/main` at `ab30890`. Inspected v0.2.5. Preserved owner changes to
  `prompt.md`, untracked video, existing logs and qualification screenshots.
- SSH connected with strict known-host verification to the authorized Nuxel host.
- Nuxel is aarch64; its Windows os-release metadata is spoofed. Installed
  package: `ncast-0.2.5-1.nuxel.aarch64`; `rpm -V ncast` initially clean.
- Owner-supplied RPM SHA-256 matches published v0.2.5 SHA256SUMS:
  `1ba5311379a9a77f81825cc3540b9a40cfa9323682c9aca32677bd48fd3ac7a7`.
- Both installed Nuxel icon files exactly match repository `ncast-logo.png`.
- Mac home is `/Users/wicked`; cats.mp4 exists, H.264 720x1280 at 30 FPS,
  AAC stereo 44100 Hz, duration 8.799 seconds. Installed Mac app reports 0.2.5.
- No cats video found at supplied Nuxel paths or within the searched home tree.
- Nuxel firewall uses nftables, not firewalld. Inspected all active tables:
  explicit ZeroTier-interface accepts precede restrictions, including VPN egress.
  No firewall changes made. Media path testing remains pending.

## Reproduced startup failure

Launching installed GUI as `nuxel` with its existing Wayland socket and D-Bus
session exits with `NoGlutinConfigs` / EGL InitializationFailed. Mesa reports
`kbase=0 fd=-1`. The platform's native graphics profile supplies the Mali kbase
environment missing from the package launcher. Applying that existing profile
starts the same binary successfully (`kbase=1`, panfrost, screen up), without
changing ButterSmooth or device permissions.

Physical compositor screenshot `qualification/two-way-casting/screenshots/nuxel-startup.png`
shows the real Cast GUI on the phone. Process runs as nuxel, not root. The
desktop minimum window size causes clipping on the phone; repair pending.
Packaged launcher integration added; rebuild/relaunch validation pending.

## Verification boundaries

GUI startup is visually confirmed from a physical compositor capture. Casting,
audio, authentication, codec stability and owner auditory observations are NOT
TESTED. No claim of bidirectional casting success is made.

## Runtime repair evidence

- Mac ZeroTier address discovered as 10.11.12.88 on feth2088; route to phone
  uses that interface. Nuxel interface is ztly5zthnf.
- Copied missing test video to `/home/nuxel/cats.mp4` and assigned it to nuxel.
- Original installed Mac VP8 self-test: video=100, changed=54, audio=161,
  640x360. H.264: video=100, changed=34, audio=161, 640x360. These are
  supplementary loopback results, not physical casting acceptance.
- Nuxel original VP8 timed out; H.264 also did not establish media within
  its outer timeout. ICE debug showed checking -> failed. A bounded loopback
  packet capture showed ICE packets using non-loopback local IP addresses.
  The existing raw firewall drops non-loopback destination addresses on lo.
- Added explicit local ICE address configuration using GStreamer's
  [add-local-ip-address API](https://gstreamer.freedesktop.org/documentation/webrtclib/gstwebrtcice.html).
  Self-tests now bind 127.0.0.1. No firewall rules were changed.
- Rebuilt and installed Nuxel receiver: VP8 video=100, changed=58, audio=162;
  H.264 video=100, changed=48, audio=160; both 640x360.
- Modified Mac self-tests also pass with loopback binding (VP8 changed=57,
  audio=160; H.264 changed=34, audio=161; each video=100 and 640x360).
- Added GUI listening/media address selection, applying it to ICE and receiver
  TCP binding/pairing advertisement. Physical ZeroTier validation pending.
- Source review found payload was not blocked until SDP transcript verification.
  Added sender and receiver buffer gates, opened only after signed binding
  verification. Existing authenticated GUI-frame integration test passes.
  Dedicated gate regression and remaining session tests are running.
- Nuxel responsive UI retry still showed clipping; its initial desktop-sized
  surface also needs a phone-sized initial request. Additional repair building.
- Installed wf-recorder as a possible standard wlroots screen-capture backend;
  no compositor or graphics packages replaced. Capture qualification pending.
- Mac packaging emits duplicate GTK class/plugin scanner warnings; successful
  codec self-tests do not resolve those packaging warnings.

## Follow-up validation

- Transcript gate test passes; all six session tests pass.
- Phone layout root cause verified with Wayland protocol trace: first
  set_min_size was 640x800 on a 360x760 logical output, before scale correction.
  Removing the mobile minimum constraint fixes the physical display. Evidence:
  `screenshots/nuxel-responsive-3.png`.
- UDP ZeroTier echo: 3/3 responses at 1200 bytes and 3/3 at 2600 bytes, RTT
  4.72–17.84 ms in this small sample. At 4000 bytes, 2/3 timed out and one
  returned in 27.21 ms. This is a probe sample, not a sustained media loss metric.
- Mac plugin packaging copied all 274 build-host plugins, including GTK/Python.
  Rebuilding with the explicit native-media plugin set and disabling system
  plugin search in packaged execution. Original packaging run intentionally
  stopped; corrected packaging and isolated-runtime tests pending.

## Resumed physical preflight

- Fetched origin and tags again; main and v0.2.5 remain ab30890. Existing source
  edits and owner files preserved on the existing mission branch.
- Strict known-host SSH verification succeeded. Current installed package is
  0.2.5-1.nuxel; app/receiver/desktop files have qualification modifications.
- Reconfirmed foreground phone GUI via compositor capture, running as nuxel.
  Screenshot: `screenshots/nuxel-resumed-foreground.png`. Logo SHA-256 matches
  repository PNG: e7228db6cd236413d487e65d61aedf65a4e5ce71ab6c430b335d63dd4acc5ad5.
- Repeated installed Nuxel self-tests: VP8 video=100, changed=56, audio=160;
  H.264 video=100, changed=49, audio=161; both 640x360. Supplementary only.
- Rechecked all nftables tables: ZeroTier interface accepts exist in input,
  output, raw, VPN egress and console guards. No security bypass is needed.
- Physical phone output is 720x1520, logical 360x760 at 60 Hz. Mac is ARM64
  with active built-in 3024x1964 display; desktop screenshot capture succeeded.
- PipeWire runs in the device's shared `/run/nuxel-wayland` runtime. Default
  XDG runtime alone cannot connect; PIPEWIRE_RUNTIME_DIR resolves it. No
  existing video nodes. Phoc exposes wlroots screencopy v3. Pulse monitor
  `alsa_output.hw_0_1.monitor` capture probe succeeds as nuxel.
- Existing application offers no explicit system playback audio option.
  Live audiovisual acceptance remains NOT TESTED.

## Foreground diagnostic attempt and recovery required

- Rebuilt Mac application with the restricted plugin set, verified its code
  signature, backed up the prior app under /tmp, installed and opened it.
  Installed VP8 and H.264 self-tests passed. H.264 emits an NSApplication
  main-thread warning in the CLI self-test; GUI behavior still needs validation.
- Complete Rust workspace tests passed before the new playback-audio changes;
  subsequent workspace check passed. Final regression gate remains pending.
- Visibly selected Receive and Start listening on Mac, bound specifically to
  10.11.12.88:47878. Phone GUI pointer automation did not reliably focus the
  token field. No authenticated cross-device session was established.
- Native phone touch-injection helper triggered a compositor stall during
  evdev device removal. Phoc PID 6152 is in uninterruptible wait with kernel
  stack evdev_release/input_close_device -> synchronize_rcu -> __wait_rcu_gp.
  Both Wayland input and screenshot requests subsequently hang; SSH works.
  Requested physical normal restart from owner. No kernel/graphics changes.
  Mac listener stopped; no diagnostic acceptance is claimed.
- Added separate System playback audio selection and explicit Linux default
  sink monitor capture, plus shared Nuxel audio runtime in launcher. These
  changes compile on Mac but are not yet deployed or physically qualified.
  Native Mac system playback capture remains unimplemented.
- Following playback changes: complete workspace tests, formatting and Clippy
  with warnings denied pass on Mac. ARM64 Linux compilation is in progress.
- Interim full acceptance matrix is in `qualification/two-way-casting/summary.md`.

## Resume — 2026-12-12 (session 2)

- Nuxel rebooted (uptime ~10min at 11:07); compositor healthy after prior stall.
- Ncast v0.2.5 confirmed installed on Nuxel (0.2.5-1.nuxel.aarch64, rpm -V clean,
  SHA matches published). Ncast app running as uid 1000 with GPU profile
  (panfrost/Mali), visible on phone. Verified via wlrctl toplevel list:
  "Ncast" + "nuxel-pwa-host: Nuxel". Screen NOT locked (lock-state.json
  locked:false, reason credential-verified).
- Logo verified: hicolor 256/512 ncast.png and launcher appicon (128px, exact
  downscale) all match repo ncast-logo.png sha e7228db6... .
- Firewall: nftables accept on ztly5zthnf (both directions). No changes needed.
- Display: 720x1520 physical @ scale 2 = 360x760 logical. Has zwlr_screencopy,
  zwlr_export_dmabuf, virtual pointer/keyboard, foreign toplevel.
- ZeroTier: Mac 10.11.12.88 (feth2088), Nuxel 10.11.12.99 (ztly5zthnf).
  Ping 3/3 0% loss. SSH 22 OPEN. Ncast 47878 CLOSED (receiver not listening).
- macOS: Ncast.app v0.2.5 running (PID visible). Plist 0.2.5.

## Reproduced: receiver listener dies (root cause fixed)

- Reproduced: macOS Ncast GUI reported "Listening on 10.11.12.88:47878" while
  `lsof`/`netstat` showed NO listening socket. The receiver worker thread had
  exited, dropping the TcpListener, but the UI status text was stale (the
  `TryRecvError::Disconnected` path in `poll_workers` clears worker/listening
  but never updates the status string).
- Root cause #1: `accept_with_stop` sets the LISTENER non-blocking; on macOS the
  accepted `TcpStream` inherits non-blocking mode, so the handshake `read_msg`
  returns EAGAIN (`Resource temporarily unavailable (os error 35)`). The old code
  treated this as a fatal `SessionError::Io`, exiting the worker and dropping the
  listener.
- Root cause #2: any failed per-connection handshake (bad/expired pairing proof,
  unsupported profile, declined consent) returned from `accept_with_stop` and
  tore down the listener, so one rejected attempt killed the whole receiver.
- Fix in `crates/ncast-session/src/lib.rs`:
  * Set each accepted stream back to blocking before the handshake.
  * Keep listening after `Auth`, `ConsentDenied`, `Protocol`, `Timeout`,
    `Security`, and `Media` handshake errors; only an established session,
    explicit Stop, or a fatal listener I/O error terminates the loop.
- Added regression test `listener_survives_rejected_handshake` (a wrong-secret
  attempt is rejected, then a correct-secret attempt is still accepted).
  Full ncast-session suite: 7 passed.
