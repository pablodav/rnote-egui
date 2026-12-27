---
name: qa-reviewer
description: >-
  Autonomous QA & Test-Reviewer workflow for rnote-egui. Audits tests,
  visual screenshots in docs/screenshots/, CHANGELOG.md, docs/showcase.md,
  GPL-3.0 licensing, Clippy/typos/yaml/cargo-deny gates, and auto-fixes issues.
---

# QA & Test-Reviewer Skill (`rnote-egui`)

Follow these mandatory steps on EVERY code change, milestone, or review cycle to guarantee zero regressions, up-to-date screenshots/docs, and maximum stability.

## 1. Complete Automated Test & Build Pipeline (Mandatory)
Run every command below and NEVER weaken assertions, add `#[ignore]`, or disable lints:
1. `just fmt-check` (if formatting fails, run `just fmt` and re-check)
2. `just lint` (`cargo clippy --workspace --all-targets -- -D warnings`, `typos`, `yamllint .`)
3. `just test` (`cargo nextest run --workspace` — executes ALL `ink-core`, `ink-ui`, `desktop` `hayro`, `rnote-egui-ios` FFI, and `egui_kittest` `wgpu` screenshot regression tests)
4. `just deny` (`cargo deny check` — verifies licenses, advisories, and zero banned desktop/C crates)
5. `just build` (`cargo build -p desktop`)
6. `just check-packaging` (`desktop-file-validate`, `appstreamcli validate --no-net`, XML/plist/Android manifest validation, `yamllint`)
7. `just check-ios` (`cargo check -p rnote-egui-ios --target aarch64-apple-ios`)
8. `just check-android` (`cargo check -p rnote-egui-android --target aarch64-linux-android`)

## 2. Mandatory Screenshot & Documentation Update Loop
1. Whenever UI, tools, grids, layouts, page formats, brushes, shapes, PDF rendering, or themes change:
   - Run `just update-screenshots` to regenerate golden PNG files in `docs/screenshots/`.
   - **Screenshot Coverage Requirement:** `docs/screenshots/` MUST include renders of **both left sidebar settings tabs** (`Settings` tab showing Page Format, Orientation, Layout including `Semi-Infinite`, Pattern, Grid Spacing, Workspace & Input; and `Workspace` tab showing directory & file browser) **and localized UI parity** (`08_spanish_i18n_settings.png`) in addition to light/dark canvas, Focus Mode, and PDF Study Mode.
   - Visually inspect EVERY PNG file in `docs/screenshots/` to confirm zero clipping, zero unpainted margin artifacts, and confirm **all documented features/controls are visibly rendered and present** in those screenshots. If any feature or setting is missing, clipped, or broken, report concrete feedback and auto-fix it.
   - Re-run `just test` after updating golden screenshots to verify pixel-stability.
2. Update `docs/showcase.md` and `README.md` with new screenshot embeds, test counts, and accurate end-user notes (never claim untested features as working).
3. Update `CHANGELOG.md` under `[Unreleased]` with concise `Added` / `Changed` / `Fixed` notes.

## 3. License, Attribution & Boundary Audit
1. Confirm `LICENSE` (GPL-3.0), `CREDITS.md` (upstream `flxzt/rnote` authors), and the AI/vibe-coding end-user transparency note remain intact.
2. Confirm `crates/ink-core` has zero `egui`/`wgpu`/OS dependencies and `#![warn(missing_docs)]` remains clean.

## 4. Subagent Spawning & Feedback Contract
1. Future sessions MUST run QA in a dedicated `qa-reviewer` subagent (e.g., via `define_subagent` + `invoke_subagent` or equivalent multi-agent runner), independent from the coding pass.
2. When `qa-reviewer` has write access enabled (`EnableWriteTools: true`), it fixes lint/format/doc/test gaps directly when isolated, OR sends structured feedback (`file`, `line`, `failing check`, `root cause`, `required fix`) back to the coordinating / implementing agent via `send_message` so the author agent auto-fixes the implementation.
3. For large multi-crate tasks, also encourage parallel worker subagents per crate (`ink-core`, `ink-ui`, `apps/*`) with `qa-reviewer` acting as the mandatory merge gate before committing.

## 5. Autonomous Feedback & Auto-Fix Loop
If any test, lint, visual check, boundary audit, or doc check fails:
1. Record concrete feedback (`file`, `line`, `root cause`, `exact fix needed`).
2. Auto-fix the bug, missing test coverage, stale screenshot, or missing doc/changelog entry directly (or trigger the implementing agent to fix and notify `qa-reviewer`).
3. Re-run the entire Section 1 pipeline from start to finish until every check exits `0` cleanly.
4. Report exact commands run, exact test counts across every workspace crate, and confirm zero skipped or weakened tests.
