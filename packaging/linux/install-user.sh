#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${HOME}/.local"

install -Dm755 "${HERE}/bin/rnote-egui" "${PREFIX}/bin/rnote-egui"
install -Dm644 "${HERE}/share/applications/net.flxzt.rnote_egui.desktop" \
  "${PREFIX}/share/applications/net.flxzt.rnote_egui.desktop"
install -Dm644 "${HERE}/share/metainfo/net.flxzt.rnote_egui.metainfo.xml" \
  "${PREFIX}/share/metainfo/net.flxzt.rnote_egui.metainfo.xml"
install -Dm644 "${HERE}/share/mime/packages/net.flxzt.rnote_egui.mime.xml" \
  "${PREFIX}/share/mime/packages/net.flxzt.rnote_egui.mime.xml"
install -Dm644 "${HERE}/share/icons/hicolor/scalable/apps/net.flxzt.rnote_egui.svg" \
  "${PREFIX}/share/icons/hicolor/scalable/apps/net.flxzt.rnote_egui.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${PREFIX}/share/applications" || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "${PREFIX}/share/mime" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" || true
fi

echo "Installed rnote-egui to ${PREFIX}/bin/rnote-egui"
