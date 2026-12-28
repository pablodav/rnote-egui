# Building & Running `rnote-egui`

> **License & Ethos:** `rnote-egui` is licensed under **GNU GPL v3.0 or later** ([`LICENSE`](../LICENSE)), created out of appreciation for upstream [**Rnote**](https://github.com/flxzt/rnote) to bring an Rnote-style workflow to iPadOS, Android tablets, and Desktop.

Because `rnote-egui` uses pure-Rust rendering (`eframe` / `egui` / `wgpu` / `lyon` / `hayro`), **it requires zero GTK4, Libadwaita, Poppler, or Cairo system libraries**.

---

## 1. Prerequisites by Host OS

| Platform | Required Tools | Optional Packaging / Test Tools |
| :--- | :--- | :--- |
| **Linux** (Ubuntu / Fedora / Arch) | Rust `>= 1.95` (`rustup`), Clang/mold or GCC, Vulkan/Wayland/X11 runtime libraries (`mesa-vulkan-drivers` for software/headless GPU) | `just`, `cargo-nextest`, `cargo-deny`, `typos`, `yamllint`, `flatpak`, `flatpak-builder`, `desktop-file-utils`, `appstream` |
| **Windows 10/11** | Rust `>= 1.95` (`x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools | [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`) |
| **macOS** | Rust `>= 1.95`, Xcode Command Line Tools | Xcode 15+ & `xcodegen` (for iPadOS/iOS host), `create-dmg` |
| **iPadOS / iOS** (built on macOS) | `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`, Xcode 15+ | `brew install xcodegen` |
| **Android Tablets** | `rustup target add aarch64-linux-android`, JDK 21 LTS, Android SDK (API 35) + NDK r30 LTS (`30.0.16248370`), `cargo install cargo-ndk` | Android Studio / Gradle 9.x |

On headless Linux / CI containers without hardware GPUs, install Mesa's software Vulkan driver (`mesa-vulkan-drivers` on Debian/Ubuntu, `mesa-vulkan-drivers` on Fedora) so headless `wgpu` visual regression tests pass automatically.

---

## 2. Running the Desktop App

```bash
cd rnote-egui
cargo run -p desktop
# Or using just:
just run
```

You can also open a notebook or PDF directly from the command line:

```bash
cargo run -p desktop -- path/to/notes.inkbook
cargo run -p desktop -- path/to/upstream.rnote
cargo run -p desktop -- path/to/textbook.pdf
```

Install the pre-built release binary locally:

```bash
cargo build --release -p desktop
# Output binary: target/release/rnote-egui (or target/release/rnote-egui.exe on Windows)
```

---

## 3. Running Automated Tests, Lints & Audits

```bash
just fmt-check         # Verify rustfmt formatting
just lint              # Run clippy (-D warnings), typos, and yamllint
just test-core         # Fast ink-core unit + property tests
just test              # Run ALL tests (ink-core, ink-ui, hayro PDF, FFI, and 8 wgpu visual tests)
just deny              # Verify licenses (GPL-3.0 compatible), advisories, and banned C crates
just check-packaging   # Validate .desktop, AppStream metainfo.xml, Flatpak YAML, and XML plists/manifests
just check-ios         # Cross-check aarch64-apple-ios staticlib compilation
just check-android     # Cross-check aarch64-linux-android cdylib compilation
```

To regenerate the golden showcase PNG screenshots in `docs/screenshots/`:

```bash
just update-screenshots
```

---

## 4. Installing Local Git Hooks

To run formatting, Clippy, and `ink-core` checks before every commit:

```bash
just install-hooks
```

See [**Packaging & Deployment**](packaging-and-deployment.md) for creating distributable Flatpak bundles, Windows installers, macOS `.app`/`.dmg` packages, iPadOS Xcode archives, and Android APKs.
