# Project Architecture & Autonomous Agent Rules (`rnote-egui`)

Read `AGENTS.md` at the repository root for complete instructions. Non-negotiable rules for every AI session:

1. **Strict Crate Separation:** `crates/ink-core` is 100% pure Rust (zero `egui`, `eframe`, `wgpu`, or OS crates). `crates/ink-ui` holds shared `egui` UI, tessellation, PDF caching, and input state. `apps/desktop`, `apps/ios`, and `apps/android` are thin runners only.
2. **Graphics & Dependencies:** Use `eframe` with `wgpu` only (no `glow`). Never add banned crates (`gtk4`, `libadwaita`, `cairo-rs`, `piet-cairo`, `glib`, `gio`, `poppler`, `librsvg`). Never use `.unwrap()`, `.expect()`, or `panic!()` in non-test production code.
3. **License & Respectful Attribution:** Always preserve `GPL-3.0-or-later` (`LICENSE`), upstream `rnote` credits (`CREDITS.md`), and the AI/vibe-coding end-user transparency notice.
4. **Always Update Changelog, Screenshots & Docs:** Every feature/fix must update `CHANGELOG.md` under `[Unreleased]`. Any UI or rendering change must regenerate `docs/screenshots/*.png` (`just update-screenshots`), visually inspect every PNG, and update `docs/showcase.md`.
5. **Mandatory Subagents, Cross-Agent Feedback & Auto-Fix Loop:**
   - Delegate complex research to `research` subagents and spawn an independent `qa-reviewer` subagent (`.agents/skills/qa-reviewer/SKILL.md`) before concluding any implementation task.
   - `qa-reviewer` must run `just fmt-check`, `just lint`, `just test`, `just deny`, `just build`, `just check-ios`, and `just check-android`, verify production error handling / boundaries, visually inspect **both `Settings` and `Workspace` tab screenshots** to confirm all features/controls are present and unclipped, and check screenshots and docs.
   - Any failure, warning, missing test, or stale doc/screenshot must produce structured feedback (`file`, `line`, `root cause`, `fix`) and trigger an **auto-fix + full QA re-run loop** until every check exits `0`. Never weaken tests or skip checks.
