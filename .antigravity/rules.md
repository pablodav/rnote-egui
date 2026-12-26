# Project Architecture & Agent Rules (`rnote-egui`)

Read `AGENTS.md` at the repository root for full guidelines. Summary of non-negotiable guardrails:

1. **Strict Crate Separation:** `crates/ink-core` is 100% pure Rust (no `egui`, `eframe`, `wgpu`, or OS crates). `crates/ink-ui` holds all `egui` UI, tessellation, and input state. `apps/desktop` and `apps/ios` are thin runners only.
2. **Graphics & Dependencies:** Use `eframe` with `wgpu` only (no `glow`). Never add `gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, or `librsvg`.
3. **PDF Rendering:** Abstract PDF page rasterization behind `ink_core::pdf::PdfProvider` (`hayro` on Desktop, `PDFKit` on iPadOS).
4. **Rnote Aesthetic:** Use canvas-first `CentralPanel` (`Frame::NONE`) with floating `egui::Area` toolbars and custom `theme.rs` visuals — no dense sidebars.
5. **Tests & Quality:** No `.unwrap()`/`.expect()` in non-test code. Every `ink-core` or `ink-ui` feature requires automated tests (`just test` & `just lint`).
