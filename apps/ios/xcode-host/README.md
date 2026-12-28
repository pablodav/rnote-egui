# iPadOS & iOS Xcode Host (`apps/ios/xcode-host`)

Minimal Swift/UIKit wrapper hosting `librnote_egui_ios.a` on a `CAMetalLayer` via `wgpu` + `egui-wgpu` (`4x` MSAA, `CADisplayLink` ProMotion frame loop), routing 240 Hz coalesced Apple Pencil `UITouch` events, multi-touch UI/canvas gestures, iPadOS **Files** (`UIDocumentPickerViewController` + `hayro` PDF), and `PDFKit` into `rnote-egui`.

## Prerequisites (macOS)

- Xcode 15+ (with iOS / iPadOS 17.0+ SDK)
- Rust target: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`
- Optional project generator: `brew install xcodegen`

## One-Command Build

```bash
./apps/ios/xcode-host/build-ios.sh iphoneos          # device build (.xcarchive)
./apps/ios/xcode-host/build-ios.sh iphonesimulator   # iPad Simulator build
```

## Manual Xcode Setup (without `xcodegen`)

1. Compile the Rust static library:
   ```bash
   cargo build -p rnote-egui-ios --release --target aarch64-apple-ios
   ```
2. Add `target/aarch64-apple-ios/release/librnote_egui_ios.a` and `RnoteBridge.h` to your Xcode iOS App target's Bridging Header.
3. Copy `Info.plist`, `RnoteMetalViewController.swift`, and `PdfKitBridge.swift` into the app target.
4. Link Apple frameworks: `Metal`, `MetalKit`, `QuartzCore`, `PDFKit`, `PencilKit`, `UniformTypeIdentifiers`.
