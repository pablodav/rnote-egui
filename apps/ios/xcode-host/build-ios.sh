#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../../.." && pwd)"
SDK="${1:-iphoneos}" # iphoneos | iphonesimulator

if [ "${SDK}" = "iphonesimulator" ]; then
  RUST_TARGET="aarch64-apple-ios-sim"
else
  RUST_TARGET="aarch64-apple-ios"
fi

echo "==> Building rnote-egui-ios Rust static library for ${RUST_TARGET}..."
cd "${ROOT_DIR}"
cargo build -p rnote-egui-ios --release --target "${RUST_TARGET}"

cd "${SCRIPT_DIR}"
if command -v xcodegen >/dev/null 2>&1; then
  echo "==> Generating Xcode project via XcodeGen..."
  xcodegen generate --spec project.yml
fi

if command -v xcodebuild >/dev/null 2>&1 && [ -d "RnoteEgui.xcodeproj" ]; then
  echo "==> Archiving unsigned iPadOS/iOS app (${SDK})..."
  xcodebuild \
    -project RnoteEgui.xcodeproj \
    -scheme RnoteEgui \
    -configuration Release \
    -sdk "${SDK}" \
    -archivePath "${ROOT_DIR}/target/RnoteEgui-${SDK}.xcarchive" \
    CODE_SIGNING_ALLOWED=NO \
    CODE_SIGNING_REQUIRED=NO \
    archive
  echo "Archived successfully at ${ROOT_DIR}/target/RnoteEgui-${SDK}.xcarchive"
else
  echo "Note: Run on macOS with Xcode & xcodegen installed to generate and archive RnoteEgui.xcodeproj."
fi
