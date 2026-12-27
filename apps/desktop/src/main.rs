//! Desktop entry point for `rnote-egui` using `eframe` + `wgpu` and pure-Rust `hayro` PDF rendering.

#[cfg(target_os = "linux")]
mod wayland_tablet;

use eframe::egui;
use ink_core::{HayroPdfProvider, import_rnote_bytes, load_inkbook};
use ink_ui::input::{StylusPhase, StylusSample};
use ink_ui::{AppPreferences, FileDialogRequest, RnoteApp};
use std::path::PathBuf;
use std::sync::Arc;

struct DesktopShell {
    app: RnoteApp,
    last_saved_prefs: AppPreferences,
    #[cfg(target_os = "linux")]
    tablet: Option<wayland_tablet::WaylandTabletBridge>,
    #[cfg(target_os = "linux")]
    tablet_stroke_on_canvas: bool,
    #[cfg(target_os = "linux")]
    tablet_ui_button_down: bool,
}

impl DesktopShell {
    fn new(cc: &eframe::CreationContext<'_>, app: RnoteApp) -> Self {
        #[cfg(target_os = "linux")]
        let tablet = wayland_tablet::WaylandTabletBridge::try_start(cc);
        #[cfg(not(target_os = "linux"))]
        let _ = cc;
        let last_saved_prefs = app.snapshot_preferences();
        Self {
            app,
            last_saved_prefs,
            #[cfg(target_os = "linux")]
            tablet,
            #[cfg(target_os = "linux")]
            tablet_stroke_on_canvas: false,
            #[cfg(target_os = "linux")]
            tablet_ui_button_down: false,
        }
    }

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
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        #[cfg(target_os = "linux")]
        if let Some(ref tablet) = self.tablet {
            for ev in tablet.drain_events() {
                let pos = egui::pos2(ev.x, ev.y);
                match ev.phase {
                    Some(StylusPhase::Began) => {
                        let canvas_hit =
                            self.app.is_canvas_hit(ctx, pos) && !ctx.memory(|m| m.any_popup_open());
                        if canvas_hit {
                            self.tablet_stroke_on_canvas = true;
                            self.app.ios_queue.push_stylus_with_meta(
                                StylusSample {
                                    phase: StylusPhase::Began,
                                    x: ev.x,
                                    y: ev.y,
                                    pressure: ev.pressure,
                                    tilt_x: ev.tilt_x,
                                    tilt_y: ev.tilt_y,
                                    timestamp_s: ev.timestamp_s,
                                },
                                ev.tool_kind,
                                ev.barrel_button,
                            );
                        } else {
                            self.tablet_stroke_on_canvas = false;
                            self.tablet_ui_button_down = true;
                            raw_input.events.push(egui::Event::PointerMoved(pos));
                            raw_input.events.push(egui::Event::PointerButton {
                                pos,
                                button: if ev.barrel_button {
                                    egui::PointerButton::Secondary
                                } else {
                                    egui::PointerButton::Primary
                                },
                                pressed: true,
                                modifiers: raw_input.modifiers,
                            });
                        }
                    }
                    Some(StylusPhase::Moved) => {
                        if self.tablet_stroke_on_canvas {
                            self.app.ios_queue.push_stylus_with_meta(
                                StylusSample {
                                    phase: StylusPhase::Moved,
                                    x: ev.x,
                                    y: ev.y,
                                    pressure: ev.pressure,
                                    tilt_x: ev.tilt_x,
                                    tilt_y: ev.tilt_y,
                                    timestamp_s: ev.timestamp_s,
                                },
                                ev.tool_kind,
                                ev.barrel_button,
                            );
                        } else {
                            raw_input.events.push(egui::Event::PointerMoved(pos));
                        }
                    }
                    Some(StylusPhase::Ended | StylusPhase::Cancelled) => {
                        let phase = ev.phase.unwrap_or(StylusPhase::Ended);
                        if self.tablet_stroke_on_canvas {
                            self.tablet_stroke_on_canvas = false;
                            self.app.ios_queue.push_stylus_with_meta(
                                StylusSample {
                                    phase,
                                    x: ev.x,
                                    y: ev.y,
                                    pressure: ev.pressure,
                                    tilt_x: ev.tilt_x,
                                    tilt_y: ev.tilt_y,
                                    timestamp_s: ev.timestamp_s,
                                },
                                ev.tool_kind,
                                ev.barrel_button,
                            );
                        } else if self.tablet_ui_button_down {
                            self.tablet_ui_button_down = false;
                            raw_input.events.push(egui::Event::PointerMoved(pos));
                            raw_input.events.push(egui::Event::PointerButton {
                                pos,
                                button: if ev.barrel_button {
                                    egui::PointerButton::Secondary
                                } else {
                                    egui::PointerButton::Primary
                                },
                                pressed: false,
                                modifiers: raw_input.modifiers,
                            });
                        }
                    }
                    None => {
                        if ev.in_proximity && !self.tablet_stroke_on_canvas {
                            raw_input.events.push(egui::Event::PointerMoved(pos));
                        } else if !ev.in_proximity && self.tablet_ui_button_down {
                            self.tablet_ui_button_down = false;
                            raw_input.events.push(egui::Event::PointerGone);
                        }
                    }
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (ctx, raw_input);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.ui(ctx);
        for req in self.app.take_file_requests() {
            self.handle_file_request(req);
        }
        let cur_prefs = self.app.snapshot_preferences();
        if cur_prefs != self.last_saved_prefs {
            self.last_saved_prefs = cur_prefs.clone();
            save_preferences(&cur_prefs);
        }
    }

    fn on_exit(&mut self) {
        let cur_prefs = self.app.snapshot_preferences();
        save_preferences(&cur_prefs);
    }
}

fn preferences_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join("rnote-egui").join("settings.json"));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("rnote-egui")
                .join("settings.json")
        });
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("rnote-egui").join("settings.json"));
        }
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join(".config")
                .join("rnote-egui")
                .join("settings.json")
        })
    }
}

fn load_preferences() -> Option<AppPreferences> {
    let path = preferences_path()?;
    let content = std::fs::read_to_string(&path).ok()?;
    match AppPreferences::from_json(&content) {
        Ok(prefs) => Some(prefs),
        Err(err) => {
            tracing::warn!(?path, "ignoring unreadable settings file: {err}");
            None
        }
    }
}

fn save_preferences(prefs: &AppPreferences) {
    let Some(path) = preferences_path() else {
        return;
    };
    if let Some(parent) = path.parent()
        && let Err(err) = std::fs::create_dir_all(parent)
    {
        tracing::warn!(?parent, "failed to create settings directory: {err}");
        return;
    }
    match prefs.to_json_pretty() {
        Ok(json) => {
            if let Err(err) = std::fs::write(&path, json) {
                tracing::warn!(?path, "failed to persist settings: {err}");
            }
        }
        Err(err) => tracing::warn!("failed to serialize settings: {err}"),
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

    let saved_prefs = load_preferences();
    let mut app = RnoteApp::with_system_locale();
    if let Some(ref prefs) = saved_prefs {
        app.apply_preferences(prefs, true);
    }
    if let Some(arg) = std::env::args_os().nth(1) {
        let path = PathBuf::from(arg);
        match load_initial_file(&path) {
            Ok(mut loaded) => {
                if let Some(ref prefs) = saved_prefs {
                    loaded.apply_preferences(prefs, false);
                } else {
                    loaded.set_locale(app.i18n.locale());
                }
                app = loaded;
            }
            Err(err) => tracing::error!(?path, "failed to load file: {err:#}"),
        }
    }

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        multisampling: 4,
        viewport: egui::ViewportBuilder::default()
            .with_title("Rnote (egui)")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };

    eframe::run_native(
        "rnote-egui",
        native_options,
        Box::new(|cc| Ok(Box::new(DesktopShell::new(cc, app)))),
    )
    .map_err(|err| anyhow::anyhow!("eframe error: {err}"))
}
