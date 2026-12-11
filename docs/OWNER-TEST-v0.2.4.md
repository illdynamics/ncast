# Owner Test Guide — Ncast v0.2.4

This is the physical acceptance guide. Only tests you can actually observe should
be marked `PHYSICAL_PASS`. Automated media/decode evidence already exists for
Linux (see `docs/STATUS.md`).

## 0. Prepare

On every machine, remove or back up any old `~/.ncast` identity if you want a
clean pairing. Keep pairing tokens off screenshots and public logs.

Have two machines on the same LAN/Wi-Fi (or a routed private network) and know
the receiver's IPv4/IPv6/hostname and port (default `47878`).

## 1. Install

### Linux RPM x86_64

```sh
sudo dnf install ./ncast-0.2.4-linux-rpm-x86_64.rpm
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

Expected: two `selftest ok` lines with `video_buffers=100`, changing frames and
audio buffers.

### Linux RPM arm64

```sh
sudo dnf install ./ncast-0.2.4-linux-rpm-arm64.rpm
ncast-recv --selftest --codec vp8 --timeout 40
```

### Linux DEB amd64

```sh
sudo apt install ./ncast-0.2.4-linux-deb-amd64.deb
ncast-recv --selftest --codec vp8 --timeout 40
ncast-recv --selftest --codec h264 --timeout 40
```

### Linux DEB arm64

```sh
sudo apt install ./ncast-0.2.4-linux-deb-arm64.deb
ncast-recv --selftest --codec vp8 --timeout 40
```

### Nuxel RPM arm64

```sh
sudo rpm -Uvh ./ncast-0.2.4-nuxel-arm64.rpm
ncast-recv --selftest --codec vp8 --timeout 40
```

If the Nuxel image lacks a GStreamer package, install the matching runtime
packages or record a blocker.

### Windows x86_64

Run `ncast-0.2.4-windows-x86_64-setup.exe`, launch Ncast, and confirm the app
starts. The installer bundles GStreamer.

### macOS

Open the matching DMG, drag Ncast to Applications, launch it, and grant Screen
Recording and Microphone permissions when prompted.

### Android

The current APK is identity/pairing preview only. Android casting is `BLOCKED`;
do not record a physical pass.

### iOS

Install the unsigned `ncast-0.2.4-ios-arm64-unsigned.ipa` only after signing it
with your own Apple Developer identity and provisioning profile. The preview
exposes the shared identity and pairing UI; iOS media capture/WebRTC is
`BLOCKED` and must not be recorded as a physical casting pass. The reusable
`ncast-0.2.4-ios-xcframework.zip` is available for Swift integrations that only
need the identity/pairing FFI.

## 2. Pair and cast (two Fedora machines or Fedora → other native peer)

Receiver:

1. `ncast-app` → **Receive** → set port → **Start listening**.
2. Copy the `ncast://pair?...` token.

Sender:

1. `ncast-app` → **Cast**.
2. Paste the token.
3. Choose **Test pattern** first, codec **VP8**, audio **Test tone**.
4. Press **Cast**.
5. On the receiver, verify the consent prompt shows the sender name/fingerprint
   and press **Accept**.
6. Confirm live moving video and audible test audio in the receiver window.
7. Press **Stop** on both sides.

CLI equivalent:

```sh
# receiver
ncast-recv --listen 0.0.0.0:47878 --accept --json
# sender (separate machine/process)
ncast-send --connect RECEIVER:47878 --token 'ncast://pair?...' \
  --codec vp8 --audio test --seconds 30 --json
```

Required observation: the receiver's RESULT reports `"transcript_verified":
true`, `video_buffers >= 100`, `changed_frames >= 10`, `audio_buffers > 0`.

## 3. Real screen and audio (Fedora)

```sh
ncast-send --connect RECEIVER:47878 --token '...' \
  --source screen --audio mic --codec h264 --seconds 60
```

Verify actual desktop motion and microphone audio. On Wayland set
`NCAST_PIPEWIRE_NODE` if the portal does not select a node. On X11 ensure
`DISPLAY` is set. Grant screen/microphone permission when prompted.

## 4. Codec matrix

Repeat the cast with:

- VP8 + Opus
- H.264 + Opus
- VP8 video-only (`--audio none`)

All three must decode at the receiver. H.264 requires the OpenH264 plugin.

## 5. Cross-platform scenarios

| Scenario | Steps | Pass criteria |
|---|---|---|
| Mac ↔ Fedora | Fedora receiver → macOS sender (and reverse) | Video/audio, consent, Stop |
| Nuxel ↔ Mac | Nuxel receiver/peer ↔ macOS sender | Same |
| Android ↔ Fedora | Blocked until Android media exists | Do not test as a pass |
| Native → browser | Not implemented | Record blocker |
| Ethernet ↔ Wi-Fi | One peer on Ethernet, one on Wi-Fi | Same LAN routing, media |
| IPv6 | `--connect '[fd00::20]:47878'` | Handshake + media |
| Hostname | `--connect receiver.local:47878` | Handshake + media |
| Routed namespace | Two network namespaces with routing | Handshake + media |
| ZeroTier | Two authorized peers | Handshake + media (do not claim tested if unavailable) |

## 6. Security negative tests

1. Wrong pairing secret: edit the `s=` component → sender must fail; receiver
   must reject.
2. Untrusted identity without a token: receiver started with `--no-pairing`;
   sender with `--expect <receiver-fp>` → reject.
3. Wrong receiver fingerprint: valid token + `--expect 00..00` → reject.
4. Consent denial: receiver `--deny` → sender rejects.
5. Revocation: revoke the peer in **Devices**, reconnect without a new token →
   pairing required/rejected.

## 7. Endurance and reconnect

Run a 30-minute session with changing content. Watch CPU, memory, video freezes
and audio dropouts. Stop, start a new session, and repeat twice. Automatic
reconnect is not implemented; record manual reconnect behavior.

## 8. Logs and rollback

```sh
GST_DEBUG=3 ncast-recv --listen 0.0.0.0:47878 --json
GST_DEBUG=3 ncast-send --connect HOST:47878 --token '...' --seconds 60 --json
```

Rollback:

```sh
sudo dnf remove ncast          # Fedora
sudo apt remove ncast          # Debian/Ubuntu
# Windows: Apps → Ncast → Uninstall
# macOS: move Ncast.app to Trash
```

Reset identity/trust by removing `~/.ncast`, `%APPDATA%\Ncast` or
`~/Library/Application Support/Ncast`. Re-pair afterwards.

## 9. Record results

For each test record: platform, OS version, CPU/GPU, source (test/screen),
codec, audio source, resolution/FPS, receiver decoded buffer counts, audio
buffers, visible motion/audio, consent prompt, stop behavior, errors and logs
(redacted).
