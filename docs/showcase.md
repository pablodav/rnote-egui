# `rnote-egui` Showcase & Automated Test Status

> **Respectful Tribute & License Notice**
>
> This project is licensed under **GNU GPL v3.0 or later** ([`LICENSE`](../LICENSE)) — the exact same license as the original [**Rnote**](https://github.com/flxzt/rnote) project ([rnote.flxzt.net](https://rnote.flxzt.net)).
>
> I started this repository purely because I love the original **Rnote** and wanted to explore having an Rnote-style infinite-canvas note-taking app running natively on **iPadOS** as well as Desktop. I deeply recognize and thank the original Rnote authors and contributors ([`CREDITS.md`](../CREDITS.md)), and nothing here is intended to compete with or act against the original project.
>
> **AI & End-User Transparency:** Everything in this repository has been built through AI-assisted ("vibe coding") workflows. I evaluate the app from an **end-user perspective** and cannot personally review every line of Rust code from a deep technical perspective. To keep quality high and catch regressions early, every commit is guarded by Rust's compiler, strict Clippy lints, `cargo-deny`, automated unit/property tests, headless `wgpu` visual screenshot tests, and an autonomous QA reviewer checklist.

---

## Visual Proof: Headless `wgpu` Test Screenshots

All screenshots below are **automatically rendered by the test suite** (`crates/ink-ui/tests/screenshots.rs`) via `egui_kittest` + `wgpu` and verified on every `just test` run to catch visual regressions.

### 1. Light Paper, Square Grid & Layered Ink (`100%`)
*Fountain pen, semi-transparent highlighter layered beneath ink, fineliner, floating top toolbar, and bottom-right zoom/grid HUD.*

![Light Square Grid Ink](screenshots/01_light_square_grid_ink.png)

### 2. Dark Paper Mode & Dot Grid (`100%`)
*Dark-mode paper background with adaptive dot grid and dark floating HUDs.*

![Dark Dot Grid Ink](screenshots/02_dark_dot_grid_ink.png)

### 3. Lined Paper & Zoomed Canvas (`175%`)
*Camera zoomed to 175% with lined paper and active tool selection (`Eraser`).*

![Lined Zoomed Canvas](screenshots/03_lined_zoomed_canvas.png)

---

## What Currently Works & Is Verified by Automated Tests

| Area | Implemented & Verified Behavior | Automated Test Coverage |
| :--- | :--- | :--- |
| **Pure-Rust Engine (`ink-core`)** | `Stroke`, `StrokePoint` (clamped pressure), `rstar` `SpatialIndex`, `Document` undo/redo stacks, `PdfProvider` layout helper, gzipped JSON `.inkbook` save/load + `.rnote` header probe | Unit tests + `proptest` property tests in `crates/ink-core` |
| **Infinite Canvas (`ink-ui`)** | Cursor-anchored zoom (`10%`–`800%`), pan, adaptive grid LOD (`Blank`, `Lined`, `Square`, `Dots`) | `screen_world_round_trip_and_cursor_anchor` |
| **GPU Mesh Tessellation** | `lyon` stroke tessellation into `egui::Mesh` (single-point dots & multi-point rounded strokes) | `tessellated_mesh_has_valid_indices_and_finite_vertices`, `tessellated_single_point_dot_has_valid_mesh` |
| **Input & Palm Rejection** | Stylus/Mouse routed to active tool; finger/palm touch suppressed while stylus active; two-finger pan/zoom | `palm_touch_is_rejected_while_stylus_is_active` |
| **Floating HUD & Themes** | Canvas-first `CentralPanel`, floating top tool pill, bottom-right zoom/grid HUD, light & dark visuals | Headless `egui_kittest` interaction tests + 3 `wgpu` visual regression screenshots |
| **Multi-Platform Compilation** | Desktop (`eframe` + `wgpu`) binary & iPadOS `aarch64-apple-ios` `staticlib` target | `just build`, `just check-ios`, and multi-OS GitHub Actions CI |

> For upcoming Rnote feature-parity work (modeled fountain pens, stroke-splitting eraser, lasso selection, shapes, full `.rnote` import/export, `hayro` + `PDFKit` textbook mode, and iPadOS Xcode host), see [`CHANGELOG.md`](../CHANGELOG.md).

---

## Reproduce Locally

```bash
just fmt-check   # Check formatting
just lint        # Clippy (-D warnings), typos, yamllint
just test        # Run all unit, property, headless UI, and screenshot regression tests
just deny        # Verify licenses, advisories, and banned crates
just build       # Build desktop binary
just check-ios   # Verify aarch64-apple-ios compilation
```
