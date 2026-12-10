# Building Ncast for Nuxel

Build instructions for the v0.2.1 development candidate. The filenames are expected outputs; successful packaging and runtime qualification must be verified separately.

Nuxel is a native mobile Linux distribution (postmarketOS-derived), not Android. The Nuxel package is a dedicated ARM64 RPM built from the same shared Rust core and binaries as the Fedora aarch64 package, using Nuxel's GTK/app launcher conventions (desktop entry, AppStream metadata, hicolor icons). It contains no Android userspace components.

## Prerequisites

An aarch64 Linux environment with the same dependencies as `docs/BUILD-LINUX.md`, or the GitHub Actions ARM64 runner.

## Build

```sh
./packaging/nuxel/build-nuxel-rpm.sh
```

The artifact is `dist/ncast-0.2.1-nuxel-aarch64.rpm`.

## Nuxel device constraints

- **Galaxy S10+ (beyond2lte):** Exynos 9820, Mali-G76 MP12 (libmali), downstream Linux 4.14.253. No mandatory Linux 6.x dependency.
- **Moto G7 Power (ocean):** Snapdragon 632, Adreno 506 (freedreno), mainline Linux 6.x path.
- Hardware encode/decode and DMA-BUF zero-copy are gated behind a verified pipeline and are not claimed merely because the kernel exposes DMA-BUF. A software fallback is required.

Physical device qualification is recorded separately in `docs/INTEROPERABILITY-MATRIX.md`.
