# AGENTS.md — AI & Contributor Engineering Guide (`rnote-egui`)

This repository is an experimental, AI-assisted ("vibe-coded") multi-platform rewrite of **Rnote** in **Rust + `egui`/`eframe` (`wgpu`)**, targeting **Linux, macOS, Windows, iPadOS, and Android tablets**.

> **Project Ethos & Transparency:**
> This project exists out of appreciation for the original [`flxzt/rnote`](https://github.com/flxzt/rnote) to explore running an Rnote-style workflow on iPadOS as well as Desktop. It uses the exact same **`GPL-3.0-or-later`** license and credits all original Rnote authors in `CREDITS.md`. Because the repository maintainer directs development via AI and evaluates behavior from an end-user perspective rather than manual line-by-line code review, **strict automated testing, linting, visual screenshot verification, and autonomous QA agent review are mandatory on every change**.

## 1. Architecture & Strict Crate Boundaries

```text
apps/desktop (eframe + wgpu + hayro)   apps/ios (Metal + PDFKit)   apps/android (GameActivity + wgpu + hayro)
         \                                      |                                      /
          v                                     v                                     v
                  crates/ink-ui (egui widgets, theme, tessellation, pdf_cache, input)
                                                |
                                                v
                  crates/ink-core (100% pure Rust: geometry, rstar, undo/redo, storage, PdfProvider)
```

- **`crates/ink-core` (Pure Rust Engine):**
  - **NEVER** import `egui`, `eframe`, `wgpu`, or OS/windowing libraries.
  - Must compile cleanly on Linux, macOS, Windows, `aarch64-apple-ios`, and `aarch64-linux-android`.
  - `#![warn(missing_docs)]` is enabled: document all public types, traits, and methods.
- **`crates/ink-ui` (Shared GUI & GPU Mesh Renderer):**
  - Contains `App`, `theme.rs`, `canvas.rs`, `tessellate.rs`, `pdf_cache.rs`, `toolbar.rs`, `input.rs`.
  - Keep stylus drawing (`PointerSource::Stylus`) strictly decoupled from multi-touch navigation (`RoutedAction::PanZoom`) for zero-latency palm rejection.
- **`apps/desktop`, `apps/ios` & `apps/android` (Thin Runners):**
  - Platform entry points, file dialogs, and `PdfProvider` wiring (`hayro` on Desktop/Android, `PDFKit` on iPadOS).
  - **NEVER** place drawing math, undo/redo logic, or document state inside `apps/`.

## 2. Forbidden Crates & Patterns

- **Banned dependencies** (enforced by `deny.toml`): `gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, `librsvg`.
- **Rendering backend:** Always use `eframe` with `wgpu` (disable `glow`/OpenGL) so Metal works natively on iPadOS and Vulkan/DX12/Metal work on Desktop.
- **Error handling:** Use `thiserror` for typed errors in `ink-core`, `anyhow` in `apps/*` and tests. Avoid `.unwrap()`, `.expect()`, and `panic!()` in non-test code (enforced by workspace Clippy lints + `clippy.toml`).
- **Logging:** Use `tracing` (`debug!`, `info!`, `warn!`, `error!`), never `println!` in library crates.

## 3. Mandatory Documentation, Changelog & Screenshot Rules

Every AI session modifying code or features MUST:
1. **License & Attribution:** Keep `LICENSE` (`GPL-3.0-or-later`), `CREDITS.md`, and the AI transparency / upstream attribution notices intact.
2. **Update `CHANGELOG.md`:** Record every user-facing, test, or architectural change under `[Unreleased]` in `CHANGELOG.md`.
3. **Update Screenshots & Showcase Docs:** Whenever UI, canvas rendering, grids, brushes, tools, or themes change:
   - Regenerate verified screenshots in `docs/screenshots/` using `just update-screenshots`.
   - Visually inspect the generated PNG files to confirm there are no layout glitches or blank renders.
   - Update `docs/showcase.md` (and `README.md` if needed) so visitors see what currently works and is tested.

## 4. Standard Local Commands (`just`)

Run these before committing or opening a PR:

| Task | Command |
| :--- | :--- |
| Format check | `just fmt-check` |
| Lint (Clippy + typos + YAML) | `just lint` |
| Run all tests (including screenshot regression) | `just test` |
| Regenerate golden screenshots in `docs/screenshots/` | `just update-screenshots` |
| Fast core unit/property tests | `just test-core` |
| Dependency & license audit | `just deny` |
| Build desktop binary | `just build` |
| iOS cross-compile check | `just check-ios` |
| Android cross-compile check | `just check-android` |
| Launch desktop app | `just run` |

## 5. Mandatory QA & Test-Reviewer Loop

Before declaring any task complete:
1. **`ink-core` changes** must include unit tests (`#[cfg(test)]`) and/or `proptest` invariants covering transforms, `rstar` spatial queries, undo/redo equivalence, or storage round-trips.
2. **`ink-ui` changes** must include tessellation/input unit tests, `egui_kittest` interaction tests, and visual snapshot tests in `crates/ink-ui/tests/screenshots.rs`.
3. **Spawn / Run the QA Reviewer (`.agents/skills/qa-reviewer/SKILL.md`):**
   - Independently run `just fmt-check`, `just lint`, `just test`, `just deny`, `just build`, `just check-ios`, and `just check-android`.
   - Verify `CHANGELOG.md`, `docs/showcase.md`, `docs/screenshots/*.png`, `LICENSE`, and `CREDITS.md` are up to date.
   - Provide feedback and **auto-fix** any failing checks, lints, or stale screenshots/docs before finishing.
   - **Never weaken or skip tests** to make CI pass.
