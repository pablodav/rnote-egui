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

  APP_EXEC=$(find "${ROOT_DIR}/target/RnoteEgui-${SDK}.xcarchive/Products/Applications" -maxdepth 2 -type f -perm -111 | head -n1 || true)
  if [ -n "${APP_EXEC}" ]; then
    BIN_SIZE=$(wc -c < "${APP_EXEC}" | tr -d '[:space:]')
    echo "==> Archived executable: ${APP_EXEC} (${BIN_SIZE} bytes)"
    if [ "${BIN_SIZE}" -lt 5000000 ]; then
      echo "ERROR: Archived iOS executable is unexpectedly small (${BIN_SIZE} bytes < 5 MB); dead-code stripping likely removed Rust UI symbols." >&2
      exit 1
    fi
  fi
  echo "Archived successfully at ${ROOT_DIR}/target/RnoteEgui-${SDK}.xcarchive"
else
  echo "Note: Run on macOS with Xcode & xcodegen installed to generate and archive RnoteEgui.xcodeproj."
fi
