//! Infinite canvas camera transform and adaptive background grid rendering.

use crate::theme::to_egui_color;
use eframe::egui;
use ink_core::{GridStyle, PaperConfig};
use kurbo::{Point, Rect};

/// Camera transform mapping between infinite world coordinates and screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasTransform {
    /// Screen-space offset of world origin `(0, 0)`.
    pub offset: egui::Vec2,
    /// Zoom scale factor (`1.0` = 100%).
    pub zoom: f32,
}

impl Default for CanvasTransform {
    fn default() -> Self {
        Self {
            offset: egui::Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl CanvasTransform {
    /// Minimum allowed zoom (`10%`).
    pub const MIN_ZOOM: f32 = 0.1;
    /// Maximum allowed zoom (`800%`).
    pub const MAX_ZOOM: f32 = 8.0;

    /// Converts a screen-space position to world coordinates.
    #[must_use]
    pub fn screen_to_world(&self, screen: egui::Pos2) -> Point {
        let x = f64::from((screen.x - self.offset.x) / self.zoom);
        let y = f64::from((screen.y - self.offset.y) / self.zoom);
        Point::new(x, y)
    }

    /// Converts a world-space point to screen coordinates.
    #[must_use]
    pub fn world_to_screen(&self, world: Point) -> egui::Pos2 {
        egui::pos2(
            (world.x as f32) * self.zoom + self.offset.x,
            (world.y as f32) * self.zoom + self.offset.y,
        )
    }

    /// Pans the camera by a screen-space delta.
    pub fn pan_screen(&mut self, delta: egui::Vec2) {
        self.offset += delta;
    }

    /// Zooms around `anchor_screen` so the world point under the cursor remains stationary.
    pub fn zoom_at_screen_pos(&mut self, anchor_screen: egui::Pos2, factor: f32) {
        let world_before = self.screen_to_world(anchor_screen);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let screen_after = self.world_to_screen(world_before);
        self.offset += anchor_screen - screen_after;
    }

    /// Computes the visible world-space bounding rectangle for `screen_rect`.
    #[must_use]
    pub fn visible_world_rect(&self, screen_rect: egui::Rect) -> Rect {
        let min = self.screen_to_world(screen_rect.min);
        let max = self.screen_to_world(screen_rect.max);
        Rect::new(min.x, min.y, max.x, max.y)
    }
}

/// Draws the infinite background paper pattern with level-of-detail fading.
pub fn draw_grid(
    painter: &egui::Painter,
    screen_rect: egui::Rect,
    transform: &CanvasTransform,
    paper: &PaperConfig,
) {
    if paper.grid_style == GridStyle::None {
        return;
    }

    let world = transform.visible_world_rect(screen_rect);
    let spacing = paper.grid_spacing.max(4.0);
    let lod_alpha = ((transform.zoom - 0.15) / 0.35).clamp(0.0, 1.0);
    if lod_alpha <= 0.01 {
        return;
    }

    let mut color = to_egui_color(paper.grid_color);
    color = color.gamma_multiply(lod_alpha);
    let stroke = egui::Stroke::new(1.0_f32, color);

    let start_x = (world.x0 / spacing).floor() * spacing;
    let start_y = (world.y0 / spacing).floor() * spacing;

    match paper.grid_style {
        GridStyle::None => {}
        GridStyle::Lined => {
            let mut y = start_y;
            while y <= world.y1 {
                let sy = transform.world_to_screen(Point::new(0.0, y)).y;
                painter.line_segment(
                    [
                        egui::pos2(screen_rect.min.x, sy),
                        egui::pos2(screen_rect.max.x, sy),
                    ],
                    stroke,
                );
                y += spacing;
            }
        }
        GridStyle::Square => {
            let mut x = start_x;
            while x <= world.x1 {
                let sx = transform.world_to_screen(Point::new(x, 0.0)).x;
                painter.line_segment(
                    [
                        egui::pos2(sx, screen_rect.min.y),
                        egui::pos2(sx, screen_rect.max.y),
                    ],
                    stroke,
                );
                x += spacing;
            }
            let mut y = start_y;
            while y <= world.y1 {
                let sy = transform.world_to_screen(Point::new(0.0, y)).y;
                painter.line_segment(
                    [
                        egui::pos2(screen_rect.min.x, sy),
                        egui::pos2(screen_rect.max.x, sy),
                    ],
                    stroke,
                );
                y += spacing;
            }
        }
        GridStyle::Dots => {
            let radius = (1.3 * transform.zoom).clamp(0.75, 2.5);
            let mut x = start_x;
            while x <= world.x1 {
                let mut y = start_y;
                while y <= world.y1 {
                    let pos = transform.world_to_screen(Point::new(x, y));
                    painter.circle_filled(pos, radius, color);
                    y += spacing;
                }
                x += spacing;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_world_round_trip_and_cursor_anchor() {
        let mut transform = CanvasTransform {
            offset: egui::vec2(120.0, -45.0),
            zoom: 1.5,
        };
        let anchor = egui::pos2(320.0, 240.0);
        let world_before = transform.screen_to_world(anchor);

        transform.zoom_at_screen_pos(anchor, 2.0);
        let world_after = transform.screen_to_world(anchor);

        assert!((world_before.x - world_after.x).abs() < 1e-3);
        assert!((world_before.y - world_after.y).abs() < 1e-3);
    }
}
