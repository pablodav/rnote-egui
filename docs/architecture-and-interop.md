# Architecture & `.rnote` Interoperability

## 1. Crate Boundaries

```text
+-----------------------+    +----------------------+    +------------------------------+
| apps/desktop          |    | apps/ios             |    | apps/android                 |
| eframe + wgpu + hayro |    | Metal + PDFKit C FFI |    | GameActivity + wgpu + hayro  |
+-----------+-----------+    +-----------+----------+    +--------------+---------------+
            |                            |                              |
            +----------------------------+------------------------------+
                                         |
                                         v
            +-----------------------------------------------------------+
            | crates/ink-ui                                             |
            | Libadwaita-inspired egui UI, SVG icon suite, gettext .po, |
            | CanvasTransform, grids/borders, lyon StrokeMeshCache,     |
            | PdfTextureCache, StylusEventQueue, kittest visual suite   |
            +----------------------------+------------------------------+
                                         |
                                         v
            +-----------------------------------------------------------+
            | crates/ink-core (100% Pure Rust, zero GUI/OS crates)      |
            | Document, PaperConfig, DocumentLayout, PageFormat, Stroke |
            | ShapeKind, BrushPreset, rstar SpatialIndex, Undo/Redo,    |
            | .inkbook + .rnote importer, PdfProvider (+ hayro-pdf)     |
            +-----------------------------------------------------------+
```

1. **`crates/ink-core`** enforces `#![warn(missing_docs)]` and strictly forbids `egui`, `eframe`, `wgpu`, or OS crates (enforced via `deny.toml`).
2. **`crates/ink-ui`** owns the shared Libadwaita-inspired layout, pointer routing (`Stylus` vs multi-touch `PanZoom`), GPU ribbon tessellation (`lyon::FillTessellator`), tile cache (`PdfTextureCache`), and runtime `.po` translation loader (`i18n.rs`).
3. **`apps/*`** are thin platform hosts connecting OS file dialogs (`rfd`), Metal/UIKit Apple Pencil coalesced input (`RnoteMetalViewController.swift`), and Android `GameActivity` (`MainActivity.kt`) into `RnoteApp`.

---

## 2. Document Formats: `.rnote` & `.inkbook`

| Feature | `.rnote` (Upstream Interop) | `.inkbook` (Native Open Format) |
| :--- | :--- | :--- |
| **Container** | Gzip-compressed JSON snapshot (tested up to v0.15) | Semver-checked ZIP archive (`manifest.json` + JSON payload) |
| **Strokes & Pens** | Imports `BrushStroke` (`smooth`, `textured`, `shaper`, highlighter) and color/width metadata | Full round-trip for `FountainPen`, `Fineliner`, `Highlighter`, `Textured`, `ShapeKind` (including `fill_color`), and Typewriter text blocks |
| **Layouts & Paper** | Imports `engine_snapshot.document.config.layout` (`SemiInfinite`, `ContinuousVertical`, `FixedSize`, `Infinite`), `format`, `background`, `pattern`, and spacing | Preserves `PaperConfig` (`layout`, `page_format`, `orientation`, `show_format_borders`, `format_border_color`, `background`, `grid_style`, `grid_spacing`, `grid_color`) |
| **Compatibility** | Non-destructive import — test fixture `crates/ink-core/tests/fixtures/v0-15-0-test.rnote` runs in CI | Forward-compatible `semver::Version` header validation (`StorageError::UnsupportedVersion`) |
