//! Desktop entry point for `rnote-egui` using `eframe` + `wgpu` and pure-Rust `hayro` PDF rendering.

use eframe::egui;
use ink_core::{HayroPdfProvider, import_rnote_bytes, load_inkbook};
use ink_ui::{FileDialogRequest, RnoteApp};
use std::path::PathBuf;
use std::sync::Arc;

struct DesktopShell {
    app: RnoteApp,
}

impl DesktopShell {
    fn handle_file_request(&mut self, req: FileDialogRequest) {
        match req {
            FileDialogRequest::OpenDocument => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Notebooks & PDFs", &["inkbook", "rnote", "pdf"])
                    .pick_file()
                {
                    self.open_path(&path);
                }
            }
            FileDialogRequest::OpenPath(path) => {
                self.open_path(&path);
            }
            FileDialogRequest::SelectWorkspaceFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.app.workspace_dir = Some(dir);
                    self.app.refresh_workspace_files();
                }
            }
            FileDialogRequest::ImportPdf => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF Documents", &["pdf"])
                    .pick_file()
                {
                    self.import_pdf_path(&path);
                }
            }
            FileDialogRequest::SaveDocument => {
                if let Some(path) = self.app.active_file_path.clone()
                    && path.extension().and_then(|e| e.to_str()) == Some("inkbook")
                {
                    self.save_to_path(&path);
                } else {
                    self.prompt_save_as();
                }
            }
            FileDialogRequest::SaveDocumentAs => {
                self.prompt_save_as();
            }
        }
    }

    fn open_path(&mut self, path: &PathBuf) {
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Document")
            .to_owned();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("inkbook");
        if ext.eq_ignore_ascii_case("pdf") {
            self.import_pdf_path(path);
            return;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                if let Err(err) =
                    self.app
                        .load_document_from_bytes(title, Some(path.clone()), ext, &bytes)
                {
                    self.app.status_message = Some(format!("Failed to open file: {err}"));
                } else {
                    self.app.status_message = Some(format!("Opened {}", path.display()));
                }
            }
            Err(err) => {
                self.app.status_message = Some(format!("Read error: {err}"));
            }
        }
    }

    fn import_pdf_path(&mut self, path: &PathBuf) {
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("PDF Textbook")
            .to_owned();
        let res = (|| -> anyhow::Result<()> {
            let bytes = std::fs::read(path)?;
            let provider = Arc::new(HayroPdfProvider::from_bytes(bytes)?);
            self.app.set_pdf_provider(provider)?;
            Ok(())
        })();
        match res {
            Ok(()) => {
                self.app.active_title = title;
                self.app.active_subtitle = path.display().to_string();
                self.app.return_to_origin();
                self.app.status_message = Some(format!("Imported PDF {}", path.display()));
            }
            Err(err) => {
                self.app.status_message = Some(format!("PDF import failed: {err}"));
            }
        }
    }

    fn prompt_save_as(&mut self) {
        let default_name = format!("{}.inkbook", self.app.active_title);
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("Inkbook", &["inkbook"])
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("inkbook");
            }
            self.save_to_path(&path);
        }
    }

    fn save_to_path(&mut self, path: &PathBuf) {
        match self.app.save_inkbook_bytes() {
            Ok(bytes) => {
                if let Err(err) = std::fs::write(path, bytes) {
                    self.app.status_message = Some(format!("Save write error: {err}"));
                } else {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        self.app.active_title = stem.to_owned();
                    }
                    self.app.active_subtitle = path.display().to_string();
                    self.app.active_file_path = Some(path.clone());
                    self.app.status_message = Some(format!("Saved {}", path.display()));
                }
            }
            Err(err) => {
                self.app.status_message = Some(format!("Serialization error: {err}"));
            }
        }
    }
}

impl eframe::App for DesktopShell {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.ui(ctx);
        for req in self.app.take_file_requests() {
            self.handle_file_request(req);
        }
    }
}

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
            app.document = load_inkbook(bytes.as_slice())?;
        }
    }
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        app.active_title = stem.to_owned();
    }
    app.active_subtitle = path.display().to_string();
    app.active_file_path = Some(path.clone());
    Ok(app)
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let mut app = RnoteApp::with_system_locale();
    if let Some(arg) = std::env::args_os().nth(1) {
        let path = PathBuf::from(arg);
        match load_initial_file(&path) {
            Ok(mut loaded) => {
                loaded.set_locale(app.i18n.locale());
                app = loaded;
            }
            Err(err) => tracing::error!(?path, "failed to load file: {err:#}"),
        }
    }

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Rnote (egui)")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };

    let shell = DesktopShell { app };
    eframe::run_native(
        "rnote-egui",
        native_options,
        Box::new(|_cc| Ok(Box::new(shell))),
    )
    .map_err(|err| anyhow::anyhow!("eframe error: {err}"))
}
