# Project Architecture & Agent Rules (`rnote-egui`)

Read `AGENTS.md` at the repository root for full guidelines. Summary of non-negotiable guardrails:

1. **Strict Crate Separation:** `crates/ink-core` is 100% pure Rust (no `egui`, `eframe`, `wgpu`, or OS crates). `crates/ink-ui` holds all `egui` UI, tessellation, and input state. `apps/desktop`, `apps/ios`, and `apps/android` are thin runners only.
2. **Graphics & Dependencies:** Use `eframe` with `wgpu` only (no `glow`). Never add `gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, or `librsvg`.
3. **License & Respectful Attribution:** Always preserve `GPL-3.0-or-later` (`LICENSE`), upstream `rnote` credits (`CREDITS.md`), and the AI/vibe-coding end-user transparency notice.
4. **Always Document Changelog & Screenshots:** Every feature/fix must update `CHANGELOG.md` under `[Unreleased]`. Any UI/rendering change must regenerate `docs/screenshots/*.png` (`just update-screenshots`), inspect them visually, and update `docs/showcase.md`.
5. **Mandatory Subagents, Feedback & Auto-Fix Loop:** Before finishing any task, spawn an independent `qa-reviewer` subagent following `.agents/skills/qa-reviewer/SKILL.md` (and use `research` / worker subagents for multi-crate work). QA must capture/verify screenshots of **both `Settings` and `Workspace` tabs** and verify all features are present and wired; when QA finds any test failure, missing control/test, lint/typo warning, crate-boundary violation, visual defect, or stale doc/screenshot, exchange structured feedback with the implementing agent and **auto-fix** immediately, then re-run `just fmt-check`, `just lint`, `just test`, `just deny`, `just build`, `just check-ios`, and `just check-android` until all checks exit `0`. Never weaken tests or disable lints.
