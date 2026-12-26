---
name: qa-reviewer
description: >-
  Autonomous QA & Test-Reviewer workflow for rnote-egui. Audits tests,
  visual screenshots in docs/screenshots/, CHANGELOG.md, docs/showcase.md,
  GPL-3.0 licensing, Clippy/typos/yaml/cargo-deny gates, and auto-fixes issues.
---

# QA & Test-Reviewer Skill (`rnote-egui`)

Use this checklist whenever verifying a milestone, PR, or code change — or when running as a dedicated QA subagent reviewing another agent's work.

## 1. Automated Quality Gates
Run every check and fix any failure without weakening assertions or disabling lints:
1. `just fmt-check` (if it fails, run `just fmt` and re-check)
2. `just lint` (`cargo clippy --workspace --all-targets -- -D warnings`, `typos`, `yamllint .`)
3. `just test` (`cargo nextest run --workspace`, including `ink-core` unit/proptest tests and `ink-ui` `egui_kittest` + `wgpu` screenshot tests)
4. `just deny` (`cargo deny check` — verify zero banned crates or unapproved licenses)
5. `just build` (`cargo build -p desktop`)
6. `just check-ios` (`cargo check -p rnote-egui-ios --target aarch64-apple-ios`)

## 2. Visual Screenshot & Documentation Audit
1. If UI, grid, brush, or theme code changed, run `just update-screenshots` and visually inspect every PNG in `docs/screenshots/` to confirm crisp rendering and zero visual regressions.
2. Verify `docs/showcase.md` and `README.md` accurately reflect currently working and tested features (never claim untested features as working).
3. Verify `CHANGELOG.md` has an entry under `[Unreleased]` summarizing all changes.

## 3. License & Attribution Audit
1. Confirm `LICENSE` (GPL-3.0), `CREDITS.md` (upstream `flxzt/rnote` authors), and the AI/vibe-coding end-user transparency note remain intact.
2. Confirm `AGENTS.md` and `.antigravity/rules.md` reflect any new architectural rules or test workflows.

## 4. Feedback & Auto-Fix Loop
If any check fails or a test gap is found:
1. Write concrete, actionable feedback identifying the file, line, and root cause.
2. Auto-fix the defect (or missing test/doc/changelog entry) directly.
3. Re-run the full gate suite from Step 1 until every check exits `0`.
