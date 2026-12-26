# Android Tablet Host (`apps/android/android-host`)

Gradle + `GameActivity` wrapper hosting `librnote_egui_android.so` on Android tablets (Samsung S-Pen, USI, Lenovo, Pixel Tablet) with `wgpu` (Vulkan) and pure-Rust `hayro` PDF rendering.

## Building `.so` on Linux/macOS/Windows with `cargo-ndk`
```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o apps/android/android-host/src/main/jniLibs build -p rnote-egui-android --no-default-features --features game-activity --release
```
Then open `apps/android/android-host/` in Android Studio or build with `./gradlew assembleDebug`.
