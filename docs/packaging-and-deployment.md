# Multi-Platform Packaging & Deployment Guide

Every target in `rnote-egui` uses a distinct application ID (`net.flxzt.rnote_egui` on Linux/Flatpak, `net.flxzt.rnote.egui` on Android, `net.flxzt.rnote-egui` on Apple platforms) so you can install and test `rnote-egui` **side by side** with upstream [**Rnote**](https://github.com/flxzt/rnote) (`com.github.flxzt.rnote`) without conflicts.

---

## 1. Linux (Tarball, XDG Desktop & Flatpak)

Packaging files live in [`packaging/linux/`](../packaging/linux/) and [`packaging/flatpak/`](../packaging/flatpak/).

### Quick Local Archive & XDG Install Bundle

```bash
just package-linux
```

This builds `target/release/rnote-egui` and packages it alongside:
- `packaging/linux/net.flxzt.rnote_egui.desktop`
- `packaging/linux/net.flxzt.rnote_egui.metainfo.xml`
- `packaging/linux/net.flxzt.rnote_egui.mime.xml`
- `packaging/icons/net.flxzt.rnote_egui.svg`

### Validate Linux Metadata

```bash
just check-packaging
```

Runs `desktop-file-validate`, `appstreamcli validate --no-net`, XML schema parsing across all XML/plist/Android manifests, and `yamllint`.

### Flatpak Single-File Bundle (`net.flxzt.rnote_egui`)

Install the Freedesktop 26.08 SDK & Rust extension once:

```bash
flatpak install -y flathub \
  org.freedesktop.Platform//26.08 \
  org.freedesktop.Sdk//26.08 \
  org.freedesktop.Sdk.Extension.rust-stable//26.08
```

Then build the distributable `.flatpak` bundle cleanly offline using vendored crates:

```bash
just package-flatpak
# Outputs: target/rnote-egui-linux-<arch>.flatpak
```

Install locally to test:

```bash
flatpak install --user -y target/rnote-egui-linux-*.flatpak
flatpak run net.flxzt.rnote_egui
```

---

## 2. Windows (`x86_64` `.zip` & Inno Setup Installer)

Because `rnote-egui` links zero GTK4/Adwaita/Cairo/Poppler runtime libraries, `target\release\rnote-egui.exe` is a **single standalone executable**.

### Portable `.zip`

```powershell
cargo build --release -p desktop
Compress-Archive -Path target\release\rnote-egui.exe, LICENSE, CREDITS.md -DestinationPath rnote-egui-win64.zip
```

### Inno Setup Installer (`.exe`)

With [Inno Setup 6](https://jrsoftware.org/isinfo.php) installed:

```powershell
cargo build --release -p desktop
iscc packaging\windows\rnote-egui.iss
# Outputs: target\windows-installer\rnote-egui-0.2.1-win64-setup.exe
```

The installer uses `packaging/icons/rnote-egui.ico`, registers `.inkbook` and `.rnote` Explorer file associations, and bundles translations for English, Spanish, French, and German.

---

## 3. macOS (`.app` Bundle & `.dmg`)

On macOS:

```bash
./packaging/macos/build-dmg.sh
```

This compiles `target/release/rnote-egui`, assembles `target/macos-bundle/Rnote (egui).app` with [`packaging/macos/Info.plist`](../packaging/macos/Info.plist), registers `.inkbook` / `.rnote` / `.pdf` document types, and compresses `target/rnote-egui-macos.dmg` via `hdiutil`.

For notarized/signed distribution, sign the `.app` and `.dmg` with `codesign --deep --options runtime` and submit via `xcrun notarytool` using your Apple Developer certificate.

---

## 4. iPadOS & iOS (`apps/ios/xcode-host`)

On macOS with Xcode 15+ and `xcodegen` installed:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
./apps/ios/xcode-host/build-ios.sh iphoneos
```

- Uses [`apps/ios/xcode-host/project.yml`](../apps/ios/xcode-host/project.yml) + [`apps/ios/xcode-host/Info.plist`](../apps/ios/xcode-host/Info.plist) to generate `RnoteEgui.xcodeproj` linking `librnote_egui_ios.a` (`egui-wgpu` Metal `CoreAnimationLayer` + `4x` MSAA + `hayro` PDF + C-ABI input/Files bridges) against `Metal`, `MetalKit`, `QuartzCore`, `PDFKit`, `PencilKit`, and `UniformTypeIdentifiers`.
- `RnoteMetalViewController.swift` drives a ProMotion-capable `CADisplayLink` loop (`rnote_egui_ios_render_frame`), 240Hz coalesced Apple Pencil + multi-touch UI/canvas routing, and iPadOS **Files** (`UIDocumentPickerViewController`) for `.rnote`, `.inkbook`, and `.pdf`.
- `build-ios.sh` verifies the archived `.app` binary exceeds 5 MiB so release linker dead-code stripping cannot drop the Rust UI engine.
- Unsigned archives are produced cleanly at `target/RnoteEgui-iphoneos.xcarchive` and packaged by release CI as `rnote-egui-ipados-unsigned.ipa` for sideloading (AltStore / SideStore / Sideloadly).
- Pass `iphonesimulator` to build for Apple Silicon iPad Simulators.

---

## 5. Android Tablets (`apps/android/android-host`)

With JDK 21 LTS, Android SDK (API 35), Android NDK r30 LTS (`30.0.16248370`), Gradle 9.x, and `cargo-ndk`:

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android
./apps/android/android-host/build-android.sh debug   # or 'release'
```

This compiles `librnote_egui_android.so` (`arm64-v8a`) with `--no-default-features --features game-activity`, places it in `apps/android/android-host/src/main/jniLibs/arm64-v8a/`, and builds the APK via `GameActivity` + Vulkan `wgpu` (`rnote-egui-android-arm64.apk` in GitHub Releases).

---

## 6. Automated GitHub Release Pipeline

Tagging a release (`git tag v0.2.1 && git push --tags`) or triggering **Actions → Release Multi-Platform Packages → Run workflow** builds distributable end-user packages:
- **Linux (`x86_64`):** `rnote-egui-linux-x86_64.flatpak` (single-file Flatpak bundle) + `rnote-egui-linux-x86_64.tar.gz` (binary + XDG desktop/MIME/icons + `install-user.sh`)
- **Windows (`x86_64`):** `rnote-egui-0.2.1-win64-setup.exe` (Inno Setup installer) + `rnote-egui-win64-portable.zip`
- **macOS (`arm64`/`x86_64` runner):** `rnote-egui-macos.dmg`
- **iPadOS:** `rnote-egui-ipados-unsigned.ipa`
- **Android Tablet (`arm64-v8a`):** `rnote-egui-android-arm64.apk`
