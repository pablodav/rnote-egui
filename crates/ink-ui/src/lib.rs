//! Shared `egui` UI, infinite canvas transform, stroke tessellation, PDF cache, and input handling.

pub mod canvas;
pub mod input;
pub mod pdf_cache;
pub mod tessellate;
pub mod theme;

use canvas::{CanvasTransform, draw_document_pages, draw_grid};
use eframe::egui;
use ink_core::{
    BrushPreset, Color, Document, DocumentLayout, GridStyle, PdfDocumentState, PdfProvider,
    ShapeKind, Stroke, StrokeKey, StrokePoint,
};
use input::{
    ActiveTool, PointerSource, RoutedAction, ShapeToolMode, StylusEventQueue, StylusPhase,
    StylusSample,
};
use kurbo::Point;
use pdf_cache::PdfTextureCache;
use std::sync::Arc;
use tessellate::{StrokeMeshCache, tessellate_stroke};

/// Main multi-platform Rnote-egui application state.
pub struct RnoteApp {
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
    /// Optional platform PDF provider (`hayro` on Desktop & Android, `PDFKit` on iPadOS).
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
    /// Shared queue for tablet stylus (Apple Pencil / S-Pen / USI) and multi-touch events.
    pub ios_queue: StylusEventQueue,
}

/// Wrapper keeping `InputState` accessible under `app.input`.
pub type InputStateWrap = input::InputState;

impl std::fmt::Debug for RnoteApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RnoteApp")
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
    /// Creates a new [`RnoteApp`] with default paper, transform, and pen settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            document: Document::new(),
            transform: CanvasTransform::default(),
            input: input::InputState::default(),
            active_preset: BrushPreset::FountainPen,
            active_color: Color::BLACK,
            active_width: 3.5,
            eraser_split_mode: true,
            selected_strokes: Vec::new(),
            dark_mode: false,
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

    /// Renders the UI and handles canvas input inside an [`egui::Context`].
    pub fn ui(&mut self, ctx: &egui::Context) {
        theme::apply_theme(ctx, self.dark_mode);
        self.drain_ios_events();
        self.handle_shortcuts(ctx);

        let bg = if matches!(
            self.document.paper.layout,
            DocumentLayout::ContinuousVerticalPages { .. }
        ) {
            if self.dark_mode {
                egui::Color32::from_rgb(20, 22, 26)
            } else {
                egui::Color32::from_rgb(225, 228, 232)
            }
        } else {
            theme::to_egui_color(self.document.paper.background)
        };

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let painter = ui.painter_at(rect);

                draw_document_pages(
                    &painter,
                    rect,
                    &self.transform,
                    &self.document.paper,
                    self.dark_mode,
                );
                draw_grid(&painter, rect, &self.transform, &self.document.paper);
                self.draw_pdf_pages(ctx, &painter, rect);
                self.handle_canvas_pointer(ui, &response);
                self.draw_strokes(&painter, rect);
                self.draw_overlays(&painter);
            });

        self.draw_top_toolbar(ctx);
        self.draw_bottom_hud(ctx);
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
                3.0,
                egui::Color32::from_black_alpha(40),
            );
            painter.rect_filled(sr, 2.0, egui::Color32::WHITE);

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
                2.0,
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
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(56, 132, 244)),
            ));
        }
        if let Some(bounds) = self.document.combined_bounds(&self.selected_strokes) {
            let sr = self.transform.world_rect_to_screen(bounds).expand(6.0);
            painter.rect_stroke(
                sr,
                4.0,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(56, 132, 244)),
                egui::StrokeKind::Outside,
            );
        }
    }

    fn draw_top_toolbar(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("top_toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .show(ctx, |ui| {
                theme::floating_pill_frame(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                self.input.active_tool == ActiveTool::Pen
                                    && self.active_preset != BrushPreset::Highlighter,
                                "Pen",
                            )
                            .clicked()
                        {
                            self.input.active_tool = ActiveTool::Pen;
                            if self.active_preset == BrushPreset::Highlighter {
                                self.active_preset = BrushPreset::FountainPen;
                                self.active_color = Color::BLACK;
                            }
                        }
                        if ui
                            .selectable_label(
                                self.input.active_tool == ActiveTool::Pen
                                    && self.active_preset == BrushPreset::Highlighter,
                                "Marker",
                            )
                            .clicked()
                        {
                            self.input.active_tool = ActiveTool::Pen;
                            self.active_preset = BrushPreset::Highlighter;
                            self.active_color = Color::HIGHLIGHTER_YELLOW;
                            self.active_width = 16.0;
                        }
                        ui.selectable_value(
                            &mut self.input.active_tool,
                            ActiveTool::Eraser,
                            "Eraser",
                        );
                        ui.selectable_value(
                            &mut self.input.active_tool,
                            ActiveTool::Lasso,
                            "Lasso",
                        );
                        ui.selectable_value(
                            &mut self.input.active_tool,
                            ActiveTool::Shape(ShapeToolMode::Rectangle),
                            "Rect",
                        );
                        ui.selectable_value(
                            &mut self.input.active_tool,
                            ActiveTool::Shape(ShapeToolMode::Arrow),
                            "Arrow",
                        );
                        ui.separator();

                        for (label, swatch) in [
                            ("Blk", Color::BLACK),
                            ("Blu", Color::BLUE),
                            ("Red", Color::RED),
                            ("Grn", Color::GREEN),
                        ] {
                            let c32 = theme::to_egui_color(swatch);
                            let btn = egui::Button::new(
                                egui::RichText::new(label).color(egui::Color32::WHITE),
                            )
                            .fill(c32)
                            .min_size(egui::vec2(28.0, 20.0));
                            if ui.add(btn).clicked() {
                                if !self.selected_strokes.is_empty() {
                                    self.document
                                        .recolor_strokes(&self.selected_strokes, swatch);
                                } else {
                                    self.active_color = swatch;
                                }
                            }
                        }

                        ui.separator();
                        if ui.button("Undo").clicked() {
                            self.document.undo();
                            self.selected_strokes.clear();
                        }
                        if ui.button("Redo").clicked() {
                            self.document.redo();
                            self.selected_strokes.clear();
                        }
                    });
                });
            });
    }

    fn draw_bottom_hud(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("bottom_hud"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -12.0))
            .show(ctx, |ui| {
                theme::floating_pill_frame(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if !self.pdf_doc.pages.is_empty() {
                            let center_world =
                                self.transform.screen_to_world(ctx.screen_rect().center());
                            let current_page = self.pdf_doc.page_at_y(center_world.y).unwrap_or(0);
                            if ui.button("<").clicked() && current_page > 0 {
                                self.jump_to_pdf_page(current_page - 1, ctx.screen_rect().size());
                            }
                            ui.label(format!(
                                "Page {}/{}",
                                current_page + 1,
                                self.pdf_doc.pages.len()
                            ));
                            if ui.button(">").clicked()
                                && current_page + 1 < self.pdf_doc.pages.len()
                            {
                                self.jump_to_pdf_page(current_page + 1, ctx.screen_rect().size());
                            }
                            ui.separator();
                        }

                        let zoom_pct = (self.transform.zoom * 100.0).round() as u32;
                        if ui.button(format!("{zoom_pct}%")).clicked() {
                            self.transform.zoom = 1.0;
                        }
                        ui.separator();
                        let grid_label = match self.document.paper.grid_style {
                            GridStyle::None => "Blank",
                            GridStyle::Lined => "Lined",
                            GridStyle::Square => "Square",
                            GridStyle::Dots => "Dots",
                            GridStyle::IsometricGrid => "IsoGrid",
                            GridStyle::IsometricDots => "IsoDots",
                        };
                        if ui.button(grid_label).clicked() {
                            self.document.paper.grid_style = match self.document.paper.grid_style {
                                GridStyle::Square => GridStyle::Lined,
                                GridStyle::Lined => GridStyle::Dots,
                                GridStyle::Dots => GridStyle::IsometricGrid,
                                GridStyle::IsometricGrid => GridStyle::IsometricDots,
                                GridStyle::IsometricDots => GridStyle::None,
                                GridStyle::None => GridStyle::Square,
                            };
                        }
                        let layout_label = match self.document.paper.layout {
                            DocumentLayout::Infinite => "Infinite",
                            DocumentLayout::ContinuousVerticalPages { .. } => "A4 Pages",
                        };
                        if ui.button(layout_label).clicked() {
                            self.document.paper.layout = match self.document.paper.layout {
                                DocumentLayout::Infinite => DocumentLayout::a4_vertical(),
                                DocumentLayout::ContinuousVerticalPages { .. } => {
                                    DocumentLayout::Infinite
                                }
                            };
                        }
                        if ui
                            .button(if self.dark_mode { "Light" } else { "Dark" })
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            self.document.paper.background = if self.dark_mode {
                                Color::PAPER_DARK
                            } else {
                                Color::PAPER_LIGHT
                            };
                        }
                    });
                });
            });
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

        harness.get_by_label("Lasso").click();
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Lasso);

        harness.get_by_label("Rect").click();
        harness.run();
        assert_eq!(
            harness.state().input.active_tool,
            ActiveTool::Shape(ShapeToolMode::Rectangle)
        );

        harness.get_by_label("Pen").click();
        harness.run();
        assert_eq!(harness.state().input.active_tool, ActiveTool::Pen);
    }

    #[test]
    fn hud_controls_undo_redo_grid_cycle_and_zoom_reset() {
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

        harness.get_by_label("200%").click();
        harness.run();
        assert!((harness.state().transform.zoom - 1.0).abs() < f32::EPSILON);

        harness.get_by_label("Square").click();
        harness.run();
        assert_eq!(harness.state().document.paper.grid_style, GridStyle::Lined);

        harness.get_by_label("Infinite").click();
        harness.run();
        assert!(matches!(
            harness.state().document.paper.layout,
            DocumentLayout::ContinuousVerticalPages { .. }
        ));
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
