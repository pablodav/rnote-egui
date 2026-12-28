#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

APP_NAME="Rnote (egui).app"
STAGE_DIR="${ROOT_DIR}/target/macos-bundle"
APP_DIR="${STAGE_DIR}/${APP_NAME}"
DMG_PATH="${ROOT_DIR}/target/rnote-egui-macos.dmg"

echo "==> Building release binary for macOS..."
if command -v lipo >/dev/null 2>&1 && command -v rustup >/dev/null 2>&1 \
  && rustup target list --installed | grep -q '^aarch64-apple-darwin$' \
  && rustup target list --installed | grep -q '^x86_64-apple-darwin$'; then
  echo "==> Building universal (arm64 + x86_64) macOS binary..."
  cargo build --release -p desktop --target aarch64-apple-darwin
  cargo build --release -p desktop --target x86_64-apple-darwin
  mkdir -p target/release
  lipo -create \
    target/aarch64-apple-darwin/release/rnote-egui \
    target/x86_64-apple-darwin/release/rnote-egui \
    -output target/release/rnote-egui
else
  cargo build --release -p desktop
fi

rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp target/release/rnote-egui "${APP_DIR}/Contents/MacOS/rnote-egui"
cp packaging/macos/Info.plist "${APP_DIR}/Contents/Info.plist"
cp LICENSE "${APP_DIR}/Contents/Resources/LICENSE"
cp CREDITS.md "${APP_DIR}/Contents/Resources/CREDITS.md"

if command -v codesign >/dev/null 2>&1; then
  echo "==> Ad-hoc signing macOS bundle..."
  codesign --force --deep --sign - "${APP_DIR}" || true
fi

if command -v hdiutil >/dev/null 2>&1; then
  echo "==> Creating DMG image at ${DMG_PATH}..."
  rm -f "${DMG_PATH}"
  hdiutil create \
    -volname "Rnote (egui)" \
    -srcfolder "${STAGE_DIR}" \
    -ov \
    -format UDZO \
    "${DMG_PATH}"
  echo "Created ${DMG_PATH}"
else
  echo "Assembled .app bundle at ${APP_DIR} (hdiutil is macOS-only; skipping DMG compression)."
fi
