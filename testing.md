# Ncast v0.2.2 — Full Test Plan and Maturity Assessment

This is the owner-facing acceptance guide for Ncast v0.2.2. It explains what is
mature, what is still a preview, and exactly how to test each capability. Use
the verdict vocabulary at the end of each test.

---

## 1. Read this first: roles, buttons and the cast icon

Ncast has two roles:

- **Sender / Cast** — the device that originates video and audio.
- **Receiver / Receive** — the device that listens, asks for consent and shows
  the stream.

For one cast you need **one sender and one receiver**. You do **not** press both
Send and Receive on the same machine. A typical first cast is:

1. On the receiver: open **Receive**, press **Start listening**, copy the
   `ncast://pair?...` token.
2. On the sender: open **Cast**, paste the token, choose a source and codec,
   press **Cast**.
3. On the receiver: read the consent prompt and press **Accept**.
4. Observe video and audio on the receiver. Press **Stop** on both sides when
   finished.

### Can I use the cast icon in a video player?

**No, not in v0.2.2.** The cast icon inside YouTube, VLC, a browser video player,
Netflix, etc. speaks **Google Cast / AirPlay / Miracast**. Ncast is not
registered as one of those targets, and those applications do not generate the
Ncast pairing token or the Ncast authenticated handshake.

There is also **no system-wide Ncast cast icon** in this release. To cast, use
the Ncast app or `ncast-send`. If a future integration adds a share/open-with or
player-plugin path, it will be documented here. For now:

- **Start the Ncast receiver first.**
- **Press Cast in Ncast** (or run `ncast-send`).
- **Accept on the receiver.**

### What does "cast the screen" mean?

The sender captures either:

- a moving **Test pattern** (diagnostics; no display permission needed), or
- the real **Screen capture** (PipeWire/X11 on Linux, Graphics Capture on
  Windows, ScreenCaptureKit on macOS).

The receiver displays the decoded remote video and plays the audio. Ncast does
not "cast a file" in v0.2.2; it casts a live source.

---

## 2. Maturity assessment (honest status)

| Platform / feature | Maturity | What that means |
|---|---|---|
| Linux native engine (VP8/H.264 + Opus, auth, consent, GUI/CLI) | **Functional beta / owner-test ready** | Real media is decoded in automated independent-process tests. The Linux desktop core is the most mature part of Ncast. |
| Linux RPM x86_64 | **Package built + install tested** | Extracted package passes the native self-test. Physical multi-device testing remains. |
| Linux RPM arm64 | **Package built in CI** | Same engine; physical arm64 device testing remains. |
| Linux DEB amd64/arm64 | **Package built in CI + self-test in CI** | New in v0.2.2. Physical install and multi-device testing remain. |
| Nuxel arm64 RPM | **Package built in CI** | Dedicated mobile Nuxel package. Physical S10+/Nuxel device testing remains. |
| macOS arm64/Intel DMG | **Package built in CI with bundled self-test** | The old dylibbundler hang is fixed. Physical Gatekeeper/permission/capture testing remains. |
| Windows x86_64 installer | **Package built in CI** | GStreamer runtime is bundled. Physical SmartScreen/capture testing remains. |
| Android APK | **Preview only (blocked for casting)** | Persistent identity, fingerprint and pairing-token preview. No MediaProjection/WebRTC media engine. |
| iOS IPA/XCFramework | **Preview only (not implemented for casting)** | Shared identity/pairing core and a SwiftUI preview app. No media engine. |
| Browser receiver | **Not implemented** | Same-browser laboratory exists, but it is not the production authenticated receiver. |
| Real screen/mic capture | **Owner hardware required** | Backend selection exists; CI has no display/audio device. |
| Adaptive bitrate / auto-reconnect | **Not implemented** | Fixed bitrate; start a new session manually. |
| TLS-wrapped signaling | **Not implemented** | Signaling is authenticated but not TLS-wrapped. Media is DTLS-SRTP. |

**Bottom line:** Linux desktop casting is a functional beta. Linux/Nuxel package
builds and the macOS/Windows bundles are CI-qualified but need physical owner
testing. Android and iOS are previews only.

---

## 3. Test environment

Prepare:

- Two machines on the same LAN/Wi-Fi, or a routed private network/ZeroTier.
- Receiver IP address (IPv4 or IPv6) and port (default `47878`).
- Ability to copy the pairing token out-of-band (clipboard, QR, secure message).
- Optional: a second network path (Ethernet vs Wi-Fi) for the network matrix.
- Optional: a display, speakers/headphones, microphone and screen-capture
  permission for real capture tests.

Clean identity (only when you want a fresh pairing):

```sh
# Linux
mv ~/.ncast ~/.ncast.backup
# macOS
mv "$HOME/Library/Application Support/Ncast" "$HOME/Library/Application Support/Ncast.backup"
# Windows (PowerShell)
Move-Item "$env:APPDATA\Ncast" "$env:APPDATA\Ncast.backup"
```

Never paste pairing tokens, private keys or unredacted logs into public issues.

---

## 4. Automated gates (run first)

These do not need a second machine.

### T-A1 — Formatting, lint and unit tests

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

**Pass:** all commands exit 0 with no warnings/failures.

### T-A2 — Native media self-test

```sh
cargo build --release -p ncast-recv
./target/release/ncast-recv --selftest --codec vp8  --timeout 40
./target/release/ncast-recv --selftest --codec h264 --timeout 40
```

**Pass:** both print `selftest ok` with `video_buffers >= 100`, changing frames
and audio buffers. H.264 uses `openh264enc`, `x264enc` or `avenc_h264`.

### T-A3 — Independent-process authenticated interop

```sh
cargo build -p ncast-recv -p ncast-send
python3 tools/native_interop.py
```

**Pass:** all positive cases decode media; wrong pairing secret, untrusted
identity, wrong fingerprint and consent denial all exit non-zero.

### T-A4 — Conformance and browser lab

```sh
python -m unittest discover -s tests -v
node conformance/validate_js.mjs
cd reference/tcp-v0.1 && python -m unittest discover -s tests -v && cd ../..
python3 tools/tcp_smoke.py
python3 -m pip install -r requirements-browser.txt
python3 tools/browser_probe.py
```

**Pass:** the existing conformance/reference suite passes. The browser lab is
not the production receiver.

---

## 5. Package-specific tests

### T-P1 — Linux RPM (x86_64 or arm64)

Quickstart:

```sh
# Fedora/RHEL-family receiver and sender
sudo dnf install ./ncast-0.2.2-linux-rpm-x86_64.rpm   # or linux-rpm-arm64
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
rpm -qpl ./ncast-0.2.2-linux-rpm-x86_64.rpm
```

**Pass:** install succeeds, both self-tests pass, and the package contains
`ncast-app`, `ncastd`, `ncastctl`, `ncast-recv`, `ncast-send`.

### T-P2 — Linux DEB (amd64 or arm64)

Quickstart:

```sh
sudo apt install ./ncast-0.2.2-linux-deb-amd64.deb   # or linux-deb-arm64
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
dpkg-deb --contents ./ncast-0.2.2-linux-deb-amd64.deb
```

**Pass:** install pulls the runtime dependencies, both self-tests pass, and the
package contains the five binaries plus desktop/AppStream metadata.

### T-P3 — Nuxel arm64 RPM

Quickstart:

```sh
sudo rpm -Uvh ./ncast-0.2.2-nuxel-arm64.rpm
gst-inspect-1.0 webrtcbin
gst-inspect-1.0 vp8enc
gst-inspect-1.0 opusenc
ncast-recv --selftest --codec vp8 --timeout 40
ncast-app
```

**Pass:** package installs without Android userspace dependencies, GStreamer
plugins are present, self-test passes, GUI launches and fits the device screen.
Real S10+ screen/audio capture is still owner testing.

### T-P4 — macOS DMG (arm64 or Intel)

Quickstart:

```sh
# Mount the DMG, drag Ncast.app to /Applications, then:
APP="/Applications/Ncast.app/Contents/MacOS"
"$APP/ncast-recv" --selftest --codec vp8 --timeout 40
"$APP/ncast-recv" --selftest --codec h264 --timeout 40
open /Applications/Ncast.app
```

Grant Screen Recording and Microphone when prompted. **Pass:** the packaged
self-tests pass without Homebrew installed, the app launches, and no
`libgstaudio-1.0.0.dylib does not exist` prompt appears. The CI DMG build runs
the same self-tests before creating the DMG.

### T-P5 — Windows installer

Quickstart (PowerShell):

```powershell
# Run the installer, then:
& "$env:ProgramFiles\Ncast\ncast-recv.exe" --selftest --codec vp8 --timeout 40
& "$env:ProgramFiles\Ncast\ncast-recv.exe" --selftest --codec h264 --timeout 40
& "$env:ProgramFiles\Ncast\ncast-app.exe"
```

**Pass:** the installer completes, the app launches, the bundled GStreamer
runtime works without a separate install, and both self-tests pass. SmartScreen
may warn because the installer is unsigned.

### T-P6 — Android preview

```sh
adb install ncast-0.2.2-android.apk
adb shell am start -n org.ncast/.MainActivity
```

**Pass (preview only):** the app launches, shows a persistent fingerprint, and
creates/parses pairing tokens. **Casting is not implemented; do not record a
casting pass.**

### T-P7 — iOS preview

1. Sign `ncast-0.2.2-ios-arm64-unsigned.ipa` with your Apple Developer identity.
2. Install on a device running iOS 16+.
3. Launch **Ncast**.

**Pass (preview only):** the app shows a persistent fingerprint, creates a
pairing token from a host/port, and parses a pasted `ncast://pair?...` token.
**Casting is not implemented; do not record a casting pass.**

---

## 6. Two-machine casting tests

### T-C1 — GUI first cast (recommended smoke test)

**Receiver:**

1. Launch `ncast-app`.
2. Open **Receive**.
3. Leave port `47878` (or choose another free port).
4. Press **Start listening**.
5. Copy the displayed `ncast://pair?...` token.

**Sender:**

1. Launch `ncast-app`.
2. Open **Cast**.
3. Paste the token (the endpoint is filled from the token).
4. Source: **Test pattern (diagnostics)**.
5. Video codec: **VP8**.
6. Audio: **Test tone (diagnostics)**.
7. Press **Cast**.

**Receiver:**

8. The consent prompt shows the sender name, fingerprint and address.
9. Press **Accept**.
10. Confirm live moving video in the receiver window and audible test tone.

**Pass:** consent appears before media, the video moves, audio is audible, both
sides show a connected state, and **Stop** ends the session.

### T-C2 — CLI first cast

Receiver:

```sh
ncast-recv --listen 0.0.0.0:47878 --accept --json
# copy the TOKEN line
```

Sender on the other machine:

```sh
ncast-send --connect RECEIVER_IP:47878 \
  --token 'ncast://pair?...' \
  --codec vp8 --audio test --seconds 30 --json
```

**Pass:** receiver `RESULT` shows `"transcript_verified": true`,
`"video_buffers" >= 100`, `"changed_frames" >= 10`, and `"audio_buffers" > 0`;
sender exits 0.

### T-C3 — Interactive consent and denial

Receiver:

```sh
ncast-recv --listen 0.0.0.0:47878 --json
# when prompted, type: accept   (or deny)
```

Sender: same as T-C2.

**Pass (accept):** media flows after typing `accept`.
**Pass (deny):** sender exits non-zero and no media starts.

### T-C4 — Codec matrix

Repeat T-C1 or T-C2 with:

| Case | Sender options | Expected |
|---|---|---|
| VP8 + Opus | `--codec vp8 --audio test` | Video + audio |
| H.264 + Opus | `--codec h264 --audio test` | Video + audio (encoder fallback allowed) |
| VP8 video-only | `--codec vp8 --audio none --no-require-audio` (receiver) | Video, no audio |

**Pass:** all three decode video; audio is present only when requested.

### T-C5 — Real screen capture

Linux:

```sh
# Wayland/PipeWire
ncast-send --connect RECEIVER:47878 --token '...' \
  --source screen --audio test --codec vp8 --seconds 60
# If the portal does not select a node:
NCAST_PIPEWIRE_NODE=<node-id> ncast-send --connect RECEIVER:47878 --token '...' \
  --source screen --audio test --codec vp8 --seconds 60
```

Windows/macOS: choose **Screen capture** in the GUI and grant the OS permission
when prompted.

**Pass:** the receiver shows actual desktop motion, not the test pattern.
**Fail:** record the error; screen capture is a known owner-hardware gate.

### T-C6 — Real microphone audio

```sh
ncast-send --connect RECEIVER:47878 --token '...' \
  --source test --audio mic --codec vp8 --seconds 60
```

**Pass:** the receiver plays live microphone audio. On a receiver without an
audio device, use headless `--json` and verify `audio_buffers > 0` instead.

### T-C7 — GUI Stop and restart

1. Start a cast as in T-C1.
2. Press **Stop** on the sender; confirm the receiver stops.
3. Start a new session and repeat.
4. Press **Stop** on the receiver; confirm the sender stops.

**Pass:** no hung process, no stuck "Waiting" state, and a new session starts
without restarting the app.

---

## 7. Security negative tests

### T-S1 — Wrong pairing secret

Edit the `s=` component of the token to random characters, then send.

**Pass:** sender exits non-zero; receiver rejects. No media.

### T-S2 — Untrusted identity without a token

Receiver:

```sh
ncast-recv --listen 0.0.0.0:47878 --no-pairing --accept --json
```

Sender:

```sh
ncast-send --connect RECEIVER:47878 --expect RECEIVER_FINGERPRINT \
  --codec vp8 --audio test --seconds 10
```

**Pass:** rejected because no pairing window is open and the sender is not
trusted.

### T-S3 — Wrong receiver fingerprint

Use a valid token but override the expected fingerprint:

```sh
ncast-send --connect RECEIVER:47878 --token '...' --expect 0000000000000000000000000000000000000000000000000000000000000000
```

**Pass:** sender rejects before media.

### T-S4 — Consent denial

Receiver: `ncast-recv --listen 0.0.0.0:47878 --deny --json`.
Sender: normal token cast.

**Pass:** sender exits non-zero; no media.

### T-S5 — Revocation

1. Pair successfully.
2. Open **Devices**, revoke the peer.
3. Reconnect without a new token.

**Pass:** pairing is required again or the connection is rejected.

### T-S6 — Token reuse and expiry

1. Complete a pairing.
2. Reuse the same token.

**Pass:** the token is rejected (single-use). Wait more than five minutes and
try again; the pairing window is also closed.

---

## 8. Network matrix

Run T-C2 (or T-C1) for each row:

| Test | Quickstart | Pass criteria |
|---|---|---|
| IPv4 | `--connect 192.168.1.20:47878` | Handshake + media |
| IPv6 | `--connect '[fd00::20]:47878'` | Handshake + media |
| Hostname | `--connect receiver.local:47878` | DNS resolve + handshake + media |
| Ethernet ↔ Wi-Fi | One peer wired, one wireless, same LAN | Handshake + media |
| Routed private network | Two routed subnets with firewall allowance | Handshake + media |
| ZeroTier | Two authorized ZeroTier peers | Handshake + media (do not claim tested if unavailable) |

Firewall notes:

- TCP `47878` (or the chosen port) carries signaling.
- UDP is used for ICE/DTLS-SRTP on negotiated ports.
- mDNS is not required for manual IP/hostname connections.

**Pass:** both peers authenticate, consent works and media decodes.

---

## 9. Cross-platform tests

| Test | Setup | Pass criteria |
|---|---|---|
| Linux ↔ Linux | RPM/DEB receiver + sender | Video/audio, consent, Stop |
| Nuxel ↔ Linux | Nuxel receiver or sender ↔ Linux | Same |
| macOS ↔ Linux | DMG app/sender ↔ Linux receiver (and reverse) | Same |
| Windows ↔ Linux | Installer sender ↔ Linux receiver (and reverse) | Same |
| Android ↔ Linux | Not a casting pass | Preview only; record blocker |
| iOS ↔ Linux | Not a casting pass | Preview only; record blocker |
| Native → browser | Not implemented | Record blocker |

For macOS/Windows, use the GUI for the first cross-platform run. The packaged
CLI tools can be used on macOS (`/Applications/Ncast.app/Contents/MacOS/`) and
Windows (`%ProgramFiles%\Ncast\`).

---

## 10. Endurance, reconnect and resource use

### T-E1 — 30-minute endurance

Start a cast with changing content (test pattern or moving screen) for 30
minutes. Watch:

- receiver video for freezes/artifacts,
- audio for dropouts,
- CPU and memory on both sides,
- the reported `video_buffers`, `changed_frames` and `audio_buffers` keep
  increasing.

**Pass:** media remains usable for 30 minutes with no crash or unbounded memory
growth.

### T-E2 — Manual reconnect

1. Stop the session.
2. Start a new session without restarting either app.
3. Repeat twice.

**Pass:** every new session authenticates and decodes. Automatic reconnect is
not implemented; record whether the app requires a manual Stop/Start.

### T-E3 — Network interruption

1. Disconnect Wi-Fi/Ethernet briefly during a cast.
2. Restore the network.
3. Observe whether the session recovers or fails cleanly.

**Pass:** no hang; the error is visible. Automatic recovery is not claimed.

---

## 11. Release artifact verification

Download all assets from the GitHub prerelease, then:

```sh
sha256sum --strict -c SHA256SUMS
python3 - <<'PY'
import json
m = json.load(open('release-manifest.json'))
print(m['version'], len(m['artifacts']))
for a in m['artifacts']:
    print(a['name'], a['size'], a['sha256'][:16])
PY
```

Expected artifacts for v0.2.2:

```
ncast-0.2.2-linux-rpm-x86_64.rpm
ncast-0.2.2-linux-rpm-arm64.rpm
ncast-0.2.2-linux-deb-amd64.deb
ncast-0.2.2-linux-deb-arm64.deb
ncast-0.2.2-nuxel-arm64.rpm
ncast-0.2.2-windows-x86_64-setup.exe
ncast-0.2.2-macos-arm64.dmg
ncast-0.2.2-macos-x86_64.dmg
ncast-0.2.2-android.apk
ncast-0.2.2-ios-arm64-unsigned.ipa
ncast-0.2.2-ios-xcframework.zip
SHA256SUMS
release-manifest.json
sbom.json
```

**Pass:** all files download, `SHA256SUMS` verifies, and the manifest version is
`0.2.2`.

---

## 12. Uninstall and rollback

```sh
sudo dnf remove ncast        # RPM
sudo apt remove ncast        # DEB
```

Windows: Settings → Apps → Ncast → Uninstall.
macOS: move `Ncast.app` to Trash.
Android/iOS: uninstall the app.

To reset identity and trust, remove `~/.ncast`,
`~/Library/Application Support/Ncast`, `%APPDATA%\Ncast`, or the app-private
storage on Android/iOS. Pairing must be repeated after an identity reset.

---

## 13. Diagnostics and logs

```sh
GST_DEBUG=3 ncast-recv --listen 0.0.0.0:47878 --json
GST_DEBUG=3 ncast-send --connect HOST:47878 --token '...' --seconds 60 --json
```

Media self-test with debug:

```sh
NCAST_MEDIA_DEBUG=1 ncast-recv --selftest --codec vp8 --timeout 40
```

Record for each test:

- platform and OS version,
- CPU/GPU,
- source (test/screen) and audio source,
- codec, resolution and FPS,
- receiver decoded buffer counts and `changed_frames`,
- visible motion/audio quality,
- consent prompt behavior,
- Stop behavior,
- errors/logs (redacted).

---

## 14. Verdict vocabulary

- `COMPILED` — code builds.
- `PACKAGE_BUILT` — package artifact produced.
- `INSTALL_TESTED` — package installed/extracted and run.
- `RUNTIME_PASS` — real media decoded in automation.
- `INTEROP_PASS` — two independent processes/devices authenticated and decoded.
- `PHYSICAL_PASS` — observed on real hardware with real capture.
- `NEEDS_OWNER_TEST` — requires hardware/display/audio/second machine.
- `BLOCKED` — a software dependency prevents the test.
