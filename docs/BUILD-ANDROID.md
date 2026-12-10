# Building Ncast on Android

Build instructions for the v0.2.1 development candidate. The filenames are expected outputs; successful packaging and runtime qualification must be verified separately.

The Android app reuses the shared Rust core through a JNI `cdylib` (`crates/ncast-android`). The Kotlin layer owns presentation and lifecycle only; identity, fingerprinting and pairing are the same code as every other platform.

## Prerequisites

- JDK 17
- Android SDK platform 35, build-tools 35.0.0, NDK 26.3.11579264
- Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`
- `cargo-ndk` 3.5.4

## Build

```sh
cd android
./gradlew assembleDebug --no-daemon
```

The Gradle `buildRustNative` task invokes `cargo ndk` and places `libncast_android.so` under `app/src/main/jniLibs` for arm64-v8a, armeabi-v7a and x86_64.

Artifact: `ncast-0.2.1-android.apk`.

## Signing and MediaProjection

This build is development-signed (debug APK); there is no committed release keystore. See `docs/SIGNING.md`. Screen capture via MediaProjection is not yet wired; the app never starts capture and never bypasses Android permission flows. Protected/DRM content and app-specific audio capture restrictions are respected.

Android TV requires separate layout and remote-control qualification and is not yet advertised as supported.
