# Ncast Cross-Platform Architecture

## Goals

- One interoperable `ncast.control.v1` protocol across every platform.
- Reuse the shared Rust core wherever possible; never fork the protocol.
- Keep capture, permission, media, lifecycle and packaging behind explicit platform interfaces.
- Advertise only capabilities that actually exist on a platform.

## Shared core

| Crate | Responsibility | Portable |
|---|---|---|
| `ncast-core` | Wire codec, deterministic CBOR, message registry, session state | Yes (dependency-free) |
| `ncast-security` | Ed25519 identity, pairing, trust store, transcript | Yes (`cfg(unix)` filesystem modes) |
| `ncast-transport` | Bounded control channel, message-ID/replay guard | Yes |
| `ncast-discovery` | Interface enumeration, DNS-SD advertisement | Unix today; Windows/macOS backends planned |

## Applications

- `ncast-app` — shared `eframe`/`egui` desktop GUI for Linux, Windows and macOS. It consumes the shared core and exposes cast/receive configuration, identity, first-use pairing, trusted-device management and status.
- `ncast-android` — JNI `cdylib` exposing the same identity/pairing primitives to the Kotlin Android activity.
- `ncast-daemon`/`ncast-cli` — Unix-socket local authority (Linux/Nuxel).
- `ncast-recv`/`ncast-media` — GStreamer WebRTC sender/receiver (native Linux).

## Platform backends

Each platform supplies backends that the shared core never assumes:

| Concern | Linux/Fedora | Nuxel | Windows | macOS | Android |
|---|---|---|---|---|---|
| Identity | `ncast-security` | same | same | same | same |
| Discovery | `getifaddrs` + `mdns-sd` | same | Windows net APIs (planned) | `getifaddrs`+Bonjour (planned) | Android NSD (planned) |
| Screen capture | XDG Desktop Portal + PipeWire | PipeWire/Wayland portal or scoped backend | Windows Graphics Capture | ScreenCaptureKit | MediaProjection |
| Audio capture | PipeWire | PipeWire | WASAPI loopback | Core Audio | AudioRecord |
| Encoding | GStreamer (V4L2/hw where verified) | GStreamer/MFC | Media Foundation/D3D | VideoToolbox | MediaCodec |
| App lifecycle | desktop | Phoc/wlroots + Nuxel launcher | Windows | NSApplication | Activity/ForegroundService |
| Packaging | RPM | RPM (Nuxel conventions) | NSIS | .app + DMG | APK |

None of these backends are silently enabled. Capture always goes through an explicit OS consent flow, and capabilities are only advertised when the corresponding backend is actually present.

## Capability negotiation

The protocol already carries a `HELLO` with `version_major/version_minor`, role and identity, and a `SESSION_REQUEST` with a profile, codecs and video dimensions. The GUI and platform layers must populate these from the real backend capability set. This release does not yet advertise screen capture because no capture backend is wired.
