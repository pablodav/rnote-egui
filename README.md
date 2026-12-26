# `rnote-egui`

Multi-platform infinite-canvas handwriting and PDF study notebook in **Rust + `egui`/`eframe` (`wgpu`)**, targeting **Linux, macOS, Windows, and iPadOS**.

## Workspace Layout
- `crates/ink-core`: Pure Rust engine (strokes, `rstar` spatial index, undo/redo, `.rnote`/`.inkbook` storage, `PdfProvider` trait).
- `crates/ink-ui`: Shared `egui` UI, `CanvasTransform`, infinite adaptive grids, `kurbo`/`lyon` tessellation, input state machine.
- `apps/desktop`: Native desktop runner (`eframe` + `wgpu` + `hayro` PDF).
- `apps/ios`: iPadOS `staticlib` target (`aarch64-apple-ios`).

## Quick Start
```bash
just test       # Run all unit, property, and headless UI tests
just lint       # Run cargo clippy, typos, and yamllint
just run        # Launch desktop app
```

See [AGENTS.md](AGENTS.md) for architecture rules, coding standards, and AI maintenance guidelines.
