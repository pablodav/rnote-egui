//! Desktop entry point for `rnote-egui` using `eframe` + `wgpu` and pure-Rust `hayro` PDF rendering.

mod pdf_hayro;

use ink_core::{import_rnote_bytes, load_inkbook};
use ink_ui::RnoteApp;
use pdf_hayro::HayroPdfProvider;
use std::path::PathBuf;
use std::sync::Arc;

fn load_initial_file(path: &PathBuf) -> anyhow::Result<RnoteApp> {
    let mut app = RnoteApp::new();
    let bytes = std::fs::read(path)?;
    match path.extension().and_then(|e| e.to_str()) {
        Some("pdf") => {
            let provider = Arc::new(HayroPdfProvider::from_bytes(bytes)?);
            app.set_pdf_provider(provider)?;
        }
        Some("rnote") => {
            app.document = import_rnote_bytes(&bytes)?;
        }
        _ => {
            app.document = load_inkbook(&bytes)?;
        }
    }
    Ok(app)
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let mut app = RnoteApp::new();
    if let Some(arg) = std::env::args_os().nth(1) {
        let path = PathBuf::from(arg);
        match load_initial_file(&path) {
            Ok(loaded) => app = loaded,
            Err(err) => tracing::error!(?path, "failed to load file: {err:#}"),
        }
    }

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Rnote (egui)")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };

    eframe::run_native(
        "rnote-egui",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
    .map_err(|err| anyhow::anyhow!("eframe error: {err}"))
}
