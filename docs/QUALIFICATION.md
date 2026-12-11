# Qualification Guide — v0.2.3

This guide lists every gate and how to reproduce it. A gate passes only when the
command succeeds and the stated media evidence is present.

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

Required: `selftest ok` with `video_buffers >= 100`, changing frames and decoded
audio buffers.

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

## 5. Package gates

```sh
packaging/fedora/build-rpm.sh x86_64
rpm -qpl dist/ncast-0.2.3-fedora-x86_64.rpm
rpm -qpR dist/ncast-0.2.3-fedora-x86_64.rpm

packaging/debian/build-deb.sh amd64
dpkg-deb -I dist/ncast-0.2.3-debian-amd64.deb
dpkg-deb -c dist/ncast-0.2.3-debian-amd64.deb
```

Extract and run the packaged engine:

```sh
TMP=$(mktemp -d)
(cd "$TMP" && rpm2cpio /path/to/ncast-0.2.3-fedora-x86_64.rpm | cpio -idm)
"$TMP/usr/bin/ncast-recv" --selftest --codec vp8
```

Extract and run the Debian package:

```sh
TMP=$(mktemp -d)
dpkg-deb -x dist/ncast-0.2.3-debian-amd64.deb "$TMP"
"$TMP/usr/bin/ncast-recv" --selftest --codec vp8
```

## 6. Physical / platform gates (owner)

Record `PHYSICAL_PASS` only after observing real media on real hardware:

- Fedora laptop screen + microphone → Fedora receiver.
- Debian/Ubuntu sender or receiver using the `.deb` package.
- Windows sender → Fedora receiver (and reverse).
- macOS ARM64 and Intel sender → Fedora receiver.
- Nuxel S10+ receive/cast with the Nuxel RPM.
- Android casting (blocked until implemented).
- Ethernet/Wi-Fi, IPv4/IPv6/hostname, routed namespace and ZeroTier.
- 30-minute endurance and manual reconnect.

## Verdict vocabulary

`COMPILED`, `PACKAGE_BUILT`, `INSTALL_TESTED`, `RUNTIME_PASS`, `INTEROP_PASS`,
`PHYSICAL_PASS`, `NEEDS_OWNER_TEST`, `BLOCKED`.
