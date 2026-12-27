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
| Cross-check iOS (`aarch64-apple-ios`) | `just check-ios` |
| Cross-check Android (`aarch64-linux-android`) | `just check-android` |
| Validate Desktop/Flatpak/Apple/Android metadata | `just check-packaging` |
| Package Linux tarball | `just package-linux` |
| Launch desktop app | `just run` |

## 5. Mandatory Subagent Orchestration, Feedback & Auto-Fix Loop

Because changes in this repository are AI-driven and validated from an end-user perspective, single-pass self-checks are **never sufficient**. Future AI sessions MUST operate as an orchestrated multi-agent loop:

### Subagent Roles
1. **Implementing Agent(s) (Primary or delegated worker subagents):** Implement features, engine logic, UI controls, platform bridges, automated unit/UI tests, `CHANGELOG.md`, and `docs/showcase.md` updates inside strict crate boundaries.
2. **Research Subagent (`research`):** Use read-only research subagents when comparing upstream `../rnote` implementations or surveying multiple crates before large refactors.
3. **Autonomous QA & Test Reviewer (`qa-reviewer` subagent):** On EVERY milestone or code/UI change, future AI sessions MUST define/spawn a `qa-reviewer` subagent following `.agents/skills/qa-reviewer/SKILL.md` (using `define_subagent` + `invoke_subagent`, granting `EnableWriteTools: true` when autonomous auto-fixing is desired, or routing fixes back to the implementing agent).

### Closed-Loop Feedback & Auto-Fix Protocol
1. **`ink-core` changes** must include unit tests (`#[cfg(test)]`) and/or `proptest` invariants covering transforms, `rstar` spatial queries, undo/redo equivalence, or storage round-trips.
2. **`ink-ui` changes** must include tessellation/input unit tests, `egui_kittest` interaction tests, and visual snapshot tests in `crates/ink-ui/tests/screenshots.rs`.
3. **Spawn `qa-reviewer` to independently audit everything:**
   - Run `just fmt-check`, `just lint`, `just test`, `just deny`, `just check-packaging`, `just build`, `just check-ios`, and `just check-android`.
   - Audit for zero `.unwrap()` / `.expect()` / `panic!()` in non-test production code and zero banned/UI dependencies in `crates/ink-core`.
   - Visually inspect every generated PNG in `docs/screenshots/` — **including dedicated screenshots of both the `Settings` tab and the `Workspace` tab** — and verify every advertised setting, layout (`Semi-Infinite`, `Continuous`, `Fixed Size`, `Infinite`), page format (`A4`, `A3`, `A5`, `A6`, `US Letter`, `US Legal`, `Custom`), and tool control is present, wired, and unclipped; verify `CHANGELOG.md`, `docs/showcase.md`, `LICENSE`, and `CREDITS.md` match the verified state.
4. **Feedback & Auto-Fix Exchange:**
   - If `qa-reviewer` finds any bug, missing test, Clippy/typos/YAML warning, layout glitch, or stale screenshot/doc, it MUST issue structured feedback (`file`, `line`, `root cause`, `exact required fix`) and either **auto-fix** directly or send that feedback back (`send_message` / structured report) to the implementing agent to fix immediately.
   - Re-run the full QA pipeline from start to finish after every auto-fix until **every check exits `0` with zero failures**.
   - **Never weaken assertions, delete failing tests, add `#[ignore]`, or suppress Clippy lints** to pass QA.
