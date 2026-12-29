# Changelog

All notable changes to `rnote-egui` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- **AI Agent Governance, Parity Gates & Reusable Vibe-Coding Skills (`AGENTS.md`, `.agents/`, `.antigravity/`):**
  - Updated `AGENTS.md`, `.agents/rules/rnote-egui.md`, `.antigravity/rules.md`, and `.agents/skills/qa-reviewer/SKILL.md` to enforce upfront upstream UI/icon/i18n/tool-mode parity audits, real fixture & multi-tab user-flow checks, `AppPreferences` persistence, `ScrollArea`/glyph layout checks, non-stub native target checks (`>= 5 MiB` `.ipa` guard), honest local-vs-CI platform verification reporting, and periodic dependency/SDK/CI pins audits.
  - Added workspace `.agents/skills/pins-check-and-modernize/SKILL.md` alongside 4 reusable global Antigravity skills (`vibe-coding-bootstrap`, `reference-ui-parity-audit`, `multiplatform-shipping-and-qa`, `pins-check-and-modernize`).

## [0.2.1] - 2026-12-28

### Fixed
- **Full iPadOS Metal Renderer & App Bundle (`apps/ios`, `apps/ios/xcode-host`, `.github/workflows/release.yml`):**
  - Replaced the unlinked in-memory stub in `apps/ios/src/lib.rs` with a complete `wgpu` Metal `CAMetalLayer` (`CoreAnimationLayer`) + `egui-wgpu` (`4x` MSAA) renderer, `AppPreferences` JSON persistence, and full C-ABI frame, resize, touch, pointer, keyboard, and Files.app byte I/O (`hayro` PDF + `.rnote`/`.inkbook` open/export) entrypoints so Xcode release linking retains the entire Rust UI engine instead of dead-stripping it down to a 154 KB stub.
  - Updated `RnoteMetalViewController.swift` and `RnoteBridge.h` to drive a ProMotion `CADisplayLink` frame loop (`120 Hz`), forward both single/multi-finger `UITouch` events and 240 Hz coalesced Apple Pencil samples (including Pencil taps on sidebars/toolbars), and wire `UIDocumentPickerViewController` + Open-in-Place URLs for iPadOS **Files**.
  - Added `UILaunchScreen` (native full-screen iPad layout without launch warnings) and `UIApplicationSupportsIndirectInputEvents` to `apps/ios/xcode-host/Info.plist`, plus a `>= 5 MiB` executable size assertion in `build-ios.sh` and `release.yml`.

## [0.2.0] - 2026-12-28

### Changed
- **Full-Stack Pins, Security & LTS Upgrade (`Cargo.toml`, `deny.toml`, `.github/workflows/`, `packaging/flatpak/`, `apps/android/`):**
  - Upgraded Rust workspace MSRV (`1.85` -> `1.95`) and direct dependencies to latest upstream releases: `egui` / `eframe` / `egui_extras` / `egui_kittest` (`0.31` -> `0.38.1`, bringing `skrifa`/`vello_cpu` text shaping and `wgpu 30.0.2`), `hayro` (`0.8` -> `0.10.0`), `rfd` (`0.15` -> `0.18.0`), `kurbo` (`0.11` -> `0.13.2`), `rstar` (`0.12` -> `0.14.0`), `base64` (`0.21` -> `0.23.1`), `proptest` (`1.6` -> `1.12.0`), `approx` (`0.5` -> `0.7.2`), and compatible patch/compression updates.
  - Migrated `ink-ui` and `apps/desktop` to `egui 0.38` APIs (`eframe::App::ui`, `egui::Panel`, `egui::Popup::menu`, `egui::Role`, `ColorImage::new`, `smooth_scroll_delta`, `Harness::new_ui_state` / `build_ui_state`), migrated `SpatialIndex` (`rstar 0.14`), moved `accesskit` out of Android `native-activity` to `game-activity` + `desktop` + `ink-ui` tests, and switched `Invert Colors` from `centered_and_justified` to `top_down_justified` so it keeps compact button height in `egui 0.38`.
  - Eliminated all 3 previously ignored `RUSTSEC-2026-*` advisories (`RUSTSEC-2026-0194`, `RUSTSEC-2026-0195`, `RUSTSEC-2026-0724`) from `deny.toml` (`ignore = []` with `advisories ok`).
  - Upgraded GitHub Actions pins off deprecated Node.js 20 / `@v1` / `@v4` tags (`actions/checkout@v7`, `actions/upload-artifact@v7`, `actions/download-artifact@v8`, `actions/setup-java@v6`, `gradle/actions/setup-gradle@v6`, `crate-ci/typos@v1.53.0`, `softprops/action-gh-release@v3`).
  - Upgraded Linux Flatpak manifest and CI to **`org.freedesktop.Platform//26.08`** / **`Sdk//26.08`** / **`rust-stable//26.08`** (EOL Sept 2028).
  - Upgraded Android host stack to **JDK 21 LTS**, **Android NDK r30 LTS (`30.0.16248370`)**, **AGP `9.5.3`** (built-in Kotlin `compilerOptions`), **Gradle `9.9.4`**, `androidx.appcompat:1.8.0`, and `androidx.games:games-activity:4.4.2`.
  - Regenerated all 8 headless `wgpu` showcase screenshots in `docs/screenshots/` under `egui 0.38.1` + `wgpu 30.0.2`.

### Added
- **Ready-to-Install End-User Release Packaging (`.github/workflows/release.yml`, `packaging/`, `apps/android/`):**
  - Updated `release.yml` to build and publish ready-to-install assets on `v*` tags: `rnote-egui-linux-x86_64.flatpak` (single-file Flatpak bundle targeting Freedesktop `26.08`), `rnote-egui-android-arm64.apk` (Android tablet debug-signed APK via Gradle `9.9.4` + `AGP 9.5.3` + `androidx.appcompat:1.8.0`), `rnote-egui-ipados-unsigned.ipa` (sideloadable iPadOS `.ipa`), `rnote-egui-macos.dmg` (ad-hoc signed), `rnote-egui-0.2.0-win64-setup.exe` + `rnote-egui-win64-portable.zip`, and `rnote-egui-linux-x86_64.tar.gz` (with `install-user.sh`).
- **Upstream-Faithful Selector Tool Parity (`ink-core`, `ink-ui`):**
  - Replaced freehand-only `ActiveTool::Lasso` with `ActiveTool::Selector(SelectorMode)` supporting all 4 upstream Rnote selector modes: **Rectangle / Square** (`SelectorMode::Rectangle`, default), **Freehand Lasso Polygon** (`SelectorMode::Polygon`), **Click / Tap One by One** (`SelectorMode::Single`, plus click-to-select fallback in all modes), and **Intersecting Path** (`SelectorMode::IntersectingPath`).
  - Added 7 normalized white upstream Rnote SVG icons (`pen-selector-rectangle-symbolic`, `pen-selector-single-symbolic`, `pen-selector-intersectingpath-symbolic`, `selection-resize-lock-aspectratio-symbolic`, `selection-select-all-symbolic`, `selection-deselect-all-symbolic`, `selection-invert-color-symbolic` — normalized all selector/selection icons to `#ffffff` for crisp light/dark tinting) and Spanish translations.
  - Wired **Lock Aspect Ratio**, **Select All**, **Deselect All**, **Invert Selection Colors**, atomic batch **Duplicate** / **Delete**, and interactive canvas **corner Resize & right-edge Rotate handles** backed by `UndoCommand::ReplaceStrokesData` single-step undo/redo.
- **Full `.rnote` Image, Text & Export Interoperability (`ink-core`, `ink-ui`):**
  - Added `BitmapImageData`, `VectorImageData`, and `StrokeLayer::Image` in `ink-core`, plus base64 RGBA/BGRA decoding (`base64`) and 6-/9-element affine transform parsing so upstream Rnote `v0.14+` / `v0.15+` `.rnote` files (including `tests/Documento nuevo.rnote` and `tests/fixtures/v0-15-0-test.rnote`) import and render embedded bitmap images, vector SVG images, `textstroke` blocks, `pattern_color`, `border_color`, and chronological draw ordering/layers cleanly.
  - Added `RnoteApp::image_cache` (`egui::TextureHandle` caching for `Color32::from_rgba_premultiplied` bitmaps and `egui_extras::image::load_svg_bytes` SVGs).
  - Implemented `export_rnote_bytes` (`ink-core`) and `RnoteApp::save_rnote_bytes` (`ink-ui`) to write upstream-compatible `.rnote` (`0.15.0`) notebooks directly.

### Changed
- **Native `.rnote` Primary Save Format (`apps/desktop`):** Switched **Save** (in-place when editing `.rnote` or `.inkbook`) and **Save As…** to default to `.rnote` (`<title>.rnote` + `"Rnote Notebooks"` filter), while preserving legacy `.inkbook` read/open backwards compatibility.

### Fixed
- **Multi-Tab Document & PDF Opening (`ink-ui`, `apps/desktop`):** Added `RnoteApp::open_document_in_new_tab` and `RnoteApp::open_pdf_in_new_tab` so opening a `.rnote`, `.inkbook`, or `.pdf` file via the App Menu, Workspace sidebar, or Import PDF opens a new tab (or switches if that path is already open) while keeping all existing open tabs and documents intact.

### Added
- **Coordinate System & Grid Shapes (`ink-core`, `ink-ui`):**
  - Added 4 upstream Rnote Shaper shapes to `ShapeKind`, `ShapeToolMode`, and the Shaper sidebar: `CoordSystem2D` (2D four-quadrant X-Y cross), `QuadrantCoordSystem2D` (1st-quadrant 2D L-axes), `CoordSystem3D` (3D X-Y-Z axes), and `Grid` (uniform table grid).
  - Replaced single-polyline shape assumptions with `ShapeKind::to_polylines()` so multi-axis shapes tessellate cleanly via disjoint `lyon` subpaths without diagonal bridging artifacts and hit-test / lasso-enclose without phantom diagonals.
  - Bundled the 4 corresponding normalized Rnote symbolic SVG icons (`shapebuilder-coordsystem2d-symbolic`, `shapebuilder-quadrantcoordsystem2d-symbolic`, `shapebuilder-coordsystem3d-symbolic`, `shapebuilder-grid-symbolic`), normalized all 8 `shapebuilder-*` SVG icons to white for crisp light/dark theme tinting, and added Spanish `.po`/runtime translations.
- **Desktop File Dialog QA Coverage (`apps/desktop`):**
  - Added 5 automated desktop tests covering `.inkbook` save/reopen round-trips, `.rnote` v0.15 fixture opening, missing/corrupt file error handling, invalid PDF error handling, filename/extension sanitization, and Linux dialog backend setup.

### Changed
- **Default Light-Paper Grid Color (`ink-core`, `ink-ui`):** Updated `Color::DEFAULT_GRID_LIGHT` (used by `PaperConfig::default()` and `toggle_dark_mode()` light-mode reset) to `RGBA(149, 149, 149, 140)`.

### Fixed
- **Desktop Save & Open Dialogs on Linux Wayland / KDE (`apps/desktop`):**
  - Enabled a multi-threaded `tokio` runtime in `DesktopShell` (`target_os = "linux"`) for `rfd::AsyncFileDialog` (`ashpd` / `xdg-portal`) and passed `.set_parent(frame)` so Open/Save/Import dialogs actually launch under XDG Desktop Portal instead of failing silently when no Tokio reactor is active.
  - Added `kdialog` fallback when no XDG Desktop Portal service is registered (avoiding missing `zenity` failures on KDE systems), plus filename sanitization and automatic `.inkbook` extension handling.
- **Libadwaita `PreferencesGroup` & `ActionRow` Sidebar Redesign (`ink-core`, `ink-ui`):**
  - Bundled 10 additional normalized upstream Rnote symbolic SVG icons (`workspacebrowser-symbolic`, `settings-symbolic`, `workspacelistentryicon-folder-symbolic`, `workspacelistentryicon-document-symbolic`, `restore-symbolic`, `stylus-button-primary-symbolic`, `stylus-button-secondary-symbolic`, `mouse-button-secondary-symbolic`, `touch-two-finger-long-press-symbolic`, `keyboard-ctrl-space-shortcut-symbolic` — 49 total SVGs).
  - Expanded left sidebar to `296px` with Libadwaita-style `[Workspace | Settings]` icon+label segmented tabs, rounded `PreferencesGroup` cards with crisp hairline dividers, flush-right `ActionRow` dropdowns (`Language`, `Format`, `Document Layout`, `Pattern`, `Secondary Button`), animated blue Libadwaita toggle switches (`Right-handed Tools`, `Touch Drawing`, `Block Pinch Zoom`, `Show Format Borders`, `Origin Indicator`), interactive `Format Border Color` / `Background Color` / `Pattern Color` swatch pickers, `Pattern Spacing` `[- 32 px +]` stepper, `Page Format` header `Reset Format` (`Icon::Restore` + `PaperConfig::reset_format_defaults`), and `Button Shortcuts` group with `MouseButtonSecondary` icon.
- **Complete Multi-Platform Packaging & Deployment Tooling:**
  - Linux / XDG (`packaging/linux/net.flxzt.rnote_egui.{desktop,metainfo.xml,mime.xml}`) + launcher icons (`packaging/icons/net.flxzt.rnote_egui.svg`, `packaging/icons/rnote-egui.ico`), plus offline Flatpak manifest and builder (`packaging/flatpak/net.flxzt.rnote_egui.yml`, `build-flatpak.sh`).
  - Windows standalone Inno Setup script (`packaging/windows/rnote-egui.iss`) with zero GTK/Poppler DLL dependencies and `.inkbook`/`.rnote` Explorer associations, plus `[[bin]] name = "rnote-egui"` in `apps/desktop/Cargo.toml`.
  - macOS `.app` + `.dmg` builder (`packaging/macos/{Info.plist,build-dmg.sh}`), iPadOS/iOS `XcodeGen` host project (`apps/ios/xcode-host/{project.yml,Info.plist,build-ios.sh}`), and Android `GameActivity` Gradle/Kotlin packaging (`apps/android/android-host/{settings.gradle.kts,gradle.properties,res/values/strings.xml,build-android.sh}`).
  - Added `just check-packaging`, `just package-linux`, `.github/workflows/release.yml`, and XDG/`yamllint`/`typos`/packaging checks in `.github/workflows/ci.yml`.
- **Comprehensive Documentation (`README.md`, `docs/`):**
  - Added [`docs/building-and-running.md`](docs/building-and-running.md), [`docs/packaging-and-deployment.md`](docs/packaging-and-deployment.md), [`docs/architecture-and-interop.md`](docs/architecture-and-interop.md), and [`docs/user-guide.md`](docs/user-guide.md), and expanded [`README.md`](README.md) & [`docs/showcase.md`](docs/showcase.md).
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
- **Settings Persistence Across Tabs, New Documents & Restarts (`crates/ink-ui`, `apps/desktop`):** Added `AppPreferences` JSON persistence (`$XDG_CONFIG_HOME/rnote-egui/settings.json` / `%APPDATA%\rnote-egui\settings.json`) and synced `RnoteApp::default_paper` whenever settings change so custom grid line colors (`grid_color`), patterns, spacing, page formats, backgrounds, dark mode, localization, and tool/touch preferences persist across app launches and carry automatically into `+` New Tab and App Menu → New Document (`RnoteApp::new_document`). Also isolated `adw_color_swatch_button` popup/HSVA cache IDs cleanly with `push_id`.
- **Natural Smooth & Anti-Aliased Ink Rendering (`crates/ink-core`, `crates/ink-ui`, `apps/desktop`):** Upgraded `Stroke::smoothed_points` to apply two denoising passes plus Catmull-Rom curve subdivision, increased `ShapeKind::Ellipse` sampling to 64 segments, added rounded semicircular ribbon start/end caps with `FillRule::NonZero` (eliminating tight-curve pinholes) and a zoom-invariant `0.75 px` sub-pixel anti-aliasing feathering skirt in `StrokeMeshCache`, and enabled `4x` MSAA (`multisampling: 4`) in `apps/desktop`.
- **Linux Wayland Hardware Stylus (`apps/desktop/src/wayland_tablet.rs`):** Added native `zwp_tablet_manager_v2` support sharing `eframe`'s `wl_display` / `wl_surface` so Wacom/USI/AES pens (tested on Lenovo Yoga Gen 2 `Wacom HID 5285 Pen`) paint with pressure, tilt, hardware eraser tip, barrel button shortcuts (`SecondaryButtonAction`), and tap UI buttons cleanly on Wayland compositors (KDE KWin, GNOME, Sway).
- **Stylus Tool Parity & Touch Navigation (`crates/ink-ui`):** Extended `apply_stylus_envelope` to support all canvas tools (`Pen`, `Shape`, `Typewriter`, `Eraser`, `Lasso`, `Tools`) while guarding against strokes originating on floating overlays or toolbars. Fixed `handle_canvas_pointer` to track live `Event::Touch` fingers and `multi_touch()` gestures: 2-finger pinch/drag now always pans & zooms across pages cleanly (canceling any partial finger-1 stroke even when `Touch Drawing` is enabled), while 1-finger touch pans when `Touch Drawing` is OFF and draws when `Touch Drawing` is ON, with palm rejection whenever a stylus is active.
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
