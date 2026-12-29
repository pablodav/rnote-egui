---
name: qa-reviewer
description: >-
  Autonomous QA & Test-Reviewer workflow for rnote-egui. Audits tests,
  user-flow fixtures, mobile non-stub packaging (>= 5 MiB IPA), visual
  screenshots in docs/screenshots/, pins/advisories, CHANGELOG.md, docs,
  GPL-3.0 licensing, and Clippy/typos/yaml/cargo-deny gates with auto-fix.
---

# QA & Test-Reviewer Skill (`rnote-egui`)

Follow these mandatory steps on EVERY code change, milestone, pins check, or release review cycle to guarantee zero regressions, full UI/platform parity, and maximum stability.

## 1. Complete Automated Test & Build Pipeline (Mandatory)

Run every command below and NEVER weaken assertions, add `#[ignore]`, or disable lints:
1. `just fmt-check` (if formatting fails, run `just fmt` and re-check)
2. `just lint` (`cargo clippy --workspace --all-targets -- -D warnings`, `typos`, `yamllint .`)
3. `just test` (executes all `ink-core`, `ink-ui`, `desktop`, `rnote-egui-ios`, `rnote-egui-android`, and `egui_kittest` `wgpu` screenshot tests)
4. `just deny` (`cargo deny check` — verify zero license, banned-crate, or unaddressed `RUSTSEC-*` advisory regressions)
5. `just build` (`cargo build -p desktop`)
6. `just check-packaging` (`desktop-file-validate`, `appstreamcli validate --no-net`, XML/plist/Android manifest validation, `yamllint`)
7. `just check-ios` (`cargo check -p rnote-egui-ios --target aarch64-apple-ios`)
8. `just check-android` (`cargo check -p rnote-egui-android --target aarch64-linux-android`)

When Flatpak manifests or workspace crates changed significantly, also run `./packaging/flatpak/build-flatpak.sh` (`just package-flatpak`) if the Freedesktop SDK is installed locally.

## 2. Mandatory Visual & UI Parity Inspection

1. Whenever UI, tools, grids, layouts, page formats, brushes, shapes, PDF rendering, i18n, or UI toolkit crates change:
   - Run `just update-screenshots` to regenerate golden PNG files in `docs/screenshots/`.
   - **Coverage Requirement:** Confirm screenshots cover Light canvas (`01`), Dark theme + 10-icon Selector handles (`02`), Focus Mode + Split Eraser (`03`), Document Settings + 8-tool Shaper + coordinate cross (`04`), PDF Study Mode (`05`), Semi-Infinite A4 + **Settings tab** (`06`), **Workspace tab** (`07`), and **Spanish i18n** (`08`).
2. Visually inspect EVERY PNG in `docs/screenshots/` to verify:
   - Zero clipped controls, zero blank renders, zero tofu (`□`) glyphs, and zero vertically stretched buttons inside `ScrollArea` (e.g., `Invert Colors` must stay single-button height).
   - Symbolic SVG icons remain clearly legible on both Light and Dark themes (`#ffffff` normalized fills).
   - Default light-paper grid uses `RGBA(149, 149, 149, 140)` and curves/strokes render smoothly without jagged stepping.
3. Re-run `just test` after updating golden screenshots.

## 3. Real User-Flow, Fixture & Platform Non-Stub Audit

Verify automated coverage and diffs did not introduce regressions or empty stubs:
1. **Fixtures & Multi-Tab File I/O:** `.rnote` v0.15 `export_rnote_bytes` + `import_rnote_bytes` (including `tests/fixtures/v0-15-0-test.rnote` and `tests/Documento nuevo.rnote` with bitmap/vector SVG images and text), `open_document_in_new_tab` / `open_pdf_in_new_tab` preserving existing tabs, and desktop dialog error handling.
2. **Persistence & Input:** `AppPreferences` persists settings across tabs, `New Document`, and restarts; hardware stylus (`StylusEnvelope`) respects canvas overlay bounds (`is_canvas_hit`), barrel shortcuts, and cancels concurrent touch tools; two-finger pinch/drag zooms & pans cleanly without painting.
3. **iPadOS & Mobile Packaging Integrity:**
   - Verify `apps/ios/src/lib.rs`, `apps/ios/xcode-host/RnoteBridge.h`, and `RnoteMetalViewController.swift` share matching C-ABI signatures, wire real `wgpu` Metal `CoreAnimationLayer` + `egui-wgpu` rendering (`CADisplayLink`), handle `TexturesDelta::clear()`, include `<key>UILaunchScreen</key>` in `Info.plist`, and keep the `>= 5 MiB` executable size gate in `build-ios.sh` & `.github/workflows/release.yml`.
   - When verifying a GitHub `.ipa` release artifact, check `unzip -l` to confirm the inner Mach-O binary is multi-megabyte (not a stripped stub).
4. **Honest Platform Status:** Ensure docs/changelog/reports distinguish Linux/Windows interactive user testing from CI-built macOS/Android/iPadOS artifacts.

## 4. License, Attribution, Pins & Documentation Audit

1. Confirm `LICENSE` (`GPL-3.0-or-later`), `CREDITS.md`, and AI transparency notices remain intact.
2. Confirm `crates/ink-core` has zero `egui`/`wgpu`/OS crates and clean docs (`#![warn(missing_docs)]`), and production code has zero `.unwrap()`, `.expect()`, or `panic!()`.
3. Verify `CHANGELOG.md` (`[Unreleased]`), `docs/showcase.md`, `docs/building-and-running.md`, `docs/packaging-and-deployment.md`, and `docs/architecture-and-interop.md` match current versions, commands, and pins.

## 5. Subagent Spawning & Feedback Loop

1. Future sessions MUST run QA in a dedicated `qa-reviewer` subagent independent from the coding pass (granting `EnableWriteTools: true` for isolated auto-fixes or sending structured `file`/`line`/`root cause`/`required fix` feedback via `send_message`).
2. Re-run the entire Section 1 pipeline after the final auto-fix until every check exits `0`. Report exact commands run, exact test counts per crate, and confirm zero skipped or weakened tests.
