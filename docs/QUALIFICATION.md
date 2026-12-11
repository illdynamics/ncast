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

`packaging/macos/build-dmg.sh arm64` runs the bundled `ncast-recv --selftest`
for VP8 and H.264 before creating the DMG. It also fails if any Homebrew path
survives in `otool -L`, or if `dylibbundler` cannot resolve a dependency. This is
the regression guard for the old `libgstaudio-1.0.0.dylib` prompt loop.

## 7. Physical / platform gates (owner)

Record `PHYSICAL_PASS` only after observing real media on real hardware:

- Fedora laptop screen + microphone → Fedora receiver.
- Debian/Ubuntu sender or receiver using the `.deb` package.
- Windows sender → Fedora receiver (and reverse).
- macOS ARM64 and Intel sender → Fedora receiver.
- Nuxel S10+ receive/cast with the Nuxel RPM.
- Android casting (blocked until implemented).
- iOS casting (not implemented; preview only).
- Ethernet/Wi-Fi, IPv4/IPv6/hostname, routed namespace and ZeroTier.
- 30-minute endurance and manual reconnect.

## Verdict vocabulary

`COMPILED`, `PACKAGE_BUILT`, `INSTALL_TESTED`, `RUNTIME_PASS`, `INTEROP_PASS`,
`PHYSICAL_PASS`, `NEEDS_OWNER_TEST`, `BLOCKED`.
