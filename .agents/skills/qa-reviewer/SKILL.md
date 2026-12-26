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
6. `just check-ios` (`cargo check -p rnote-egui-ios --target aarch64-apple-ios`)
7. `just check-android` (`cargo check -p rnote-egui-android --target aarch64-linux-android`)

## 2. Mandatory Screenshot & Documentation Update Loop
1. Whenever UI, tools, grids, brushes, shapes, PDF rendering, or themes change:
   - Run `just update-screenshots` to regenerate golden PNG files in `docs/screenshots/`.
   - Visually inspect EVERY PNG file in `docs/screenshots/` to confirm zero clipping, blank frames, or visual glitches.
   - Re-run `just test` after updating golden screenshots to verify pixel-stability.
2. Update `docs/showcase.md` and `README.md` with new screenshot embeds, test counts, and accurate end-user notes (never claim untested features as working).
3. Update `CHANGELOG.md` under `[Unreleased]` with concise `Added` / `Changed` / `Fixed` notes.

## 3. License, Attribution & Boundary Audit
1. Confirm `LICENSE` (GPL-3.0), `CREDITS.md` (upstream `flxzt/rnote` authors), and the AI/vibe-coding end-user transparency note remain intact.
2. Confirm `crates/ink-core` has zero `egui`/`wgpu`/OS dependencies and `#![warn(missing_docs)]` remains clean.

## 4. Autonomous Feedback & Auto-Fix Loop
If any test, lint, visual check, or doc check fails:
1. Record concrete feedback (file, line, root cause).
2. Auto-fix the bug, missing test coverage, stale screenshot, or missing doc/changelog entry directly.
3. Re-run the entire Section 1 pipeline from start to finish until every check exits `0`.
