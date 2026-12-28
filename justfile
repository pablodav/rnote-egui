# justfile for rnote-egui

export PATH := env_var('PATH') + ":/home/linuxbrew/.linuxbrew/opt/rustup/bin"
export RUST_BACKTRACE := "1"

default:
    just --list

# Install local git pre-commit hook
install-hooks:
    chmod +x build-aux/git-hooks/pre-commit
    mkdir -p .git/hooks
    ln -sf ../../build-aux/git-hooks/pre-commit .git/hooks/pre-commit

# Format all Rust code
fmt:
    cargo fmt --all

# Check formatting without modifying files
fmt-check:
    cargo fmt --all -- --check

# Run Clippy, typos, and YAML lints
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    @if command -v typos >/dev/null 2>&1; then typos; else echo "typos not installed, skipping"; fi
    @if command -v yamllint >/dev/null 2>&1; then yamllint .; else echo "yamllint not installed, skipping"; fi

# Audit dependencies, licenses, and banned crates
deny:
    cargo deny check

# Fast unit and property tests for pure-Rust core
test-core:
    @if command -v cargo-nextest >/dev/null 2>&1; then cargo nextest run -p ink-core; else cargo test -p ink-core; fi

# Run all workspace tests (ink-core + ink-ui headless tests + screenshot regression)
test:
    @if command -v cargo-nextest >/dev/null 2>&1; then cargo nextest run --workspace; else cargo test --workspace; fi

# Regenerate golden screenshots in docs/screenshots/ from headless wgpu tests
update-screenshots:
    @if command -v cargo-nextest >/dev/null 2>&1; then UPDATE_SNAPSHOTS=1 cargo nextest run -p ink-ui --test screenshots; else UPDATE_SNAPSHOTS=1 cargo test -p ink-ui --test screenshots; fi

# Generate HTML test coverage report (requires cargo-llvm-cov)
test-coverage:
    cargo llvm-cov nextest --workspace --html

# Build desktop binary
build:
    cargo build -p desktop

# Validate desktop, AppStream, Flatpak, Apple, and Android packaging metadata
check-packaging:
    desktop-file-validate packaging/linux/net.flxzt.rnote_egui.desktop
    appstreamcli validate --no-net packaging/linux/net.flxzt.rnote_egui.metainfo.xml
    python3 -c "import xml.etree.ElementTree as ET, pathlib; [ET.fromstring(p.read_text()) for p in [pathlib.Path('packaging/linux/net.flxzt.rnote_egui.metainfo.xml'), pathlib.Path('packaging/linux/net.flxzt.rnote_egui.mime.xml'), pathlib.Path('packaging/macos/Info.plist'), pathlib.Path('apps/ios/xcode-host/Info.plist'), pathlib.Path('apps/android/android-host/AndroidManifest.xml'), pathlib.Path('apps/android/android-host/res/values/strings.xml')]]"
    @if command -v yamllint >/dev/null 2>&1; then yamllint packaging/flatpak/net.flxzt.rnote_egui.yml apps/ios/xcode-host/project.yml .github/workflows/*.yml; fi

# Package release Linux binary + XDG desktop/metainfo/mime/icon tarball
package-linux: check-packaging
    cargo build --release -p desktop
    rm -rf target/rnote-egui-linux && mkdir -p target/rnote-egui-linux/bin target/rnote-egui-linux/share/applications target/rnote-egui-linux/share/metainfo target/rnote-egui-linux/share/mime/packages target/rnote-egui-linux/share/icons/hicolor/scalable/apps
    cp target/release/rnote-egui target/rnote-egui-linux/bin/
    cp packaging/linux/net.flxzt.rnote_egui.desktop target/rnote-egui-linux/share/applications/
    cp packaging/linux/net.flxzt.rnote_egui.metainfo.xml target/rnote-egui-linux/share/metainfo/
    cp packaging/linux/net.flxzt.rnote_egui.mime.xml target/rnote-egui-linux/share/mime/packages/
    cp packaging/icons/net.flxzt.rnote_egui.svg target/rnote-egui-linux/share/icons/hicolor/scalable/apps/
    cp packaging/linux/install-user.sh target/rnote-egui-linux/
    chmod +x target/rnote-egui-linux/install-user.sh
    cp LICENSE CREDITS.md target/rnote-egui-linux/
    tar -C target -czf target/rnote-egui-linux-x86_64.tar.gz rnote-egui-linux

# Build single-file offline Flatpak bundle
package-flatpak: check-packaging
    ./packaging/flatpak/build-flatpak.sh

# Cross-check iPadOS staticlib compilation
check-ios:
    cargo check -p rnote-egui-ios --target aarch64-apple-ios

# Cross-check Android tablet cdylib compilation
check-android:
    cargo check -p rnote-egui-android --target aarch64-linux-android

# Launch desktop application
run:
    cargo run -p desktop
