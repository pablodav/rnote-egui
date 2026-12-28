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
    dialog_rt: Option<tokio::runtime::Runtime>,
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
        let dialog_rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|err| {
                tracing::warn!("failed to create Tokio runtime for XDG file dialogs: {err}");
                err
            })
            .ok();
        #[cfg(target_os = "linux")]
        let tablet = wayland_tablet::WaylandTabletBridge::try_start(cc);
        #[cfg(not(target_os = "linux"))]
        let _ = cc;
        let last_saved_prefs = app.snapshot_preferences();
        Self {
            app,
            last_saved_prefs,
            #[cfg(target_os = "linux")]
            dialog_rt,
            #[cfg(target_os = "linux")]
            tablet,
            #[cfg(target_os = "linux")]
            tablet_stroke_on_canvas: false,
            #[cfg(target_os = "linux")]
            tablet_ui_button_down: false,
        }
    }

    fn handle_file_request(&mut self, frame: &eframe::Frame, req: FileDialogRequest) {
        match req {
            FileDialogRequest::OpenDocument => {
                match self.run_open_file_dialog(
                    frame,
                    "Rnote Notebooks & PDFs",
                    &["rnote", "pdf", "inkbook"],
                ) {
                    Ok(Some(path)) => open_path(&mut self.app, &path),
                    Ok(None) => {}
                    Err(err) => self.app.status_message = Some(format!("File dialog error: {err}")),
                }
            }
            FileDialogRequest::OpenPath(path) => {
                open_path(&mut self.app, &path);
            }
            FileDialogRequest::SelectWorkspaceFolder => match self.run_pick_folder_dialog(frame) {
                Ok(Some(dir)) => {
                    self.app.workspace_dir = Some(dir);
                    self.app.refresh_workspace_files();
                }
                Ok(None) => {}
                Err(err) => self.app.status_message = Some(format!("Folder dialog error: {err}")),
            },
            FileDialogRequest::ImportPdf => {
                match self.run_open_file_dialog(frame, "PDF Documents", &["pdf"]) {
                    Ok(Some(path)) => import_pdf_path(&mut self.app, &path),
                    Ok(None) => {}
                    Err(err) => self.app.status_message = Some(format!("PDF dialog error: {err}")),
                }
            }
            FileDialogRequest::SaveDocument => {
                if let Some(path) = self.app.active_file_path.clone()
                    && matches!(
                        path.extension().and_then(|e| e.to_str()),
                        Some("rnote" | "inkbook")
                    )
                {
                    save_to_path(&mut self.app, &path);
                } else {
                    self.prompt_save_as(frame);
                }
            }
            FileDialogRequest::SaveDocumentAs => {
                self.prompt_save_as(frame);
            }
        }
    }

    fn prompt_save_as(&mut self, frame: &eframe::Frame) {
        let default_name = sanitize_default_filename(&self.app.active_title);
        match self.run_save_file_dialog(frame, &default_name, "Rnote Notebooks", &["rnote"]) {
            Ok(Some(path)) => {
                let final_path = ensure_rnote_extension(path);
                save_to_path(&mut self.app, &final_path);
            }
            Ok(None) => {}
            Err(err) => self.app.status_message = Some(format!("Save dialog error: {err}")),
        }
    }

    fn run_open_file_dialog(
        &self,
        frame: &eframe::Frame,
        filter_name: &str,
        extensions: &[&str],
    ) -> anyhow::Result<Option<PathBuf>> {
        #[cfg(target_os = "linux")]
        {
            if !linux_portal_available()
                && let Some(res) = kdialog_pick_file(filter_name, extensions)
            {
                return res;
            }
            if let Some(ref rt) = self.dialog_rt {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_parent(frame)
                    .add_filter(filter_name, extensions);
                return Ok(rt
                    .block_on(dialog.pick_file())
                    .map(|f| f.path().to_path_buf()));
            }
            anyhow::bail!("no native file dialog backend available (XDG portal / kdialog)");
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(rfd::FileDialog::new()
                .set_parent(frame)
                .add_filter(filter_name, extensions)
                .pick_file())
        }
    }

    fn run_pick_folder_dialog(&self, frame: &eframe::Frame) -> anyhow::Result<Option<PathBuf>> {
        #[cfg(target_os = "linux")]
        {
            if !linux_portal_available()
                && let Some(res) = kdialog_pick_folder()
            {
                return res;
            }
            if let Some(ref rt) = self.dialog_rt {
                let dialog = rfd::AsyncFileDialog::new().set_parent(frame);
                return Ok(rt
                    .block_on(dialog.pick_folder())
                    .map(|f| f.path().to_path_buf()));
            }
            anyhow::bail!("no native folder dialog backend available (XDG portal / kdialog)");
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(rfd::FileDialog::new().set_parent(frame).pick_folder())
        }
    }

    fn run_save_file_dialog(
        &self,
        frame: &eframe::Frame,
        default_name: &str,
        filter_name: &str,
        extensions: &[&str],
    ) -> anyhow::Result<Option<PathBuf>> {
        #[cfg(target_os = "linux")]
        {
            if !linux_portal_available()
                && let Some(res) = kdialog_save_file(default_name, filter_name, extensions)
            {
                return res;
            }
            if let Some(ref rt) = self.dialog_rt {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_parent(frame)
                    .set_file_name(default_name)
                    .add_filter(filter_name, extensions);
                return Ok(rt
                    .block_on(dialog.save_file())
                    .map(|f| f.path().to_path_buf()));
            }
            anyhow::bail!("no native save dialog backend available (XDG portal / kdialog)");
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(rfd::FileDialog::new()
                .set_parent(frame)
                .set_file_name(default_name)
                .add_filter(filter_name, extensions)
                .save_file())
        }
    }
}

fn sanitize_default_filename(title: &str) -> String {
    let cleaned: String = title
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '\0' => '-',
            c if c.is_control() => '-',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    let base = if trimmed.is_empty() {
        "document"
    } else {
        trimmed
    };
    if base.ends_with(".rnote") {
        base.to_owned()
    } else {
        let stem = base.strip_suffix(".inkbook").unwrap_or(base);
        format!("{stem}.rnote")
    }
}

fn ensure_rnote_extension(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension("rnote");
    }
    path
}

fn open_path(app: &mut RnoteApp, path: &std::path::Path) {
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document")
        .to_owned();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("rnote");
    if ext.eq_ignore_ascii_case("pdf") {
        import_pdf_path(app, path);
        return;
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            if let Err(err) =
                app.open_document_in_new_tab(title, Some(path.to_path_buf()), ext, &bytes)
            {
                app.status_message = Some(format!("Failed to open file: {err}"));
            } else {
                app.status_message = Some(format!("Opened {}", path.display()));
            }
        }
        Err(err) => {
            app.status_message = Some(format!("Read error: {err}"));
        }
    }
}

fn import_pdf_path(app: &mut RnoteApp, path: &std::path::Path) {
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("PDF Textbook")
        .to_owned();
    let res = (|| -> anyhow::Result<()> {
        let bytes = std::fs::read(path)?;
        let provider = Arc::new(HayroPdfProvider::from_bytes(bytes)?);
        app.open_pdf_in_new_tab(title, Some(path.to_path_buf()), provider)?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            app.status_message = Some(format!("Imported PDF {}", path.display()));
        }
        Err(err) => {
            app.status_message = Some(format!("PDF import failed: {err}"));
        }
    }
}

fn save_to_path(app: &mut RnoteApp, path: &std::path::Path) {
    let is_legacy_inkbook = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("inkbook"));
    let serialized = if is_legacy_inkbook {
        app.save_inkbook_bytes()
    } else {
        app.save_rnote_bytes()
    };
    match serialized {
        Ok(bytes) => {
            if let Err(err) = std::fs::write(path, bytes) {
                app.status_message = Some(format!("Save write error: {err}"));
            } else {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    app.active_title = stem.to_owned();
                }
                app.active_subtitle = path.display().to_string();
                app.active_file_path = Some(path.to_path_buf());
                app.status_message = Some(format!("Saved {}", path.display()));
            }
        }
        Err(err) => {
            app.status_message = Some(format!("Serialization error: {err}"));
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_portal_available() -> bool {
    std::process::Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.DBus",
            "--type=method_call",
            "--print-reply=literal",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.NameHasOwner",
            "string:org.freedesktop.portal.Desktop",
        ])
        .output()
        .is_ok_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("true")
        })
}

#[cfg(target_os = "linux")]
fn run_kdialog(args: &[String]) -> Option<anyhow::Result<Option<PathBuf>>> {
    let out = match std::process::Command::new("kdialog").args(args).output() {
        Ok(out) => out,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(err) => return Some(Err(err.into())),
    };
    if !out.status.success() {
        return Some(Ok(None));
    }
    let selected = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if selected.is_empty() {
        Some(Ok(None))
    } else {
        Some(Ok(Some(PathBuf::from(selected))))
    }
}

#[cfg(target_os = "linux")]
fn format_kdialog_filter(filter_name: &str, extensions: &[&str]) -> String {
    let patterns: Vec<String> = extensions.iter().map(|ext| format!("*.{ext}")).collect();
    format!("{filter_name} ({})", patterns.join(" "))
}

#[cfg(target_os = "linux")]
fn kdialog_pick_file(
    filter_name: &str,
    extensions: &[&str],
) -> Option<anyhow::Result<Option<PathBuf>>> {
    run_kdialog(&[
        "--getopenfilename".to_owned(),
        String::new(),
        format_kdialog_filter(filter_name, extensions),
    ])
}

#[cfg(target_os = "linux")]
fn kdialog_save_file(
    default_name: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Option<anyhow::Result<Option<PathBuf>>> {
    run_kdialog(&[
        "--getsavefilename".to_owned(),
        default_name.to_owned(),
        format_kdialog_filter(filter_name, extensions),
    ])
}

#[cfg(target_os = "linux")]
fn kdialog_pick_folder() -> Option<anyhow::Result<Option<PathBuf>>> {
    run_kdialog(&["--getexistingdirectory".to_owned(), String::new()])
}

impl eframe::App for DesktopShell {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        #[cfg(target_os = "linux")]
        if let Some(ref tablet) = self.tablet {
            let mods = ctx.input(|i| i.modifiers);
            for ev in tablet.drain_events() {
                let pos = egui::pos2(ev.x, ev.y);
                match ev.phase {
                    Some(StylusPhase::Began) => {
                        let canvas_hit =
                            self.app.is_canvas_hit(ctx, pos) && !egui::Popup::is_any_open(ctx);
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
                                modifiers: mods,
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
                                modifiers: mods,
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

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui);
        for req in self.app.take_file_requests() {
            self.handle_file_request(frame, req);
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

#[cfg(test)]
mod tests {
    use super::*;
    use ink_core::{BrushPreset, Color, Stroke, StrokeLayer, StrokePoint};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sanitize_default_filename_and_extension_work() {
        assert_eq!(
            sanitize_default_filename("Math / Notes: 1"),
            "Math - Notes- 1.rnote"
        );
        assert_eq!(sanitize_default_filename("   ...  "), "document.rnote");
        assert_eq!(sanitize_default_filename("lecture.rnote"), "lecture.rnote");
        assert_eq!(sanitize_default_filename("legacy.inkbook"), "legacy.rnote");
        assert_eq!(
            ensure_rnote_extension(PathBuf::from("/tmp/notes")),
            PathBuf::from("/tmp/notes.rnote")
        );
        assert_eq!(
            ensure_rnote_extension(PathBuf::from("/tmp/notes.rnote")),
            PathBuf::from("/tmp/notes.rnote")
        );
    }

    #[test]
    fn save_rnote_and_open_in_new_tab_preserves_existing_tabs() {
        let tmp = TempDirGuard::new("rnote-egui-save-open");
        let target = ensure_rnote_extension(tmp.0.join("geometry_notes"));

        let mut app = RnoteApp::new();
        app.active_title = "Existing Draft".to_owned();
        app.document.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(10.0, 20.0, 0.7, 0.0),
                StrokePoint::new(110.0, 120.0, 0.8, 0.02),
            ],
            Color::BLACK,
            2.5,
            BrushPreset::Fineliner,
        ));
        save_to_path(&mut app, &target);
        assert!(target.exists(), "saved .rnote file should exist on disk");
        assert_eq!(app.active_file_path.as_ref(), Some(&target));
        assert_eq!(app.active_title, "geometry_notes");
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("Saved ")),
            "expected Saved status, got {:?}",
            app.status_message
        );

        let fixture_path = tmp.0.join("Documento nuevo.rnote");
        let fixture = include_bytes!("../../../tests/Documento nuevo.rnote");
        std::fs::write(&fixture_path, fixture).expect("write Documento nuevo fixture");

        // Opening another .rnote file must open a NEW tab and keep the saved tab intact.
        open_path(&mut app, &fixture_path);
        assert_eq!(app.tab_count(), 2);
        assert_eq!(app.active_title, "Documento nuevo");
        assert!(app.document.stroke_count() >= 85);
        assert!(
            app.document
                .iter_strokes()
                .any(|(_, s)| s.bitmap_image.is_some() && s.layer == StrokeLayer::Image),
            "expected bitmap image stroke on Image layer"
        );
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("Opened ")),
            "expected Opened status, got {:?}",
            app.status_message
        );

        app.switch_tab(0);
        assert_eq!(app.active_title, "geometry_notes");
        assert_eq!(app.document.stroke_count(), 1);
    }

    #[test]
    fn open_rnote_fixture_and_report_errors_gracefully() {
        let tmp = TempDirGuard::new("rnote-egui-rnote-err");
        let rnote_path = tmp.0.join("fixture.rnote");
        let fixture = include_bytes!("../../../tests/fixtures/v0-15-0-test.rnote");
        std::fs::write(&rnote_path, fixture).expect("write fixture");

        let mut app = RnoteApp::new();
        open_path(&mut app, &rnote_path);
        assert!(app.document.stroke_count() >= 400);
        assert_eq!(app.tab_count(), 2);
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("Opened "))
        );

        let missing = tmp.0.join("missing.rnote");
        open_path(&mut app, &missing);
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("Read error: "))
        );

        let corrupt = tmp.0.join("corrupt.rnote");
        std::fs::write(&corrupt, b"not-a-valid-rnote").expect("write corrupt");
        open_path(&mut app, &corrupt);
        assert_eq!(app.tab_count(), 2);
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("Failed to open file: "))
        );
    }

    #[test]
    fn import_pdf_path_handles_valid_and_invalid_files() {
        let tmp = TempDirGuard::new("rnote-egui-pdf");
        let bad_pdf = tmp.0.join("bad.pdf");
        std::fs::write(&bad_pdf, b"%PDF-broken").expect("write bad pdf");

        let mut app = RnoteApp::new();
        import_pdf_path(&mut app, &bad_pdf);
        assert_eq!(app.tab_count(), 1);
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|m| m.starts_with("PDF import failed: "))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn dialog_tokio_runtime_and_kdialog_filter_construct_cleanly() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("multi-thread Tokio runtime for XDG Portal dialogs should build");
        let sum = rt.block_on(async { 2 + 2 });
        assert_eq!(sum, 4);
        assert_eq!(
            format_kdialog_filter("Rnote Notebooks & PDFs", &["rnote", "pdf", "inkbook"]),
            "Rnote Notebooks & PDFs (*.rnote *.pdf *.inkbook)"
        );
    }
}
