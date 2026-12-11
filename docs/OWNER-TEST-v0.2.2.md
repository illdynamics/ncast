# Owner Test Guide — Ncast v0.2.2

The complete, canonical test plan — maturity assessment, per-test quickstarts,
the cast-icon explanation, codec/network/security matrices and release artifact
checks — now lives at the repository root:

**[../testing.md](../testing.md)**

Use that document for v0.2.2 acceptance. In short:

- Linux desktop casting is the functional-beta path.
- Linux RPM/DEB and Nuxel packages are CI-built; physical device tests remain.
- macOS/Windows bundles are CI-built and self-tested, but physical capture tests
  remain owner work.
- Android and iOS are identity/pairing previews, not casting builds.
