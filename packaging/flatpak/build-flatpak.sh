#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

ARCH="$(uname -m)"
BUILD_DIR="${ROOT_DIR}/target/flatpak-build"
REPO_DIR="${ROOT_DIR}/target/flatpak-repo"
OUT_BUNDLE="${ROOT_DIR}/target/rnote-egui-linux-${ARCH}.flatpak"
VENDOR_DIR="${ROOT_DIR}/vendor"

echo "==> Validating XDG desktop & AppStream metadata..."
desktop-file-validate packaging/linux/net.flxzt.rnote_egui.desktop
appstreamcli validate --no-net packaging/linux/net.flxzt.rnote_egui.metainfo.xml

if ! command -v flatpak-builder >/dev/null 2>&1; then
  echo "error: flatpak-builder not found in PATH" >&2
  exit 1
fi

# Vendor dependencies offline if Cargo config is not already set up for offline Flatpak sandbox builds.
if [ ! -d "${VENDOR_DIR}" ]; then
  echo "==> Vendoring Cargo crates for offline Flatpak sandbox build..."
  mkdir -p .cargo
  cargo vendor "${VENDOR_DIR}" > .cargo/config.toml.flatpak-tmp
fi

if [ -f .cargo/config.toml.flatpak-tmp ]; then
  if [ -f .cargo/config.toml ]; then
    cp .cargo/config.toml .cargo/config.toml.bak
  fi
  mv .cargo/config.toml.flatpak-tmp .cargo/config.toml
  trap 'if [ -f .cargo/config.toml.bak ]; then mv .cargo/config.toml.bak .cargo/config.toml; else rm -f .cargo/config.toml; fi' EXIT
fi

echo "==> Building Flatpak with flatpak-builder..."
flatpak-builder \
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
