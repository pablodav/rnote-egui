//! Shared `egui` UI, infinite canvas transform, stroke tessellation, and input handling.

pub mod canvas;
pub mod input;
pub mod tessellate;
pub mod theme;

use canvas::{CanvasTransform, draw_grid};
use eframe::egui;
use ink_core::{BrushPreset, Color, Document, GridStyle, Stroke, StrokePoint};
use input::{ActiveTool, InputState};
use tessellate::tessellate_stroke;

/// Main multi-platform Rnote-egui application state.
#[derive(Debug)]
pub struct RnoteApp {
    /// Core pure-Rust document.
    pub document: Document,
    /// Infinite canvas camera transform.
    pub transform: CanvasTransform,
    /// Active tool and gesture state.
    pub input: InputState,
    /// Active brush preset.
    pub active_preset: BrushPreset,
    /// Active ink color.
    pub active_color: Color,
    /// Active base stroke width in world units.
    pub active_width: f32,
    /// Stroke currently being drawn (not yet committed to [`Document`]).
    active_stroke: Option<Stroke>,
    /// Whether dark paper theme is active.
    pub dark_mode: bool,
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
            input: InputState::default(),
            active_preset: BrushPreset::FountainPen,
            active_color: Color::BLACK,
            active_width: 3.5,
            active_stroke: None,
            dark_mode: false,
        }
    }

    /// Renders the UI and handles canvas input inside an [`egui::Context`].
    pub fn ui(&mut self, ctx: &egui::Context) {
        theme::apply_theme(ctx, self.dark_mode);
        self.handle_shortcuts(ctx);

        let bg = theme::to_egui_color(self.document.paper.background);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let painter = ui.painter_at(rect);

                draw_grid(&painter, rect, &self.transform, &self.document.paper);
                self.handle_canvas_pointer(ui, &response);
                self.draw_strokes(&painter, rect);
            });

        self.draw_top_toolbar(ctx);
        self.draw_bottom_hud(ctx);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::Z) {
                if i.modifiers.shift {
                    self.document.redo();
                } else {
                    self.document.undo();
                }
            } else if i.modifiers.command && i.key_pressed(egui::Key::Y) {
                self.document.redo();
            }
        });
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

        if self.input.active_tool == ActiveTool::Pen {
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
    }

    fn draw_strokes(&self, painter: &egui::Painter, screen_rect: egui::Rect) {
        let viewport = self.transform.visible_world_rect(screen_rect);
        for (_, stroke) in self.document.visible_strokes(viewport) {
            let mesh = tessellate_stroke(stroke, &self.transform);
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

    fn draw_top_toolbar(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("top_toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .show(ctx, |ui| {
                theme::floating_pill_frame(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.input.active_tool, ActiveTool::Pen, "Pen");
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
                        ui.separator();
                        if ui.button("Undo").clicked() {
                            self.document.undo();
                        }
                        if ui.button("Redo").clicked() {
                            self.document.redo();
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
                        };
                        if ui.button(grid_label).clicked() {
                            self.document.paper.grid_style = match self.document.paper.grid_style {
                                GridStyle::Square => GridStyle::Lined,
                                GridStyle::Lined => GridStyle::Dots,
                                GridStyle::Dots => GridStyle::None,
                                GridStyle::None => GridStyle::Square,
                            };
                        }
                    });
                });
            });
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

        let mut harness = Harness::new_state(|ctx, app: &mut RnoteApp| app.ui(ctx), app);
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

        assert_eq!(harness.state().document.paper.grid_style, GridStyle::Square);
        harness.get_by_label("Square").click();
        harness.run();
        assert_eq!(harness.state().document.paper.grid_style, GridStyle::Lined);
        harness.get_by_label("Lined").click();
        harness.run();
        assert_eq!(harness.state().document.paper.grid_style, GridStyle::Dots);
        harness.get_by_label("Dots").click();
        harness.run();
        assert_eq!(harness.state().document.paper.grid_style, GridStyle::None);
        harness.get_by_label("Blank").click();
        harness.run();
        assert_eq!(harness.state().document.paper.grid_style, GridStyle::Square);
    }
}
