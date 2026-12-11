# Troubleshooting — v0.2.4

## `selftest failed: timed out waiting for media`

Check that GStreamer and the required plugins are installed:

```sh
gst-inspect-1.0 webrtcbin
gst-inspect-1.0 vp8enc
gst-inspect-1.0 vp8dec
gst-inspect-1.0 opusenc
gst-inspect-1.0 opusdec
gst-inspect-1.0 nicesrc
```

On Debian/Ubuntu install `gstreamer1.0-plugins-good`,
`gstreamer1.0-plugins-bad`, `gstreamer1.0-libav` and `gstreamer1.0-nice`.

On Fedora install `gstreamer1-plugins-good`, `gstreamer1-plugins-bad-free`,
`gstreamer1-plugin-openh264` and `libnice-gstreamer1`. On Debian/Ubuntu install
`gstreamer1.0-plugins-good`, `gstreamer1.0-plugins-bad`, `gstreamer1.0-libav`
and `gstreamer1.0-nice`.

If `nicesrc` is missing, ICE cannot connect. If `vp8dec` or `opusdec` is
missing, the receiver cannot decode.

## H.264 fails but VP8 works

Ncast tries `openh264enc`, then `x264enc`, then `avenc_h264`. Install at least
one of the OpenH264 plugin, `gst-plugins-good` (x264) or `gst-libav`. The H.264
decoder is also distributed separately from some base GStreamer packages.

## Audio is missing

- Confirm the sender used `--audio test` or `--audio mic` (not `--audio none`).
- Confirm `opusenc`/`opusdec` are installed.
- The sender waits briefly before creating its offer so Opus caps are ready; if
  audio still fails, run with `RUST_LOG`/GStreamer debug and report the SDP.
- On a receiver with no audio device, `autoaudiosink` may fail; use headless
  `--json` qualification to test decode independently of playback.

## Screen capture fails

- Linux: install PipeWire GStreamer plugins and set `NCAST_PIPEWIRE_NODE` if
  the portal does not auto-select a node. X11 fallback requires `DISPLAY` and
  `ximagesrc`.
- Windows: install the GStreamer runtime containing
  `d3d11screencapturesrc`.
- macOS: grant Screen Recording permission in System Settings → Privacy &
  Security.
- In CI/headless mode use `--source test` / `NCAST_CAPTURE=test`.

## `libgstaudio-1.0.0.dylib does not exist. Try again` (macOS)

This was the old dylibbundler prompt loop. Current builds add every Homebrew
`lib/` and `lib/gstreamer-1.0/` directory as a bundler search path, bundle the
plugin scanner and fail fast on a genuinely missing dependency. Rebuild with
`packaging/macos/build-dmg.sh`; the DMG step also runs the packaged self-test.

## Cast icon in a video player does nothing

That icon is Chromecast/AirPlay/Miracast, not Ncast. Start the Ncast receiver and
press **Cast** in Ncast (or run `ncast-send`). One device sends; the other
receives. You do not press both Send and Receive on the same machine.

## Pairing token rejected

- Tokens are single-use and expire after five minutes.
- The token must be used by the same receiver process that generated it.
- A changed receiver identity invalidates old tokens.
- `wrong receiver fingerprint` means the token's fingerprint does not match the
  server; verify you connected to the intended machine.

## Consent never appears

The GUI requires the peer to reach the authenticated handshake. Check the
receiver's status line for authentication errors. In CLI mode, run with
`--accept` only for automation; otherwise type `accept` when prompted.

## Firewall / routed network

- The receiver listens on TCP (default 47878) for signaling.
- WebRTC uses UDP for ICE/DTLS-SRTP. Allow UDP on the negotiated port range.
- mDNS is not required for manual IP/hostname connections.
- ZeroTier and routed private networks work as ordinary IP; no overlay ID is
  hardcoded.

## Voice/video is choppy

The current beta uses a fixed bitrate. Reduce `--width`, `--height`, `--fps` or
`--bitrate` on the sender. Adaptive bitrate is not implemented yet.

## Logs

Run the CLI directly to see errors. GStreamer diagnostics:

```sh
GST_DEBUG=3 ncast-recv --selftest --codec vp8 --timeout 40
GST_DEBUG=3 ncast-send --connect HOST:PORT --token '...' --seconds 10
```

Do not paste pairing tokens or private keys into public issue reports.
