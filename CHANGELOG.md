# Changelog

All notable changes to `rnote-egui` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Milestone 2 (Ink, Eraser, Lasso & Shaper):**
  - Pressure-tapered variable-width fountain pen ribbon tessellation (`lyon::FillTessellator`) with 3-tap stroke smoothing (`Stroke::smoothed_points`).
  - World-space `StrokeMeshCache` avoiding `lyon` re-tessellation on pan/zoom frames.
  - Interactive `Eraser` (with stroke-splitting `erase_at(..., split_mode = true)`), `Lasso` polygon selection + drag-to-move + swatch recoloring, and parametric `ShapeKind` (`Line`, `Rectangle`, `Ellipse`, `Arrow`).
- **Milestone 3 (`.rnote` Interop, Layouts & Isometric Grids):**
  - Real `.rnote` v0.15 notebook importer (`import_rnote_bytes`) tested against `tests/fixtures/v0-15-0-test.rnote` (400+ strokes).
  - `DocumentLayout::ContinuousVerticalPages` (A4 pages with borders & shadows) and `GridStyle::IsometricGrid` / `IsometricDots`.
  - Expanded floating top toolbar (Pen, Marker, Eraser, Lasso, Rect, Arrow, color swatches, Undo/Redo) and bottom HUD (Zoom reset, Grid cycler, Layout toggle, Dark/Light paper toggle).
- **Milestone 4 (Pure-Rust PDF Study Mode):**
  - `PdfDocumentState` + `PdfTextureCache` (quantized zoom buckets + distance/LRU eviction) + floating `Page X/Y` navigation HUD in `ink-ui`.
  - `HayroPdfProvider` in `apps/desktop` using pure-Rust `hayro` (`0.8`) with CLI file loading (`.pdf`, `.rnote`, `.inkbook`) and automated PDF render tests.
- **Milestone 5 (iPadOS & Apple Pencil Bridge):**
  - Thread-safe `StylusEventQueue` and C-ABI FFI (`rnote_egui_ios_init`, `rnote_egui_ios_push_stylus_sample`, `rnote_egui_ios_push_touch_pan_zoom`, `IosPdfProvider`) in `apps/ios` with unit tests.
  - Minimal Xcode Swift/UIKit/Metal host wrapper in `apps/ios/xcode-host/` (`RnoteBridge.h`, `RnoteMetalViewController.swift`, `PdfKitBridge.swift`, `README.md`) for 240Hz coalesced Apple Pencil input and `PDFKit`.
- GNU GPL v3.0 `LICENSE` matching upstream `flxzt/rnote` (`GPL-3.0-or-later`), `CREDITS.md`, `docs/showcase.md`, `docs/screenshots/*.png`, and `qa-reviewer` workspace skill.

### Fixed
- Corrected `Document::visible_strokes` draw-order sorting using `SecondaryMap<StrokeKey, usize>` draw ranks.
- Fixed `Document` undo/redo history key remapping so undoing/redoing across `RemoveStroke`, `AddStroke`, `TranslateStrokes`, `RecolorStrokes`, and `Batch` stays consistent when `SlotMap` reassigns keys.
- Guarded `ShapeKind::Arrow::to_sample_points` against zero-length arrows (`start == end`) to prevent `NaN` bounds/vertices, and added overflow checking in `IosPdfProvider::render_page`.
- Fixed `load_inkbook` to probe `semver::Version` before full document deserialization so unsupported major versions cleanly return `StorageError::UnsupportedVersion`.
- Resolved `typos` acronym check in `AGENTS.md`.

## [0.1.0] - 2026-12-25

### Added
- Initial multi-platform Cargo workspace (`crates/ink-core`, `crates/ink-ui`, `apps/desktop`, `apps/ios`), pure-Rust `ink-core`, basic `ink-ui` canvas, local `justfile` automation, and multi-OS GitHub Actions CI.
