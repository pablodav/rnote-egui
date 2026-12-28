# Architecture & `.rnote` Interoperability

## 1. Crate Boundaries

```text
+-----------------------+    +----------------------+    +------------------------------+
| apps/desktop          |    | apps/ios                   |    | apps/android                 |
| eframe + wgpu + hayro |    | Metal CAMetalLayer + wgpu  |    | GameActivity + wgpu + hayro  |
+-----------+-----------+    +-------------+------------+    +--------------+---------------+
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
            | ShapeKind, BrushPreset, Images/SVG, rstar SpatialIndex,   |
            | Undo/Redo, native .rnote R/W + .inkbook, PdfProvider      |
            +-----------------------------------------------------------+
```

1. **`crates/ink-core`** enforces `#![warn(missing_docs)]` and strictly forbids `egui`, `eframe`, `wgpu`, or OS crates (enforced via `deny.toml`).
2. **`crates/ink-ui`** owns the shared Libadwaita-inspired layout, pointer routing (`Stylus` vs multi-touch `PanZoom`), GPU ribbon tessellation (`lyon::FillTessellator`), tile cache (`PdfTextureCache`), and runtime `.po` translation loader (`i18n.rs`).
3. **`apps/*`** are thin platform hosts connecting OS file dialogs (`rfd`), Metal/UIKit Apple Pencil coalesced input (`RnoteMetalViewController.swift`), and Android `GameActivity` (`MainActivity.kt`) into `RnoteApp`.

---

## 2. Document Formats: `.rnote` (Default) & `.inkbook` (Legacy)

| Feature | `.rnote` (Primary Save & Open Format) | `.inkbook` (Legacy Compatibility Format) |
| :--- | :--- | :--- |
| **Container** | Gzip-compressed JSON `engine_snapshot` (reads v0.14+/v0.15+, writes v0.15.0) | Gzip-compressed JSON (`version` + `document`) |
| **Strokes, Images & Text** | Reads and writes `BrushStroke` (`smooth`, `textured`, highlighter), `ShapeStroke`, `TextStroke`, `BitmapImage` (base64 premultiplied RGBA), and `VectorImage` (SVG) | Full read/open backwards compatibility for older `Inkbook` notebooks |
| **Layouts & Paper** | Preserves `engine_snapshot.document.config.layout` (`SemiInfinite`, `ContinuousVertical`, `FixedSize`, `Infinite`), `format`, `border_color`, `background`, `pattern`, `pattern_color`, and spacing | Preserves `PaperConfig` (`layout`, `page_format`, `orientation`, `show_format_borders`, `format_border_color`, `background`, `grid_style`, `grid_spacing`, `grid_color`) |
| **Compatibility** | Default format for **Save** & **Save As…** — tested with both `tests/fixtures/v0-15-0-test.rnote` and `tests/Documento nuevo.rnote` | Forward-compatible `semver::Version` header validation (`StorageError::UnsupportedVersion`) |
