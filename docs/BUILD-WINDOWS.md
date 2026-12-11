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
cargo build --release --locked -p ncast-app
```

The GUI is the sender and receiver. `ncast-send`/`ncast-recv` are Unix-oriented
CLI tools and are not packaged on Windows.

## Installer

Stage the runtime and build the installer:

```powershell
Copy-Item target\release\ncast-app.exe packaging\windows\ncast-app.exe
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

## Capture and audio

- Screen: `d3d11screencapturesrc` (Windows Graphics Capture).
- Audio: `wasapisrc`.
- Verify with `gst-inspect-1.0`.

Physical install/launch/capture is an owner test. The build environment cannot
run Windows.
