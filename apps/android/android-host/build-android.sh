#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../../.." && pwd)"
JNI_DIR="${SCRIPT_DIR}/src/main/jniLibs"
BUILD_VARIANT="${1:-debug}" # debug | release

echo "==> Checking prerequisites (cargo-ndk, rust target aarch64-linux-android)..."
if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "error: cargo-ndk is required (install with: cargo install cargo-ndk)" >&2
  exit 1
fi

cd "${ROOT_DIR}"
mkdir -p "${JNI_DIR}"
echo "==> Compiling librnote_egui_android.so for arm64-v8a..."
cargo ndk -t arm64-v8a -o "${JNI_DIR}" build -p rnote-egui-android --no-default-features --features game-activity --release

cd "${SCRIPT_DIR}"
if [ -x "./gradlew" ]; then
  GRADLE_CMD="./gradlew"
elif command -v gradle >/dev/null 2>&1; then
  GRADLE_CMD="gradle"
else
  echo "Built JNI library at ${JNI_DIR}/arm64-v8a/librnote_egui_android.so."
  echo "Install Android Gradle / Gradle wrapper to assemble the APK."
  exit 0
fi

if [ "${BUILD_VARIANT}" = "release" ]; then
  "${GRADLE_CMD}" assembleRelease
else
  "${GRADLE_CMD}" assembleDebug
fi
