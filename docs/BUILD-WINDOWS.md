# Building Ncast on Windows

Build instructions for the v0.2.1 development candidate. The filenames are expected outputs; successful packaging and runtime qualification must be verified separately.

## Prerequisites

- Windows x86_64 with the Rust `x86_64-pc-windows-msvc` target (MSVC toolchain).
- NSIS 3 for the installer.

## Build

```powershell
cargo build --release --locked -p ncast-app
Copy-Item target/release/ncast-app.exe packaging/windows/ncast-app.exe
cd packaging/windows
makensis ncast.nsi
```

The installer is `ncast-0.2.1-windows-x86_64-setup.exe`.

The installer installs `ncast-app.exe`, creates Start Menu and optional desktop shortcuts, registers an uninstall entry, and ships the license. The application does not require the user to install Rust, Python, FFmpeg, or GStreamer manually. No firewall rules are disabled; optional Windows Firewall prompts/configuration for discovery are a future, narrowly scoped addition.

## Signing

Without Authenticode credentials the installer is unsigned and SmartScreen may warn. See `docs/SIGNING.md`.
