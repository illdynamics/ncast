# OPERATION TWO-WAY CASTING PENGUIN
## Ncast — Physical Hardware Qualification, Autonomous Debugging & Repair

### 1. Primary mission

Repository: https://github.com/illdynamics/ncast

Starting release: **v0.2.6**

Mandatory final release: **v0.2.6**

Your mission is to achieve fully functional, real-world, bidirectional live full-screen audiovisual casting between:

- Nuxel → macOS
- macOS → Nuxel

Execute these directions in exactly that order.

For every encountered issue:

1. Reproduce it.
2. Collect diagnostic evidence.
3. Identify the actual root cause.
4. Implement a proper fix.
5. Build the corrected software.
6. Deploy it to the relevant devices.
7. Retry the failed test.
8. Run regression tests.
9. Continue until the casting direction genuinely works.

Do not simply document blockers and move on when they can be resolved.

You are already working inside the Ncast repository. Verify the current repository and feature branch before editing. You are explicitly authorized to implement missing functionality, add missing components, repair existing code, dependencies, packaging, permissions, GUI controls, capture backends, transport and integration wherever necessary for this mission. Missing functionality is an implementation task, not a reason to skip a test. Make durable source-level fixes in Ncast, add regression coverage, rebuild, deploy and repeat the actual foreground physical tests until both directions pass. Do not rely on temporary device-only workarounds. Keep unrelated changes intact and do not claim untested platform functionality.

This is an implementation, debugging, deployment and physical qualification mission, not a theoretical analysis exercise.

---

## 2. Explicit authorization

The device owner explicitly authorizes and approves you to:

- Control the local MacBook on which you are running.
- Open, close and interact with graphical applications.
- Use AppleScript, Accessibility APIs and other legitimate macOS UI automation mechanisms.
- Capture screenshots of the test applications.
- Install and replace Ncast application builds.
- Remove quarantine attributes from the trusted, locally verified Ncast application.
- Request necessary macOS Screen Recording, Microphone and Accessibility permissions.
- Connect to the Nuxel device using SSH.
- Execute administrative commands on Nuxel.
- Install required packages and runtime dependencies.
- Inspect and modify Ncast source code.
- Build, package and deploy corrected versions.
- Restart Ncast and relevant services when necessary.
- Collect application logs, network diagnostics and performance measurements.
- Perform all necessary non-destructive actions to complete this mission.

This authorization does not override operating-system security requirements or tool-level approval mechanisms.

If macOS requires the owner to manually grant a protected permission, open the relevant settings page in the foreground and clearly explain the exact action required.

Do not disable SIP, Gatekeeper globally, the entire firewall or other unrelated security mechanisms.

Do not expose private keys, pairing secrets or credentials in logs or Git commits.

---

## 3. Hardware and connection information

### Device A — macOS

- Hardware: MacBook Pro M1 Max
- Architecture: ARM64 / Apple Silicon
- Memory: 32 GB unified memory
- Local username: wicked
- Casting source: live full macOS display
- Ncast installation: `/Applications/Ncast.app`
- Initial release: v0.2.5

Identify the active display and verify that live screen capture is available before proceeding.

### Device B — Nuxel

- Hardware: Samsung Galaxy S10+
- Architecture: ARM64
- Operating system: Nuxel native Linux
- Compositor: Phoc / Wayland
- Remote access: ZeroTier
- ZeroTier IP: `10.11.12.99`
- SSH username: root
- SSH private key: `[owner-supplied SSH key path]`
- Casting source: live full Nuxel display

Connect using:

```bash
ssh -i [owner-supplied SSH key path] \
    -o IdentitiesOnly=yes \
    root@10.11.12.99
```

Verify the SSH host identity. Do not bypass host-key verification.

No MP4 or other media file is required. Cast the active physical display directly.

---

## 4. Mandatory foreground execution

**ALL graphical casting and playback tests must be performed visibly in the foreground on both physical devices.**

The owner must be able to watch the entire process.

On macOS:

- Open the actual Ncast graphical application.
- Bring Ncast into the foreground.
- Show the live desktop or launcher and visibly interact with applications.
- Visibly interact with Cast, Receive, Start listening, Accept and Stop.
- Show the actual received video.
- Show relevant connection and media statistics.

On Nuxel:

- Launch the actual graphical Ncast application inside the active graphical user session.
- Do not launch the GUI as root merely because SSH uses root.
- Discover the correct graphical user, Wayland socket, runtime directory and D-Bus session.
- Show the live desktop or launcher and visibly interact with applications.
- Make the receiving application visible on the physical phone display.
- Perform visible graphical interactions wherever supported.

Use SSH for orchestration, diagnostics, deployment and launching graphical applications in the existing user session.

Do not substitute:

- Headless receivers.
- Fake GUI demonstrations.
- Synthetic screenshots.
- Loopback-only tests.
- Test-pattern-only results.
- CLI-only casting.
- A successful network handshake without actual decoded video.
- Direct SCP transfer followed by local playback presented as casting.

Headless diagnostics are permitted as supplementary debugging tools, but never as substitutes for the foreground acceptance tests.

---

## 5. Phase 0 — Repository preparation

Before making changes:

1. Fetch the latest repository state and tags.
2. Inspect main and v0.2.5.
3. Check for existing uncommitted changes.
4. Preserve all unrelated owner changes.
5. Create a dedicated feature branch from current main:

```bash
git fetch origin --tags
git switch -c cs/ncast-two-way-casting-penguin origin/main
```

If the branch already exists, inspect and safely resume it.

Deep-analyze the following components before testing:

- ncast-app
- ncast-media
- ncast-session
- ncast-security
- ncast-discovery
- ncast-transport
- ncast-send
- ncast-recv
- Nuxel packaging
- macOS packaging
- Release workflows
- Existing qualification documentation

Understand the actual implementation rather than relying solely on README claims.

Create:

```text
docs/TWO-WAY-CASTING-QUALIFICATION.md
```

Use this document as the continuously updated mission log.

---

## 6. Phase 1 — Device and runtime preflight

### macOS preflight

Verify:

- Apple Silicon architecture.
- Installed Ncast version.
- GStreamer runtime availability.
- Bundled GStreamer plugin discovery.
- WebRTC and ICE support.
- VP8 encoding and decoding.
- H.264 encoding and decoding.
- Opus encoding and decoding.
- Screen capture availability.
- System audio capture availability.
- Microphone permissions.
- Screen Recording permissions.
- Accessibility permissions where required.
- Local network access.
- ZeroTier connectivity.
- Active display resolution and orientation.

Verify the active display and capture resolution.

Download the official v0.2.5 ARM64 DMG if necessary:

```text
https://github.com/illdynamics/ncast/releases/download/v0.2.5/ncast-0.2.5-macos-arm64.dmg
```

Verify its SHA-256 checksum against the published release manifest.

Install the application into `/Applications`.

If quarantine prevents execution, remove quarantine only from the verified Ncast application:

```bash
xattr -dr com.apple.quarantine /Applications/Ncast.app
```

Open the application visibly:

```bash
open -a Ncast
```

Inspect the actual application bundle to determine the correct packaged binary paths and environment variables.

### Nuxel preflight

Verify:

- SSH connectivity.
- Nuxel version.
- CPU architecture.
- Available RAM and storage.
- Installed Ncast version.
- Active Wayland compositor.
- Active graphical user session.
- PipeWire availability.
- WirePlumber availability.
- Screen-capture portal availability.
- wlroots capture protocol availability.
- GStreamer plugins.
- WebRTC and ICE support.
- VP8 and H.264 support.
- Opus support.
- Audio playback and capture routes.
- GPU acceleration.
- ZeroTier interface and routes.
- Active display resolution and orientation.

Download and verify the official Nuxel ARM64 RPM:

```text
https://github.com/illdynamics/ncast/releases/download/v0.2.5/ncast-0.2.5-nuxel-arm64.rpm
```

Install or upgrade Ncast using the appropriate package manager.

Do not force installation using `--nodeps`.

Do not replace working Nuxel graphics, compositor, audio or telephony components unnecessarily.

Preserve the existing ButterSmooth graphics stack.

### Runtime self-tests

Run VP8 and H.264 media self-tests on both devices using the actual installed binaries.

For example, where supported:

```bash
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

Record:

- Decoded video buffers.
- Changing video frames.
- Decoded audio buffers.
- Resolution.
- Runtime errors.
- Missing plugins.
- Authentication status.

Fix any runtime failure before starting cross-device qualification.

---

## 7. Phase 2 — ZeroTier network qualification

The primary network for this mission is ZeroTier.

Discover the MacBook's actual ZeroTier IP address. Do not assume it.

Verify bidirectional network connectivity between:

```text
MacBook ZeroTier IP ↔ 10.11.12.99
```

Check:

- Interface selection.
- Routing tables.
- TCP connectivity.
- UDP connectivity.
- Ncast signaling port 47878.
- Negotiated WebRTC media traffic.
- ICE candidate selection.
- Selected candidate pair.
- Firewall restrictions.
- Packet loss.
- Round-trip latency.
- MTU-related problems.

Ensure that the Ncast connection actually uses ZeroTier rather than silently falling back to the physical LAN.

If the pairing token advertises an incorrect network address, use the manual endpoint override while preserving the original receiver fingerprint and pairing secret.

If necessary, improve Ncast to allow explicit selection of the listening interface and advertised pairing address.

Never log complete pairing tokens.

Do not expose the receiver to the public internet.

---

## 8. Phase 3 — Test 01: Nuxel → MacBook

### 3.1 Prepare macOS as receiver

1. Open Ncast visibly on the MacBook.
2. Select Receive.
3. Configure the listening port.
4. Press Start listening.
5. Generate a fresh pairing token.
6. Ensure the advertised endpoint is reachable through ZeroTier.
7. Keep the receiver window visible.

### 3.2 Prepare Nuxel as sender

1. Open Ncast visibly on Nuxel.
2. Select Cast.
3. Supply the MacBook receiver's pairing token.
4. Select the MacBook ZeroTier endpoint if necessary.
5. Configure the initial diagnostic settings:

```text
Source: Test pattern
Resolution: 1280 × 720
Frame rate: 30 FPS
Codec: VP8
Bitrate: 2500 kbps
Audio: Test tone
```

6. Press Cast.
7. Accept the incoming request visibly on macOS.

### 3.3 Diagnostic acceptance

Confirm:

- Successful authentication.
- Receiver consent.
- Verified session transcript.
- Connected ICE state.
- Established encrypted media transport.
- Changing video frames visible on the MacBook.
- Audible test audio.
- Correct resolution.
- Stable transmission.

Run for at least 60 seconds.

If anything fails, stop and repair it before continuing.

### 3.4 Actual live full-screen casting

Stop the diagnostic session cleanly.

On Nuxel:

1. Show the active launcher and desktop on the physical display.
2. Configure Ncast for live full-screen capture, not file or single-window capture.
3. Configure actual system/playback audio capture.
4. Start a fresh authenticated casting session.
5. Interact visibly with the Nuxel screen.
6. Observe the same live screen appearing on the MacBook.

The MacBook must receive the live Nuxel display through Ncast, not through local playback.

Perform visible screen interactions:

- Open and close applications.
- Navigate the launcher and settings.
- Scroll through visible content.
- Switch between applications.
- Change orientation where supported.
- Return to the launcher.

Verify that the received stream reflects these interactions in real time.

Generate audible system sounds or use a local audio test application to verify system audio independently of any MP4. The received audio must originate from the system playback stream, not from a microphone recording the phone's speaker or Ncast's synthetic test tone.

### 3.5 Nuxel screen capture repair requirements

If real screen capture fails, investigate:

- PipeWire screen-capture nodes.
- Portal ScreenCast integration.
- Wayland permissions.
- Phoc compatibility.
- wlroots screencopy support.
- DMA-BUF capture compatibility.
- Pixel formats and strides.
- Capture frame timing.
- Portrait and landscape transformations.
- Hardware versus software encoding.

Implement a reliable Nuxel-compatible capture backend if required.

Prefer standard interfaces and preserve existing compositor stability.

Do not claim success simply because a PipeWire element exists.

### 3.6 Nuxel system audio repair requirements

If video arrives without actual system playback audio, inspect:

- PipeWire playback streams.
- Sink monitor sources.
- WirePlumber routing.
- PulseAudio-compatible monitor devices.
- GStreamer audio capture source selection.
- Opus encoding and decoding.
- Audio timestamps.
- Sample rates and channel layouts.

Implement an explicit system/playback audio capture option if the current application only captures microphone input.

Keep microphone capture and system audio capture distinct.

Avoid acoustic feedback.

### 3.7 Codec and stability qualification

Repeat actual live screen casting using:

- VP8 at 720p30.
- H.264 at 720p30.
- VP8 at 1080p30.
- H.264 at 1080p30.

Begin at conservative bitrates and increase where stable.

Run the best-performing configuration for at least 10 continuous minutes.

Do not claim 1080p support if the stream silently falls back to 720p.

Continue visibly interacting with the live screen throughout the test duration.

Only proceed to Phase 4 after the primary Nuxel → MacBook audiovisual casting test passes.

---

## 9. Phase 4 — Test 02: MacBook → Nuxel

Reverse the device roles.

### 4.1 Prepare Nuxel as receiver

1. Stop all previous casting sessions.
2. Open Ncast visibly on the Nuxel display.
3. Select Receive.
4. Press Start listening.
5. Generate a fresh pairing token.
6. Verify that the receiver advertises `10.11.12.99` or use the correct manual endpoint.

### 4.2 Prepare macOS as sender

1. Open Ncast visibly on the MacBook.
2. Select Cast.
3. Supply the Nuxel receiver's pairing token.
4. Select the initial VP8 720p30 diagnostic configuration.
5. Press Cast.
6. Accept the incoming request visibly on Nuxel.

Verify actual changing test frames and audible test audio.

Run for at least 60 seconds.

### 4.3 Actual live full-screen casting

On the MacBook:

1. Show the active macOS desktop.
2. Configure Ncast for live full-screen capture, not file or single-window capture.
3. Configure actual system/playback audio capture.
4. Establish a fresh casting session.
5. Interact visibly with the macOS desktop.
6. Observe the live MacBook screen on the physical Nuxel display.

Perform:

- Open and close applications.
- Move and resize windows.
- Scroll through visible content.
- Switch between applications.
- Enter and exit fullscreen.
- Generate audible system sounds or use a local audio test application to verify system audio.

Verify the received stream follows the sender's live screen in real time.

### 4.4 macOS screen capture repair requirements

If capture fails, investigate:

- Screen Recording permissions.
- TCC authorization.
- Application bundle identity.
- GStreamer avfvideosrc.
- ScreenCaptureKit availability.
- Display and window selection.
- Retina resolution scaling.
- Pixel format conversion.
- Frame timing.
- Packaged runtime plugin availability.

Implement a reliable modern macOS screen capture backend where necessary.

If ScreenCaptureKit is the appropriate solution, implement it with correct availability checks and application permission handling.

Do not bypass macOS privacy protections.

### 4.5 macOS system audio repair requirements

If actual playback audio is missing:

- Determine whether the current audio source is microphone-only.
- Investigate native system audio capture using supported macOS APIs.
- Implement a proper system audio capture path.
- Verify timestamps and audiovisual synchronization.
- Ensure the receiving Nuxel device plays the actual system playback audio.

Do not install an unnecessary third-party virtual audio driver if a supported native solution is available.

### 4.6 Nuxel receiver optimization

Investigate:

- GStreamer decoder selection.
- GUI rendering.
- RGBA frame copying.
- GPU texture uploads.
- Wayland presentation.
- Frame pacing.
- Portrait and landscape rendering.
- Audio output routing.
- CPU utilization.
- Memory usage.
- Thermal behavior.

Preserve the existing Nuxel graphics acceleration and compositor functionality.

Optimize bottlenecks where justified by measured evidence.

Do not make speculative kernel modifications.

### 4.7 Codec and stability qualification

Repeat:

- VP8 at 720p30.
- H.264 at 720p30.
- VP8 at 1080p30.
- H.264 at 1080p30.

Run the best-performing configuration for at least 10 continuous minutes.

---

## 10. Phase 5 — Autonomous fix-and-retry loop

For every failed test, follow this mandatory loop:

```text
TEST
  ↓
FAILURE?
  ├── NO → Record evidence → Continue
  └── YES
       ↓
       Collect logs and diagnostics
       ↓
       Identify root cause
       ↓
       Implement proper fix
       ↓
       Build and run automated tests
       ↓
       Package and deploy
       ↓
       Restart foreground application
       ↓
       Repeat failed physical test
       ↓
       Run regression tests
```

Never mark a failed test as passed.

Never hide errors behind fallback behavior.

Never weaken authentication or encryption to establish connectivity.

If the same failure occurs repeatedly, change the diagnostic approach rather than endlessly repeating the same commands.

Only request owner assistance when a genuine external blocker requires physical interaction or protected OS permission.

---

## 11. Phase 6 — Reliability and regression testing

Once both primary casting directions work, test:

- Stop casting from the sender.
- Stop receiving from the receiver.
- Immediate reconnection.
- Three consecutive sessions without restarting the application.
- Switching between sender and receiver roles.
- Receiver consent denial.
- Invalid pairing token rejection.
- Expired pairing token rejection.
- Incorrect receiver fingerprint rejection.
- Network interruption and clean recovery.
- Application closure during an active session.
- Audio continuing correctly after screen interactions and session pause/resume where supported.
- Live screen video continuing correctly after screen interactions and session pause/resume where supported.
- No stale frames from previous sessions.
- No orphaned processes.
- No stuck network listeners.
- No microphone or screen capture remaining active after Stop.
- No significant memory growth across repeated sessions.

If automatic reconnection is not implemented, verify clean manual reconnection and document that limitation accurately.

Review and fix any encountered issues involving:

- Blocking session cleanup.
- Sender connection cancellation.
- Incorrect interface selection.
- Stale receiver consent.
- Media exposure before transcript verification.
- Unbounded queues.
- Audio/video synchronization.
- Incorrect application status reporting.

Do not introduce unrelated features during this mission.

---

## 12. Phase 7 — Performance measurements

Collect actual measurements for both directions.

For every tested configuration, record:

- Sender device.
- Receiver device.
- Network interface.
- Selected ICE candidate pair.
- Video codec.
- Audio codec.
- Configured resolution.
- Actual decoded resolution.
- Configured FPS.
- Actual measured FPS where available.
- Configured bitrate.
- Actual network bitrate.
- Packet loss.
- Jitter.
- Network RTT.
- Estimated or measured end-to-end latency.
- Dropped frames.
- CPU utilization on both devices.
- RAM consumption on both devices.
- Nuxel thermal measurements.
- Test duration.
- Audio quality.
- Visual quality.
- Errors and warnings.

Do not invent metrics.

If a metric cannot be measured, report NOT MEASURED and explain why.

Target:

- Stable 720p30 audiovisual casting in both directions.
- Stable 1080p30 where hardware and network permit.
- Correct playback audio.
- No persistent freezing.
- No major audiovisual desynchronization.
- No application crashes.
- Clean session termination.
- Repeatable connection establishment.

Prioritize reliability over maximum resolution or bitrate.

---

## 13. Phase 8 — Evidence collection

Create a structured local evidence directory:

```text
qualification/two-way-casting/
├── macos/
├── nuxel/
├── network/
├── screenshots/
├── logs/
├── measurements/
└── summary.md
```

Collect evidence of:

- Both applications running visibly.
- Actual live screen interactions on the sender.
- Actual received video on the receiver.
- Successful authenticated session state.
- Changing decoded frames.
- Decoded audio.
- Selected ZeroTier network path.
- Successful stop and reconnect operations.

Where possible, capture timestamped screenshots of both devices during active casting.

Do not commit private video files, unredacted pairing tokens, private keys or sensitive raw logs.

Include only sanitized evidence in Git.

The final report must distinguish:

- Automated test results.
- Physical device test results.
- Visual confirmation.
- Audio verification.
- Owner-confirmed observations.
- Unverified assumptions.

If audible quality cannot be independently verified by automation, ask the owner to confirm what they hear while the test is visibly running.

---

## 14. Phase 9 — Release workflow repair

Fix the known v0.2.5 publishing assertion bug:

```text
Unknown JSON field: "isLatest"
```

Replace the unsupported GitHub CLI field with supported release metadata and the REST latest-release endpoint.

For example:

```bash
test "$(gh release view "$V" \
  --json isDraft,isPrerelease \
  --jq '(.isDraft | not) and (.isPrerelease | not)')" = true

test "$(gh api "repos/$GITHUB_REPOSITORY/releases/latest" \
  --jq '.tag_name')" = "$V"
```

Validate the workflow syntax.

Do not delete or overwrite the published v0.2.5 release.

---

## 15. Phase 10 — Final repository cleanup

After both casting directions pass:

1. Run the complete Rust workspace test suite.
2. Run formatting checks.
3. Run Clippy.
4. Run native interoperability tests.
5. Run relevant platform packaging tests.
6. Check for security regressions.
7. Review the complete Git diff.
8. Remove temporary debugging code.
9. Remove sensitive information.
10. Update relevant documentation.
11. Update README with accurately qualified capabilities.
12. Update troubleshooting and installation instructions.
13. Complete `docs/TWO-WAY-CASTING-QUALIFICATION.md`.
14. Execute the mandatory v0.2.6 release procedure below.

### 15.1 Mandatory v0.2.6 version bump, merge and release

The owner explicitly authorizes all repository changes, commits, pushes, PR creation and merge, creation of the v0.2.6 tag on main, and triggering and publishing the GitHub release for all supported platforms. No additional owner approval is required for these authorized actions, subject to tool and repository permission requirements.

Only proceed after both real full-screen audiovisual casting directions meet the primary physical acceptance criteria. Secondary targets must be reported honestly; do not disguise failures.

1. Version-bump the entire Ncast repository to `0.2.6` (release tag `v0.2.6`). Audit workspace and crate manifests, lockfiles, platform application metadata, Android/iOS versions and build numbers, packaging, installers, CI, version files, documentation and any other active version references. Preserve historical release references and changelog history.
2. Update README, changelog, installation instructions and qualification documentation with the actual fixes and verified Nuxel ↔ macOS results. Do not claim Android/iOS casting was physically tested if it was not.
3. Rebuild and deploy the final versioned builds on both devices, confirm the reported version, and repeat both foreground casting acceptance tests. Run the full regression suite again.
4. Review the complete diff and ensure credentials, unlock PINs, pairing tokens, private keys, private screen content and raw sensitive logs are excluded. Stage all intended source, packaging and documentation changes with `git add`, commit them and push the feature branch to origin. Do not stage unrelated owner changes or secrets.
5. Fetch current main, integrate any new upstream changes into the feature branch, resolve conflicts correctly and rerun affected tests. Push the updated branch.
6. Create or update a pull request targeting main. Ensure required checks pass and merge the PR into main using the repository's supported merge method. Do not bypass branch protections or required checks.
7. Fetch main again and verify that the merged commit contains all intended fixes and the complete v0.2.6 version bump. Check whether the release tag already exists; never silently overwrite an existing tag.
8. Create the `v0.2.6` tag pointing to the verified merged main commit and push it to origin. For example, after confirming the tag does not exist:

```bash
git fetch origin main --tags
git tag -a v0.2.6 origin/main -m "Ncast v0.2.6 — Two-way screen casting qualification"
git push origin refs/tags/v0.2.6
```

9. Verify that the GitHub release workflow has triggered for `v0.2.6` and that it builds from the tagged main commit. If the workflow requires a manual dispatch, use the actual supported workflow and inputs for that tag. Avoid duplicate release runs.
10. Ensure the release matrix retains every existing supported platform and architecture: Linux RPM x86_64 and ARM64, Linux DEB x86_64 and ARM64, Nuxel ARM64, macOS Apple Silicon and Intel, Windows, Android and iOS, including all existing installer/package variants and required checksum, manifest and SBOM assets. Inspect the actual workflow to verify completeness; do not remove a failing platform to make CI green.
11. Monitor the release workflow through completion. If a job fails, inspect the logs, fix the root cause through the feature-branch/PR process, and rerun where appropriate. Do not silently move a published or existing tag to a different commit; if a source change after tagging requires a new release decision, report the blocker and obtain approval before replacing any tag. Never claim a successful release while jobs are failing or artifacts are missing.
12. Verify that the GitHub release is published, non-draft, non-prerelease, marked latest, and contains the complete expected artifact set with valid checksums. Report the PR URL, merged commit SHA, tag SHA, workflow run URL, release URL and per-platform artifact/build status.

Leave both devices running the final successfully tested v0.2.6 builds.

---

## 16. Mandatory final acceptance matrix

Report the following with PASS, FAIL, BLOCKED or NOT TESTED.

| Test | Result |
|---|---|
| macOS packaged runtime | |
| Nuxel packaged runtime | |
| ZeroTier bidirectional connectivity | |
| Nuxel → Mac test pattern | |
| Nuxel → Mac live full-screen capture | |
| Nuxel → Mac actual playback audio | |
| Nuxel → Mac VP8 720p30 | |
| Nuxel → Mac H.264 720p30 | |
| Nuxel → Mac VP8 1080p30 | |
| Nuxel → Mac H.264 1080p30 | |
| Nuxel → Mac 10-minute stability | |
| Mac → Nuxel test pattern | |
| Mac → Nuxel live full-screen capture | |
| Mac → Nuxel actual playback audio | |
| Mac → Nuxel VP8 720p30 | |
| Mac → Nuxel H.264 720p30 | |
| Mac → Nuxel VP8 1080p30 | |
| Mac → Nuxel H.264 1080p30 | |
| Mac → Nuxel 10-minute stability | |
| Sender Stop | |
| Receiver Stop | |
| Repeated reconnection | |
| Role switching | |
| Authentication regression tests | |
| Resource cleanup | |
| Release workflow assertion fix | |
| Full automated regression suite | |
| Final v0.2.6 builds physically retested | |
| Feature branch committed and pushed | |
| Pull request merged into main | |
| v0.2.6 tag verified on merged main | |
| All-platform release workflow successful | |
| Published latest release and complete verified artifacts | |

---

## 17. Definition of mission success

The primary mission is successful ONLY when:

- The live full Nuxel screen is visibly received on the MacBook through Ncast.
- The live full MacBook screen is visibly received on Nuxel through Ncast.
- Actual system playback audio is transmitted in both directions.
- Both sessions use authenticated and encrypted media transport.
- Both sessions are proven to use ZeroTier.
- Both directions sustain stable 720p30 casting.
- Both directions pass the 10-minute stability test.
- Both applications can stop and reconnect cleanly.
- All encountered primary casting blockers are fixed.
- Fixes are persistent in the source code and installed builds.
- The owner can visibly observe the graphical casting process.

Higher resolutions are secondary qualification targets and must be reported separately.

No simulated success.
No fake media.
No silent fallback to local playback.
No claiming that a handshake equals casting.
No claiming that microphone audio equals system audio.
No stopping at the first fixable blocker.

**Two physical devices. Two directions. Real screens. Real video. Real audio. ZeroTier. Penguin happiness.**

The complete mission additionally requires the v0.2.6 release procedure to succeed, with all platform artifacts published and verified. Distinguish physical casting success from release success if an external blocker remains.

BEGIN EXECUTION NOW.

connect to nuxel over ssh root@10.11.12.99 using privkey [owner-supplied SSH key path] and make sure the latest v0.2.5 Ncast is installed its located on nuxel at ~/ncast-0.2.5-nuxel-arm64.rpm, then make sure the application logo everywhere and on nuxel is ./ncast-logo.png be sure to double check the firewall on nuxel to be allowing this, also if Ncast needs some capabilities or permissions allow that. also Ncast does NOT open at the moment on Nuxel, make sure it works open it in fro
nt of my physically on the phone so I can see it. then start testing please and if the screen is locked from nuxel the fallback pin to unlock is [owner-supplied PIN] you are allowed to control my mac and nuxel. and bear in mind nuxel is a custom mobile linux OS based on fedora and looks like windows ignore that that is spoofing. install any tools required for debugging if needed like tshark, add any missing permissions or anything required just make it work.
