# Ncast v0.1 — Operation Penguin Happiness Research and Implementation Blueprint

## Research outcome

The two uploaded prompts have been reconciled into one requirements set. The first file is the authoritative 27-section engineering specification and names all 20 required Markdown outputs; the second largely duplicates that specification while adding the prior Nuxel-repository observations, desired product vision and compatibility framing. The package produced below covers every requested section and includes the standalone coding-agent build prompt. fileciteturn0file0 fileciteturn0file1

The primary architectural decision is **GO for Ncast as an independent application-level casting protocol**, with **WebRTC as the single mandatory v0.1 real-time media transport**, rather than building an independent QUIC media stack immediately. Ncast itself owns discovery, pairing, device identity, permission semantics, capabilities, session state, casting profiles, control messages, errors and interoperability rules. WebRTC supplies the mature underlying RTP/RTCP, ICE and DTLS-SRTP machinery and, critically, direct browser interoperability. The W3C WebRTC Recommendation standardises `RTCPeerConnection` and ICE-based connectivity, while the WebRTC media RFCs require broad baseline codec support. citeturn678007search8turn631314search0turn631314search1turn631314search4

QUIC remains the correct **future native transport profile**, not a rejected technology. QUIC v1 gives TLS-integrated secure transport, multiplexed streams and migration, and RFC 9221 adds unreliable congestion-controlled DATAGRAM frames, but neither specification gives Ncast the complete RTP-style real-time adaptation, jitter/recovery, codec negotiation or browser media stack that WebRTC supplies today. Shipping QUIC and WebRTC simultaneously in the first release would therefore increase implementation and security surface without improving the fastest path to a working cast. citeturn678007search0turn678007search1

The concrete v0.1 baseline selected in the protocol package is **H.264 Constrained Baseline video plus Opus audio**, with VP8 retained as an important WebRTC interoperability/fallback codec. RFC 7742 requires WebRTC video implementations to implement both VP8 and H.264 Constrained Baseline; RFC 7874 requires Opus support. H.264's source-code availability does not remove patent/licensing considerations, so distribution requires a separate legal review. citeturn631314search0turn631314search1

The reference implementation architecture is **Rust for protocol/security/state/discovery and policy, plus GStreamer for capture/media/WebRTC integration**. At the research date, GStreamer lists 1.28.9, released 6 November 2026, as its latest stable release; `webrtcbin` implements the principal WebRTC peer-connection functionality needed by this architecture. citeturn155090search1turn155090search2turn155090search12

## Repository audit and what is actually proven

The supplied historical baseline is `133cd52a09d57dc3e85a0f78da4221ed3c27179b`, whose raw `VERSION` is `v0.9.70-beta`. The current `main` files inspected during this research also expose `v0.9.70-beta`; however, the research web surface did **not expose the current `main` head SHA through GitHub's dynamic commit interface or REST endpoint**, so I have deliberately not invented one. The first command in `NCAST-MVP-BUILD-PROMPT.md` is consequently `git ls-remote ... refs/heads/main`, and implementation must record that result before making any changes. citeturn979078view3turn393498view1

The current Nuxel portal configuration still explicitly says Screenshot and ScreenCast are **not mapped** because the wlr portal backend cannot connect to the root-owned PipeWire socket; the file says advertising ScreenCast would be a false capability. The same condition is present in the supplied baseline revision. That means the concern in the prompts remains valid and the production Ncast capture path cannot simply assume a functional XDG ScreenCast portal today. citeturn647719view0turn979078view0

The existing cast diagnostic is also correctly characterised by the prompt: it detects candidate components and labels outcomes `MIRACAST_CANDIDATE` or `LAN_SCREENSHARE_CANDIDATE`, but explicitly says a real capture pipeline is still required and that a moving picture on a real receiver remains `NEEDS_OWNER_TEST`. This is source-level evidence of capability probing, not evidence that Nuxel already has a working casting pipeline. citeturn743727view3

The DMA-BUF screencopy probe is similarly narrow. Its own source says it asks whether the live compositor emits `zwlr_screencopy` Linux DMA-BUF events or only SHM buffer events. Even a successful run would establish only capture-buffer export, not GPU colour conversion, encoder DMA-BUF import, modifier compatibility, synchronisation, hardware encoding or zero-copy capture-to-encoder operation. citeturn743727view4

The WayVNC launcher still reads an address from its configuration and then overwrites it with `10.11.12.99`; the baseline file has the same behaviour. Ncast therefore must not inherit this model. It must enumerate OS routes/interfaces and let ICE/selective policy choose Ethernet, Wi-Fi, IPv6, ZeroTier or another permitted IP path without fixed interface names, prefixes or overlay network IDs. citeturn647719view2turn979078view1

The Book Player's DLNA implementation contains some useful ideas—ephemeral token, one-current-file scope and Range requests—but its security model is unsuitable for Ncast. Current code binds its HTTP server to `0.0.0.0`, generates a plaintext `http://` URL and directly fetches unauthenticated SSDP `LOCATION` URLs with `urllib.request.urlopen`; those URLs and subsequent AVTransport control endpoints therefore need strict destination and redirect validation before any concept is reused. The baseline shows the same implementation. citeturn743727view0turn743727view1turn743727view2turn979078view2

For production capture, the preferred Linux path is XDG ScreenCast → PipeWire, because the portal protocol already defines explicit session/source selection and a PipeWire remote while PipeWire has portal access-control mechanisms and DMA-BUF negotiation. Nuxel's present portal issue therefore deserves repair rather than bypass with ambient capture privileges. citeturn484231search0turn484231search1turn484231search2

## The interoperable v0.1 protocol

The package contains a complete preliminary **Ncast Protocol Specification v0.1 Draft**. Control traffic uses deterministic CBOR as defined by RFC 8949 and a fixed 24-byte Ncast framing header over WebRTC DataChannel `ncast.control.v1`. The frame carries the `NCST` magic, major/minor version, message type, flags, reserved field, payload length and 64-bit message ID. The specification caps a v0.1 control payload at 64 KiB, caps pending/unprocessed data, defines handling for unknown critical and non-critical types and rejects malformed lengths, invalid UTF-8, illegal state transitions and non-zero reserved fields. CBOR provides a compact language-neutral representation with a defined deterministic encoding model suitable for golden vectors and cross-language conformance. citeturn678007search4

The protocol defines `HELLO`, capability offer/answer, session start/accept/reject, stream lifecycle, play/pause/seek/volume, privacy pause/resume, statistics, errors, stop and session-resumption messages. Its state machine is:

```text
IDLE
  -> DISCOVERING
  -> PAIRING
  -> AUTHENTICATING
  -> NEGOTIATING
  -> CONNECTING
  -> STREAMING <-> PAUSED
  -> RECONNECTING -> STREAMING
  -> STOPPING -> CLOSED

Any non-terminal state -> ERROR -> CLOSED
```

The golden test vector included in the specification is a PING with deterministic-CBOR payload `{0:1}` and message ID `1`:

```text
4e4353540100000200000000000000030000000000000001a10001
```

Security is layered rather than delegated to the network. Native devices keep long-lived asymmetric device identities; first pairing uses QR identity binding or a human-confirmed short authentication string, followed by pinned trust. TLS 1.3 protects bootstrap signalling; the Ncast HELLO transcript binds the two Ncast identities, session/version selection, SDP and WebRTC DTLS fingerprints, preventing a signalling intermediary from silently substituting a WebRTC peer. Media remains protected by DTLS-SRTP. Modern TLS 1.3 remains the standards basis, and service identity guidance explicitly supports securely preconfigured/pinned identities rather than certificate-warning bypasses. citeturn140261search0turn140261search4

A human short code is **not** an encryption key. If Ncast later needs typed-code-only pairing rather than QR/SAS, the design reserves use of a proper PAKE such as OPAQUE; RFC 9807 defines OPAQUE as an augmented PAKE with mutual authentication and forward-secrecy properties. This complexity is deliberately outside the smallest MVP. citeturn140261search2turn140261search3

Discovery is `_ncast._tcp` DNS-SD locally, not `_ncast._udp`, because the v0.1 advertised bootstrap service is TLS/TCP. mDNS is explicitly only a convenience: RFC 6762 is fundamentally link-local, while DNS-SD can also operate using conventional unicast DNS. Every conforming Ncast product therefore has a non-multicast route such as manual hostname/IP, QR, cached trusted peer or optional unicast DNS-SD/private directory. citeturn678007search5turn678007search6

## From clean devices to the first real cast

The fastest credible implementation sequence does **not** wait for zero-copy or hardware encoding. First build a native Linux sender and receiver using GStreamer WebRTC and a generated test source; then pair securely and verify the complete control/state machinery; then replace the test source with real Nuxel capture. Software H.264 at 720p30 is an acceptable first physical target. Hardware encoding and DMA-BUF are parallel feasibility workstreams, not blockers.

On Nuxel, a prototype may use the existing Phoc/wlroots capture route through a narrowly scoped capture component because the production portal path is presently broken. The production goal is still XDG ScreenCast/PipeWire. `ext-image-copy-capture-v1` is the preferable future compositor-level direction where supported; the older `wlr-screencopy` protocol is unstable/deprecated and should remain a transition mechanism rather than a long-lived public dependency. citeturn484231search3turn484231search4

PipeWire can negotiate DMA-BUF buffers and fall back to shared-memory paths when modifier/import requirements cannot be satisfied. That makes the protocol resilient to the most important zero-copy uncertainty: Ncast can be functionally correct first and enable DMA-BUF only when capture format, modifier, plane layout, fences and encoder import have all been proven on the target device. citeturn484231search2turn484231search5

The proposed privacy behaviour is fail-closed. Screen capture begins only after explicit local consent; a persistent indicator and immediate Stop action remain visible; screen locking causes `PRIVACY_PAUSE` and a neutral receiver frame; microphone and future remote-input access are separate permissions. XDG's RemoteDesktop model similarly treats capture and input as permissioned facilities rather than ambient rights, and Android MediaProjection provides a useful modern precedent for explicit session consent and visible stop controls. citeturn484231search6turn380036search4

For ZeroTier, Ncast simply treats the virtual interface as a routed IP path. ZeroTier supports managed routes and can have direct or relayed peer paths; multicast availability/configuration must not be assumed, particularly when routing between virtual and physical networks. Ncast-level authentication and encryption remain enabled even though ZeroTier itself provides authenticated encryption. citeturn751592search0turn751592search3turn751592search5turn751592search6turn751592search7

No Ncast code should contain a fixed ZeroTier network ID, address or interface. WebRTC ICE gathers permitted host candidates from the OS; cached peer records, QR/manual addresses or unicast DNS provide the remote bootstrap. If the overlay's underlying connectivity becomes indirect or relayed, the media controller responds to measured bandwidth/RTT/loss by reducing bitrate, frame rate or resolution instead of accumulating latency. ZeroTier's diagnostics distinguish direct and relayed/tunnelled connectivity, which can be exposed in Ncast's diagnostics without becoming part of its wire protocol. citeturn751592search8turn751592search10

## Existing-device compatibility and unavoidable prerequisites

“Out of the box” cannot mean “every existing television understands Ncast without software”. A new protocol necessarily needs an implementation somewhere at the receiving side.

| Existing target | Practical Ncast path | Status |
|---|---|---|
| Linux/Nuxel PC or phone | install native Ncast receiver | **GO** |
| Windows/macOS | future native receiver or compatible browser | **GO, implementation required** |
| Android/Android TV/Google TV | native app; browser where suitable | **GO, platform work required** |
| iOS/iPadOS/tvOS | native app within platform rules; browser receive where capable | **CONDITIONAL GO** |
| Desktop modern browser | Ncast Web over WebRTC | **GO with trusted HTTPS prerequisite** |
| Samsung Tizen/LG webOS browser | model/firmware-specific web receiver | **CONDITIONAL GO; physically qualify each model** |
| Unmodified Chromecast/AirPlay/Miracast receiver | not native Ncast | **NO-GO without adapter/gateway** |
| Arbitrary HDMI TV | Raspberry Pi/ARM64 Ncast HDMI receiver | **GO** |
| Closed device with no app/browser/documented adapter path | none | **NO-GO directly** |

A browser receiver does not require a Ncast native application, but it **does require a secure HTTPS origin and the browser's normal WebRTC/autoplay/local-network permissions**. Ncast cannot securely manufacture first-use trust for an arbitrary self-signed local certificate in an unchanged, offline browser. The supported solutions are a one-time trusted local CA/profile, a pre-provisioned managed trust anchor, a native receiver, or a publicly trusted static HTTPS receiver page whose actual media still travels peer-to-peer. WebRTC and WebCodecs remain constrained by browser security and codec availability rather than giving pages unrestricted raw network access. citeturn678007search8turn678007search9

Cross-platform capture should use each OS's permissioned native facilities: Windows Graphics Capture on Windows, ScreenCaptureKit on Apple platforms and MediaProjection on Android. Those APIs deliberately integrate capture permission and security UI; Ncast should not work around them. citeturn380036search0turn380036search2turn380036search3turn380036search4

For hardware encode, the **Galaxy S10+ is CONDITIONAL GO**. Samsung documents the Exynos 9820's MFC multimedia capabilities, but that proves the silicon, not a usable H.264 encoder path in Nuxel's Linux 4.14 environment. The build plan therefore requires inspection of V4L2 nodes, formats, firmware and a sustained physical encode before advertising hardware support. citeturn787601search2turn787601search1

The **Moto G7 Power is also CONDITIONAL GO**. Motorola documents the Snapdragon 632/Adreno 506 platform, Linux has Qualcomm Venus/V4L2 media-driver infrastructure, and current kernel work contains the G7 Power device description; nevertheless, the actual encoder node, firmware and integration on the user's target Linux build still require physical verification. citeturn101062search0turn787601search4turn101062search11

The **Pixel 10 Pro XL native-Linux hardware encoder remains UNKNOWN/NO-GO until proven**. Google's current Pixel documentation establishes Tensor G5-era stock-platform media-format capability, but stock Android codec support cannot be treated as evidence that a native Linux kernel/userspace stack exposes those encoder blocks. The reference implementation must therefore retain software encode and must not advertise Pixel hardware encoding until a real native-Linux driver/firmware probe succeeds. citeturn787601search3turn787601search7

## Physical validation and release gates

The research package brings hardware feasibility forward rather than leaving it to a late optimisation stage. The S10+ experiment begins with exact kernel/device-node/GStreamer/V4L2 inventory, executes the repository DMA-BUF probe, performs a valid 30-minute H.264 encode, verifies the output independently, and only then attempts `V4L2_MEMORY_DMABUF` import. A zero-copy claim requires proof of the entire capture-to-encoder path, not merely a DMA-BUF event.

The minimum definition of “working Ncast MVP” is deliberately strict: a reproducible **720p30 Nuxel → native Linux receiver** mirror for 30 minutes; authenticated pairing; no screen before receiver acceptance; IPv4 and IPv6 validation; a ZeroTier routed test with no hardcoded address; lock-screen privacy; telephone/microphone exclusion; bounded queue/memory/file-descriptor behaviour; network-loss adaptation; and capture-to-display latency measured physically rather than inferred only from software timestamps.

The principal capability verdicts are:

- **GO:** independent Ncast protocol; native Linux sender/receiver; ordinary Ethernet/Wi-Fi/routed-IP operation; authenticated ZeroTier operation; Raspberry Pi-class HDMI receiver.
- **CONDITIONAL GO:** first S10+ 720p30 mirror, Moto hardware acceleration, S10+ MFC hardware encoding, DMA-BUF capture-to-encoder, browser receive, smart-TV browser/app support, remote wide-area quality.
- **NO-GO for the v0.1 MVP:** remote input, multiroom synchronisation, mandatory QUIC media, direct-Internet relay infrastructure, universal 4K60 claims, native support on arbitrary unmodified proprietary casting sinks.
- **NO-GO until new evidence exists:** Pixel 10 Pro XL native-Linux hardware encode and any claim that an unmodified closed receiver understands Ncast.

No binary, physical cast, latency score or hardware-encoder success has been represented as completed by this research. Those outcomes are deliberately expressed as test gates.

## Research package

The downloadable package contains **all 20 requested Markdown deliverables**, plus `README.md`, `SOURCES.md`, a requirements-to-deliverables traceability matrix and a SHA-256 manifest. It includes the RFC-style wire protocol, architecture, source audit, security model, ZeroTier design, graphics/DMA-BUF plan, device/platform matrices, browser security model, performance targets, conformance tests, staged roadmap and the standalone autonomous coding-agent master prompt. fileciteturn0file0

[Download the complete 20-document Ncast research package](sandbox:/mnt/data/NCAST-OPERATION-PENGUIN-HAPPINESS-RESEARCH-2026-12-10.zip)

[Open NCAST-PROTOCOL-SPEC-v0.1.md](sandbox:/mnt/data/ncast-research-package/NCAST-PROTOCOL-SPEC-v0.1.md)

[Open NCAST-MVP-BUILD-PROMPT.md](sandbox:/mnt/data/ncast-research-package/NCAST-MVP-BUILD-PROMPT.md)

[Open NCAST-REPOSITORY-AUDIT.md](sandbox:/mnt/data/ncast-research-package/NCAST-REPOSITORY-AUDIT.md)

[Open the requirements traceability matrix](sandbox:/mnt/data/ncast-research-package/NCAST-REQUIREMENTS-TRACEABILITY.md)

[Open the complete source index](sandbox:/mnt/data/ncast-research-package/SOURCES.md)