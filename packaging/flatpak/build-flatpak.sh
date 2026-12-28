#!/usr/bin/env bash
set -euo pipefail

export PATH="${PATH}:/home/linuxbrew/.linuxbrew/opt/rustup/bin"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

ARCH="$(uname -m)"
BUILD_DIR="${ROOT_DIR}/target/flatpak-build"
REPO_DIR="${ROOT_DIR}/target/flatpak-repo"
OUT_BUNDLE="${ROOT_DIR}/target/rnote-egui-linux-${ARCH}.flatpak"
VENDOR_DIR="${ROOT_DIR}/vendor"
CREATED_VENDOR=0

echo "==> Validating XDG desktop & AppStream metadata..."
desktop-file-validate packaging/linux/net.flxzt.rnote_egui.desktop
appstreamcli validate --no-net packaging/linux/net.flxzt.rnote_egui.metainfo.xml

if ! command -v flatpak-builder >/dev/null 2>&1; then
  echo "error: flatpak-builder not found in PATH" >&2
  exit 1
fi

cleanup() {
  if [ -f .cargo/config.toml.bak ]; then
    mv .cargo/config.toml.bak .cargo/config.toml
  elif [ "${CREATED_VENDOR}" -eq 1 ]; then
    rm -f .cargo/config.toml
    rmdir .cargo 2>/dev/null || true
  fi
  if [ "${CREATED_VENDOR}" -eq 1 ]; then
    rm -rf "${VENDOR_DIR}"
  fi
}
trap cleanup EXIT

# Vendor dependencies offline if Cargo config is not already set up for offline Flatpak sandbox builds.
if [ ! -d "${VENDOR_DIR}" ]; then
  echo "==> Vendoring Cargo crates for offline Flatpak sandbox build..."
  CREATED_VENDOR=1
  mkdir -p .cargo
  if [ -f .cargo/config.toml ]; then
    cp .cargo/config.toml .cargo/config.toml.bak
  fi
  cargo vendor vendor > .cargo/config.toml
fi

echo "==> Building Flatpak with flatpak-builder..."
rm -rf "${REPO_DIR}" "${BUILD_DIR}"
mkdir -p "${ROOT_DIR}/target"
flatpak-builder \
  --user \
  --install-deps-from=flathub \
  --state-dir="${ROOT_DIR}/target/flatpak-state" \
  --force-clean \
  --repo="${REPO_DIR}" \
  "${BUILD_DIR}" \
  packaging/flatpak/net.flxzt.rnote_egui.yml

echo "==> Creating single-file Flatpak bundle: ${OUT_BUNDLE}"
flatpak build-bundle \
  "${REPO_DIR}" \
  "${OUT_BUNDLE}" \
  net.flxzt.rnote_egui

echo "Built Flatpak bundle successfully: ${OUT_BUNDLE}"
