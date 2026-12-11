# Ncast Signing and Release Trust Status

No production signing credentials are available in this environment. Every package is therefore honestly labelled as development/unsigned where applicable.

| Platform | Signing status | User-visible consequence |
|---|---|---|
| Linux RPM | unsigned | `dnf`/`rpm` installs fine but no GPG signature |
| Linux DEB | unsigned | `apt`/`dpkg` installs fine but no repository signature |
| Nuxel RPM | unsigned | same as the Linux RPM |
| Windows EXE | unsigned | SmartScreen may warn |
| macOS DMG | ad-hoc signed (no Developer ID/notarization) | Gatekeeper will warn on first launch |
| Android APK | development/debug-signed | installable directly; not suitable for Play Store; upgrades require a stable key |
| iOS IPA | unsigned | CI has no Apple signing identity; the user must sign the IPA |

## How production signing would be enabled

- **Windows:** set an Authenticode certificate secret and sign `ncast-app.exe` and the installer with `signtool`.
- **macOS:** set a Developer ID Application certificate, run `codesign --options runtime`, `notarytool submit`, and staple the ticket.
- **Android:** provide a persistent release keystore (`signingConfigs.release`), and keep `versionCode` monotonic.
- **RPM:** provide a GPG signing key for `rpm --addsign` (or use a signing host).

No fake publisher credentials are generated and SmartScreen/notarization approval is never claimed.
