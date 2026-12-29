# AGENTS.md — AI & Contributor Engineering Guide (`rnote-egui`)

This repository is an experimental, AI-assisted ("vibe-coded") multi-platform rewrite of **Rnote** in **Rust + `egui`/`eframe` (`wgpu`)**, targeting **Linux, macOS, Windows, iPadOS, and Android tablets**.

> **Project Ethos & Transparency:**
> This project exists out of appreciation for the original [`flxzt/rnote`](https://github.com/flxzt/rnote) to explore running an Rnote-style workflow on iPadOS and Android tablets as well as Desktop. It uses the exact same **`GPL-3.0-or-later`** license and credits all original Rnote authors in `CREDITS.md`. Because the repository maintainer directs development via AI and evaluates behavior from an end-user perspective rather than manual line-by-line code review, **strict automated testing, upstream visual/feature parity, non-stub packaging checks, pins currency audits, and autonomous QA agent review are mandatory on every change**.

## 1. Architecture & Strict Crate Boundaries

```text
apps/desktop (eframe + wgpu + hayro)   apps/ios (CAMetalLayer + egui-wgpu + hayro/PDFKit)   apps/android (GameActivity + wgpu + hayro)
         \                                      |                                                          /
          v                                     v                                                         v
                  crates/ink-ui (egui widgets, theme, tessellation, pdf_cache, input, i18n, persistence)
                                                |
                                                v
                  crates/ink-core (100% pure Rust: geometry, rstar, undo/redo, .rnote/.inkbook, hayro/PdfProvider)
```

- **`crates/ink-core` (Pure Rust Engine):**
  - **NEVER** import `egui`, `eframe`, `wgpu`, or OS/windowing libraries.
  - Must compile cleanly on Linux, macOS, Windows, `aarch64-apple-ios`, and `aarch64-linux-android`.
  - `#![warn(missing_docs)]` is enabled: document all public types, traits, and methods.
  - Primary storage is upstream-compatible `.rnote` (v0.15 read/write, including embedded bitmap/vector SVG images, text strokes, layouts, and colors), while `.inkbook` remains readable for compatibility. Default light-paper grid color is `RGBA(149, 149, 149, 140)`.
- **`crates/ink-ui` (Shared GUI, Mesh Tessellation, Persistence & Input):**
  - Owns Libadwaita-inspired UI chrome, `CanvasTransform`, `lyon` `StrokeMeshCache`, `PdfTextureCache`, pure-Rust `.po` i18n (`36` bundled upstream Rnote locales), `AppPreferences` JSON persistence across tabs/new documents/restarts, and `StylusEventQueue`.
  - Keep stylus drawing (`PointerSource::Stylus`) decoupled from 1/2-finger navigation (`Event::Touch` / `RoutedAction::PanZoom`) so palm rejection and two-finger pinch/pan never clash with `Touch Drawing`.
  - Normalize symbolic SVG icons to `#ffffff` for light/dark theme tinting, avoid expanding centered layouts (`centered_and_justified`) inside `ScrollArea` (use `top_down_justified` so lower buttons never collapse or vanish), and set `MissingGlyphPolicy::Tofu`.
- **`apps/desktop`, `apps/ios` & `apps/android` (Thin Runners — No Stubs):**
  - **`apps/desktop`:** `eframe` + `wgpu` (`4x` MSAA), Linux Wayland `zwp_tablet_manager_v2`, Tokio-backed `rfd` portal dialogs + `kdialog` fallback.
  - **`apps/ios`:** `wgpu` Metal `CoreAnimationLayer` + `egui-wgpu` (`4x` MSAA) + ProMotion `CADisplayLink`, 240 Hz coalesced Apple Pencil + finger `UITouch` routing, `UILaunchScreen`, and iPadOS **Files** (`UIDocumentPickerViewController` + `hayro-pdf`). **Never ship an unlinked staticlib stub** (`build-ios.sh` and `release.yml` enforce `>= 5 MiB` on the archived executable).
  - **`apps/android`:** `GameActivity` (`--no-default-features --features game-activity`) + S-Pen/USI JNI + `hayro`.
  - **NEVER** place drawing math, undo/redo logic, or document state inside `apps/`.

## 2. Forbidden Crates & Patterns

- **Banned dependencies** (enforced by `deny.toml`): `gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, `librsvg`.
- **Rendering backend:** Always use `wgpu` (`eframe` / `egui-wgpu`, disable `glow`/OpenGL).
- **Error handling & logging:** Use `thiserror` in `ink-core`, `anyhow` in `apps/*`/tests. Zero `.unwrap()`, `.expect()`, or `panic!()` in non-test production code. Use `tracing`, never `println!` in library crates.

## 3. Upstream Parity, End-to-End Flow & Pins Discipline

Apply the companion skills (`reference-ui-parity-audit`, `multiplatform-shipping-and-qa`, `pins-check-and-modernize`, plus repo `qa-reviewer` and `vibe-coding-bootstrap` for clean rebuilds):

1. **Full Reference Parity Before Coding UI:** Whenever implementing or adjusting Rnote features, check upstream UI structure, icons, sidebar tabs (`Settings` and `Workspace`), all selector modes (`Rectangle`, `Polygon`, `Single`, `IntersectingPath` + resize/rotate handles & selection actions), all 8 shapes (`CoordSystem*`, `Grid`, etc.), page formats (`A6`–`A2`, `US Letter`, `US Legal`, `Custom`, `Semi-Infinite`), and `.po` translations. Never replace expected controls with simplified text stubs.
2. **Real User-Flow & Fixture Verification:**
   - Test opening real `.rnote` fixtures (including `tests/fixtures/v0-15-0-test.rnote` and `tests/Documento nuevo.rnote` with bitmap/vector images) in new tabs without clobbering existing tabs (`open_document_in_new_tab`), plus `.rnote` save/export round-trips.
   - Verify `AppPreferences` persistence across new tabs, `New Document`, and app restarts.
   - Verify OS dialogs/pickers, stylus pressure/barrel/UI-tap hits, and two-finger pan/zoom over `Touch Drawing`.
3. **Mandatory Periodic & Pre-Release Pins Check (`pins-check-and-modernize`):**
   - Keep Cargo crates & MSRV current and `deny.toml` advisories clean (`advisories.ignore = []` whenever upstream patches exist).
   - Keep GitHub Actions majors (off deprecated Node.js 20), Freedesktop Flatpak SDK (`26.08`+), Android LTS (`JDK 21`, `NDK r30 LTS`, `AGP`, `Gradle`, `androidx`), and supported Apple/macOS runner labels updated.
   - Re-run `just package-flatpak` and `just update-screenshots` after SDK/UI toolkit upgrades.
4. **Honest Platform Verification Reporting:** Explicitly distinguish **user/device-verified platforms** (currently Linux and Windows) from **CI/cross-compiled/archived builds** (macOS, Android APK, iPadOS IPA awaiting on-device hardware testing). Never claim runtime hardware verification where only compilation/packaging ran.

## 4. Mandatory Documentation, Changelog & Screenshot Rules

Every AI session modifying code or features MUST:
1. Preserve `LICENSE` (`GPL-3.0-or-later`), `CREDITS.md`, and the AI transparency / upstream attribution notices.
2. Update `CHANGELOG.md` under `[Unreleased]` with accurate `Added` / `Changed` / `Fixed` entries.
3. Regenerate `docs/screenshots/*.png` via `just update-screenshots` on any UI, grid, brush, shape, layout, PDF, i18n, or toolkit change, visually inspect all PNG files (both `Settings` and `Workspace` tabs + Spanish locale), and update `docs/showcase.md` / `docs/building-and-running.md` / `docs/packaging-and-deployment.md`.

## 5. Standard Local Commands (`just`)

| Task | Command |
| :--- | :--- |
| Format check | `just fmt-check` |
| Lint (`clippy -D warnings`, `typos`, `yamllint`) | `just lint` |
| Run all workspace + screenshot tests | `just test` |
| Regenerate golden screenshots in `docs/screenshots/` | `just update-screenshots` |
| Fast core unit/property tests | `just test-core` |
| Dependency, advisory & license audit | `just deny` |
| Build desktop binary | `just build` |
| Cross-check iOS (`aarch64-apple-ios`) | `just check-ios` |
| Cross-check Android (`aarch64-linux-android`) | `just check-android` |
| Validate Desktop/Flatpak/Apple/Android metadata | `just check-packaging` |
| Build offline Linux Flatpak bundle | `just package-flatpak` |
| Package Linux tarball | `just package-linux` |
| Launch desktop app | `just run` |

## 6. Mandatory Subagent Orchestration, Feedback & Auto-Fix Loop

1. **Research (`research`) & Worker Subagents:** Survey upstream `../rnote` implementations or multi-crate changes with read-only `research` subagents before big refactors.
2. **Autonomous QA Reviewer (`qa-reviewer` subagent):** On every milestone or code/UI/packaging/pins change, spawn/message a `qa-reviewer` subagent following `.agents/skills/qa-reviewer/SKILL.md` to independently run Section 5 checks, audit `ink-core` purity and zero `.unwrap()`/`.expect()`/`.panic!()` usage, inspect all `docs/screenshots/*.png` (especially `Settings` tab, `Workspace` tab, `08_spanish_i18n_settings.png`, and `ScrollArea` button sizing), verify packaging/`.ipa` size guards, and check docs/`CHANGELOG.md`.
3. **Feedback & Auto-Fix Loop:** Record concrete findings (`file`, `line`, `root cause`, `exact fix`), auto-fix directly or route feedback to implementing agents, and re-run the full verification suite until every check exits `0`. **Never weaken assertions, add `#[ignore]`, or suppress Clippy lints to pass QA.**
