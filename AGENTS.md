# AGENTS.md — AI & Contributor Engineering Guide (`rnote-egui`)

This repository is a multi-platform rewrite of **Rnote** in **Rust + `egui`/`eframe` (`wgpu`)**, targeting **Linux, macOS, Windows, and iPadOS**.

## 1. Architecture & Strict Crate Boundaries

```text
apps/desktop (eframe + wgpu + hayro)   apps/ios (staticlib + Metal + PDFKit)
         \                                      /
          v                                    v
        crates/ink-ui (egui widgets, theme, tessellation, pdf_cache, input)
                       |
                       v
        crates/ink-core (100% pure Rust: geometry, rstar, undo/redo, storage, PdfProvider)
```

- **`crates/ink-core` (Pure Rust Engine):**
  - **NEVER** import `egui`, `eframe`, `wgpu`, or OS/windowing libraries.
  - Must compile cleanly on Linux, macOS, Windows, and `aarch64-apple-ios`.
  - `#![warn(missing_docs)]` is enabled: document all public types, traits, and methods.
- **`crates/ink-ui` (Shared GUI & GPU Mesh Renderer):**
  - Contains `App`, `theme.rs`, `canvas.rs`, `tessellate.rs`, `pdf_cache.rs`, `toolbar.rs`, `input.rs`.
  - Keep stylus drawing (`PointerInput::Stylus`) strictly decoupled from multi-touch navigation (`PointerInput::TouchPanZoom`) for zero-latency palm rejection.
- **`apps/desktop` & `apps/ios` (Thin Runners):**
  - Platform entry points, file dialogs, and `PdfProvider` implementations (`hayro` on Desktop, `PDFKit` on iPadOS).
  - **NEVER** place drawing math, undo/redo logic, or document state inside `apps/`.

## 2. Forbidden Crates & Patterns

- **Banned dependencies** (enforced by `deny.toml`): `gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, `librsvg`.
- **Rendering backend:** Always use `eframe` with `wgpu` (disable `glow`/OpenGL) so Metal works natively on iPadOS and Vulkan/DX12/Metal work on Desktop.
- **Error handling:** Use `thiserror` for typed errors in `ink-core`, `anyhow` in `apps/*` and tests. Avoid `.unwrap()`, `.expect()`, and `panic!()` in non-test code (enforced by workspace Clippy lints).
- **Logging:** Use `tracing` (`debug!`, `info!`, `warn!`, `error!`), never `println!` in library crates.

## 3. File Format & Interoperability

- `ink-core::storage` supports versioned gzipped JSON (`.rnote` wrapper compatibility with `semver` version dispatch + native `.inkbook` snapshots).
- **Rule:** Any change to serialized structs in `ink-core` MUST include a round-trip unit test and must not break loading existing `.rnote` test fixtures.

## 4. Standard Local Commands (`just`)

Run these before committing or opening a PR:

| Task | Command |
| :--- | :--- |
| Format check | `just fmt-check` |
| Lint (Clippy + typos + YAML) | `just lint` |
| Run all tests | `just test` |
| Fast core unit/property tests | `just test-core` |
| Dependency & license audit | `just deny` |
| iOS cross-compile check | `just check-ios` |
| Launch desktop app | `just run` |

## 5. Testing Requirements for All Changes

1. **`ink-core` changes:** Add unit tests (`#[cfg(test)]`) and/or `proptest` invariants covering coordinate transforms, `rstar` spatial queries, undo/redo state equivalence, or storage round-trips.
2. **`ink-ui` changes:**
   - Tessellation changes must assert valid triangle indices (`idx < vertices.len()`) and finite coordinates (no `NaN`/`Inf`).
   - New widgets or toolbars must include headless `egui_kittest` tests verifying interaction state.
   - Input state machine changes must include unit tests for palm rejection and gesture transitions.
3. **Never weaken or skip tests** to make CI pass.
