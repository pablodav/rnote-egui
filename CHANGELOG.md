# Changelog

All notable changes to `rnote-egui` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- GNU GPL v3.0 `LICENSE` matching upstream `flxzt/rnote` (`GPL-3.0-or-later`).
- `CREDITS.md` acknowledging upstream Rnote authors and transparently documenting the AI-assisted ("vibe-coded") nature and iPadOS motivation of this project.
- Headless `wgpu` visual screenshot regression tests (`crates/ink-ui/tests/screenshots.rs`) via `egui_kittest` generating golden images in `docs/screenshots/`.
- Public showcase and test status article in `docs/showcase.md` and updated `README.md` with live test screenshots.
- Persistent `qa-reviewer` workspace skill (`.agents/skills/qa-reviewer/SKILL.md`) and mandatory QA/changelog/screenshot rules in `AGENTS.md` and `.antigravity/rules.md`.

### Fixed
- `Document::visible_strokes` now preserves `(StrokeLayer, draw_order)` sorting via a `draw_rank` `SecondaryMap`, matching its documented contract.
- Fixed `typos` check failure on `AGENTS.md` (plural acronym phrasing).
- Expanded unit and headless `egui_kittest` coverage for `Document::remove_stroke` undo/redo, layer/draw-order sorting, `Stroke::translate`, `.rnote` header probing, unsupported storage versions, single-point dot/empty tessellation, and HUD Undo/Redo/grid-cycle/zoom-reset interactions.

## [0.1.0] - 2026-12-25

### Added
- Initial multi-platform Cargo workspace (`crates/ink-core`, `crates/ink-ui`, `apps/desktop`, `apps/ios`).
- Pure-Rust `ink-core` engine with `Stroke`, `rstar` `SpatialIndex`, `Document` undo/redo history, `PdfProvider` trait, and gzipped JSON `.inkbook`/`.rnote` storage probe.
- Shared `ink-ui` canvas with `CanvasTransform`, adaptive LOD background grids (`Blank`, `Lined`, `Square`, `Dots`), `lyon` stroke tessellation, palm-rejection `InputState`, and Rnote-inspired floating pill HUDs.
- Local automation (`justfile`, `clippy.toml`, `deny.toml`, `rustfmt.toml`, `typos.toml`, `build-aux/git-hooks/pre-commit`) and multi-OS GitHub Actions CI (`.github/workflows/ci.yml`).
