---
name: pins-check-and-modernize
description: >-
  Repository-specific dependency, MSRV, RUSTSEC advisory, GitHub Actions,
  Flatpak SDK, Android LTS, and Apple runner pins check and upgrade workflow for
  rnote-egui.
---

# `rnote-egui` Pins Check & Modernization

Run this workflow periodically, before tagging releases, or whenever CI warns about deprecated action runtimes or SDKs.

## 1. Audit All Repository Layers

1. **Workspace Crates, MSRV & Security (`Cargo.toml`, `deny.toml`):**
   - Check latest compatible upstream versions for `egui` / `eframe` / `egui_extras` / `egui_kittest`, `wgpu`, `hayro`, `rfd`, `kurbo`, `rstar`, `lyon`, `base64`, compression crates, `proptest`, and `approx`.
   - Run `just deny` (`cargo deny check`) and check whether upgrading transitive dependencies lets `advisories.ignore` in `deny.toml` remain empty (`ignore = []`).
   - Verify `rust-version` matches the installed toolchain and Flatpak SDK `rustc`.
2. **GitHub Actions (`.github/workflows/ci.yml`, `.github/workflows/release.yml`):**
   - Keep action majors on current Node runtimes (`actions/checkout`, `upload-artifact`, `download-artifact`, `setup-java`, `setup-gradle`, `softprops/action-gh-release`, `crate-ci/typos`, `EmbarkStudios/cargo-deny-action`).
   - Verify macOS runners (`macos-15`, `macos-15-intel`, etc.) against active GitHub-hosted capacity & deprecation schedules (keep `ci.yml` and `release.yml` resilient to arm64 capacity crunches).
3. **Linux Flatpak (`packaging/flatpak/net.flxzt.rnote_egui.yml` & `release.yml`):**
   - Check `org.freedesktop.Platform` / `Sdk` / `rust-stable` version and EOL date (`26.08` -> next release) and keep `release.yml` step names matching the runtime version.
4. **Android Host (`apps/android/android-host/build.gradle.kts` & `release.yml`):**
   - Verify JDK LTS (`21`), NDK LTS (`ndkVersion`), AGP (`9.x` built-in Kotlin `compilerOptions`), Gradle version, and `androidx.*` (`appcompat`, `games-activity`).
5. **Apple Host (`apps/ios/xcode-host/{project.yml,Info.plist}`):**
   - Check iOS deployment target, Swift version, and `>= 5 MiB` `.ipa` archive size guard (`build-ios.sh` + `release.yml`).

## 2. Migrate, Inspect Screenshots & Verify

1. Apply API migrations without suppressing warnings or weakening tests (`just test`).
2. Run `just update-screenshots` whenever `egui`/`wgpu`/`hayro`/`resvg` upgrades occur and inspect every PNG in `docs/screenshots/` (confirming zero `ScrollArea` vertical stretching, zero tofu glyphs, crisp AA grids/curves).
3. Sync `docs/building-and-running.md`, `docs/packaging-and-deployment.md`, and `CHANGELOG.md` (`[Unreleased]`).
4. Run `just fmt-check && just lint && just deny && just check-packaging && just check-ios && just check-android && just test` plus `just package-flatpak`, pass `qa-reviewer`, push `main`, and verify GitHub Actions CI passes.
