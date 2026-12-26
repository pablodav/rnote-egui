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
- **Rnote-Faithful UI Redesign (`ink-ui`):**
  - Added Libadwaita-inspired top HeaderBar (`sidebar-reveal`, `tab-new`, `focus-mode`, centered document title/subtitle, `save`, `canvasmenu`, zoom menu) and horizontal Document Tabs strip with multi-tab switching.
  - Replaced text toolbar pills with Rnote's authentic **Top-Center Color Picker Pill** (stroke nib + fill bucket + 8 Adwaita swatches + color wheel), **Side Vertical Pen-Options Pill** (contextual Brush/Shaper/Eraser/Selector controls + stroke width stepper + 3 proportional width dots), **Bottom-Center Pen Picker Pill** using 29 bundled GPL-3.0 Rnote symbolic SVG icons via `egui_extras`, and collapsible **Left Document Settings Sidebar**.
  - Added green `(0, 0)` origin indicator `×`, page-clipped grids on A4 paper with drop shadows, Focus Mode, and Rnote-style selection bounding box with corner resize handles + right-edge rotation circle.
  - Added AccessKit labels to all symbolic icon buttons so screen readers and headless `egui_kittest` tests interact with every control by name.
- **Milestone 5 (iPadOS & Android Tablet Support):**
  - Thread-safe `StylusEventQueue` and C-ABI FFI (`rnote_egui_ios_init`, `rnote_egui_ios_push_stylus_sample`, `rnote_egui_ios_push_touch_pan_zoom`, `IosPdfProvider`) in `apps/ios` with unit tests.
  - Minimal Xcode Swift/UIKit/Metal host wrapper in `apps/ios/xcode-host/` (`RnoteBridge.h`, `RnoteMetalViewController.swift`, `PdfKitBridge.swift`, `README.md`) for 240Hz coalesced Apple Pencil input and `PDFKit`.
  - Android tablet `cdylib` runner in `apps/android` (`aarch64-linux-android`) with `NativeActivity` / `GameActivity` (`android_main`), shared `HayroPdfProvider`, S-Pen/USI stylus queue FFI (`rnote_egui_android_push_stylus_sample`, `Java_net_flxzt_rnote_egui_MainActivity_nativePushStylusSample`, `rnote_egui_android_push_touch_pan_zoom`), and Gradle/Kotlin `apps/android/android-host/` wrapper.
  - Refactored `HayroPdfProvider` into `ink-core` (`hayro-pdf` feature) so Desktop and Android share the exact same pure-Rust PDF backend without duplication, and extracted shared `StylusPhase::from_raw` / `StylusSample::from_raw` / `StylusEventQueue::push_raw_pan_zoom` helpers in `ink-ui` so iOS and Android FFI bridges share raw input decoding.
- **Final Feature Parity & UIX Overlook (`ink-core`, `ink-ui`, `apps/desktop`):**
  - Bundled 11 additional normalized Rnote symbolic SVG icons (40 total), including Typewriter, Tools (`VerticalSpace`, `Zoom`, `Laser`), `Textured` brush, Zoom In/Out/Fit Width, `ReturnOrigin`, and `WindowClose`.
  - Added shape `fill_color: Option<Color>`, inline Typewriter text blocks (`Stroke::new_text`), `BrushPreset::Textured`, undoable `Document::clear()` and `Document::insert_vertical_space(...)` in `ink-core`.
  - Wired all previously inactive HeaderBar & overlay controls: working `Save`, `CanvasMenu` popover (Zoom `-`/`100%`/`+`/Fit Width, Touch Drawing, Block Pinch Zoom, Origin indicator toggle, Return to Origin, Clear Document), `MiscMenu` App Menu (Theme, New Tab, Open, Import PDF, Save, Save As, Focus Mode), per-tab `×` close buttons, custom RGBA Color Wheel popover, Fill Color bucket toggle on shapes, Eraser size stepper/dots, Typewriter inline canvas editor + font-size stepper, Tools sidebar (`VerticalSpace`, `Zoom`, `Laser`), and `Grid Spacing` / `Workspace & Input` sidebar cards.
  - Wired pure-Rust desktop native file dialogs (`rfd` with XDG Desktop Portal on Linux) in `apps/desktop` for `.inkbook`, `.rnote`, and `.pdf` Open/Save/Import.
- **Autonomous Multi-Agent & QA Governance (`AGENTS.md`, `.agents/rules/rnote-egui.md`, `.antigravity/rules.md`, `.agents/skills/qa-reviewer/SKILL.md`):**
  - Codified mandatory subagent orchestration (`qa-reviewer`, `research`, worker subagents), structured cross-agent feedback contracts, and autonomous auto-fix + full pipeline re-verification loops for all future AI development sessions (including mandatory screenshots and feature-completeness review of both `Settings` and `Workspace` sidebar tabs).
- **Semi-Infinite Pages, Full Page Formats & Sidebar Tabs (`ink-core`, `ink-ui`, `apps/desktop`):**
  - Added `DocumentLayout::SemiInfinite` (endless canvas anchored at `(0, 0)` with tiled page-size borders & clipped lines/grid/isometric patterns) and `DocumentLayout::FixedSize`, plus `PageFormat` (`A6`, `A5`, `A4`, `A3`, `A2`, `US Letter`, `US Legal`, `Custom`), `PageOrientation` (`Portrait`/`Landscape`), and `Show Page Borders` toggle — including `.rnote` v0.15 `config.layout` & `config.format` import.
  - Added Rnote-style **Workspace** | **Settings** segmented tabs to the Left Sidebar, clickable workspace file browser (`.inkbook`, `.rnote`, `.pdf`), `Open Folder…` desktop chooser, and two new headless `wgpu` visual regression screenshots (`06_semi_infinite_a4_settings.png`, `07_workspace_sidebar_tab.png`).
- **Multi-Language i18n Parity, Invert Colors & Secondary Button Shortcut (`ink-ui`, `apps/desktop`):**
  - Bundled upstream Rnote's gettext `.po` community catalogs (`crates/ink-ui/assets/po/`, 36 locales exposed via `BUNDLED_LOCALES`) with a pure-Rust `.po` parser (`i18n.rs`), automatic POSIX system locale detection (`LC_ALL`/`LC_MESSAGES`/`LANG` in `RnoteApp::with_system_locale()`), GTK mnemonic `_` normalization, and live `Language` dropdown in Settings.
  - Added **Invert Colors** (`invert_color_brightness`) and **Secondary Button** right-click/barrel override (`Eraser`, `Move`, `None`) matching Rnote's Settings layout, plus `08_spanish_i18n_settings.png` and localized UI tests.
- GNU GPL v3.0 `LICENSE` matching upstream `flxzt/rnote` (`GPL-3.0-or-later`), `CREDITS.md`, `docs/showcase.md`, `docs/screenshots/*.png`, and `qa-reviewer` workspace skill.

### Fixed
- Corrected `Document::visible_strokes` draw-order sorting using `SecondaryMap<StrokeKey, usize>` draw ranks.
- Fixed `Document` undo/redo history key remapping so undoing/redoing across `RemoveStroke`, `AddStroke`, `TranslateStrokes`, `RecolorStrokes`, and `Batch` stays consistent when `SlotMap` reassigns keys.
- Guarded `ShapeKind::Arrow::to_sample_points` against zero-length arrows (`start == end`) to prevent `NaN` bounds/vertices, and added overflow checking in `IosPdfProvider::render_page`.
- Fixed `load_inkbook` to probe `semver::Version` before full document deserialization so unsupported major versions cleanly return `StorageError::UnsupportedVersion`.
- Resolved `typos` acronym check in `AGENTS.md`.
- Made `native-activity` and `game-activity` mutually exclusive Cargo features in `apps/android/Cargo.toml`, added zero-dimension validation to `HayroPdfProvider::render_page`, and wired the Android JNI symbol matching `MainActivity.kt`.
- Compacted the left `Settings` sidebar layout and included `PageFormat::A2` in `Page Format` presets so all controls — including `Origin (0,0)`, `Clear Doc`, and `PDF Textbook` page navigation — fit cleanly without clipping at 680px window height.

## [0.1.0] - 2026-12-25

### Added
- Initial multi-platform Cargo workspace (`crates/ink-core`, `crates/ink-ui`, `apps/desktop`, `apps/ios`), pure-Rust `ink-core`, basic `ink-ui` canvas, local `justfile` automation, and multi-OS GitHub Actions CI.
