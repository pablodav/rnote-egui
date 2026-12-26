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

# Cross-check iPadOS staticlib compilation
check-ios:
    cargo check -p rnote-egui-ios --target aarch64-apple-ios

# Cross-check Android tablet cdylib compilation
check-android:
    cargo check -p rnote-egui-android --target aarch64-linux-android

# Launch desktop application
run:
    cargo run -p desktop
