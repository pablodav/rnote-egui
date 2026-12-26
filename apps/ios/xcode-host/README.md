# iPadOS Xcode Host (`apps/ios/xcode-host`)

Minimal Swift/UIKit wrapper hosting `librnote_egui_ios.a` on a `CAMetalLayer`, routing 240Hz coalesced Apple Pencil `UITouch` events and `PDFKit` page rasterization into `rnote-egui`.

## Building on macOS with Xcode
1. Compile the Rust static library:
   ```bash
   cargo build -p rnote-egui-ios --release --target aarch64-apple-ios
   ```
2. Add `target/aarch64-apple-ios/release/librnote_egui_ios.a` and `RnoteBridge.h` to your Xcode iOS App target's Bridging Header.
3. Link Apple frameworks: `Metal`, `QuartzCore`, `UIKit`, `CoreGraphics`, `PDFKit`.
