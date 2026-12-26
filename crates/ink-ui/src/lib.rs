//! Shared `egui` UI, infinite canvas transform, stroke tessellation, PDF cache, and input handling.

pub mod canvas;
pub mod icons;
pub mod input;
pub mod pdf_cache;
pub mod tessellate;
pub mod theme;
pub mod toolbar;

use canvas::{CanvasTransform, draw_document_pages, draw_grid, draw_origin_indicator};
use eframe::egui;
use ink_core::{
    BrushPreset, Color, Document, DocumentLayout, PdfDocumentState, PdfProvider, ShapeKind, Stroke,
    StrokeKey, StrokePoint,
};
use input::{
    ActiveTool, PointerSource, RoutedAction, ShapeToolMode, StylusEventQueue, StylusPhase,
    StylusSample,
};
use kurbo::Point;
use pdf_cache::PdfTextureCache;
use std::sync::Arc;
use tessellate::{StrokeMeshCache, tessellate_stroke};

struct BackgroundTab {
    title: String,
    subtitle: String,
    document: Document,
    transform: CanvasTransform,
    selected_strokes: Vec<StrokeKey>,
    pdf_provider: Option<Arc<dyn PdfProvider>>,
    pdf_doc: PdfDocumentState,
}

/// Main multi-platform Rnote-egui application state.
pub struct RnoteApp {
    /// Active tab display title.
    pub active_title: String,
    /// Active tab subtitle (e.g. file path or `"Draft"`).
    pub active_subtitle: String,
    /// Core pure-Rust document.
    pub document: Document,
    /// Infinite canvas camera transform.
    pub transform: CanvasTransform,
    /// Active tool and gesture state.
    pub input: InputStateWrap,
    /// Active brush preset.
    pub active_preset: BrushPreset,
    /// Active ink color.
    pub active_color: Color,
    /// Active base stroke width in world units.
    pub active_width: f32,
    /// Whether eraser deletes whole strokes or splits strokes at cursor.
    pub eraser_split_mode: bool,
    /// Currently selected stroke keys (from Lasso tool).
    pub selected_strokes: Vec<StrokeKey>,
    /// Whether dark paper theme is active.
    pub dark_mode: bool,
    /// Whether the left document/settings sidebar is open.
    pub sidebar_open: bool,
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
    /// World-space mesh cache for committed strokes.
    mesh_cache: StrokeMeshCache,
    /// Stroke currently being drawn (not yet committed to [`Document`]).
    active_stroke: Option<Stroke>,
    /// Active shape drag start in world coordinates.
    active_shape_start: Option<Point>,
    /// Active lasso polygon points in world coordinates.
    lasso_polygon: Vec<Point>,
    /// Whether user is currently dragging the selected strokes.
    dragging_selection: bool,
    /// Accumulated translation delta during an active selection drag (for single undo entry).
    selection_drag_total: (f64, f64),
    /// Shared queue for 240Hz Apple Pencil / Android stylus & multi-touch events.
    pub ios_queue: StylusEventQueue,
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
        Self {
            active_title: "New Document".to_owned(),
            active_subtitle: "Draft".to_owned(),
            document: doc,
            transform: CanvasTransform::default(),
            input: input::InputState::default(),
            active_preset: BrushPreset::FountainPen,
            active_color: Color::BLACK,
            active_width: 3.5,
            eraser_split_mode: true,
            selected_strokes: Vec::new(),
            dark_mode: false,
            sidebar_open: false,
            focus_mode: false,
            right_handed_palette_on_right: false,
            pdf_provider: None,
            pdf_doc: PdfDocumentState::default(),
            pdf_cache: PdfTextureCache::default(),
            mesh_cache: StrokeMeshCache::default(),
            active_stroke: None,
            active_shape_start: None,
            lasso_polygon: Vec::new(),
            dragging_selection: false,
            selection_drag_total: (0.0, 0.0),
            ios_queue: StylusEventQueue::default(),
            extra_tabs: vec![BackgroundTab {
                title: "New Document".to_owned(),
                subtitle: "Draft".to_owned(),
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

    /// Adds a display-only or interactive background tab (useful for multi-tab workspace setup).
    pub fn add_tab_label(&mut self, title: impl Into<String>, subtitle: impl Into<String>) {
        let mut doc = Document::new();
        doc.paper.layout = DocumentLayout::a4_vertical();
        self.extra_tabs.push(BackgroundTab {
            title: title.into(),
            subtitle: subtitle.into(),
            document: doc,
            transform: CanvasTransform::default(),
            selected_strokes: Vec::new(),
            pdf_provider: None,
            pdf_doc: PdfDocumentState::default(),
        });
    }

    /// Opens and switches to a brand-new blank tab.
    pub fn add_new_tab(&mut self) {
        let num = self.extra_tabs.len() + 1;
        self.add_tab_label(format!("Document {num}"), "Draft");
        self.switch_tab(self.extra_tabs.len() - 1);
    }

    /// Switches the active tab index, preserving current document state.
    pub fn switch_tab(&mut self, new_idx: usize) {
        if new_idx >= self.extra_tabs.len() || new_idx == self.active_tab {
            return;
        }
        self.swap_active_tab_storage(self.active_tab);
        self.active_tab = new_idx;
        self.swap_active_tab_storage(self.active_tab);
        self.mesh_cache = StrokeMeshCache::default();
        self.pdf_cache = PdfTextureCache::default();
    }

    fn swap_active_tab_storage(&mut self, idx: usize) {
        let Some(slot) = self.extra_tabs.get_mut(idx) else {
            return;
        };
        std::mem::swap(&mut self.active_title, &mut slot.title);
        std::mem::swap(&mut self.active_subtitle, &mut slot.subtitle);
        std::mem::swap(&mut self.document, &mut slot.document);
        std::mem::swap(&mut self.transform, &mut slot.transform);
        std::mem::swap(&mut self.selected_strokes, &mut slot.selected_strokes);
        std::mem::swap(&mut self.pdf_provider, &mut slot.pdf_provider);
        std::mem::swap(&mut self.pdf_doc, &mut slot.pdf_doc);
    }

    /// Toggles dark/light paper theme and updates default paper color accordingly.
    pub fn toggle_dark_mode(&mut self) {
        self.dark_mode = !self.dark_mode;
        if self.dark_mode {
            self.document.paper.background = Color::PAPER_DARK;
            self.document.paper.grid_color = Color::new(0.45, 0.50, 0.60, 0.55);
            if self.active_color == Color::BLACK {
                self.active_color = Color::new(0.95, 0.96, 0.98, 1.0);
            }
        } else {
            self.document.paper.background = Color::PAPER_LIGHT;
            self.document.paper.grid_color = Color::new(0.76, 0.80, 0.86, 0.55);
            if self.active_color == Color::new(0.95, 0.96, 0.98, 1.0) {
                self.active_color = Color::BLACK;
            }
        }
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

    /// Renders the Rnote-faithful UI and handles canvas input inside an [`egui::Context`].
    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.loaders_installed {
            egui_extras::install_image_loaders(ctx);
            self.loaders_installed = true;
        }
        theme::apply_theme(ctx, self.dark_mode);
        self.drain_ios_events();
        self.handle_shortcuts(ctx);

        let _header_bottom = toolbar::draw_headerbar(self, ctx);
        let _tabs_bottom = toolbar::draw_tabs_bar(self, ctx);
        toolbar::draw_left_sidebar(self, ctx);

        let surround_bg = if matches!(
            self.document.paper.layout,
            DocumentLayout::ContinuousVerticalPages { .. }
        ) || !self.pdf_doc.pages.is_empty()
        {
            if self.dark_mode {
                egui::Color32::from_rgb(24, 26, 30)
            } else {
                egui::Color32::from_rgb(225, 228, 232)
            }
        } else {
            theme::to_egui_color(self.document.paper.background)
        };

        let mut canvas_rect = ctx.screen_rect();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(surround_bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                canvas_rect = rect;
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
                    draw_origin_indicator(&painter, &self.transform, &self.document.paper);
                }
                self.draw_pdf_pages(ctx, &painter, rect);
                self.handle_canvas_pointer(ui, &response);
                self.draw_strokes(&painter, rect);
                self.draw_overlays(&painter);
            });

        toolbar::draw_color_picker_pill(self, ctx, canvas_rect);
        toolbar::draw_pen_options_sidebar(self, ctx, canvas_rect);
        toolbar::draw_pen_picker_pill(self, ctx, canvas_rect);
    }

    fn drain_ios_events(&mut self) {
        for g in self.ios_queue.drain_pan_zoom() {
            if self.input.route_pointer(PointerSource::Touch, 2) == RoutedAction::PanZoom {
                self.transform.pan_screen(egui::vec2(g.pan_dx, g.pan_dy));
                if (g.zoom_factor - 1.0).abs() > 1e-4 {
                    self.transform
                        .zoom_at_screen_pos(egui::pos2(g.anchor_x, g.anchor_y), g.zoom_factor);
                }
            }
        }

        for sample in self.ios_queue.drain_stylus() {
            self.apply_stylus_sample(sample);
        }
    }

    fn apply_stylus_sample(&mut self, sample: StylusSample) {
        let world = self
            .transform
            .screen_to_world(egui::pos2(sample.x, sample.y));
        match sample.phase {
            StylusPhase::Began => {
                self.input.stylus_active = true;
                if self.input.active_tool == ActiveTool::Pen {
                    let mut stroke = Stroke::new(
                        Vec::new(),
                        self.active_color,
                        self.active_width,
                        self.active_preset,
                    );
                    stroke.push_point(StrokePoint::new(
                        world.x,
                        world.y,
                        sample.pressure,
                        sample.timestamp_s,
                    ));
                    self.active_stroke = Some(stroke);
                }
            }
            StylusPhase::Moved => {
                if let Some(stroke) = &mut self.active_stroke {
                    stroke.push_point(StrokePoint::new(
                        world.x,
                        world.y,
                        sample.pressure,
                        sample.timestamp_s,
                    ));
                }
            }
            StylusPhase::Ended | StylusPhase::Cancelled => {
                self.input.stylus_active = false;
                if let Some(stroke) = self.active_stroke.take()
                    && sample.phase == StylusPhase::Ended
                    && !stroke.points.is_empty()
                {
                    self.document.add_stroke(stroke);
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
        let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
        if response.hovered()
            && scroll_delta.abs() > f32::EPSILON
            && let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let zoom_factor = (scroll_delta * 0.002).exp();
            self.transform.zoom_at_screen_pos(pointer_pos, zoom_factor);
        }

        let middle_drag = ui.input(|i| i.pointer.middle_down());
        if middle_drag && response.dragged() {
            self.transform.pan_screen(response.drag_delta());
            return;
        }

        if self.input.route_pointer(PointerSource::Mouse, 0) != RoutedAction::Tool {
            return;
        }

        match self.input.active_tool {
            ActiveTool::Pen => self.handle_pen_drag(response),
            ActiveTool::Eraser => self.handle_eraser_drag(response),
            ActiveTool::Lasso => self.handle_lasso_drag(response),
            ActiveTool::Shape(mode) => self.handle_shape_drag(response, mode),
        }
    }

    fn handle_pen_drag(&mut self, response: &egui::Response) {
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let world = self.transform.screen_to_world(pos);
            let mut stroke = Stroke::new(
                Vec::new(),
                self.active_color,
                self.active_width,
                self.active_preset,
            );
            stroke.push_point(StrokePoint::new(world.x, world.y, 0.7, 0.0));
            self.active_stroke = Some(stroke);
        } else if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
            && let Some(stroke) = &mut self.active_stroke
        {
            let world = self.transform.screen_to_world(pos);
            let t = stroke.points.len() as f64 * 0.008;
            stroke.push_point(StrokePoint::new(world.x, world.y, 0.7, t));
        } else if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(stroke) = self.active_stroke.take()
            && !stroke.points.is_empty()
        {
            self.document.add_stroke(stroke);
        }
    }

    fn handle_eraser_drag(&mut self, response: &egui::Response) {
        if (response.dragged_by(egui::PointerButton::Primary)
            || response.clicked_by(egui::PointerButton::Primary))
            && let Some(pos) = response.interact_pointer_pos()
        {
            let world = self.transform.screen_to_world(pos);
            let radius = 14.0 / f64::from(self.transform.zoom.max(0.25));
            self.document
                .erase_at(world, radius, self.eraser_split_mode);
        }
    }

    fn handle_lasso_drag(&mut self, response: &egui::Response) {
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let world = self.transform.screen_to_world(pos);
            if let Some(bounds) = self.document.combined_bounds(&self.selected_strokes)
                && bounds.contains(world)
            {
                self.dragging_selection = true;
                self.selection_drag_total = (0.0, 0.0);
                return;
            }
            self.selected_strokes.clear();
            self.lasso_polygon.clear();
            self.lasso_polygon.push(world);
        } else if response.dragged_by(egui::PointerButton::Primary) {
            if self.dragging_selection {
                let delta = response.drag_delta();
                let dx = f64::from(delta.x / self.transform.zoom);
                let dy = f64::from(delta.y / self.transform.zoom);
                self.document
                    .translate_strokes(&self.selected_strokes, dx, dy, false);
                self.selection_drag_total.0 += dx;
                self.selection_drag_total.1 += dy;
            } else if let Some(pos) = response.interact_pointer_pos() {
                self.lasso_polygon.push(self.transform.screen_to_world(pos));
            }
        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
            if self.dragging_selection {
                self.dragging_selection = false;
                let (dx, dy) = self.selection_drag_total;
                self.document
                    .record_translation(self.selected_strokes.clone(), dx, dy);
                self.selection_drag_total = (0.0, 0.0);
            } else if self.lasso_polygon.len() >= 3 {
                self.selected_strokes = self.document.select_in_lasso(&self.lasso_polygon);
                self.lasso_polygon.clear();
            } else {
                self.lasso_polygon.clear();
            }
        }
    }

    fn handle_shape_drag(&mut self, response: &egui::Response, mode: ShapeToolMode) {
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.active_shape_start = Some(self.transform.screen_to_world(pos));
        } else if response.dragged_by(egui::PointerButton::Primary)
            && let Some(start) = self.active_shape_start
            && let Some(pos) = response.interact_pointer_pos()
        {
            let end = self.transform.screen_to_world(pos);
            let shape = build_shape(mode, start, end);
            self.active_stroke = Some(Stroke::new_shape(
                shape,
                self.active_color,
                self.active_width,
            ));
        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.active_shape_start = None;
            if let Some(stroke) = self.active_stroke.take() {
                self.document.add_stroke(stroke);
            }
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

    fn draw_strokes(&mut self, painter: &egui::Painter, screen_rect: egui::Rect) {
        let viewport = self.transform.visible_world_rect(screen_rect);
        let doc = &self.document;
        self.mesh_cache
            .retain_keys(|k| doc.get_stroke(*k).is_some());

        for (key, stroke) in doc.visible_strokes(viewport) {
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

    fn draw_overlays(&self, painter: &egui::Painter) {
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
    }
}

impl eframe::App for RnoteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn toolbar_switches_tools_headlessly() {
        let mut harness = Harness::new_state(
            |ctx, app: &mut RnoteApp| {
                app.ui(ctx);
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
        assert_eq!(harness.state().input.active_tool, ActiveTool::Lasso);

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

        let mut harness = Harness::new_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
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

        harness.get_by_label("Lines").click();
        harness.run();
        assert_eq!(
            harness.state().document.paper.grid_style,
            ink_core::GridStyle::Lined
        );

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
        let mut harness = Harness::new_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);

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
}
