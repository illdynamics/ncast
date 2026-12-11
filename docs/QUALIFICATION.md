# Qualification Guide — v0.2.4

This guide lists every gate and how to reproduce it. A gate passes only when the
command succeeds and the stated media evidence is present. The complete owner
test matrix is [../testing.md](../testing.md).

## 1. Static and unit gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

Required: no warnings, no failures. `ncast-session` tests include real media
decode through GStreamer and negative authentication cases.

## 2. Native codec self-tests

```sh
cargo build -p ncast-recv
./target/debug/ncast-recv --selftest --codec vp8  --timeout 40
./target/debug/ncast-recv --selftest --codec h264 --timeout 40
```

Required: `selftest ok` with `video_buffers >= 100`, genuinely changing frames
and decoded audio buffers. The changed-frame hash ignores PTS, so a static source
cannot pass the motion gate.

## 3. Independent-process authenticated interop

```sh
cargo build -p ncast-recv -p ncast-send
python3 tools/native_interop.py
```

Required: all positive cases decode media and all negative cases exit non-zero.
The harness uses real TCP sockets, the real pairing token, the real Ed25519
transcript and real DTLS-SRTP.

## 4. GUI media path

`cargo test -p ncast-session app_sink_delivers_decoded_rgba_frames` proves that
decoded RGBA frames reach the GUI frame slot. The GUI uses the same
`ncast-session` API for Cast/Receive/Stop and consent.

Manual GUI check (owner):

1. Start the receiver, copy the token.
2. On another process/machine, start `ncast-send` with the token and
   `--source screen --audio mic`.
3. Accept on the receiver.
4. Verify live changing video in the window and audible audio.
5. Press Stop on both sides and confirm the session state returns to stopped.

## 5. Linux package gates

```sh
packaging/fedora/build-rpm.sh x86_64
rpm -qpl dist/ncast-0.2.4-linux-rpm-x86_64.rpm
rpm -qpR dist/ncast-0.2.4-linux-rpm-x86_64.rpm

packaging/debian/build-deb.sh amd64
dpkg-deb -I dist/ncast-0.2.4-linux-deb-amd64.deb
dpkg-deb -c dist/ncast-0.2.4-linux-deb-amd64.deb
```

Extract and run the packaged engine:

```sh
TMP=$(mktemp -d)
(cd "$TMP" && rpm2cpio /path/to/ncast-0.2.4-linux-rpm-x86_64.rpm | cpio -idm)
"$TMP/usr/bin/ncast-recv" --selftest --codec vp8
```

Extract and run the Debian package:

```sh
TMP=$(mktemp -d)
dpkg-deb -x dist/ncast-0.2.4-linux-deb-amd64.deb "$TMP"
"$TMP/usr/bin/ncast-recv" --selftest --codec vp8
```

## 6. macOS package gate

`packaging/macos/build-dmg.sh arm64` uses Homebrew GStreamer. The x86_64 CI
build uses the SHA256-verified official universal GStreamer 1.26.11 packages
via `NCAST_MACOS_GSTREAMER_ROOT`. Both run the bundled `ncast-recv --selftest`
for VP8 and H.264 before creating the DMG. They fail if any Homebrew or
`GStreamer.framework` path survives in `otool -L`, if `dylibbundler` cannot
resolve a dependency, or if the required `libgstnice` / WebRTC / VP8 / Opus /
H.264 plugins are missing. This is the regression guard for the old
`libgstaudio-1.0.0.dylib` prompt loop and the GStreamer 1.28
`libnice-gstreamer` split.

## 7. iOS package gate

`packaging/ios/build-ios.sh` builds the Rust XCFramework for device and
simulator, generates the XcodeGen project, and produces:

- `dist/ncast-0.2.4-ios-arm64-unsigned.ipa`
- `dist/ncast-0.2.4-ios-xcframework.zip`

The IPA is intentionally unsigned; CI verifies the `.app` binary is arm64 and
that the IPA/XCFramework zip are non-empty. Physical installation requires the
owner to sign the IPA with an Apple Developer identity.

## 8. Physical / platform gates (owner)

Record `PHYSICAL_PASS` only after observing real media on real hardware:

- Linux RPM laptop screen + microphone → Linux RPM receiver.
- Linux DEB sender or receiver using the `.deb` package.
- Windows sender → Linux RPM receiver (and reverse).
- macOS arm64 / x86_64 sender → Linux RPM receiver.
- Nuxel S10+ receive/cast with the Nuxel RPM.
- Android casting (blocked until implemented).
- iOS casting (not implemented; preview IPA/XCFramework only).
- Ethernet/Wi-Fi, IPv4/IPv6/hostname, routed namespace and ZeroTier.
- 30-minute endurance and manual reconnect.

## Verdict vocabulary

`COMPILED`, `PACKAGE_BUILT`, `INSTALL_TESTED`, `RUNTIME_PASS`, `INTEROP_PASS`,
`PHYSICAL_PASS`, `NEEDS_OWNER_TEST`, `BLOCKED`.
