# Build — Windows x86_64

## Prerequisites

- Rust stable with the `x86_64-pc-windows-msvc` target.
- Visual Studio Build Tools (C++).
- GStreamer MSVC runtime **and** development installers (1.26.x):
  - `gstreamer-1.0-msvc-x86_64-<ver>.msi`
  - `gstreamer-1.0-devel-msvc-x86_64-<ver>.msi`
- `pkg-config` (for example `choco install pkgconfiglite`).
- NSIS 3.

Set the environment:

```powershell
$root = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
$env:PKG_CONFIG_PATH = "$root\lib\pkgconfig"
$env:PATH = "$root\bin;$env:PATH"
```

## Build

```powershell
cargo build --release --locked -p ncast-app -p ncast-send -p ncast-recv
```

The GUI is the primary sender/receiver. `ncast-send.exe` and `ncast-recv.exe`
are also packaged so the bundled runtime can be self-tested and driven from the
command line.

## Installer

Stage the runtime and build the installer:

```powershell
Copy-Item target\release\ncast-app.exe packaging\windows\ncast-app.exe
Copy-Item target\release\ncast-send.exe packaging\windows\ncast-send.exe
Copy-Item target\release\ncast-recv.exe packaging\windows\ncast-recv.exe
New-Item -ItemType Directory -Force packaging\windows\runtime\lib\gstreamer-1.0
Copy-Item "$root\bin\*.dll" packaging\windows\runtime\
Copy-Item "$root\bin\gst-plugin-scanner.exe" packaging\windows\runtime\
Copy-Item "$root\bin\gst-inspect-1.0.exe" packaging\windows\runtime\
Copy-Item "$root\lib\gstreamer-1.0\*.dll" packaging\windows\runtime\lib\gstreamer-1.0\
cd packaging\windows
& "C:\Program Files (x86)\NSIS\makensis.exe" ncast.nsi
```

The app sets `GST_PLUGIN_PATH`, `GST_PLUGIN_SCANNER` and `PATH` relative to the
installed executable.

## Local loopback ICE binding

The sender/receiver self-test (`ncast-recv --selftest`) and same-host
qualification bind ICE to the local loopback address. libnice only gathers host
candidates for the addresses it is given or discovers, and on Windows its
interface enumeration does not surface `127.0.0.1`; pinning IPv4 loopback
therefore gathers nothing and ICE is reported as
`cannot bind ICE to 127.0.0.1`. Both media roles normalize loopback to `::1` on
Windows (`local_ice_binding`), which is present and bindable there, so same-host
qualification completes over the IPv6 loopback transport. Non-loopback LAN and
ZeroTier addresses are used verbatim. Same-host qualification says nothing
about cross-device connectivity, which still needs a real Windows host.

## Capture and audio

- Screen: `d3d11screencapturesrc` (Windows Graphics Capture).
- Audio: `wasapisrc`.
- Verify with `gst-inspect-1.0`.

Physical install/launch/capture is an owner test. The build environment cannot
run Windows.

## v0.2.8 Windows parity qualification (candidate)

Windows now uses the shared receiver discovery UI and cross-platform interface enumeration. Select the local LAN or ZeroTier address explicitly. DNS-SD advertisements are hints only: first pairing and authenticated key possession plus per-session receiver consent remain mandatory. Manual IP/port and remembered trusted receiver remain available.

The candidate uses D3D11 desktop capture with an explicit GPU download for the existing CPU encoding path; GDI is an availability fallback. WASAPI2/WASAPI loopback captures system playback, distinct from microphone. Check exact plugins and properties in the packaged runtime; no claim of protected-content, lockscreen or unattended capture.

The release workflow stages the actual bundled DLLs, fails on missing plugin scanner, checks required elements, runs VP8/H.264 self-tests and independent authenticated interop (including negative cases), then installs the EXE silently and smoke-tests the installed runtime. These are CI gates, not proof of an interactive Windows desktop session. On a real Windows 10/11 machine or suitable interactive VM, test installed app/shortcuts/icons, normal-user launch, LAN/ZeroTier discovery, first pairing, remembered reconnect after reboot, consent denial/revocation, D3D11 full-screen + actual playback audio in both directions with another native Ncast peer, microphone/no-audio, resolution/FPS changes, lock/unlock, stop/restart, upgrade/uninstall, firewall scope and teardown. Do not disable Defender or Windows Firewall globally. If no interactive host exists, mark physical qualification NOT RUN and do not claim hardware parity.

Windows daemon/CLI local control IPC remains Unix-specific (not bundled on Windows); if required for full parity implement authenticated current-user named-pipe transport and package/test both tools. Never run the GUI or receiver permanently elevated. No automatic broad firewall rules.
