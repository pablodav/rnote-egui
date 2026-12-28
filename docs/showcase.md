# `rnote-egui` Showcase & Automated Test Status

> **Respectful Tribute & License Notice**
>
> This project is licensed under **GNU GPL v3.0 or later** ([`LICENSE`](../LICENSE)) — the exact same license as the original [**Rnote**](https://github.com/flxzt/rnote) project ([rnote.flxzt.net](https://rnote.flxzt.net)).
>
> I started this repository purely because I love the original **Rnote** and wanted to explore having an Rnote-style infinite-canvas note-taking app running natively on **iPadOS and Android tablets** as well as Desktop. I deeply recognize and thank the original Rnote authors and contributors ([`CREDITS.md`](../CREDITS.md)), and nothing here is intended to compete with or act against the original project.
>
> **AI & End-User Transparency:** Everything in this repository has been built through AI-assisted ("vibe coding") workflows. I evaluate the app from an **end-user perspective** and cannot personally review every line of Rust code from a deep technical perspective. To keep quality high and catch regressions early, every commit is guarded by Rust's compiler, strict Clippy lints, `cargo-deny`, automated unit/property tests, headless `wgpu` visual screenshot tests, and an autonomous QA reviewer checklist.

---

## Visual Proof: Headless `wgpu` Test Screenshots

All screenshots below are **automatically rendered by the test suite** (`crates/ink-ui/tests/screenshots.rs`) via `egui_kittest` + `wgpu` and verified on every `just test` run to catch visual regressions.

### 1. Overview Mode — Rnote-Style Tabs, Images, Text & Imported `.rnote` Notes
*Libadwaita-inspired HeaderBar (`overview`), multi-tab strip, top-center Color Picker pill, left vertical Pen Options pill, bottom-center SVG Pen Picker pill, green `(0, 0)` origin `×`, and full upstream `tests/fixtures/v0-15-0-test.rnote` fidelity (freehand ink, highlighter, `textstroke`, `vectorimage` SVG, and `bitmapimage`).*

![Overview Light Mode](screenshots/01_light_square_grid_ink.png)

### 2. Dark Theme & Full Selector Sidebar (`lecture_note_1`)
*Dark Adwaita theme, square grid page, geometric shapes & strokes inside Rnote-style blue selection box with interactive corner resize handles + right-edge rotation handle, and full right-edge Selector options pill (`Polygon`, `Rectangle`, `Single`, `Intersecting Path`, `Lock Aspect Ratio`, `Select All`, `Deselect All`, `Invert Selection Colors`, `Duplicate`, and `Delete`).*

![Dark Selection Mode](screenshots/02_dark_dot_grid_ink.png)

### 3. Focus Mode, Lined Page & Split Eraser (`lecture_note_2`)
*Focus Mode hides tabs and floating overlays for distraction-free writing on a lined A4 page, demonstrating `erase_at` splitting a stroke cleanly in two.*

![Focus Mode Lined Canvas](screenshots/03_lined_zoomed_canvas.png)

### 4. Collapsible Libadwaita Document Settings Sidebar, Coordinate Shapes, Typewriter & Isometric Grid (`document_settings`)
*Left Libadwaita-styled Document Settings sidebar (`PreferencesGroup` cards + `ActionRow` controls) alongside an isometric-grid A4 page featuring the **8-tool Shaper sidebar** (`Line`, `Rectangle`, `Ellipse`, `Arrow`, `CoordSystem2D` 2D X-Y cross, `QuadrantCoordSystem2D`, `CoordSystem3D`, `Grid`), a rendered 2D X-Y coordinate cross, a filled translucent ellipse, Typewriter text, and Textured brush stroke.*

![Document Settings Sidebar](screenshots/04_isometric_a4_lasso_selection.png)

### 5. Multi-Page PDF Study Mode (`pdf_annotation`)
*PDF textbook page rendered via `PdfProvider` + `PdfTextureCache` with highlighter and arrow annotations and sidebar `Page 1 / 3` navigation.*

![PDF Study Mode](screenshots/05_pdf_study_mode.png)

### 6. Semi-Infinite A4 Layout & Settings Tab (`semi_infinite_a4`)
*Left Sidebar open on the **Settings** tab (`General`, `Page Format` A4/A3/A5/A6/A2/US Letter/Legal/Custom + `Portrait`/`Landscape` + `Reset Format`, `Document` with **Semi-Infinite** / `Continuous` / `Fixed Size` / `Infinite` layouts, `Show Format Borders`, color swatches, `Pattern`, and `Pattern Spacing` stepper) with an endless Semi-Infinite A4 lined sheet showing tiled page borders anchored at `(0, 0)`.*

![Semi-Infinite A4 Settings Tab](screenshots/06_semi_infinite_a4_settings.png)

### 7. Workspace Sidebar Tab & Notebook Browser (`01-limits`)
*Left Sidebar switched to the **Workspace** tab displaying `Workspace Directory` (`Open Folder…` / `Refresh`) and clickable `.inkbook`, `.rnote`, and `.pdf` notebooks beside a Semi-Infinite A4 square-grid sheet.*

![Workspace Sidebar Tab](screenshots/07_workspace_sidebar_tab.png)

### 8. Multi-Language Translations & Spanish UI Parity (`Documento nuevo` / `Configuración`)
*Live gettext `.po` translation support reusing 36 upstream Rnote community catalogs (`English`, `Español`, `Deutsch`, `Français`, `Português (BR)`, `日本語`, `中文`, etc.) with automatic system locale detection and runtime language switcher (`Idioma: Español`), showing `Área de trabajo` / `Configuración`, `Formato de la página`, `Semiinfinito`, `Invertir colores`, and `Botón secundario`.*

![Spanish i18n Settings](screenshots/08_spanish_i18n_settings.png)

---

## What Currently Works & Is Verified by Automated Tests

| Milestone / Area | Implemented & Verified Behavior | Automated Test Coverage |
| :--- | :--- | :--- |
| **Pure-Rust Engine (`ink-core`)** | `Stroke` multi-pass denoising & Catmull-Rom curve subdivision, `BrushPreset` (`FountainPen`, `Fineliner`, `Highlighter`, `Textured`), `ShapeKind` (`Line`, `Rectangle`, `Ellipse`, `Arrow`, `CoordSystem2D` X-Y cross, `QuadrantCoordSystem2D`, `CoordSystem3D`, `Grid` via disjoint `to_polylines()` + optional `fill_color`), `BitmapImageData` & `VectorImageData` (`StrokeLayer::Image`), Selector queries (`select_in_rect`, `select_at_point`, `select_intersecting_path`, `all_stroke_keys`) + `scale_from` / `rotate_around` / `invert_selection_brightness` + `UndoCommand::ReplaceStrokesData`, default light grid color `RGBA(149, 149, 149, 140)`, inline Typewriter `Stroke::new_text`, `DocumentLayout` (`SemiInfinite`, `ContinuousVerticalPages`, `FixedSize`, `Infinite`), `PageFormat` (`A4`, `A3`, `A5`, `A6`, `A2`, `US Letter`, `US Legal`, `Custom` + `Portrait`/`Landscape`), `Document::clear` & `insert_vertical_space`, `rstar` `SpatialIndex`, `Document` undo/redo, native `.rnote` v0.15 `export_rnote_bytes` + v0.14/v0.15 `import_rnote_bytes` (plus legacy `.inkbook` support) | 31 pure-core tests (`ink-core`, incl. `hayro-pdf`, `proptest`, `tests/fixtures/v0-15-0-test.rnote`, `tests/Documento nuevo.rnote`, and `export_rnote_bytes` round-trip) |
| **Rnote-Style UI, Persistence, i18n, Settings Tabs & File I/O (`ink-ui`, `apps/desktop`)** | HeaderBar (`Save`, `CanvasMenu`, `MiscMenu`), closeable multi-tab strip preserving existing open tabs when opening new `.rnote`/`.inkbook`/`.pdf` files (`open_document_in_new_tab`, `open_pdf_in_new_tab`), GPU `image_cache` for bitmap & SVG vector images, Focus Mode, `296px` Libadwaita-styled Left Sidebar (`PreferencesGroup` + `ActionRow` + **Workspace** & **Settings** icon tabs), tiled `Semi-Infinite` page borders, persistent `AppPreferences` JSON config, pure-Rust `.po` i18n runtime (36 Rnote language catalogs), Color Picker pill + `FillColor` + RGBA Color Wheel, 6-tool SVG PenPicker + 8-shape Shaper sidebar + 4-mode / 6-action Selector (`Rectangle`, `Polygon`, `Single`, `Intersecting Path`, corner resize + rotate handles, `Lock Aspect Ratio`, `Select All`, `Deselect All`, `Invert Selection Colors`, `Duplicate`, `Delete`), native `.rnote` Save / Save As dialogs via Tokio-backed `rfd` XDG Portal + `kdialog` fallback | 28 `ink-ui` unit & `egui_kittest` tests + 5 `desktop` multi-tab & `.rnote`/PDF I/O tests |
| **GPU Mesh Tessellation & Sub-Pixel AA** | Multi-pass Catmull-Rom curve smoothing + semicircular ribbon caps + `FillRule::NonZero` + zoom-invariant `0.75 px` translucent AA feathering skirt via `lyon` + world-space `StrokeMeshCache` + `4x` desktop MSAA | `tessellated_mesh_has_valid_indices_and_finite_vertices`, `tessellated_single_point_dot_has_valid_mesh`, `tessellated_shapes_produce_valid_meshes`, `filled_shapes_and_textured_brush_produce_valid_meshes`, `ribbon_aa_skirt_has_transparent_fringe_and_fineliner_smoothing`, `empty_stroke_tessellates_to_empty_mesh`, `stroke_mesh_cache_reuses_and_transforms_vertices` |
| **Input, Palm Rejection & Tablet Bridges** | Stylus vs. 1/2-finger touch pan/zoom routing (`Touch Drawing` toggle + palm rejection), 240Hz `StylusEventQueue`, Linux Wayland `zwp_tablet_manager_v2` bridge (`apps/desktop/src/wayland_tablet.rs`), iPadOS C-ABI + `PDFKit` (`apps/ios/xcode-host/`) & Android `GameActivity` S-Pen/USI + `hayro` (`apps/android/android-host/`) | `palm_touch_is_rejected_while_stylus_is_active`, `touch_drawing_and_pinch_block_flags_control_routing`, `stylus_queue_buffers_and_drains_in_order`, `ios_stylus_samples_commit_stroke_headlessly`, `two_finger_touch_pans_and_zooms_without_painting`, `one_finger_touch_respects_touch_drawing_toggle`, `stylus_supports_shapes_eraser_barrel_and_ui_bounds`, `ffi_stylus_push_is_queued_for_app`, `ios_pdf_provider_invokes_callback`, `ios_pdf_provider_reports_out_of_bounds_and_callback_failure`, `android_stylus_and_touch_events_queue_cleanly`, `android_app_rejects_invalid_pdf_gracefully` |
| **PDF Study Mode (`hayro` + `PdfTextureCache`)** | Quantized zoom-bucket texture cache with distance/LRU eviction + pure-Rust `hayro` PDF rasterization (shared by Desktop & Android) | `zoom_buckets_quantize_smoothly`, `cache_evicts_distant_pages_and_respects_budget`, `hayro_renders_minimal_pdf_page_to_rgba`, `hayro_reports_out_of_bounds_and_zero_dimensions` |
| **Packaging & Release Automation** | XDG `.desktop` + `metainfo.xml` + `.mime.xml` (`net.flxzt.rnote_egui`), Flatpak builder + YAML manifest, Windows Inno Setup (`rnote-egui.iss`), macOS `.app`/`.dmg` builder, iPadOS `XcodeGen` (`project.yml` + `Info.plist`), Android `GameActivity` Gradle/Kotlin (`build-android.sh`), GitHub Actions CI + Release workflow | `just check-packaging` (`desktop-file-validate`, `appstreamcli validate --no-net`, XML/plist/Android schema check, `yamllint`) |
| **Visual Regression Suite** | 8 full-window `wgpu` screenshots generated and pixel-verified headlessly (including **Settings**, **Workspace**, **Semi-Infinite A4**, and **Spanish i18n**) | `crates/ink-ui/tests/screenshots.rs` (8 tests) |

---

## Documentation Guides

- [**Building & Running Guide**](building-and-running.md)
- [**Multi-Platform Packaging & Deployment Guide**](packaging-and-deployment.md)
- [**Architecture & `.rnote` Interoperability**](architecture-and-interop.md)
- [**User Guide & Shortcuts**](user-guide.md)

## Reproduce Locally

```bash
just fmt-check         # Check formatting
just lint              # Clippy (-D warnings), typos, yamllint
just test              # Run all unit, property, headless UI, PDF, FFI, and screenshot tests
just deny              # Verify licenses, advisories, and banned crates
just check-packaging   # Validate Desktop, AppStream, Flatpak, Apple, and Android metadata
just build             # Build desktop binary (supports .inkbook, .rnote, and .pdf CLI args)
just check-ios         # Verify aarch64-apple-ios compilation
just check-android     # Verify aarch64-linux-android compilation
```
