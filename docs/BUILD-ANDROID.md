# Build — Android

## Current state

The v0.2.1 Android application is a **preview**. The JNI bridge exposes
persistent identity, fingerprint and pairing-token helpers. It does **not** yet
implement MediaProjection capture, a foreground media service, WebRTC media,
Surface rendering or audio playback. Android casting is `BLOCKED`.

Do not represent the APK as a functional Ncast sender/receiver.

## Build

```sh
export ANDROID_HOME=/path/to/sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/26.3.11579264
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo build --release --locked -p ncast-android \
  --target aarch64-linux-android \
  --target armv7-linux-androideabi \
  --target x86_64-linux-android
```

Copy the resulting `libncast_android.so` files into
`android/app/src/main/jniLibs/<abi>/`, then:

```sh
cd android
./gradlew assembleDebug
```

The APK uses app-private storage for identity and does not require a Google
account, Play Services or Firebase.

## Required work to unblock casting

1. MediaProjection permission flow per session.
2. Foreground service with a visible notification and stop action.
3. WebRTC/MediaCodec pipeline connected to the shared authentication protocol.
4. Surface rendering and audio playback/AudioRecord.
5. Orientation, lock-screen and permission-revocation handling.
6. Emulator + physical device interop tests.

Until these exist, Android remains `BLOCKED`, not `NEEDS_OWNER_TEST`.
