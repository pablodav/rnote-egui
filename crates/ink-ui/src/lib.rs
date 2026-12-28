//! Shared `egui` UI, infinite canvas transform, stroke tessellation, PDF cache, and input handling.

pub mod canvas;
pub mod i18n;
pub mod icons;
pub mod input;
pub mod pdf_cache;
pub mod tessellate;
pub mod theme;
pub mod toolbar;

use canvas::{
    CanvasTransform, draw_document_pages, draw_format_borders, draw_grid, draw_origin_indicator,
};
use eframe::egui;
use i18n::I18n;
use ink_core::{
    BrushPreset, Color, Document, DocumentLayout, LayoutKind, PageFormat, PageOrientation,
    PaperConfig, PdfDocumentState, PdfProvider, ShapeKind, StorageError, Stroke, StrokeKey,
    StrokePoint, export_rnote_bytes, import_rnote_bytes, load_inkbook, save_inkbook,
};
use input::{
    ActiveTool, PointerSource, RoutedAction, SelectorMode, ShapeToolMode, StylusEnvelope,
    StylusEventQueue, StylusPhase, StylusToolKind, ToolMode,
};
use kurbo::{Point, Rect};
use pdf_cache::PdfTextureCache;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tessellate::{StrokeMeshCache, tessellate_stroke};

/// File dialog or host-level I/O requests emitted by the Rnote UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialogRequest {
    /// Open an existing `.inkbook`, `.rnote`, or `.pdf` file via chooser.
    OpenDocument,
    /// Open a specific path clicked in the Workspace sidebar tab.
    OpenPath(PathBuf),
    /// Choose a workspace directory to browse in the Workspace sidebar tab.
    SelectWorkspaceFolder,
    /// Save the active document to its current path (or prompt if unsaved).
    SaveDocument,
    /// Prompt for a new destination path and save the active document.
    SaveDocumentAs,
    /// Import a `.pdf` textbook into the active tab.
    ImportPdf,
}

/// Temporary canvas override when holding mouse secondary button / stylus barrel button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SecondaryButtonAction {
    /// No secondary override.
    #[default]
    None,
    /// Temporarily erase while dragging secondary button.
    Eraser,
    /// Temporarily pan canvas while dragging secondary button.
    Pan,
}

fn default_custom_w() -> f64 {
    793.7
}

fn default_custom_h() -> f64 {
    1122.5
}

fn default_active_width() -> f32 {
    3.5
}

fn default_eraser_width() -> f32 {
    14.0
}

fn default_typewriter_font_size() -> f32 {
    28.0
}

fn default_true() -> bool {
    true
}

fn default_locale() -> String {
    "en".to_owned()
}

/// Serializable user settings persisted across desktop restarts and inherited by new tabs/documents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    /// Default paper layout, format, grid pattern, grid color, border color, and background.
    pub paper: PaperConfig,
    /// Active UI language code (`"en"`, `"es"`, `"de"`, etc.).
    #[serde(default = "default_locale")]
    pub locale: String,
    /// Whether dark mode is active.
    pub dark_mode: bool,
    /// Whether the world-origin `×` indicator is displayed.
    #[serde(default = "default_true")]
    pub show_origin_indicator: bool,
    /// Whether floating pen options dock on the right edge.
    pub right_handed_palette_on_right: bool,
    /// Whether single-finger touch draws ink (instead of panning).
    pub touch_drawing: bool,
    /// Whether two-finger pinch zoom is blocked.
    pub block_pinch_zoom: bool,
    /// Secondary mouse / stylus barrel button override.
    pub secondary_button_action: SecondaryButtonAction,
    /// Default brush preset.
    pub active_preset: BrushPreset,
    /// Default brush width.
    #[serde(default = "default_active_width")]
    pub active_width: f32,
    /// Default eraser radius.
    #[serde(default = "default_eraser_width")]
    pub eraser_width: f32,
    /// Default typewriter font size.
    #[serde(default = "default_typewriter_font_size")]
    pub typewriter_font_size: f32,
    /// Active ink color.
    pub active_color: Color,
    /// Custom page width draft.
    #[serde(default = "default_custom_w")]
    pub custom_format_width: f64,
    /// Custom page height draft.
    #[serde(default = "default_custom_h")]
    pub custom_format_height: f64,
    /// Last selected workspace directory.
    pub workspace_dir: Option<PathBuf>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        let paper = PaperConfig {
            layout: DocumentLayout::a4_vertical(),
            ..Default::default()
        };
        Self {
            paper,
            locale: default_locale(),
            dark_mode: false,
            show_origin_indicator: true,
            right_handed_palette_on_right: false,
            touch_drawing: false,
            block_pinch_zoom: false,
            secondary_button_action: SecondaryButtonAction::Eraser,
            active_preset: BrushPreset::FountainPen,
            active_width: 3.5,
            eraser_width: 14.0,
            typewriter_font_size: 28.0,
            active_color: Color::BLACK,
            custom_format_width: 793.7,
            custom_format_height: 1122.5,
            workspace_dir: None,
        }
    }
}

impl AppPreferences {
    /// Serializes preferences to pretty JSON.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Deserializes preferences from JSON, filling missing fields with defaults.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// Active tab shown in the Left Document & Workspace Sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    /// Document layout, page format, grid, and workspace input settings.
    #[default]
    Settings,
    /// Workspace folder & file browser (`.inkbook`, `.rnote`, `.pdf`).
    Workspace,
}

struct BackgroundTab {
    title: String,
    subtitle: String,
    file_path: Option<PathBuf>,
    document: Document,
    transform: CanvasTransform,
    selected_strokes: Vec<StrokeKey>,
    pdf_provider: Option<Arc<dyn PdfProvider>>,
    pdf_doc: PdfDocumentState,
}

#[derive(Debug, Clone, Default)]
enum SelectorDragOp {
    #[default]
    None,
    Translate,
    Resize {
        anchor_world: Point,
        handle_start_world: Point,
        start_bounds: Rect,
        start_strokes: Vec<(StrokeKey, Stroke)>,
    },
    Rotate {
        center: Point,
        start_angle: f64,
        start_strokes: Vec<(StrokeKey, Stroke)>,
    },
    DrawPolygon,
    DrawRectangle {
        start: Point,
        current: Point,
    },
    DrawIntersectingPath,
}

/// Main multi-platform Rnote-egui application state.
pub struct RnoteApp {
    /// Active tab display title.
    pub active_title: String,
    /// Active tab subtitle (e.g. file path or `"Draft"`).
    pub active_subtitle: String,
    /// Core pure-Rust document.
    pub document: Document,
    /// Preferred paper settings inherited by new tabs, new documents, and restarts.
    pub default_paper: PaperConfig,
    /// Infinite canvas camera transform.
    pub transform: CanvasTransform,
    /// Active tool and gesture state.
    pub input: InputStateWrap,
    /// Active brush preset.
    pub active_preset: BrushPreset,
    /// Active ink color.
    pub active_color: Color,
    /// Optional shape interior fill color (`None` = outline only).
    pub active_fill_color: Option<Color>,
    /// Whether swatch / custom color edits target fill color instead of stroke color.
    pub editing_fill_color: bool,
    /// Whether the custom RGBA color-wheel popover is open.
    pub color_wheel_open: bool,
    /// Active base stroke width in world units.
    pub active_width: f32,
    /// Eraser cursor radius in screen pixels.
    pub eraser_width: f32,
    /// Typewriter font size in world points.
    pub typewriter_font_size: f32,
    /// Whether eraser deletes whole strokes or splits strokes at cursor.
    pub eraser_split_mode: bool,
    /// Whether the world-origin `×` indicator is displayed on blank paper.
    pub show_origin_indicator: bool,
    /// Active destination path for saving the current tab.
    pub active_file_path: Option<PathBuf>,
    /// Optional transient status toast shown in the canvas corner.
    pub status_message: Option<String>,
    /// Multi-language `.po` translation catalog (`English`, `Español`, `Deutsch`, etc.).
    pub i18n: I18n,
    /// Temporary action triggered by right-mouse / stylus secondary button drag.
    pub secondary_button_action: SecondaryButtonAction,
    /// Currently selected stroke keys (from Selector tool).
    pub selected_strokes: Vec<StrokeKey>,
    /// Preferred selection mode (`Rectangle`, `Polygon`, `Single`, or `IntersectingPath`).
    pub selector_mode: SelectorMode,
    /// Whether corner resize handles lock aspect ratio by default.
    pub selector_lock_aspect_ratio: bool,
    /// Whether dark paper theme is active.
    pub dark_mode: bool,
    /// Whether the left document/settings sidebar is open.
    pub sidebar_open: bool,
    /// Which tab is active in the left sidebar (`Settings` or `Workspace`).
    pub sidebar_tab: SidebarTab,
    /// Optional workspace directory shown in the `Workspace` sidebar tab.
    pub workspace_dir: Option<PathBuf>,
    /// Filtered notebook/PDF entries discovered inside `workspace_dir`.
    pub workspace_files: Vec<PathBuf>,
    /// Editable custom width draft (px) when `PageFormat::Custom` is selected.
    pub custom_format_width: f64,
    /// Editable custom height draft (px) when `PageFormat::Custom` is selected.
    pub custom_format_height: f64,
    /// Whether focus mode hides tabs and floating toolbars.
    pub focus_mode: bool,
    /// Whether the tool-options pill floats on the right edge instead of left.
    pub right_handed_palette_on_right: bool,
    /// Optional platform PDF provider (`hayro` on Desktop/Android, `PDFKit` on iPadOS).
    pub pdf_provider: Option<Arc<dyn PdfProvider>>,
    /// Stacked page layout for the open PDF.
    pub pdf_doc: PdfDocumentState,
    /// GPU texture cache for visible PDF pages.
    pub pdf_cache: PdfTextureCache,
    /// GPU texture cache for embedded bitmap & vector image strokes.
    image_cache: std::collections::HashMap<StrokeKey, egui::TextureHandle>,
    /// World-space mesh cache for committed strokes.
    mesh_cache: StrokeMeshCache,
    /// Stroke currently being drawn (not yet committed to [`Document`]).
    active_stroke: Option<Stroke>,
    /// Active shape drag start in world coordinates.
    active_shape_start: Option<Point>,
    /// Active lasso/intersecting path points in world coordinates.
    lasso_polygon: Vec<Point>,
    /// Active selection gesture (translate, corner resize, rotate, marquee, or path).
    selector_op: SelectorDragOp,
    /// Accumulated translation delta during an active selection drag (for single undo entry).
    selection_drag_total: (f64, f64),
    /// Shared queue for Apple Pencil, Android stylus, Wayland tablet & multi-touch events.
    pub ios_queue: StylusEventQueue,
    /// Last rendered central canvas viewport rect in screen points.
    last_canvas_rect: egui::Rect,
    /// Whether the active hardware stylus stroke started over the canvas (vs. UI chrome/popup).
    stylus_canvas_stroke_active: bool,
    /// Previous stylus screen position for barrel-pan / selection-drag deltas.
    stylus_prev_screen_pos: Option<egui::Pos2>,
    /// Currently down touchscreen finger IDs (`Event::Touch`).
    active_touches: BTreeMap<egui::TouchId, egui::Pos2>,
    /// Whether an uncommitted canvas stroke/shape/lasso was initiated by touch.
    active_stroke_from_touch: bool,
    /// Blocks 1-finger drawing after multi-touch or palm rejection until all fingers lift.
    suppress_touch_draw_until_all_up: bool,
    /// Active inline Typewriter edit state: `(world_anchor, draft_text, optional_existing_key)`.
    active_text_editor: Option<(Point, String, Option<StrokeKey>)>,
    /// Active laser pointer trail `(world_pos, app_time_s)`.
    laser_trail: Vec<(Point, f64)>,
    /// Active vertical space drag `(anchor_y, current_y)`.
    vertical_space_drag: Option<(f64, f64)>,
    /// Active marquee zoom box start in world coords.
    zoom_box_start: Option<Point>,
    /// Outbound host file dialog actions queued by UI buttons.
    pending_file_requests: Vec<FileDialogRequest>,
    /// Multi-tab notebook state (`tabs[active_tab]` mirrors the active fields).
    extra_tabs: Vec<BackgroundTab>,
    active_tab: usize,
    loaders_installed: bool,
}

/// Wrapper keeping `InputState` accessible under `app.input`.
pub type InputStateWrap = input::InputState;

impl std::fmt::Debug for RnoteApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RnoteApp")
            .field("title", &self.active_title)
            .field("stroke_count", &self.document.stroke_count())
            .field("transform", &self.transform)
            .field("active_tool", &self.input.active_tool)
            .field("pdf_pages", &self.pdf_doc.pages.len())
            .finish()
    }
}

impl Default for RnoteApp {
    fn default() -> Self {
        Self::new()
    }
}

impl RnoteApp {
    /// Creates a new [`RnoteApp`] with Rnote-style A4 paper, transform, and pen defaults.
    #[must_use]
    pub fn new() -> Self {
        let mut doc = Document::new();
        doc.paper.layout = DocumentLayout::a4_vertical();
        let default_paper = doc.paper.clone();
        Self {
            active_title: "New Document".to_owned(),
            active_subtitle: "Draft".to_owned(),
            document: doc,
            default_paper,
            transform: CanvasTransform::default(),
            input: input::InputState::default(),
            active_preset: BrushPreset::FountainPen,
            active_color: Color::BLACK,
            active_fill_color: None,
            editing_fill_color: false,
            color_wheel_open: false,
            active_width: 3.5,
            eraser_width: 14.0,
            typewriter_font_size: 28.0,
            eraser_split_mode: true,
            show_origin_indicator: true,
            active_file_path: None,
            status_message: None,
            i18n: I18n::english(),
            secondary_button_action: SecondaryButtonAction::Eraser,
            selected_strokes: Vec::new(),
            selector_mode: SelectorMode::Rectangle,
            selector_lock_aspect_ratio: false,
            dark_mode: false,
            sidebar_open: false,
            sidebar_tab: SidebarTab::Settings,
            workspace_dir: std::env::current_dir().ok(),
            workspace_files: Vec::new(),
            custom_format_width: 793.7,
            custom_format_height: 1122.5,
            focus_mode: false,
            right_handed_palette_on_right: false,
            pdf_provider: None,
            pdf_doc: PdfDocumentState::default(),
            pdf_cache: PdfTextureCache::default(),
            image_cache: std::collections::HashMap::new(),
            mesh_cache: StrokeMeshCache::default(),
            active_stroke: None,
            active_shape_start: None,
            lasso_polygon: Vec::new(),
            selector_op: SelectorDragOp::None,
            selection_drag_total: (0.0, 0.0),
            ios_queue: StylusEventQueue::default(),
            last_canvas_rect: egui::Rect::NOTHING,
            stylus_canvas_stroke_active: false,
            stylus_prev_screen_pos: None,
            active_touches: BTreeMap::new(),
            active_stroke_from_touch: false,
            suppress_touch_draw_until_all_up: false,
            active_text_editor: None,
            laser_trail: Vec::new(),
            vertical_space_drag: None,
            zoom_box_start: None,
            pending_file_requests: Vec::new(),
            extra_tabs: vec![BackgroundTab {
                title: "New Document".to_owned(),
                subtitle: "Draft".to_owned(),
                file_path: None,
                document: Document::new(),
                transform: CanvasTransform::default(),
                selected_strokes: Vec::new(),
                pdf_provider: None,
                pdf_doc: PdfDocumentState::default(),
            }],
            active_tab: 0,
            loaders_installed: false,
        }
    }

    /// Creates a new [`RnoteApp`] initialized using the host system locale (`LC_ALL`/`LANG`).
    #[must_use]
    pub fn with_system_locale() -> Self {
        let mut app = Self::new();
        app.set_locale(&i18n::detect_system_locale());
        app
    }

    /// Syncs `default_paper` from the active document's paper settings.
    pub fn sync_default_paper(&mut self) {
        self.default_paper = self.document.paper.clone();
    }

    /// Captures all user settings and default paper styles for persistence across restarts.
    #[must_use]
    pub fn snapshot_preferences(&self) -> AppPreferences {
        AppPreferences {
            paper: self.default_paper.clone(),
            locale: self.i18n.locale().to_owned(),
            dark_mode: self.dark_mode,
            show_origin_indicator: self.show_origin_indicator,
            right_handed_palette_on_right: self.right_handed_palette_on_right,
            touch_drawing: self.input.touch_drawing,
            block_pinch_zoom: self.input.block_pinch_zoom,
            secondary_button_action: self.secondary_button_action,
            active_preset: self.active_preset,
            active_width: self.active_width,
            eraser_width: self.eraser_width,
            typewriter_font_size: self.typewriter_font_size,
            active_color: self.active_color,
            custom_format_width: self.custom_format_width,
            custom_format_height: self.custom_format_height,
            workspace_dir: self.workspace_dir.clone(),
        }
    }

    /// Applies saved user settings to global app preferences (and active blank document paper if requested).
    pub fn apply_preferences(&mut self, prefs: &AppPreferences, apply_paper_to_active_doc: bool) {
        self.default_paper = prefs.paper.clone();
        if apply_paper_to_active_doc {
            self.document.paper = prefs.paper.clone();
        }
        self.set_locale(&prefs.locale);
        self.dark_mode = prefs.dark_mode;
        self.show_origin_indicator = prefs.show_origin_indicator;
        self.right_handed_palette_on_right = prefs.right_handed_palette_on_right;
        self.input.touch_drawing = prefs.touch_drawing;
        self.input.block_pinch_zoom = prefs.block_pinch_zoom;
        self.secondary_button_action = prefs.secondary_button_action;
        self.active_preset = prefs.active_preset;
        self.active_width = prefs.active_width.clamp(0.5, 64.0);
        self.eraser_width = prefs.eraser_width.clamp(2.0, 96.0);
        self.typewriter_font_size = prefs.typewriter_font_size.clamp(8.0, 144.0);
        self.active_color = prefs.active_color;
        self.custom_format_width = prefs.custom_format_width.clamp(200.0, 4000.0);
        self.custom_format_height = prefs.custom_format_height.clamp(200.0, 4000.0);
        if let Some(ref dir) = prefs.workspace_dir {
            self.workspace_dir = Some(dir.clone());
            self.refresh_workspace_files();
        }
    }

    /// Switches the UI translation catalog to `code` (`"en"`, `"es"`, `"de"`, `"fr"`, etc.).
    pub fn set_locale(&mut self, code: &str) {
        let was_default_title = self.active_title == "New Document"
            || self.active_title == self.i18n.tr("New Document");
        let was_default_sub =
            self.active_subtitle == "Draft" || self.active_subtitle == self.i18n.tr("Draft");
        self.i18n = I18n::from_locale(code);
        if was_default_title {
            self.active_title = self.i18n.tr("New Document").to_owned();
        }
        if was_default_sub {
            self.active_subtitle = self.i18n.tr("Draft").to_owned();
        }
    }

    /// Convenience helper translating `msgid` through the active locale catalog.
    #[must_use]
    pub fn tr<'a>(&'a self, msgid: &'a str) -> &'a str {
        self.i18n.tr(msgid)
    }

    /// Inverts brightness of paper background, pattern lines, and page borders cleanly.
    pub fn invert_color_brightness(&mut self) {
        let inv = |c: Color| Color::new(1.0 - c.r, 1.0 - c.g, 1.0 - c.b, c.a);
        self.document.paper.background = inv(self.document.paper.background);
        self.document.paper.grid_color = inv(self.document.paper.grid_color);
        self.document.paper.format_border_color = inv(self.document.paper.format_border_color);
        self.dark_mode = !self.dark_mode;
        self.sync_default_paper();
    }

    /// Returns total open tab count.
    #[must_use]
    pub fn tab_count(&self) -> usize {
        self.extra_tabs.len()
    }

    /// Returns the index of the active tab.
    #[must_use]
    pub fn active_tab_index(&self) -> usize {
        self.active_tab
    }

    /// Returns the title of tab `idx`.
    #[must_use]
    pub fn tab_title(&self, idx: usize) -> &str {
        if idx == self.active_tab {
            &self.active_title
        } else {
            self.extra_tabs
                .get(idx)
                .map_or("Untitled", |t| t.title.as_str())
        }
    }

    /// Adds a display-only or interactive background tab inheriting [`Self::default_paper`].
    pub fn add_tab_label(&mut self, title: impl Into<String>, subtitle: impl Into<String>) {
        let mut doc = Document::new();
        doc.paper = self.default_paper.clone();
        self.extra_tabs.push(BackgroundTab {
            title: title.into(),
            subtitle: subtitle.into(),
            file_path: None,
            document: doc,
            transform: CanvasTransform::default(),
            selected_strokes: Vec::new(),
            pdf_provider: None,
            pdf_doc: PdfDocumentState::default(),
        });
    }

    /// Opens and switches to a brand-new blank tab inheriting current paper defaults.
    pub fn add_new_tab(&mut self) {
        let num = self.extra_tabs.len() + 1;
        let draft = self.i18n.tr("Draft").to_owned();
        self.add_tab_label(format!("Document {num}"), draft);
        self.switch_tab(self.extra_tabs.len() - 1);
    }

    /// Starts a fresh blank document in the active tab inheriting current paper defaults.
    pub fn new_document(&mut self) {
        self.commit_active_text();
        let mut doc = Document::new();
        doc.paper = self.default_paper.clone();
        self.document = doc;
        self.active_title = self.i18n.tr("New Document").to_owned();
        self.active_subtitle = self.i18n.tr("Draft").to_owned();
        self.active_file_path = None;
        self.selected_strokes.clear();
        self.lasso_polygon.clear();
        self.active_stroke = None;
        self.active_shape_start = None;
        self.pdf_provider = None;
        self.pdf_doc = PdfDocumentState::default();
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
        self.mesh_cache = StrokeMeshCache::default();
        self.return_to_origin();
    }

    /// Closes tab `idx` if more than one tab is open, returning `true` when closed.
    pub fn close_tab(&mut self, idx: usize) -> bool {
        if self.extra_tabs.len() <= 1 || idx >= self.extra_tabs.len() {
            return false;
        }
        self.commit_active_text();
        if idx == self.active_tab {
            let next_idx = if idx > 0 { idx - 1 } else { 1 };
            self.switch_tab(next_idx);
            self.extra_tabs.remove(idx);
            if self.active_tab > idx {
                self.active_tab -= 1;
            }
        } else {
            self.extra_tabs.remove(idx);
            if self.active_tab > idx {
                self.active_tab -= 1;
            }
        }
        self.mesh_cache = StrokeMeshCache::default();
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
        true
    }

    /// Switches the active tab index, preserving current document state.
    pub fn switch_tab(&mut self, new_idx: usize) {
        if new_idx >= self.extra_tabs.len() || new_idx == self.active_tab {
            return;
        }
        self.commit_active_text();
        self.swap_active_tab_storage(self.active_tab);
        self.active_tab = new_idx;
        self.swap_active_tab_storage(self.active_tab);
        self.mesh_cache = StrokeMeshCache::default();
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
    }

    fn swap_active_tab_storage(&mut self, idx: usize) {
        let Some(slot) = self.extra_tabs.get_mut(idx) else {
            return;
        };
        std::mem::swap(&mut self.active_title, &mut slot.title);
        std::mem::swap(&mut self.active_subtitle, &mut slot.subtitle);
        std::mem::swap(&mut self.active_file_path, &mut slot.file_path);
        std::mem::swap(&mut self.document, &mut slot.document);
        std::mem::swap(&mut self.transform, &mut slot.transform);
        std::mem::swap(&mut self.selected_strokes, &mut slot.selected_strokes);
        std::mem::swap(&mut self.pdf_provider, &mut slot.pdf_provider);
        std::mem::swap(&mut self.pdf_doc, &mut slot.pdf_doc);
    }

    /// Resets camera zoom to `100%` and returns to world origin `(0, 0)`.
    pub fn return_to_origin(&mut self) {
        self.transform.zoom = 1.0;
        self.transform.offset = egui::vec2(64.0, 24.0);
    }

    /// Adjusts camera zoom so an A4/formatted page or loaded PDF page fills the viewport width cleanly.
    pub fn zoom_fit_width(&mut self, viewport_width: f32) {
        let content_w = if let Some(first_page) = self.pdf_doc.pages.first() {
            first_page.world_rect.width() as f32
        } else {
            self.document.paper.layout.page_width().unwrap_or(793.7) as f32
        };
        let target_w = (viewport_width - 56.0).max(200.0);
        let zoom = (target_w / content_w.max(100.0))
            .clamp(CanvasTransform::MIN_ZOOM, CanvasTransform::MAX_ZOOM);
        self.transform.zoom = zoom;
        let origin_x = self
            .pdf_doc
            .pages
            .first()
            .map_or(0.0, |p| p.world_rect.x0 as f32);
        self.transform.offset.x = (viewport_width - content_w * zoom) * 0.5 - origin_x * zoom;
        self.transform.offset.y = 24.0;
    }

    /// Refreshes `workspace_files` by scanning `workspace_dir` for `.inkbook`, `.rnote`, and `.pdf` files.
    pub fn refresh_workspace_files(&mut self) {
        let Some(dir) = &self.workspace_dir else {
            self.workspace_files.clear();
            return;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("inkbook")
                            || ext.eq_ignore_ascii_case("rnote")
                            || ext.eq_ignore_ascii_case("pdf")
                    })
            })
            .collect();
        files.sort();
        self.workspace_files = files;
    }

    /// Applies layout kind, page format, and orientation cleanly.
    pub fn set_document_layout_and_format(
        &mut self,
        kind: LayoutKind,
        format: PageFormat,
        orientation: PageOrientation,
    ) {
        self.document.paper.apply_format(format, orientation);
        self.document.paper.apply_layout(kind);
        self.sync_default_paper();
    }

    /// Clears all strokes in the active document (undoable via Undo).
    pub fn clear_document(&mut self) {
        self.active_text_editor = None;
        self.selected_strokes.clear();
        let removed = self.document.clear();
        if removed > 0 {
            self.status_message = Some(format!("Cleared {removed} strokes (Ctrl+Z to undo)"));
        }
    }

    /// Queues a host-level file dialog action (e.g. desktop OS Save/Open dialog).
    pub fn request_file_action(&mut self, req: FileDialogRequest) {
        self.pending_file_requests.push(req);
    }

    /// Drains queued file dialog requests for the platform shell to handle.
    #[must_use]
    pub fn take_file_requests(&mut self) -> Vec<FileDialogRequest> {
        std::mem::take(&mut self.pending_file_requests)
    }

    /// Serializes the active document to upstream-compatible `.rnote` (v0.15) bytes.
    pub fn save_rnote_bytes(&self) -> Result<Vec<u8>, StorageError> {
        export_rnote_bytes(&self.document)
    }

    /// Serializes the active document to legacy `.inkbook` gzipped JSON bytes.
    pub fn save_inkbook_bytes(&self) -> Result<Vec<u8>, StorageError> {
        save_inkbook(&self.document)
    }

    fn find_tab_by_path(&self, path: &std::path::Path) -> Option<usize> {
        if self.active_file_path.as_deref() == Some(path) {
            return Some(self.active_tab);
        }
        self.extra_tabs
            .iter()
            .enumerate()
            .find(|(idx, slot)| *idx != self.active_tab && slot.file_path.as_deref() == Some(path))
            .map(|(idx, _)| idx)
    }

    /// Loads an `.inkbook` or `.rnote` byte slice into the active tab.
    pub fn load_document_from_bytes(
        &mut self,
        title: impl Into<String>,
        path: Option<PathBuf>,
        ext: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let doc = if ext.eq_ignore_ascii_case("rnote") {
            import_rnote_bytes(bytes)?
        } else {
            load_inkbook(bytes)?
        };
        self.commit_active_text();
        self.document = doc;
        self.active_title = title.into();
        self.active_subtitle = path
            .as_ref()
            .map_or_else(|| "Imported".to_owned(), |p| p.display().to_string());
        self.active_file_path = path;
        self.selected_strokes.clear();
        self.lasso_polygon.clear();
        self.active_stroke = None;
        self.active_shape_start = None;
        self.pdf_provider = None;
        self.pdf_doc = PdfDocumentState::default();
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
        self.mesh_cache = StrokeMeshCache::default();
        self.return_to_origin();
        Ok(())
    }

    /// Opens an `.rnote` or `.inkbook` byte slice in a new tab while keeping all other open tabs intact.
    ///
    /// If a tab already has the same `path` open, switches to that tab and reloads cleanly.
    pub fn open_document_in_new_tab(
        &mut self,
        title: impl Into<String>,
        path: Option<PathBuf>,
        ext: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let doc = if ext.eq_ignore_ascii_case("rnote") {
            import_rnote_bytes(bytes)?
        } else {
            load_inkbook(bytes)?
        };
        if let Some(ref p) = path
            && let Some(existing) = self.find_tab_by_path(p)
        {
            self.switch_tab(existing);
        } else {
            self.add_new_tab();
        }
        self.document = doc;
        self.active_title = title.into();
        self.active_subtitle = path
            .as_ref()
            .map_or_else(|| "Imported".to_owned(), |p| p.display().to_string());
        self.active_file_path = path;
        self.selected_strokes.clear();
        self.lasso_polygon.clear();
        self.active_stroke = None;
        self.active_shape_start = None;
        self.pdf_provider = None;
        self.pdf_doc = PdfDocumentState::default();
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
        self.mesh_cache = StrokeMeshCache::default();
        self.return_to_origin();
        Ok(())
    }

    /// Opens a PDF document in a new tab while keeping all other open tabs intact.
    pub fn open_pdf_in_new_tab(
        &mut self,
        title: impl Into<String>,
        path: Option<PathBuf>,
        provider: Arc<dyn PdfProvider>,
    ) -> Result<(), ink_core::PdfError> {
        let layout_state = PdfDocumentState::from_provider(provider.as_ref(), 24.0)?;
        if let Some(ref p) = path
            && let Some(existing) = self.find_tab_by_path(p)
        {
            self.switch_tab(existing);
        } else {
            self.add_new_tab();
        }
        let mut doc = Document::new();
        doc.paper = self.default_paper.clone();
        self.document = doc;
        self.active_title = title.into();
        self.active_subtitle = path
            .as_ref()
            .map_or_else(|| "PDF Textbook".to_owned(), |p| p.display().to_string());
        self.active_file_path = path;
        self.selected_strokes.clear();
        self.lasso_polygon.clear();
        self.active_stroke = None;
        self.active_shape_start = None;
        self.pdf_doc = layout_state;
        self.pdf_provider = Some(provider);
        self.pdf_cache = PdfTextureCache::default();
        self.image_cache.clear();
        self.mesh_cache = StrokeMeshCache::default();
        self.return_to_origin();
        Ok(())
    }

    /// Commits any active inline Typewriter editor text into the document.
    pub fn commit_active_text(&mut self) {
        let Some((anchor, text, existing_key)) = self.active_text_editor.take() else {
            return;
        };
        let trimmed = text.trim_end().to_owned();
        if trimmed.is_empty() {
            if let Some(k) = existing_key {
                self.document.remove_stroke(k);
            }
            return;
        }
        let stroke = Stroke::new_text(
            anchor,
            trimmed,
            self.active_color,
            self.typewriter_font_size,
        );
        if let Some(k) = existing_key {
            self.document.replace_stroke(k, stroke);
        } else {
            self.document.add_stroke(stroke);
        }
    }

    /// Toggles dark/light paper theme and updates default paper color accordingly.
    pub fn toggle_dark_mode(&mut self) {
        self.dark_mode = !self.dark_mode;
        if self.dark_mode {
            self.document.paper.background = Color::PAPER_DARK;
            self.document.paper.grid_color = Color::new(0.45, 0.50, 0.60, 0.55);
            self.document.paper.format_border_color = Color::new(0.32, 0.36, 0.44, 0.90);
            if self.active_color == Color::BLACK {
                self.active_color = Color::new(0.95, 0.96, 0.98, 1.0);
            }
        } else {
            self.document.paper.background = Color::PAPER_LIGHT;
            self.document.paper.grid_color = Color::DEFAULT_GRID_LIGHT;
            self.document.paper.format_border_color = Color::new(0.68, 0.72, 0.78, 0.85);
            if self.active_color == Color::new(0.95, 0.96, 0.98, 1.0) {
                self.active_color = Color::BLACK;
            }
        }
        self.sync_default_paper();
    }

    /// Loads a PDF provider and computes its vertical page layout.
    pub fn set_pdf_provider(
        &mut self,
        provider: Arc<dyn PdfProvider>,
    ) -> Result<(), ink_core::PdfError> {
        self.pdf_doc = PdfDocumentState::from_provider(provider.as_ref(), 24.0)?;
        self.pdf_provider = Some(provider);
        Ok(())
    }

    /// Jumps the camera smoothly to a 0-based PDF page index.
    pub fn jump_to_pdf_page(&mut self, page_index: usize, viewport_size: egui::Vec2) {
        if let Some(layout) = self.pdf_doc.pages.get(page_index) {
            let center = layout.world_rect.center();
            self.transform.offset = egui::vec2(
                viewport_size.x * 0.5 - (center.x as f32) * self.transform.zoom,
                24.0 - (layout.world_rect.y0 as f32) * self.transform.zoom,
            );
        }
    }

    /// Returns the most recent central canvas rect (excluding HeaderBar, Tabs, and Left Sidebar).
    #[must_use]
    pub fn last_canvas_rect(&self) -> egui::Rect {
        self.last_canvas_rect
    }

    /// Returns true if a screen point belongs to the bare drawing canvas rather than sidebars or floating overlays.
    #[must_use]
    pub fn is_canvas_hit(&self, ctx: &egui::Context, pos: egui::Pos2) -> bool {
        let overlay = ctx
            .layer_id_at(pos)
            .is_some_and(|id| id.order != egui::Order::Background);
        !overlay && self.last_canvas_rect.is_positive() && self.last_canvas_rect.contains(pos)
    }

    /// Renders the Rnote-faithful UI and handles canvas input inside an [`egui::Ui`].
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.loaders_installed {
            egui_extras::install_image_loaders(&ctx);
            ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            self.loaders_installed = true;
        }
        theme::apply_theme(&ctx, self.dark_mode);
        self.handle_shortcuts(&ctx);

        let _header_bottom = toolbar::draw_headerbar(self, ui);
        let _tabs_bottom = toolbar::draw_tabs_bar(self, ui);
        toolbar::draw_left_sidebar(self, ui);

        let surround_bg = if !matches!(self.document.paper.layout, DocumentLayout::Infinite)
            || !self.pdf_doc.pages.is_empty()
        {
            if self.dark_mode {
                egui::Color32::from_rgb(24, 26, 30)
            } else {
                egui::Color32::from_rgb(225, 228, 232)
            }
        } else {
            theme::to_egui_color(self.document.paper.background)
        };

        let mut canvas_rect = ctx.content_rect();
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::NONE.fill(surround_bg))
            .show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                canvas_rect = rect;
                self.last_canvas_rect = rect;
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let painter = ui.painter_at(rect);

                let page_clips = if self.pdf_doc.pages.is_empty() {
                    draw_document_pages(
                        &painter,
                        rect,
                        &self.transform,
                        &self.document.paper,
                        self.dark_mode,
                    )
                } else {
                    Vec::new()
                };
                draw_grid(
                    &painter,
                    rect,
                    &self.transform,
                    &self.document.paper,
                    &page_clips,
                );
                if self.pdf_doc.pages.is_empty() {
                    draw_format_borders(&painter, rect, &self.transform, &self.document.paper);
                }
                if self.show_origin_indicator && self.pdf_doc.pages.is_empty() {
                    draw_origin_indicator(&painter, &self.transform, &self.document.paper);
                }
                self.draw_pdf_pages(&ctx, &painter, rect);
                self.drain_stylus_and_touch_events(&ctx, rect);
                self.handle_canvas_pointer(ui, &response);
                self.draw_strokes(&ctx, &painter, rect);
                self.draw_overlays(&painter, ctx.input(|i| i.time));
            });

        self.draw_active_text_editor(&ctx);
        toolbar::draw_color_picker_pill(self, &ctx, canvas_rect);
        toolbar::draw_pen_options_sidebar(self, &ctx, canvas_rect);
        toolbar::draw_pen_picker_pill(self, &ctx, canvas_rect);
        if let Some(msg) = self.status_message.clone() {
            egui::Area::new(egui::Id::unique("rnote_status_toast"))
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(egui::pos2(
                    canvas_rect.min.x + 14.0,
                    canvas_rect.max.y - 14.0,
                ))
                .show(&ctx, |ui| {
                    crate::theme::floating_pill_frame(ui.style(), self.dark_mode).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(msg).size(11.5));
                            if ui.small_button("×").clicked() {
                                self.status_message = None;
                            }
                        });
                    });
                });
        }
    }

    fn drain_stylus_and_touch_events(&mut self, ctx: &egui::Context, canvas_rect: egui::Rect) {
        for g in self.ios_queue.drain_pan_zoom() {
            if self.input.route_pointer(PointerSource::Touch, 2) == RoutedAction::PanZoom {
                self.cancel_in_progress_touch_tool();
                self.transform.pan_screen(egui::vec2(g.pan_dx, g.pan_dy));
                if (g.zoom_factor - 1.0).abs() > 1e-4 {
                    self.transform
                        .zoom_at_screen_pos(egui::pos2(g.anchor_x, g.anchor_y), g.zoom_factor);
                }
            }
        }

        for env in self.ios_queue.drain_stylus_envelopes() {
            self.apply_stylus_envelope(ctx, canvas_rect, env);
        }
    }

    fn cancel_in_progress_touch_tool(&mut self) {
        if self.active_stroke_from_touch {
            self.active_stroke = None;
            self.active_shape_start = None;
            self.lasso_polygon.clear();
            self.cancel_selector_op();
            self.vertical_space_drag = None;
            self.zoom_box_start = None;
            self.active_stroke_from_touch = false;
        }
    }

    fn cancel_selector_op(&mut self) {
        match std::mem::take(&mut self.selector_op) {
            SelectorDragOp::Resize { start_strokes, .. }
            | SelectorDragOp::Rotate { start_strokes, .. } => {
                self.document.restore_strokes_snapshot(&start_strokes);
                self.mesh_cache.invalidate_keys(&self.selected_strokes);
            }
            SelectorDragOp::Translate => {
                let (dx, dy) = self.selection_drag_total;
                self.document
                    .translate_strokes(&self.selected_strokes, -dx, -dy, false);
            }
            SelectorDragOp::None
            | SelectorDragOp::DrawPolygon
            | SelectorDragOp::DrawRectangle { .. }
            | SelectorDragOp::DrawIntersectingPath => {}
        }
        self.lasso_polygon.clear();
        self.selection_drag_total = (0.0, 0.0);
    }

    fn apply_stylus_envelope(
        &mut self,
        ctx: &egui::Context,
        canvas_rect: egui::Rect,
        env: StylusEnvelope,
    ) {
        let sample = env.sample;
        let pos = egui::pos2(sample.x, sample.y);
        let now_s = ctx.input(|i| i.time);

        match sample.phase {
            StylusPhase::Began => {
                let over_overlay = ctx
                    .layer_id_at(pos)
                    .is_some_and(|id| id.order != egui::Order::Background);
                if !canvas_rect.contains(pos) || over_overlay {
                    self.stylus_canvas_stroke_active = false;
                    self.input.stylus_active = false;
                    return;
                }
                self.input.stylus_active = true;
                self.stylus_canvas_stroke_active = true;
                self.stylus_prev_screen_pos = Some(pos);
                // Any concurrent touch gesture must be cancelled for palm rejection.
                self.cancel_in_progress_touch_tool();

                if env.tool_kind == StylusToolKind::Eraser
                    || (env.barrel_button
                        && self.secondary_button_action == SecondaryButtonAction::Eraser)
                {
                    self.erase_at_screen(pos);
                    return;
                }
                if env.barrel_button && self.secondary_button_action == SecondaryButtonAction::Pan {
                    return;
                }

                match self.input.active_tool {
                    ActiveTool::Pen => {
                        self.start_pen_at(pos, sample.pressure.max(0.05), sample.timestamp_s);
                    }
                    ActiveTool::Shape(_) => self.start_shape_at(pos),
                    ActiveTool::Typewriter => self.open_typewriter_at(pos),
                    ActiveTool::Eraser => self.erase_at_screen(pos),
                    ActiveTool::Selector(mode) => {
                        let shift_down = ctx.input(|i| i.modifiers.shift);
                        self.start_selector_at(mode, pos, shift_down);
                    }
                    ActiveTool::Tools(mode) => self.tools_start_at(mode, pos),
                }
            }
            StylusPhase::Moved => {
                if !self.stylus_canvas_stroke_active {
                    return;
                }
                let prev = self.stylus_prev_screen_pos.replace(pos).unwrap_or(pos);
                if env.tool_kind == StylusToolKind::Eraser
                    || (env.barrel_button
                        && self.secondary_button_action == SecondaryButtonAction::Eraser)
                {
                    self.erase_at_screen(pos);
                    return;
                }
                if env.barrel_button && self.secondary_button_action == SecondaryButtonAction::Pan {
                    self.transform.pan_screen(pos - prev);
                    return;
                }

                match self.input.active_tool {
                    ActiveTool::Pen => {
                        self.move_pen_at(pos, sample.pressure.max(0.05), sample.timestamp_s);
                    }
                    ActiveTool::Shape(mode) => self.move_shape_at(mode, pos),
                    ActiveTool::Typewriter => {}
                    ActiveTool::Eraser => self.erase_at_screen(pos),
                    ActiveTool::Selector(_) => {
                        let shift_down = ctx.input(|i| i.modifiers.shift);
                        self.move_selector_at(pos, pos - prev, shift_down);
                    }
                    ActiveTool::Tools(mode) => self.tools_move_at(ctx, mode, pos, now_s),
                }
            }
            StylusPhase::Ended | StylusPhase::Cancelled => {
                let was_active = self.stylus_canvas_stroke_active;
                self.input.stylus_active = false;
                self.stylus_canvas_stroke_active = false;
                self.stylus_prev_screen_pos = None;
                if !was_active {
                    return;
                }
                if sample.phase == StylusPhase::Cancelled {
                    self.active_stroke = None;
                    self.active_shape_start = None;
                    self.cancel_selector_op();
                    self.vertical_space_drag = None;
                    self.zoom_box_start = None;
                    return;
                }

                if env.tool_kind == StylusToolKind::Eraser
                    || (env.barrel_button
                        && self.secondary_button_action != SecondaryButtonAction::None)
                {
                    return;
                }

                match self.input.active_tool {
                    ActiveTool::Pen => self.finish_pen(),
                    ActiveTool::Shape(_) => self.finish_shape(),
                    ActiveTool::Typewriter | ActiveTool::Eraser => {}
                    ActiveTool::Selector(mode) => {
                        let shift_down = ctx.input(|i| i.modifiers.shift);
                        self.finish_selector(mode, pos, shift_down);
                    }
                    ActiveTool::Tools(mode) => self.tools_end_at(mode, canvas_rect, pos),
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (undo, redo) = ctx.input(|i| {
            let undo = i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift;
            let redo = (i.modifiers.command && i.key_pressed(egui::Key::Z) && i.modifiers.shift)
                || (i.modifiers.command && i.key_pressed(egui::Key::Y));
            (undo, redo)
        });
        if undo {
            self.document.undo();
            self.selected_strokes.clear();
        } else if redo {
            self.document.redo();
            self.selected_strokes.clear();
        }
    }

    fn handle_canvas_pointer(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let was_touch_active = !self.active_touches.is_empty();
        let (
            saw_touch_event,
            multi_touch,
            zoom_factor_delta,
            scroll_delta,
            hover_pos,
            middle_down,
            secondary_down,
            space_down,
        ) = ui.input(|i| {
            let mut saw_touch = false;
            for ev in &i.events {
                if let egui::Event::Touch { id, phase, pos, .. } = ev {
                    saw_touch = true;
                    match phase {
                        egui::TouchPhase::Start | egui::TouchPhase::Move => {
                            self.active_touches.insert(*id, *pos);
                        }
                        egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                            self.active_touches.remove(id);
                        }
                    }
                }
            }
            (
                saw_touch,
                i.multi_touch(),
                i.zoom_delta(),
                i.smooth_scroll_delta.y,
                i.pointer.hover_pos(),
                i.pointer.middle_down(),
                i.pointer.secondary_down(),
                i.key_down(egui::Key::Space),
            )
        });

        let effective_touch_count =
            self.active_touches
                .len()
                .max(if multi_touch.is_some() { 2 } else { 0 });

        if response.hovered()
            && scroll_delta.abs() > f32::EPSILON
            && let Some(pointer_pos) = hover_pos
        {
            let zoom_factor = (scroll_delta * 0.002).exp();
            self.transform.zoom_at_screen_pos(pointer_pos, zoom_factor);
        } else if response.hovered()
            && multi_touch.is_none()
            && !self.input.block_pinch_zoom
            && (zoom_factor_delta - 1.0).abs() > 1e-4
            && let Some(pointer_pos) = hover_pos
        {
            self.transform
                .zoom_at_screen_pos(pointer_pos, zoom_factor_delta);
        }

        // Two-or-more finger touch always navigates (pan + pinch zoom) and never paints.
        if effective_touch_count >= 2 {
            self.suppress_touch_draw_until_all_up = true;
            self.cancel_in_progress_touch_tool();
            let routed = self
                .input
                .route_pointer(PointerSource::Touch, effective_touch_count);
            if let Some(mt) = multi_touch {
                match routed {
                    RoutedAction::PanZoom => {
                        self.transform.pan_screen(mt.translation_delta);
                        if (mt.zoom_delta - 1.0).abs() > 1e-4 {
                            self.transform
                                .zoom_at_screen_pos(mt.center_pos, mt.zoom_delta);
                        }
                    }
                    RoutedAction::Pan => {
                        self.transform.pan_screen(mt.translation_delta);
                    }
                    RoutedAction::IgnoredPalm | RoutedAction::Tool => {}
                }
            }
            return;
        }

        if self.active_touches.is_empty() && !saw_touch_event {
            self.suppress_touch_draw_until_all_up = false;
        }

        // Active hardware stylus suppresses synthetic/touch events on canvas for palm rejection.
        if self.input.stylus_active {
            self.cancel_in_progress_touch_tool();
            return;
        }

        if middle_down && response.dragged() {
            self.transform.pan_screen(response.drag_delta());
            return;
        }

        if space_down && response.dragged_by(egui::PointerButton::Primary) {
            self.transform.pan_screen(response.drag_delta());
            return;
        }

        if secondary_down {
            match self.secondary_button_action {
                SecondaryButtonAction::None => {}
                SecondaryButtonAction::Pan => {
                    if response.dragged() {
                        self.transform.pan_screen(response.drag_delta());
                    }
                    return;
                }
                SecondaryButtonAction::Eraser => {
                    if (response.dragged() || response.clicked())
                        && let Some(pos) = response.interact_pointer_pos()
                    {
                        self.erase_at_screen(pos);
                    }
                    return;
                }
            }
        }

        let is_touch = was_touch_active || saw_touch_event;
        if is_touch {
            let touch_count = effective_touch_count.max(1);
            match self.input.route_pointer(PointerSource::Touch, touch_count) {
                RoutedAction::Pan | RoutedAction::PanZoom => {
                    self.cancel_in_progress_touch_tool();
                    if response.dragged_by(egui::PointerButton::Primary) {
                        self.transform.pan_screen(response.drag_delta());
                    }
                    return;
                }
                RoutedAction::IgnoredPalm => {
                    self.cancel_in_progress_touch_tool();
                    return;
                }
                RoutedAction::Tool => {
                    if self.suppress_touch_draw_until_all_up {
                        return;
                    }
                    self.active_stroke_from_touch = true;
                }
            }
        } else if self.input.route_pointer(PointerSource::Mouse, 0) != RoutedAction::Tool {
            return;
        } else {
            self.active_stroke_from_touch = false;
        }

        match self.input.active_tool {
            ActiveTool::Pen => self.handle_pen_drag(response),
            ActiveTool::Shape(mode) => self.handle_shape_drag(response, mode),
            ActiveTool::Typewriter => self.handle_typewriter_click(response),
            ActiveTool::Eraser => self.handle_eraser_drag(response),
            ActiveTool::Selector(mode) => self.handle_selector_interaction(ui, response, mode),
            ActiveTool::Tools(mode) => self.handle_tools_drag(ui, response, mode),
        }

        if (!is_touch && response.drag_stopped_by(egui::PointerButton::Primary))
            || (is_touch && self.active_touches.is_empty())
        {
            self.active_stroke_from_touch = false;
        }
    }

    fn start_pen_at(&mut self, pos: egui::Pos2, pressure: f32, timestamp_s: f64) {
        let world = self.transform.screen_to_world(pos);
        let mut stroke = Stroke::new(
            Vec::new(),
            self.active_color,
            self.active_width,
            self.active_preset,
        );
        stroke.push_point(StrokePoint::new(world.x, world.y, pressure, timestamp_s));
        self.active_stroke = Some(stroke);
    }

    fn move_pen_at(&mut self, pos: egui::Pos2, pressure: f32, timestamp_s: f64) {
        if let Some(stroke) = &mut self.active_stroke {
            let world = self.transform.screen_to_world(pos);
            let t = if timestamp_s > 0.0 {
                timestamp_s
            } else {
                stroke.points.len() as f64 * 0.008
            };
            stroke.push_point(StrokePoint::new(world.x, world.y, pressure, t));
        }
    }

    fn finish_pen(&mut self) {
        if let Some(stroke) = self.active_stroke.take()
            && !stroke.points.is_empty()
        {
            self.document.add_stroke(stroke);
        }
    }

    fn erase_at_screen(&mut self, pos: egui::Pos2) {
        let world = self.transform.screen_to_world(pos);
        let radius =
            f64::from(self.eraser_width.max(2.0)) / f64::from(self.transform.zoom.max(0.25));
        self.document
            .erase_at(world, radius, self.eraser_split_mode);
    }

    fn selector_hit_tolerance_world(&self) -> f64 {
        10.0 / f64::from(self.transform.zoom.max(0.25))
    }

    fn snapshot_selected_strokes(&self) -> Vec<(StrokeKey, Stroke)> {
        self.selected_strokes
            .iter()
            .filter_map(|&k| self.document.get_stroke(k).map(|s| (k, s.clone())))
            .collect()
    }

    fn start_selector_at(&mut self, mode: SelectorMode, pos: egui::Pos2, shift_down: bool) {
        let world = self.transform.screen_to_world(pos);
        let hit_tol = self.selector_hit_tolerance_world();
        self.lasso_polygon.clear();
        self.selection_drag_total = (0.0, 0.0);

        if let Some(bounds) = self.document.combined_bounds(&self.selected_strokes) {
            let sr = self.transform.world_rect_to_screen(bounds).expand(8.0);
            let rot_pos = egui::pos2(sr.right(), sr.center().y);
            let corners = [
                (
                    sr.left_top(),
                    Point::new(bounds.x0, bounds.y0),
                    Point::new(bounds.x1, bounds.y1),
                ),
                (
                    sr.right_top(),
                    Point::new(bounds.x1, bounds.y0),
                    Point::new(bounds.x0, bounds.y1),
                ),
                (
                    sr.left_bottom(),
                    Point::new(bounds.x0, bounds.y1),
                    Point::new(bounds.x1, bounds.y0),
                ),
                (
                    sr.right_bottom(),
                    Point::new(bounds.x1, bounds.y1),
                    Point::new(bounds.x0, bounds.y0),
                ),
            ];
            let best_corner = corners
                .into_iter()
                .map(|(sc, hs, anchor)| (pos.distance(sc), hs, anchor))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let rot_dist = pos.distance(rot_pos);
            let corner_dist = best_corner.map_or(f32::INFINITY, |c| c.0);

            if rot_dist <= 13.0 && rot_dist < corner_dist {
                let center = bounds.center();
                let start_angle = (world.y - center.y).atan2(world.x - center.x);
                self.selector_op = SelectorDragOp::Rotate {
                    center,
                    start_angle,
                    start_strokes: self.snapshot_selected_strokes(),
                };
                return;
            }
            if let Some((dist, handle_start_world, anchor_world)) = best_corner
                && dist <= 13.0
            {
                self.selector_op = SelectorDragOp::Resize {
                    anchor_world,
                    handle_start_world,
                    start_bounds: bounds,
                    start_strokes: self.snapshot_selected_strokes(),
                };
                return;
            }

            if (mode == SelectorMode::Single || shift_down)
                && let Some(hit) = self.document.select_at_point(world, hit_tol)
                && !self.selected_strokes.contains(&hit)
            {
                self.selected_strokes.push(hit);
                self.selector_op = SelectorDragOp::None;
                return;
            }

            if bounds.contains(world) {
                self.selector_op = SelectorDragOp::Translate;
                return;
            }
        }

        if mode == SelectorMode::Single {
            if !shift_down {
                self.selected_strokes.clear();
            }
            if let Some(hit) = self.document.select_at_point(world, hit_tol)
                && !self.selected_strokes.contains(&hit)
            {
                self.selected_strokes.push(hit);
            }
            self.selector_op = SelectorDragOp::None;
            return;
        }

        self.selected_strokes.clear();
        self.selector_op = match mode {
            SelectorMode::Polygon => {
                self.lasso_polygon.push(world);
                SelectorDragOp::DrawPolygon
            }
            SelectorMode::Rectangle => SelectorDragOp::DrawRectangle {
                start: world,
                current: world,
            },
            SelectorMode::IntersectingPath => {
                self.lasso_polygon.push(world);
                SelectorDragOp::DrawIntersectingPath
            }
            SelectorMode::Single => SelectorDragOp::None,
        };
    }

    fn move_selector_at(&mut self, pos: egui::Pos2, delta: egui::Vec2, shift_down: bool) {
        let world = self.transform.screen_to_world(pos);
        match &mut self.selector_op {
            SelectorDragOp::None => {}
            SelectorDragOp::Translate => {
                let dx = f64::from(delta.x / self.transform.zoom);
                let dy = f64::from(delta.y / self.transform.zoom);
                self.document
                    .translate_strokes(&self.selected_strokes, dx, dy, false);
                self.selection_drag_total.0 += dx;
                self.selection_drag_total.1 += dy;
            }
            SelectorDragOp::Resize {
                anchor_world,
                handle_start_world,
                start_bounds,
                start_strokes,
            } => {
                let anchor = *anchor_world;
                let denom_x = handle_start_world.x - anchor.x;
                let denom_y = handle_start_world.y - anchor.y;
                let min_sx = 12.0 / start_bounds.width().max(12.0);
                let min_sy = 12.0 / start_bounds.height().max(12.0);
                let mut sx = if denom_x.abs() > 1e-3 {
                    ((world.x - anchor.x) / denom_x).clamp(min_sx, 12.0)
                } else {
                    1.0
                };
                let mut sy = if denom_y.abs() > 1e-3 {
                    ((world.y - anchor.y) / denom_y).clamp(min_sy, 12.0)
                } else {
                    1.0
                };
                if self.selector_lock_aspect_ratio || shift_down {
                    let uniform = if (sx - 1.0).abs() >= (sy - 1.0).abs() {
                        sx
                    } else {
                        sy
                    }
                    .max(min_sx.max(min_sy));
                    sx = uniform;
                    sy = uniform;
                }
                let snapshot = start_strokes.clone();
                self.document.restore_strokes_snapshot(&snapshot);
                self.document
                    .scale_strokes_live(&self.selected_strokes, anchor, sx, sy);
                self.mesh_cache.invalidate_keys(&self.selected_strokes);
            }
            SelectorDragOp::Rotate {
                center,
                start_angle,
                start_strokes,
            } => {
                let c = *center;
                let angle_delta = (world.y - c.y).atan2(world.x - c.x) - *start_angle;
                let snapshot = start_strokes.clone();
                self.document.restore_strokes_snapshot(&snapshot);
                self.document
                    .rotate_strokes_live(&self.selected_strokes, c, angle_delta);
                self.mesh_cache.invalidate_keys(&self.selected_strokes);
            }
            SelectorDragOp::DrawPolygon | SelectorDragOp::DrawIntersectingPath => {
                self.lasso_polygon.push(world);
            }
            SelectorDragOp::DrawRectangle { current, .. } => {
                *current = world;
            }
        }
    }

    fn finish_selector(&mut self, _mode: SelectorMode, pos: egui::Pos2, shift_down: bool) {
        let world = self.transform.screen_to_world(pos);
        let hit_tol = self.selector_hit_tolerance_world();
        match std::mem::take(&mut self.selector_op) {
            SelectorDragOp::None => {}
            SelectorDragOp::Translate => {
                let (dx, dy) = self.selection_drag_total;
                self.document
                    .record_translation(self.selected_strokes.clone(), dx, dy);
                self.selection_drag_total = (0.0, 0.0);
            }
            SelectorDragOp::Resize { start_strokes, .. }
            | SelectorDragOp::Rotate { start_strokes, .. } => {
                self.document.record_stroke_transforms(start_strokes);
                self.mesh_cache.invalidate_keys(&self.selected_strokes);
            }
            SelectorDragOp::DrawPolygon => {
                let path = std::mem::take(&mut self.lasso_polygon);
                let has_area = path.len() >= 3 && {
                    let first = path[0];
                    path.iter().any(|p| (*p - first).hypot2() > 36.0)
                };
                if has_area {
                    self.selected_strokes = self.document.select_in_lasso(&path);
                } else if let Some(hit) = self.document.select_at_point(world, hit_tol) {
                    self.select_single_hit(hit, shift_down);
                }
            }
            SelectorDragOp::DrawRectangle { start, current } => {
                let rect = Rect::from_points(start, current);
                if rect.width() > 6.0 || rect.height() > 6.0 {
                    self.selected_strokes = self.document.select_in_rect(rect);
                } else if let Some(hit) = self.document.select_at_point(world, hit_tol) {
                    self.select_single_hit(hit, shift_down);
                }
            }
            SelectorDragOp::DrawIntersectingPath => {
                let path = std::mem::take(&mut self.lasso_polygon);
                if path.len() >= 2 {
                    self.selected_strokes = self.document.select_intersecting_path(&path, hit_tol);
                } else if let Some(hit) = self.document.select_at_point(world, hit_tol) {
                    self.select_single_hit(hit, shift_down);
                }
            }
        }
    }

    fn select_single_hit(&mut self, hit: StrokeKey, shift_down: bool) {
        if !shift_down {
            self.selected_strokes.clear();
        }
        if !self.selected_strokes.contains(&hit) {
            self.selected_strokes.push(hit);
        }
    }

    fn start_shape_at(&mut self, pos: egui::Pos2) {
        self.active_shape_start = Some(self.transform.screen_to_world(pos));
    }

    fn move_shape_at(&mut self, mode: ShapeToolMode, pos: egui::Pos2) {
        if let Some(start) = self.active_shape_start {
            let end = self.transform.screen_to_world(pos);
            let shape = build_shape(mode, start, end);
            let fill = if matches!(mode, ShapeToolMode::Rectangle | ShapeToolMode::Ellipse) {
                self.active_fill_color
            } else {
                None
            };
            self.active_stroke = Some(Stroke::new_filled_shape(
                shape,
                self.active_color,
                fill,
                self.active_width,
            ));
        }
    }

    fn finish_shape(&mut self) {
        self.active_shape_start = None;
        if let Some(stroke) = self.active_stroke.take() {
            self.document.add_stroke(stroke);
        }
    }

    fn open_typewriter_at(&mut self, pos: egui::Pos2) {
        self.commit_active_text();
        let world = self.transform.screen_to_world(pos);
        let hit = self
            .document
            .visible_strokes(Rect::from_center_size(world, (24.0, 24.0)))
            .into_iter()
            .rev()
            .find_map(|(k, s)| {
                if s.text.is_some() && s.bounds().inflate(8.0, 8.0).contains(world) {
                    Some((k, s))
                } else {
                    None
                }
            });
        if let Some((k, s)) = hit {
            let anchor = s.points.first().map_or(world, |p| p.pos);
            let txt = s.text.clone().unwrap_or_default();
            self.typewriter_font_size = s.base_width;
            self.active_text_editor = Some((anchor, txt, Some(k)));
        } else {
            self.active_text_editor = Some((world, String::new(), None));
        }
    }

    fn tools_start_at(&mut self, mode: ToolMode, pos: egui::Pos2) {
        match mode {
            ToolMode::VerticalSpace => {
                let wy = self.transform.screen_to_world(pos).y;
                self.vertical_space_drag = Some((wy, wy));
            }
            ToolMode::Zoom => {
                self.zoom_box_start = Some(self.transform.screen_to_world(pos));
            }
            ToolMode::Laser => {}
        }
    }

    fn tools_move_at(&mut self, ctx: &egui::Context, mode: ToolMode, pos: egui::Pos2, now: f64) {
        match mode {
            ToolMode::VerticalSpace => {
                if let Some((anchor_y, _)) = self.vertical_space_drag {
                    let wy = self.transform.screen_to_world(pos).y;
                    self.vertical_space_drag = Some((anchor_y, wy));
                }
            }
            ToolMode::Zoom => {}
            ToolMode::Laser => {
                self.laser_trail
                    .push((self.transform.screen_to_world(pos), now));
                ctx.request_repaint();
            }
        }
    }

    fn tools_end_at(&mut self, mode: ToolMode, vp: egui::Rect, pos: egui::Pos2) {
        match mode {
            ToolMode::VerticalSpace => {
                if let Some((anchor_y, current_y)) = self.vertical_space_drag.take() {
                    self.document
                        .insert_vertical_space(anchor_y, current_y - anchor_y);
                }
            }
            ToolMode::Zoom => {
                if let Some(start) = self.zoom_box_start.take() {
                    let end = self.transform.screen_to_world(pos);
                    let world_box = Rect::from_points(start, end);
                    if world_box.width() > 24.0 && world_box.height() > 24.0 {
                        let zx = vp.width() / world_box.width() as f32;
                        let zy = vp.height() / world_box.height() as f32;
                        let target_zoom = zx
                            .min(zy)
                            .clamp(CanvasTransform::MIN_ZOOM, CanvasTransform::MAX_ZOOM);
                        self.transform.zoom = target_zoom;
                        let center = world_box.center();
                        self.transform.offset = egui::vec2(
                            vp.center().x - (center.x as f32) * target_zoom,
                            vp.center().y - (center.y as f32) * target_zoom,
                        );
                    }
                }
            }
            ToolMode::Laser => {}
        }
    }

    fn handle_pen_drag(&mut self, response: &egui::Response) {
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.start_pen_at(pos, 0.7, 0.0);
        } else if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.move_pen_at(pos, 0.7, 0.0);
        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.finish_pen();
        }
    }

    fn handle_eraser_drag(&mut self, response: &egui::Response) {
        if (response.dragged_by(egui::PointerButton::Primary)
            || response.clicked_by(egui::PointerButton::Primary))
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.erase_at_screen(pos);
        }
    }

    fn handle_selector_interaction(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        mode: SelectorMode,
    ) {
        let (shift_down, pressed, released, primary_down, press_origin, latest_pos) =
            ui.input(|i| {
                (
                    i.modifiers.shift,
                    i.pointer.primary_pressed(),
                    i.pointer.primary_released(),
                    i.pointer.primary_down(),
                    i.pointer.press_origin(),
                    i.pointer.latest_pos(),
                )
            });

        if response.is_pointer_button_down_on()
            && pressed
            && let Some(pos) = response.interact_pointer_pos().or(press_origin)
        {
            self.start_selector_at(mode, pos, shift_down);
        } else if (response.dragged_by(egui::PointerButton::Primary)
            || (!matches!(self.selector_op, SelectorDragOp::None) && primary_down))
            && let Some(pos) = response.interact_pointer_pos().or(latest_pos)
        {
            self.move_selector_at(pos, response.drag_delta(), shift_down);
        }

        if !matches!(self.selector_op, SelectorDragOp::None)
            && (response.drag_stopped_by(egui::PointerButton::Primary) || released)
        {
            let end_pos = response
                .interact_pointer_pos()
                .or(latest_pos)
                .unwrap_or(response.rect.center());
            self.finish_selector(mode, end_pos, shift_down);
        } else if response.clicked_by(egui::PointerButton::Primary)
            && matches!(self.selector_op, SelectorDragOp::None)
            && let Some(pos) = response.interact_pointer_pos()
            && mode != SelectorMode::Single
        {
            self.start_selector_at(SelectorMode::Single, pos, shift_down);
            self.finish_selector(SelectorMode::Single, pos, shift_down);
        }
    }

    fn handle_shape_drag(&mut self, response: &egui::Response, mode: ShapeToolMode) {
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.start_shape_at(pos);
        } else if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.move_shape_at(mode, pos);
        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.finish_shape();
        }
    }

    fn handle_typewriter_click(&mut self, response: &egui::Response) {
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.open_typewriter_at(pos);
        }
    }

    fn handle_tools_drag(&mut self, ui: &egui::Ui, response: &egui::Response, mode: ToolMode) {
        let now = ui.input(|i| i.time);
        if mode == ToolMode::Laser {
            self.laser_trail.retain(|&(_, t)| now - t <= 1.2);
            if !self.laser_trail.is_empty() {
                ui.ctx().request_repaint();
            }
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.tools_start_at(mode, pos);
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.tools_move_at(ui.ctx(), mode, pos, now);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.tools_end_at(mode, response.rect, pos);
        }
    }

    fn draw_active_text_editor(&mut self, ctx: &egui::Context) {
        let Some((anchor, _, _)) = self.active_text_editor else {
            return;
        };
        let screen_pos = self.transform.world_to_screen(anchor);
        let mut should_commit = false;
        let mut should_cancel = false;
        let mut text_draft = self
            .active_text_editor
            .as_ref()
            .map(|(_, s, _)| s.clone())
            .unwrap_or_default();

        egui::Area::new(egui::Id::unique("rnote_typewriter_editor"))
            .fixed_pos(screen_pos)
            .show(ctx, |ui| {
                crate::theme::floating_pill_frame(ui.style(), self.dark_mode).show(ui, |ui| {
                    ui.vertical(|ui| {
                        let font_sz =
                            (self.typewriter_font_size * self.transform.zoom).clamp(10.0, 72.0);
                        let edit = egui::TextEdit::multiline(&mut text_draft)
                            .desired_width(280.0)
                            .desired_rows(2)
                            .font(egui::FontId::proportional(font_sz))
                            .hint_text("Type note text...");
                        let resp = ui.add(edit);
                        resp.request_focus();
                        ui.horizontal(|ui| {
                            if ui.button("Apply").clicked()
                                || (ui.input(|i| {
                                    i.modifiers.command && i.key_pressed(egui::Key::Enter)
                                }))
                            {
                                should_commit = true;
                            }
                            if ui.button("Cancel").clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                should_cancel = true;
                            }
                        });
                    });
                });
            });

        if let Some((_, ref mut stored, _)) = self.active_text_editor {
            *stored = text_draft;
        }
        if should_cancel {
            self.active_text_editor = None;
        } else if should_commit {
            self.commit_active_text();
        }
    }

    fn draw_pdf_pages(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        screen_rect: egui::Rect,
    ) {
        let Some(provider) = &self.pdf_provider else {
            return;
        };
        let visible = self.transform.visible_world_rect(screen_rect);
        self.pdf_cache.begin_frame(visible, &self.pdf_doc);

        for page in &self.pdf_doc.pages {
            if !page.world_rect.overlaps(visible) {
                continue;
            }
            let sr = self.transform.world_rect_to_screen(page.world_rect);
            painter.rect_filled(
                sr.translate(egui::vec2(3.0, 4.0)),
                2.0,
                egui::Color32::from_black_alpha(40),
            );
            painter.rect_filled(sr, 0.0, egui::Color32::WHITE);

            if let Ok(tex_id) = self.pdf_cache.get_or_render(
                ctx,
                provider.as_ref(),
                &self.pdf_doc,
                page.page_index,
                self.transform.zoom,
            ) {
                painter.image(
                    tex_id,
                    sr,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            painter.rect_stroke(
                sr,
                0.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(180)),
                egui::StrokeKind::Outside,
            );
        }
    }

    fn draw_strokes(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        screen_rect: egui::Rect,
    ) {
        let viewport = self.transform.visible_world_rect(screen_rect);
        let doc = &self.document;
        self.mesh_cache
            .retain_keys(|k| doc.get_stroke(*k).is_some());
        self.image_cache.retain(|k, _| doc.get_stroke(*k).is_some());

        for (key, stroke) in doc.visible_strokes(viewport) {
            if let Some(bmp) = &stroke.bitmap_image {
                let tex = self.image_cache.entry(key).or_insert_with(|| {
                    let pixels: Vec<egui::Color32> = bmp
                        .rgba_premul
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| egui::Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3]))
                        .collect();
                    let img = egui::ColorImage::new(
                        [bmp.pixel_width as usize, bmp.pixel_height as usize],
                        pixels,
                    );
                    ctx.load_texture(
                        format!("rnote_bmp_{key:?}"),
                        img,
                        egui::TextureOptions::LINEAR,
                    )
                });
                let sr = self.transform.world_rect_to_screen(bmp.rect);
                painter.image(
                    tex.id(),
                    sr,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                continue;
            }
            if let Some(vec_img) = &stroke.vector_image {
                let tex = if let Some(existing) = self.image_cache.get(&key) {
                    Some(existing.clone())
                } else {
                    match egui_extras::image::load_svg_bytes(
                        vec_img.svg_data.as_bytes(),
                        &Default::default(),
                    ) {
                        Ok(color_img) => {
                            let handle = ctx.load_texture(
                                format!("rnote_svg_{key:?}"),
                                color_img,
                                egui::TextureOptions::LINEAR,
                            );
                            self.image_cache.insert(key, handle.clone());
                            Some(handle)
                        }
                        Err(err) => {
                            tracing::warn!(?key, "failed to rasterize SVG vector image: {err}");
                            None
                        }
                    }
                };
                if let Some(tex) = tex {
                    let sr = self.transform.world_rect_to_screen(vec_img.rect);
                    painter.image(
                        tex.id(),
                        sr,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                continue;
            }
            if let Some(text) = &stroke.text {
                if let Some(pt) = stroke.points.first() {
                    let spos = self.transform.world_to_screen(pt.pos);
                    let font_px = (stroke.base_width * self.transform.zoom).clamp(6.0, 160.0);
                    painter.text(
                        spos,
                        egui::Align2::LEFT_TOP,
                        text,
                        egui::FontId::proportional(font_px),
                        theme::to_egui_color(stroke.color),
                    );
                }
                continue;
            }
            let mesh = self.mesh_cache.get_or_build(key, stroke, &self.transform);
            if !mesh.is_empty() {
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        if let Some(active) = &self.active_stroke {
            let mesh = tessellate_stroke(active, &self.transform);
            if !mesh.is_empty() {
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }

    fn draw_overlays(&mut self, painter: &egui::Painter, now_s: f64) {
        self.laser_trail.retain(|&(_, t)| now_s - t <= 1.2);
        if self.laser_trail.len() >= 2 {
            for win in self.laser_trail.windows(2) {
                let age = (now_s - win[1].1).clamp(0.0, 1.2);
                let alpha = ((1.0 - age / 1.2) * 230.0) as u8;
                let a = self.transform.world_to_screen(win[0].0);
                let b = self.transform.world_to_screen(win[1].0);
                painter.line_segment(
                    [a, b],
                    egui::Stroke::new(
                        4.0_f32,
                        egui::Color32::from_rgba_unmultiplied(235, 45, 45, alpha),
                    ),
                );
            }
        }
        if let Some((anchor_y, current_y)) = self.vertical_space_drag {
            let ya = self.transform.world_to_screen(Point::new(0.0, anchor_y)).y;
            let yc = self.transform.world_to_screen(Point::new(0.0, current_y)).y;
            let x0 = painter.clip_rect().min.x;
            let x1 = painter.clip_rect().max.x;
            let blue = egui::Color32::from_rgb(53, 132, 228);
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(x0, ya.min(yc)), egui::pos2(x1, ya.max(yc))),
                0.0,
                egui::Color32::from_rgba_unmultiplied(53, 132, 228, 28),
            );
            painter.line_segment(
                [egui::pos2(x0, ya), egui::pos2(x1, ya)],
                egui::Stroke::new(1.5_f32, blue),
            );
            painter.line_segment(
                [egui::pos2(x0, yc), egui::pos2(x1, yc)],
                egui::Stroke::new(1.5_f32, blue),
            );
        }
        if let Some(start) = self.zoom_box_start
            && let Some(hover) = painter.ctx().input(|i| i.pointer.hover_pos())
        {
            let sa = self.transform.world_to_screen(start);
            let rect = egui::Rect::from_two_pos(sa, hover);
            painter.rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(53, 132, 228, 32),
            );
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(53, 132, 228)),
                egui::StrokeKind::Outside,
            );
        }
        if let SelectorDragOp::DrawRectangle { start, current } = self.selector_op {
            let sa = self.transform.world_to_screen(start);
            let sb = self.transform.world_to_screen(current);
            let rect = egui::Rect::from_two_pos(sa, sb);
            painter.rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(53, 132, 228, 32),
            );
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(53, 132, 228)),
                egui::StrokeKind::Outside,
            );
        }
        if self.lasso_polygon.len() >= 2 {
            let pts: Vec<egui::Pos2> = self
                .lasso_polygon
                .iter()
                .map(|&p| self.transform.world_to_screen(p))
                .collect();
            painter.add(egui::Shape::line(
                pts,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(53, 132, 228)),
            ));
        }
        if let Some(bounds) = self.document.combined_bounds(&self.selected_strokes) {
            let sr = self.transform.world_rect_to_screen(bounds).expand(8.0);
            let sel_blue = egui::Color32::from_rgb(53, 132, 228);
            painter.rect_stroke(
                sr,
                0.0,
                egui::Stroke::new(1.5_f32, sel_blue),
                egui::StrokeKind::Outside,
            );
            // Rnote-style corner resize handles + right-edge rotation handle
            let handle_fill = if self.dark_mode {
                egui::Color32::from_rgb(36, 36, 40)
            } else {
                egui::Color32::WHITE
            };
            for corner in [
                sr.left_top(),
                sr.right_top(),
                sr.left_bottom(),
                sr.right_bottom(),
            ] {
                let h = egui::Rect::from_center_size(corner, egui::vec2(10.0, 10.0));
                painter.rect_filled(h, 1.0, handle_fill);
                painter.rect_stroke(
                    h,
                    1.0,
                    egui::Stroke::new(1.6_f32, sel_blue),
                    egui::StrokeKind::Inside,
                );
            }
            let rot_pos = egui::pos2(sr.right(), sr.center().y);
            painter.circle_filled(rot_pos, 5.5, handle_fill);
            painter.circle_stroke(rot_pos, 5.5, egui::Stroke::new(1.6_f32, sel_blue));
        }
    }
}

fn build_shape(mode: ShapeToolMode, start: Point, end: Point) -> ShapeKind {
    match mode {
        ShapeToolMode::Line => ShapeKind::Line { start, end },
        ShapeToolMode::Rectangle => ShapeKind::Rectangle { p0: start, p1: end },
        ShapeToolMode::Ellipse => ShapeKind::Ellipse { p0: start, p1: end },
        ShapeToolMode::Arrow => ShapeKind::Arrow { start, end },
        ShapeToolMode::CoordSystem2D => ShapeKind::CoordSystem2D { p0: start, p1: end },
        ShapeToolMode::QuadrantCoordSystem2D => {
            ShapeKind::QuadrantCoordSystem2D { p0: start, p1: end }
        }
        ShapeToolMode::CoordSystem3D => ShapeKind::CoordSystem3D { p0: start, p1: end },
        ShapeToolMode::Grid => ShapeKind::Grid { p0: start, p1: end },
    }
}

impl eframe::App for RnoteApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::StylusSample;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn toolbar_switches_tools_headlessly() {
        let mut harness = Harness::new_ui_state(
            |ui, app: &mut RnoteApp| {
                app.ui(ui);
            },
            RnoteApp::new(),
        );
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Pen);

        harness.get_by_label("Eraser").click();
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Eraser);

        harness.get_by_label("Selector").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Selector(SelectorMode::Rectangle)
        );

        harness.get_by_label("Shaper").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Shape(ShapeToolMode::Rectangle)
        );

        harness.get_by_label("Brush").click();
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Pen);
    }

    #[test]
    fn hud_controls_undo_redo_sidebar_and_tabs_work() {
        let mut app = RnoteApp::new();
        app.transform.zoom = 2.0;
        app.document.add_stroke(Stroke::new(
            vec![StrokePoint::new(0.0, 0.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));

        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1280.0, 900.0));
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 1);

        harness.get_by_label("Undo").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 0);

        harness.get_by_label("Redo").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 1);

        harness.get_by_label("Show/Hide Document Sidebar").click();
        harness.run();
        assert!(harness.state().sidebar_open);

        harness.get_by_label("Pattern Select").click();
        harness.run();
        harness.get_by_label("Lines").click();
        harness.run();
        assert_eq!(
            harness.state().document.paper.grid_style,
            ink_core::GridStyle::Lined
        );

        harness.get_by_label("Layout Select").click();
        harness.run();
        harness.get_by_label("Infinite").click();
        harness.run();
        assert!(matches!(
            harness.state().document.paper.layout,
            DocumentLayout::Infinite
        ));

        harness.get_by_label("New Tab").click();
        harness.run();
        assert_eq!(harness.state().tab_count(), 2);
    }

    #[test]
    fn ios_stylus_samples_commit_stroke_headlessly() {
        let app = RnoteApp::new();
        let queue = app.ios_queue.clone();
        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);

        queue.push_stylus(StylusSample {
            phase: StylusPhase::Began,
            x: 100.0,
            y: 100.0,
            pressure: 0.4,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_s: 0.0,
        });
        queue.push_stylus(StylusSample {
            phase: StylusPhase::Moved,
            x: 140.0,
            y: 120.0,
            pressure: 0.8,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_s: 0.004,
        });
        queue.push_stylus(StylusSample {
            phase: StylusPhase::Ended,
            x: 160.0,
            y: 125.0,
            pressure: 0.5,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_s: 0.008,
        });
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 1);
    }

    #[test]
    fn parity_controls_tabs_save_color_wheel_and_menus_work() {
        let mut app = RnoteApp::new();
        app.document.add_stroke(Stroke::new_text(
            Point::new(50.0, 50.0),
            "Title Note".to_owned(),
            Color::BLACK,
            28.0,
        ));
        app.document.add_stroke(Stroke::new_filled_shape(
            ShapeKind::Rectangle {
                p0: Point::new(50.0, 100.0),
                p1: Point::new(220.0, 190.0),
            },
            Color::BLUE,
            Some(Color::HIGHLIGHTER_YELLOW),
            3.0,
        ));

        let saved_bytes = app.save_inkbook_bytes().expect("save serializes");
        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1280.0, 900.0));
        harness.run();

        // Switch to Typewriter & Tools pills
        harness.get_by_label("Typewriter").click();
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Typewriter);

        harness.get_by_label("Tools").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Tools(ToolMode::VerticalSpace)
        );
        harness.get_by_label("Laser Pointer").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Tools(ToolMode::Laser)
        );

        // Toggle fill color target & custom color wheel popover
        harness.get_by_label("Fill Color Target").click();
        harness.run();
        assert!(harness.state().editing_fill_color);
        assert!(harness.state().active_fill_color.is_some());

        harness.get_by_label("Custom Color Picker").click();
        harness.run();
        assert!(harness.state().color_wheel_open);

        // Trigger Save Document request
        harness.get_by_label("Save Document").click();
        harness.run();
        assert_eq!(
            harness.state_mut().take_file_requests(),
            vec![FileDialogRequest::SaveDocument]
        );

        // Open Canvas Menu -> Clear Document & undo restore
        harness.get_by_label("Canvas Menu").click();
        harness.run();
        harness.get_by_label("Clear Document").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 0);
        assert!(harness.state_mut().document.undo());
        assert_eq!(harness.state().document.stroke_count(), 2);

        // Add and close second tab
        harness.get_by_label("New Tab").click();
        harness.run();
        assert_eq!(harness.state().tab_count(), 2);
        harness.get_by_label("Close Tab Document 2").click();
        harness.run();
        assert_eq!(harness.state().tab_count(), 1);

        // Verify .inkbook reload preserves typewriter text & filled shape
        harness
            .state_mut()
            .load_document_from_bytes("Reloaded", None, "inkbook", &saved_bytes)
            .expect("reload succeeds");
        assert_eq!(harness.state().document.stroke_count(), 2);
    }

    #[test]
    fn sidebar_settings_and_workspace_tabs_control_semi_infinite_and_files() {
        let mut app = RnoteApp::new();
        app.document.add_stroke(Stroke::new(
            vec![StrokePoint::new(10.0, 10.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));
        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1280.0, 900.0));
        harness.run();

        harness.get_by_label("Show/Hide Document Sidebar").click();
        harness.run();
        assert!(harness.state().sidebar_open);
        assert_eq!(harness.state().sidebar_tab, SidebarTab::Settings);

        harness.get_by_label("Layout Select").click();
        harness.run();
        harness.get_by_label("Semi-Infinite").click();
        harness.run();
        harness.get_by_label("Format Select").click();
        harness.run();
        harness.get_by_label("A3").click();
        harness.run();
        assert_eq!(harness.state().document.paper.page_format, PageFormat::A3);
        harness.get_by_label("Landscape").click();
        harness.run();
        harness.get_by_label("Pattern Select").click();
        harness.run();
        harness.get_by_label("Lines").click();
        harness.run();

        assert_eq!(
            harness.state().document.paper.grid_style,
            ink_core::GridStyle::Lined
        );
        match harness.state().document.paper.layout {
            DocumentLayout::SemiInfinite {
                page_width,
                page_height,
            } => {
                assert!(
                    page_width > page_height,
                    "Landscape A3 should be wider than tall: {page_width}x{page_height}"
                );
            }
            other => panic!("expected SemiInfinite layout, got {other:?}"),
        }

        harness.get_by_label("Reset Format").click();
        harness.run();
        assert_eq!(harness.state().document.paper.page_format, PageFormat::A4);

        harness.get_by_label("Origin (0,0)").click();
        harness.run();
        assert!((harness.state().transform.zoom - 1.0).abs() < f32::EPSILON);

        harness.get_by_label("Clear Doc").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 0);

        // Switch to Workspace tab and click a populated notebook entry + Open Folder
        harness.get_by_label("Workspace Tab").click();
        harness.run();
        assert_eq!(harness.state().sidebar_tab, SidebarTab::Workspace);
        harness.state_mut().workspace_files = vec![
            PathBuf::from("/tmp/algebra.inkbook"),
            PathBuf::from("/tmp/lecture.rnote"),
            PathBuf::from("/tmp/textbook.pdf"),
        ];
        harness.run();

        harness.get_by_label("[INKBOOK] algebra.inkbook").click();
        harness.run();
        harness.get_by_label("Open Folder…").click();
        harness.run();
        assert_eq!(
            harness.state_mut().take_file_requests(),
            vec![
                FileDialogRequest::OpenPath(PathBuf::from("/tmp/algebra.inkbook")),
                FileDialogRequest::SelectWorkspaceFolder,
            ]
        );
    }

    #[test]
    fn spanish_i18n_and_invert_colors_work_headlessly() {
        let mut app = RnoteApp::new();
        app.set_locale("es");
        assert_eq!(app.active_title, "Documento nuevo");
        assert_eq!(app.active_subtitle, "Borrador");

        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1280.0, 900.0));
        harness.run();

        harness.get_by_label("Show/Hide Document Sidebar").click();
        harness.run();
        harness.get_by_label("Layout Select").click();
        harness.run();
        harness.get_by_label("Semiinfinito").click();
        harness.run();
        assert_eq!(
            harness.state().document.paper.layout.kind(),
            LayoutKind::SemiInfinite
        );

        let was_dark = harness.state().dark_mode;
        harness.get_by_label("Invertir colores").click();
        harness.run();
        assert_ne!(harness.state().dark_mode, was_dark);

        harness.get_by_label("Secondary Button Select").click();
        harness.run();
        harness.get_by_label("Mover").click();
        harness.run();
        assert_eq!(
            harness.state().secondary_button_action,
            SecondaryButtonAction::Pan
        );
    }

    fn push_synthetic_touch_frame(
        harness: &mut Harness<'_, RnoteApp>,
        touches: &[(u64, egui::TouchPhase, egui::Pos2)],
        primary_pos_pressed: Option<(egui::Pos2, Option<bool>)>,
    ) {
        let dev = egui::TouchDeviceId(42);
        let raw = harness.input_mut();
        for &(id, phase, pos) in touches {
            raw.events.push(egui::Event::Touch {
                device_id: dev,
                id: egui::TouchId::from(id),
                phase,
                pos,
                force: None,
            });
        }
        if let Some((pos, press_state)) = primary_pos_pressed {
            raw.events.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = press_state {
                raw.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        }
        harness.step();
    }

    #[test]
    fn two_finger_touch_pans_and_zooms_without_painting() {
        for touch_drawing in [false, true] {
            let mut app = RnoteApp::new();
            app.input.touch_drawing = touch_drawing;
            let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
            harness.set_size(egui::vec2(1024.0, 680.0));
            harness.run();

            let init_offset = harness.state().transform.offset;
            let init_zoom = harness.state().transform.zoom;

            // Finger 1 touches down slightly before finger 2 (matches real tablet hardware).
            let f1_start = egui::pos2(360.0, 300.0);
            let f2_start = egui::pos2(500.0, 300.0);
            push_synthetic_touch_frame(
                &mut harness,
                &[(1, egui::TouchPhase::Start, f1_start)],
                Some((f1_start, Some(true))),
            );
            push_synthetic_touch_frame(
                &mut harness,
                &[
                    (1, egui::TouchPhase::Move, egui::pos2(365.0, 302.0)),
                    (2, egui::TouchPhase::Start, f2_start),
                ],
                Some((egui::pos2(365.0, 302.0), None)),
            );
            // Spread + pan both fingers across the canvas.
            push_synthetic_touch_frame(
                &mut harness,
                &[
                    (1, egui::TouchPhase::Move, egui::pos2(330.0, 340.0)),
                    (2, egui::TouchPhase::Move, egui::pos2(590.0, 340.0)),
                ],
                Some((egui::pos2(330.0, 340.0), None)),
            );
            // Lift finger 2 before finger 1 to confirm no trailing 1-finger ink tail occurs.
            push_synthetic_touch_frame(
                &mut harness,
                &[
                    (1, egui::TouchPhase::Move, egui::pos2(332.0, 345.0)),
                    (2, egui::TouchPhase::End, egui::pos2(590.0, 340.0)),
                ],
                Some((egui::pos2(332.0, 345.0), None)),
            );
            push_synthetic_touch_frame(
                &mut harness,
                &[(1, egui::TouchPhase::End, egui::pos2(332.0, 345.0))],
                Some((egui::pos2(332.0, 345.0), Some(false))),
            );

            assert_eq!(
                harness.state().document.stroke_count(),
                0,
                "two-finger gesture must never commit strokes (touch_drawing={touch_drawing})"
            );
            assert_ne!(
                harness.state().transform.offset,
                init_offset,
                "two-finger gesture should pan the canvas"
            );
            assert!(
                harness.state().transform.zoom > init_zoom,
                "spreading two fingers should zoom in"
            );
        }
    }

    #[test]
    fn one_finger_touch_respects_touch_drawing_toggle() {
        let app = RnoteApp::new();
        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1024.0, 680.0));
        harness.run();

        let p0 = egui::pos2(300.0, 260.0);
        let p1 = egui::pos2(420.0, 320.0);
        let init_offset = harness.state().transform.offset;

        // Default (`touch_drawing = false`): 1-finger touch pans pages without drawing.
        push_synthetic_touch_frame(
            &mut harness,
            &[(10, egui::TouchPhase::Start, p0)],
            Some((p0, Some(true))),
        );
        push_synthetic_touch_frame(
            &mut harness,
            &[(10, egui::TouchPhase::Move, p1)],
            Some((p1, None)),
        );
        push_synthetic_touch_frame(
            &mut harness,
            &[(10, egui::TouchPhase::End, p1)],
            Some((p1, Some(false))),
        );
        assert_eq!(harness.state().document.stroke_count(), 0);
        assert_ne!(harness.state().transform.offset, init_offset);

        // Enabling `touch_drawing = true`: 1-finger touch draws a stroke.
        harness.state_mut().input.touch_drawing = true;
        push_synthetic_touch_frame(
            &mut harness,
            &[(11, egui::TouchPhase::Start, p0)],
            Some((p0, Some(true))),
        );
        push_synthetic_touch_frame(
            &mut harness,
            &[(11, egui::TouchPhase::Move, p1)],
            Some((p1, None)),
        );
        push_synthetic_touch_frame(
            &mut harness,
            &[(11, egui::TouchPhase::End, p1)],
            Some((p1, Some(false))),
        );
        assert_eq!(harness.state().document.stroke_count(), 1);
    }

    #[test]
    fn stylus_supports_shapes_eraser_barrel_and_ui_bounds() {
        let mut app = RnoteApp::new();
        app.input.active_tool = ActiveTool::Shape(ShapeToolMode::Rectangle);
        let queue = app.ios_queue.clone();
        let mut harness = Harness::new_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.set_size(egui::vec2(1024.0, 680.0));
        harness.run();

        // 1. Hardware stylus draws a rectangle on canvas.
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Began,
                x: 240.0,
                y: 220.0,
                pressure: 0.6,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.0,
            },
            StylusToolKind::Pen,
            false,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Moved,
                x: 380.0,
                y: 340.0,
                pressure: 0.7,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.01,
            },
            StylusToolKind::Pen,
            false,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Ended,
                x: 380.0,
                y: 340.0,
                pressure: 0.4,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.02,
            },
            StylusToolKind::Pen,
            false,
        );
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 1);

        // 2. Stylus barrel button set to Pan moves the canvas instead of drawing.
        harness.state_mut().secondary_button_action = SecondaryButtonAction::Pan;
        let offset_before = harness.state().transform.offset;
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Began,
                x: 300.0,
                y: 260.0,
                pressure: 0.5,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.03,
            },
            StylusToolKind::Pen,
            true,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Moved,
                x: 360.0,
                y: 300.0,
                pressure: 0.5,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.04,
            },
            StylusToolKind::Pen,
            true,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Ended,
                x: 360.0,
                y: 300.0,
                pressure: 0.0,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.05,
            },
            StylusToolKind::Pen,
            true,
        );
        harness.run();
        assert_ne!(harness.state().transform.offset, offset_before);
        assert_eq!(harness.state().document.stroke_count(), 1);

        // 3. Stylus tap starting over top HeaderBar (y = 12.0) does NOT draw on canvas.
        harness.state_mut().input.active_tool = ActiveTool::Pen;
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Began,
                x: 240.0,
                y: 12.0,
                pressure: 0.8,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.06,
            },
            StylusToolKind::Pen,
            false,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Ended,
                x: 240.0,
                y: 12.0,
                pressure: 0.0,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.07,
            },
            StylusToolKind::Pen,
            false,
        );
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 1);

        // 4. Hardware stylus Eraser tip erases the rectangle cleanly.
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Began,
                x: 440.0,
                y: 380.0,
                pressure: 0.6,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.08,
            },
            StylusToolKind::Eraser,
            false,
        );
        queue.push_stylus_with_meta(
            StylusSample {
                phase: StylusPhase::Ended,
                x: 440.0,
                y: 380.0,
                pressure: 0.0,
                tilt_x: 0.0,
                tilt_y: 0.0,
                timestamp_s: 0.09,
            },
            StylusToolKind::Eraser,
            false,
        );
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 0);
    }

    #[test]
    fn new_tabs_and_new_document_preserve_custom_paper_and_grid_color() {
        let mut app = RnoteApp::new();
        let custom_grid = Color::new(0.85, 0.25, 0.15, 0.80);
        let custom_bg = Color::new(0.95, 0.93, 0.86, 1.0);
        app.document.paper.grid_color = custom_grid;
        app.document.paper.background = custom_bg;
        app.document.paper.grid_style = ink_core::GridStyle::Lined;
        app.document.paper.grid_spacing = 40.0;
        app.set_document_layout_and_format(
            LayoutKind::SemiInfinite,
            PageFormat::A3,
            PageOrientation::Landscape,
        );
        app.set_locale("es");
        app.input.touch_drawing = true;

        // Opening a new tab must inherit custom grid color, layout, and paper settings.
        app.add_new_tab();
        assert_eq!(app.tab_count(), 2);
        assert_eq!(app.document.paper.grid_color, custom_grid);
        assert_eq!(app.document.paper.background, custom_bg);
        assert_eq!(app.document.paper.grid_style, ink_core::GridStyle::Lined);
        assert_eq!(app.document.paper.layout.kind(), LayoutKind::SemiInfinite);
        assert_eq!(app.document.paper.page_format, PageFormat::A3);

        // Creating a fresh blank document must also inherit custom paper defaults.
        app.new_document();
        assert_eq!(app.document.paper.grid_color, custom_grid);
        assert_eq!(app.document.paper.grid_spacing, 40.0);

        // Preferences JSON round-trip preserves all paper & input settings across restarts.
        let json = app
            .snapshot_preferences()
            .to_json_pretty()
            .expect("serialize prefs");
        let parsed = AppPreferences::from_json(&json).expect("deserialize prefs");
        let mut fresh_app = RnoteApp::new();
        fresh_app.apply_preferences(&parsed, true);
        assert_eq!(fresh_app.document.paper.grid_color, custom_grid);
        assert_eq!(fresh_app.document.paper.background, custom_bg);
        assert_eq!(
            fresh_app.document.paper.grid_style,
            ink_core::GridStyle::Lined
        );
        assert_eq!(fresh_app.i18n.locale(), "es");
        assert!(fresh_app.input.touch_drawing);
    }

    #[test]
    fn shaper_2d_coord_cross_button_and_drag_creates_shape() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 680.0))
            .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), RnoteApp::new());
        harness.state_mut().input.active_tool = ActiveTool::Shape(ShapeToolMode::Rectangle);
        harness.run();

        harness.get_by_label("2D Coordinate System").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Shape(ShapeToolMode::CoordSystem2D)
        );

        let p0 = egui::pos2(360.0, 260.0);
        let p1 = egui::pos2(520.0, 420.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(p0));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: p0,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();

        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(p1));
        harness.run();

        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: p1,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();

        let strokes: Vec<_> = harness.state().document.iter_strokes().collect();
        assert_eq!(strokes.len(), 1);
        assert!(matches!(
            strokes[0].1.shape,
            Some(ShapeKind::CoordSystem2D { .. })
        ));
    }

    #[test]
    fn opening_rnote_document_preserves_existing_tabs_and_renders_bitmap_image() {
        let mut app = RnoteApp::new();
        app.active_title = "First Note".to_owned();
        app.document.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(10.0, 10.0, 0.5, 0.0),
                StrokePoint::new(40.0, 20.0, 0.8, 0.02),
            ],
            Color::BLUE,
            3.0,
            BrushPreset::FountainPen,
        ));
        app.add_new_tab();
        app.active_title = "Second Note".to_owned();
        app.document.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(25.0, 25.0, 0.6, 0.0),
                StrokePoint::new(80.0, 40.0, 0.9, 0.02),
            ],
            Color::RED,
            4.0,
            BrushPreset::Fineliner,
        ));
        assert_eq!(app.tab_count(), 2);

        let fixture = include_bytes!("../../../tests/Documento nuevo.rnote");
        app.open_document_in_new_tab(
            "Documento nuevo",
            Some(PathBuf::from("/tmp/Documento nuevo.rnote")),
            "rnote",
            fixture,
        )
        .expect("Documento nuevo opens in new tab");

        assert_eq!(app.tab_count(), 3);
        assert_eq!(app.active_tab_index(), 2);
        assert_eq!(app.active_title, "Documento nuevo");
        assert!(app.document.stroke_count() >= 85);

        // Switching back preserves earlier tabs and their strokes completely intact.
        app.switch_tab(0);
        assert_eq!(app.active_title, "First Note");
        assert_eq!(app.document.stroke_count(), 1);
        app.switch_tab(1);
        assert_eq!(app.active_title, "Second Note");
        assert_eq!(app.document.stroke_count(), 1);

        // Re-opening an already-open path switches to that tab instead of duplicating.
        app.open_document_in_new_tab(
            "Documento nuevo",
            Some(PathBuf::from("/tmp/Documento nuevo.rnote")),
            "rnote",
            fixture,
        )
        .expect("re-opening switches to existing tab");
        assert_eq!(app.tab_count(), 3);
        assert_eq!(app.active_tab_index(), 2);

        // Running UI uploads bitmap image GPU texture without panic.
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 680.0))
            .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.state_mut().transform.zoom = 0.65;
        harness.state_mut().transform.offset = egui::vec2(120.0, 40.0);
        harness.run();
        assert!(!harness.state().image_cache.is_empty());
    }

    #[test]
    fn selector_modes_click_rectangle_resize_rotate_and_actions_work() {
        let mut app = RnoteApp::new();
        let k1 = app.document.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(120.0, 200.0, 0.7, 0.0),
                StrokePoint::new(220.0, 200.0, 0.7, 0.02),
            ],
            Color::new(0.1, 0.2, 0.8, 1.0),
            4.0,
            BrushPreset::Fineliner,
        ));
        let k2 = app.document.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(260.0, 320.0, 0.7, 0.0),
                StrokePoint::new(340.0, 320.0, 0.7, 0.02),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::Fineliner,
        ));

        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 680.0))
            .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
        harness.state_mut().transform.zoom = 1.0;
        harness.state_mut().transform.offset = egui::vec2(0.0, 0.0);
        harness.run();

        // Switch to Selector (Rectangle default) and drag square/rect marquee over k1.
        harness.get_by_label("Selector").click();
        harness.run();
        let rect_a = egui::pos2(95.0, 170.0);
        let rect_b = egui::pos2(245.0, 230.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(rect_a));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: rect_a,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(rect_b));
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: rect_b,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert_eq!(harness.state().selected_strokes, vec![k1]);

        // Click Invert Selection Colors & verify color changed.
        harness.get_by_label("Invert Selection Colors").click();
        harness.run();
        let c_inv = harness.state().document.get_stroke(k1).expect("k1").color;
        assert!((c_inv.r - 0.9).abs() < 1e-4);

        // Switch to Single click-to-select mode and click k2 to add it cleanly.
        harness.get_by_label("Select One by One").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Selector(SelectorMode::Single)
        );
        let click_k2 = egui::pos2(300.0, 320.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(click_k2));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: click_k2,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: click_k2,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert_eq!(harness.state().selected_strokes, vec![k1, k2]);

        // Switch to Intersecting Path & verify mode state + Deselect All / Select All / Lock Aspect Ratio.
        harness.get_by_label("Lock Aspect Ratio").click();
        harness.run();
        assert!(harness.state().selector_lock_aspect_ratio);

        harness.get_by_label("Deselect All").click();
        harness.run();
        assert!(harness.state().selected_strokes.is_empty());

        harness.get_by_label("Select All").click();
        harness.run();
        assert_eq!(harness.state().selected_strokes.len(), 2);

        harness.get_by_label("Select Intersecting Path").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Selector(SelectorMode::IntersectingPath)
        );
        let cross_a = egui::pos2(170.0, 160.0);
        let cross_b = egui::pos2(170.0, 240.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(cross_a));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: cross_a,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(cross_b));
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: cross_b,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert_eq!(harness.state().selected_strokes, vec![k1]);

        // Switch back to Polygon button too.
        harness.get_by_label("Select With a Polygon").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Selector(SelectorMode::Polygon)
        );

        // Drag bottom-right corner resize handle & verify Undo restores original bounds.
        let orig_w = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds")
            .width();
        let br = harness
            .state()
            .transform
            .world_rect_to_screen(
                harness
                    .state()
                    .document
                    .combined_bounds(&[k1])
                    .expect("bounds"),
            )
            .expand(8.0)
            .right_bottom();
        let resized_to = br + egui::vec2(60.0, 20.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(br));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: br,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(resized_to));
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: resized_to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        let grown_w = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds")
            .width();
        assert!(
            grown_w > orig_w + 30.0,
            "expected resize growth: {orig_w} -> {grown_w}"
        );
        harness.get_by_label("Undo").click();
        harness.run();
        let undone_w = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds")
            .width();
        assert!((undone_w - orig_w).abs() < 1e-3);

        // Undo clears selection; click k1 (click-to-select fallback in Polygon mode) to re-select it.
        let click_k1 = egui::pos2(170.0, 200.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(click_k1));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: click_k1,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: click_k1,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert_eq!(harness.state().selected_strokes, vec![k1]);

        // Drag right-edge rotation handle & verify Undo restores original bounds height/points.
        let orig_bounds = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds");
        let sr = harness
            .state()
            .transform
            .world_rect_to_screen(orig_bounds)
            .expand(8.0);
        let rot_handle = egui::pos2(sr.right(), sr.center().y);
        let rot_target = egui::pos2(sr.center().x, sr.center().y + 60.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(rot_handle));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: rot_handle,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(rot_target));
        harness.run();
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: rot_target,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        let rotated_h = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds")
            .height();
        assert!(
            rotated_h > orig_bounds.height() + 40.0,
            "expected rotation height growth: {} -> {rotated_h}",
            orig_bounds.height()
        );
        harness.get_by_label("Undo").click();
        harness.run();
        let undone_h = harness
            .state()
            .document
            .combined_bounds(&[k1])
            .expect("bounds")
            .height();
        assert!((undone_h - orig_bounds.height()).abs() < 1e-3);

        // Polygon lasso drag around k2 selects k2.
        let poly_pts = [
            egui::pos2(240.0, 290.0),
            egui::pos2(360.0, 290.0),
            egui::pos2(360.0, 350.0),
            egui::pos2(240.0, 350.0),
        ];
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(poly_pts[0]));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: poly_pts[0],
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        for &pt in &poly_pts[1..] {
            harness
                .input_mut()
                .events
                .push(egui::Event::PointerMoved(pt));
            harness.run();
        }
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: poly_pts[3],
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert_eq!(harness.state().selected_strokes, vec![k2]);

        // Duplicate Selection & Delete Selection buttons + Undo verification.
        harness.get_by_label("Duplicate Selection").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 3);
        assert_eq!(harness.state().selected_strokes.len(), 1);
        assert_ne!(harness.state().selected_strokes, vec![k2]);

        harness.get_by_label("Delete Selection").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 2);
        assert!(harness.state().selected_strokes.is_empty());

        harness.get_by_label("Undo").click();
        harness.run();
        assert_eq!(harness.state().document.stroke_count(), 3);
    }
}
