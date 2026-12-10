# Ncast Architecture

This document describes the v0.2.1 candidate architecture with GitHub-renderable Mermaid diagrams. The integrated network session engine, native receive decode, real capture, and production browser receiver remain planned or unqualified; diagrams showing them describe the target, not completed functionality.

## A. High-level system architecture

```mermaid
flowchart LR
  subgraph Senders[Send devices]
    FA[Ncast.app Fedora]
    WA[Ncast.app Windows]
    MA[Ncast.app macOS]
    AN[Android app]
  end
  subgraph Receivers[Receive devices]
    FR[Ncast Fedora/Nuxel]
    WR[Ncast Windows]
    MR[Ncast macOS]
    AR[Android]
    BR[Browser receiver]
  end
  subgraph Core[Shared Ncast core]
    P[ncast.control.v1 protocol]
    ID[Device identity]
    PA[Pairing & auth]
    SM[Session management]
    MT[Media transport WebRTC]
  end
  subgraph Platform[Platform backends]
    DISC[Discovery]
    CAP[Capture]
    ENC[Encode/decode]
    NET[Network interfaces]
  end

  Senders --> P
  Receivers --> P
  P --> ID
  P --> PA
  P --> SM
  MT --> P
  DISC --> Platform
  CAP --> Platform
  ENC --> Platform
  NET --> Platform
  Senders -.-> Platform
  Receivers -.-> Platform
```

The shared Rust core (`ncast-core`, `ncast-security`, `ncast-transport`, `ncast-discovery`) is used by every application. Platform-specific capture, media and permission backends are separate.

## B. Protocol layer architecture

```mermaid
flowchart TB
  A[Application layer]
  C[ncast.control.v1]
  S[Session & security layer]
  T[Transport abstraction]
  W[WebRTC data/media]
  TCP[Experimental TLS/TCP reference]
  Q[Future QUIC transport]
  IP[Underlying IP networking]

  A --> C
  C --> S
  S --> T
  T --> W
  T --> TCP
  T --> Q
  W --> IP
  TCP --> IP
  Q --> IP
```

`TCP` and `QUIC` are experimental/future and are not wire-compatible with the WebRTC profile. The WebRTC transport is the production profile.

## C. End-to-end media pipeline

```mermaid
flowchart LR
  SRC[Screen or media source]
  CAP[Platform capture backend]
  BUF[SHM or DMA-BUF buffers]
  CONV[Colour conversion]
  ENC[Hardware or software encoder]
  ENCRYPT[Encrypted transport DTLS-SRTP]
  DEC[Receiver decoder]
  RENDER[Rendering & audio playback]

  SRC --> CAP --> BUF --> CONV --> ENC --> ENCRYPT --> DEC --> RENDER
```

Zero-copy (DMA-BUF) paths are only claimed when the complete pipeline is verified. The default documented path is a conventional memory-copy path with a software encoder fallback.

## D. Discovery, pairing and casting sequence

```mermaid
sequenceDiagram
  participant S as Sender
  participant R as Receiver
  participant D as Discovery
  S->>D: browse/announce (untrusted)
  R->>D: advertise (untrusted)
  S->>R: manual or discovered address
  S->>R: pairing token (out-of-band)
  R->>R: verify single-use token & identity
  R->>S: trust established
  S->>R: HELLO (identity, role, version)
  R->>S: authenticate & capability negotiation
  R->>R: explicit receiver consent
  S->>R: transport establishment (WebRTC)
  S->>R: encrypted media streaming
  S->>R: session termination
```

Discovery is never trusted as authentication. Pairing binds the receiver identity through an out-of-band token before any media.

## E. Session state machine

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Pairing: pairing token
  Pairing --> Trusted: verify proof
  Pairing --> Idle: reject/timeout
  Trusted --> Negotiating: HELLO/session request
  Negotiating --> Streaming: consent + transport ready
  Negotiating --> Idle: reject/busy
  Streaming --> Paused: privacy pause
  Paused --> Streaming: resume
  Streaming --> Reconnecting: network loss
  Reconnecting --> Streaming: fresh consent + resume
  Reconnecting --> Idle: failure/timeout
  Streaming --> Idle: stop
  Paused --> Idle: stop
```

## F. Cross-platform architecture

```mermaid
flowchart TB
  CORE[Shared Ncast protocol core]
  F[Fedora app + RPM]
  N[Nuxel app + RPM]
  W[Windows app + NSIS]
  M[macOS app + DMG]
  A[Android app + APK]

  F --> CORE
  N --> CORE
  W --> CORE
  M --> CORE
  A --> CORE
  F -.-> FW[Wayland/XDG portal/PipeWire]
  N -.-> NW[Phoc/wlroots/PipeWire]
  W -.-> WW[Windows Graphics Capture/WASAPI]
  M -.-> MW[ScreenCaptureKit/Core Audio]
  A -.-> AW[MediaProjection/MediaCodec]
```

## G. Network architecture

```mermaid
flowchart LR
  L[Local Ethernet casting]
  WL[Wi-Fi casting]
  R[Routed private-network casting]
  Z[ZeroTier connectivity]
  NR[Native receivers]
  BR[Browser receivers]
  HDMI[Optional HDMI receiver devices]

  L --> NR
  WL --> NR
  R --> NR
  Z --> NR
  L --> BR
  WL --> BR
  R --> BR
  Z --> BR
  L -.-> HDMI
```

No mandatory central cloud service is required for any of these paths.

## H. CI/CD and release architecture

```mermaid
flowchart LR
  FB[Feature branch] --> PR[Pull request]
  PR --> CI[CI qualification]
  CI --> MAIN[Main branch]
  MAIN --> TAG[Version tag v0.2.1]
  TAG --> FEDX[Fedora x86_64 RPM]
  TAG --> FEDA[Fedora aarch64 RPM]
  TAG --> NUX[Nuxel aarch64 RPM]
  TAG --> WIN[Windows x86_64 EXE]
  TAG --> MACA[macOS arm64 DMG]
  TAG --> MACX[macOS x86_64 DMG]
  TAG --> AND[Android APK]
  FEDX --> VER[Artifact verification]
  FEDA --> VER
  NUX --> VER
  WIN --> VER
  MACA --> VER
  MACX --> VER
  AND --> VER
  VER --> REL[GitHub Release]
```

All seven mandatory package targets are produced in parallel and must pass before the release is published.
