# Android Tablet Host (`apps/android/android-host`)

Gradle + `GameActivity` wrapper (`net.flxzt.rnote.egui`) hosting `librnote_egui_android.so` on Android tablets (Samsung S-Pen, USI, Lenovo, Pixel Tablet) with `wgpu` (Vulkan) and pure-Rust `hayro` PDF rendering.

## Prerequisites

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android
```

You also need the Android SDK (API 35) and Android NDK (`ANDROID_NDK_HOME` set).

## One-Command Build

```bash
./apps/android/android-host/build-android.sh debug    # or 'release'
```

## Manual Build

1. Compile the `arm64-v8a` JNI shared library:
   ```bash
   cargo ndk -t arm64-v8a -o apps/android/android-host/src/main/jniLibs build \
     -p rnote-egui-android --no-default-features --features game-activity --release
   ```
2. Open `apps/android/android-host/` in Android Studio or build with `gradle assembleDebug`.
