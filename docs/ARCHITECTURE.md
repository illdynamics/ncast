# Ncast Architecture

This document describes the **implemented v0.2.2 architecture**. Diagrams show
the real sender/receiver and authenticated session paths. Android media and the
production browser receiver are called out as gaps, not as completed flows.

## A. System components

```mermaid
flowchart LR
  subgraph Apps[Applications]
    GUI[ncast-app GUI]
    SEND[ncast-send CLI]
    RECV[ncast-recv CLI]
    ADB[ncast-android JNI]
  end

  subgraph Session[ncast-session]
    HS[Mutual Ed25519 handshake]
    PP[Pairing proof + consent]
    TR[SDP/DTLS transcript binding]
    ORCH[Session threads and lifecycle]
  end

  subgraph Media[ncast-media]
    ENC[Send pipeline VP8/H264 + Opus]
    DEC[Receive pipeline decode + render]
    CAP[Test / screen / audio sources]
  end

  subgraph Security[ncast-security]
    ID[Ed25519 identity]
    TS[Atomic trust store]
    PT[Single-use pairing token]
  end

  subgraph Foundation[Shared foundation]
    CORE[ncast.control.v1 envelope/CBOR]
    DISC[Discovery and endpoints]
    TRAN[ncast-transport bounded queue]
  end

  GUI --> ORCH
  SEND --> ORCH
  RECV --> ORCH
  ORCH --> HS
  ORCH --> PP
  ORCH --> TR
  ORCH --> ENC
  ORCH --> DEC
  ENC --> CAP
  HS --> ID
  PP --> PT
  HS --> TS
  DISC --> GUI
  DISC --> SEND
  CORE --> Session
  TRAN --> Session
  ADB --> ID
  ADB --> PT
```

## B. Authenticated session handshake

```mermaid
sequenceDiagram
  participant S as Sender (ncast-send / GUI)
  participant R as Receiver (ncast-recv / GUI)
  S->>R: ClientHello(identity, nonce_c, profile, capability)
  R->>R: Validate key, check trust store
  R->>S: ServerHello(identity, nonce_s, session_id, trusted?, pairing_required?)
  S->>S: Check receiver fingerprint (token/--expect)
  opt First use
    S->>R: PairProof(HMAC-SHA256(secret, nonce_s, both identities))
    R->>R: Verify single-use secret; consume on success
  end
  S->>R: ClientAuth(Ed25519 transcript, sender role)
  R->>R: Verify signature and pairing proof
  R->>R: Ask local user for consent
  R->>S: ServerAuth(Ed25519 transcript, receiver role) + Accept
  S->>R: Offer(SDP)
  R->>S: Answer(SDP)
  S->>R: ICE candidates
  R->>S: ICE candidates
  S->>R: Bind(signature over offer+answer+DTLS fingerprints)
  R->>S: Bind(signature over offer+answer+DTLS fingerprints)
  S->>R: DTLS-SRTP VP8/H264 + Opus
  Note over S,R: Media is declared ready only after Bind verifies
```

Any mismatched identity, fingerprint, pairing proof, signature or prior consent
denial terminates the session before SDP negotiation.

## C. Media pipeline

```mermaid
flowchart TB
  subgraph Sender
    VS[videotestsrc or screen source]
    AS[audiotestsrc or microphone]
    VC[videoconvert / videoscale]
    VENC[vp8enc or openh264enc + h264parse]
    VPAY[rtpvp8pay / rtph264pay]
    AENC[opusenc]
    APAY[rtpopuspay]
    WB1[webrtcbin]
    VS --> VC --> VENC --> VPAY --> WB1
    AS --> AENC --> APAY --> WB1
  end

  subgraph Receiver
    WB2[webrtcbin src pads]
    DB[decodebin]
    VDEC[videoconvert]
    ADEC[audioconvert / audioresample]
    VOUT[autovideosink / AppSink RGBA / fakesink]
    AOUT[autoaudiosink / fakesink]
    WB2 --> DB
    DB -->|video/x-raw| VDEC --> VOUT
    DB -->|audio/x-raw| ADEC --> AOUT
  end

  WB1 ==>|DTLS-SRTP| WB2
```

The receiver links `webrtcbin` pads to `decodebin` synchronously in the
pad-added callback. Deferring this link through the GLib main context caused the
original first-buffer `not-linked` failure.

## D. Session lifecycle

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Listening: receiver starts listener
  Idle --> Connecting: sender connects
  Listening --> Authenticating: peer arrives
  Connecting --> Authenticating: TCP connected
  Authenticating --> Rejected: bad token/signature/identity
  Authenticating --> ConsentPending: receiver consent required
  ConsentPending --> Rejected: user denies
  ConsentPending --> Negotiating: user accepts
  Authenticating --> Negotiating: auto-accept/test mode
  Negotiating --> Binding: offer/answer/ICE complete
  Binding --> MediaActive: both transcript bindings verified
  MediaActive --> Stopped: Stop / peer stop / error
  Rejected --> [*]
  Stopped --> [*]
```

## E. Deployment topology

```mermaid
flowchart LR
  subgraph Home[Ordinary IP network]
    F[Linux RPM/DEB x86_64/arm64]
    N[Nuxel ARM64]
    W[Windows x86_64]
    M[macOS arm64/x86_64]
    A[Android arm64]
  end
  Z[ZeroTier or routed private network]
  F <-->|TCP signaling + DTLS-SRTP| W
  F <-->|TCP signaling + DTLS-SRTP| M
  N <-->|TCP signaling + DTLS-SRTP| M
  A <-.->|not implemented| F
  F <-->|plain IP routing| Z
```

## F. Trust model

```mermaid
flowchart TB
  TOKEN[Out-of-band ncast://pair token] --> FP[Expected receiver fingerprint]
  TOKEN --> SECRET[Single-use 256-bit secret]
  HELLO[ServerHello identity] --> FPCHECK{fingerprint matches?}
  FP --> FPCHECK
  FPCHECK -->|no| REJECT[Reject before media]
  FPCHECK -->|yes| SIG{Ed25519 transcripts valid?}
  SECRET --> PROOF{HMAC proof valid?}
  PROOF -->|no| REJECT
  SIG -->|no| REJECT
  SIG -->|yes| CONSENT{Receiver consents?}
  PROOF -->|yes| CONSENT
  CONSENT -->|no| REJECT
  CONSENT -->|yes| TRUST[Persist verified identity in trust store]
  TRUST --> BIND{Bind signatures and DTLS fingerprints match?}
  BIND -->|no| REJECT
  BIND -->|yes| MEDIA[Media allowed]
```

## G. Explicit gaps

- Android has identity/pairing JNI only; MediaProjection/WebRTC media is not
  implemented.
- The browser receiver is a laboratory, not a production authenticated
  receiver.
- TCP signaling is authenticated but not yet TLS-wrapped.
- Adaptive bitrate and automatic reconnection are not implemented.
