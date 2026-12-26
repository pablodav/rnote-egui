//! Infinite canvas camera transform, page layouts, origin indicator, and adaptive background grids.

use crate::theme::to_egui_color;
use eframe::egui;
use ink_core::{DocumentLayout, GridStyle, PaperConfig};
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

    /// Converts a world-space rectangle to screen coordinates.
    #[must_use]
    pub fn world_rect_to_screen(&self, rect: Rect) -> egui::Rect {
        let min = self.world_to_screen(Point::new(rect.x0, rect.y0));
        let max = self.world_to_screen(Point::new(rect.x1, rect.y1));
        egui::Rect::from_min_max(min, max)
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

/// Draws layout pages (`ContinuousVerticalPages`, `FixedSize`, or `SemiInfinite` sheet anchored at `(0, 0)`)
/// and returns visible page clip rects for background pattern clipping.
#[must_use]
pub fn draw_document_pages(
    painter: &egui::Painter,
    screen_rect: egui::Rect,
    transform: &CanvasTransform,
    paper: &PaperConfig,
    dark_mode: bool,
) -> Vec<(Rect, egui::Rect)> {
    let visible = transform.visible_world_rect(screen_rect);
    let page_fill = to_egui_color(paper.background);
    let border_color = to_egui_color(paper.format_border_color);
    let shadow_color = egui::Color32::from_black_alpha(if dark_mode { 95 } else { 36 });

    match paper.layout {
        DocumentLayout::Infinite => Vec::new(),
        DocumentLayout::SemiInfinite { .. } => {
            if visible.x1 <= 0.0 || visible.y1 <= 0.0 {
                return Vec::new();
            }
            let semi_world = Rect::new(
                visible.x0.max(0.0),
                visible.y0.max(0.0),
                visible.x1.max(0.0),
                visible.y1.max(0.0),
            );
            let sr = transform
                .world_rect_to_screen(semi_world)
                .intersect(screen_rect);
            if sr.width() <= 0.0 || sr.height() <= 0.0 {
                return Vec::new();
            }
            painter.rect_filled(sr, 0.0, page_fill);
            vec![(semi_world, sr)]
        }
        DocumentLayout::FixedSize {
            page_width,
            page_height,
        } => {
            let world_rect = Rect::new(0.0, 0.0, page_width, page_height);
            let sr = transform.world_rect_to_screen(world_rect);
            if !sr.intersects(screen_rect) {
                return Vec::new();
            }
            draw_page_card(
                painter,
                sr,
                page_fill,
                border_color,
                shadow_color,
                paper.show_format_borders,
            );
            vec![(world_rect, sr.intersect(screen_rect))]
        }
        DocumentLayout::ContinuousVerticalPages {
            page_width,
            page_height,
            page_gap,
        } => {
            let stride = (page_height + page_gap).max(32.0);
            let first_idx = ((visible.y0 / stride).floor() as isize).max(0) as usize;
            let last_idx = ((visible.y1 / stride).ceil() as isize).max(0) as usize;

            let mut page_rects = Vec::new();
            for idx in first_idx..=last_idx {
                let y0 = (idx as f64) * stride;
                let world_rect = Rect::new(0.0, y0, page_width, y0 + page_height);
                let sr = transform.world_rect_to_screen(world_rect);
                if !sr.intersects(screen_rect) {
                    continue;
                }
                draw_page_card(
                    painter,
                    sr,
                    page_fill,
                    border_color,
                    shadow_color,
                    paper.show_format_borders,
                );
                page_rects.push((world_rect, sr.intersect(screen_rect)));
            }
            page_rects
        }
    }
}

fn draw_page_card(
    painter: &egui::Painter,
    sr: egui::Rect,
    page_fill: egui::Color32,
    border_color: egui::Color32,
    shadow_color: egui::Color32,
    show_border: bool,
) {
    painter.rect_filled(sr.translate(egui::vec2(3.0, 4.0)), 2.0, shadow_color);
    painter.rect_filled(sr, 0.0, page_fill);
    if show_border {
        painter.rect_stroke(
            sr,
            0.0,
            egui::Stroke::new(1.0_f32, border_color),
            egui::StrokeKind::Outside,
        );
    }
}

/// Draws tiled page-format boundaries over `SemiInfinite` (and optional `Infinite`) canvases.
pub fn draw_format_borders(
    painter: &egui::Painter,
    screen_rect: egui::Rect,
    transform: &CanvasTransform,
    paper: &PaperConfig,
) {
    if !paper.show_format_borders {
        return;
    }
    let (pw, ph, clamp_origin) = match paper.layout {
        DocumentLayout::SemiInfinite {
            page_width,
            page_height,
        } => (page_width, page_height, true),
        DocumentLayout::Infinite => {
            let (w, h) = paper.page_format.size_px(paper.orientation);
            (w, h, false)
        }
        DocumentLayout::FixedSize { .. } | DocumentLayout::ContinuousVerticalPages { .. } => return,
    };

    let visible = transform.visible_world_rect(screen_rect);
    let min_x = if clamp_origin {
        visible.x0.max(0.0)
    } else {
        visible.x0
    };
    let min_y = if clamp_origin {
        visible.y0.max(0.0)
    } else {
        visible.y0
    };
    if visible.x1 <= min_x || visible.y1 <= min_y {
        return;
    }

    let bound_sr = transform
        .world_rect_to_screen(Rect::new(min_x, min_y, visible.x1, visible.y1))
        .intersect(screen_rect);
    let border_stroke = egui::Stroke::new(1.0_f32, to_egui_color(paper.format_border_color));

    let k_start = (min_x / pw).floor() as isize;
    let k_end = (visible.x1 / pw).ceil() as isize;
    for k in k_start..=k_end {
        let wx = (k as f64) * pw;
        if clamp_origin && wx < -1e-6 {
            continue;
        }
        let sx = transform.world_to_screen(Point::new(wx, 0.0)).x;
        if sx >= bound_sr.min.x - 1.0 && sx <= bound_sr.max.x + 1.0 {
            painter.line_segment(
                [
                    egui::pos2(sx, bound_sr.min.y),
                    egui::pos2(sx, bound_sr.max.y),
                ],
                border_stroke,
            );
        }
    }

    let m_start = (min_y / ph).floor() as isize;
    let m_end = (visible.y1 / ph).ceil() as isize;
    for m in m_start..=m_end {
        let wy = (m as f64) * ph;
        if clamp_origin && wy < -1e-6 {
            continue;
        }
        let sy = transform.world_to_screen(Point::new(0.0, wy)).y;
        if sy >= bound_sr.min.y - 1.0 && sy <= bound_sr.max.y + 1.0 {
            painter.line_segment(
                [
                    egui::pos2(bound_sr.min.x, sy),
                    egui::pos2(bound_sr.max.x, sy),
                ],
                border_stroke,
            );
        }
    }
}

/// Draws Rnote's subtle green origin indicator (`×`) at world `(0, 0)`.
pub fn draw_origin_indicator(
    painter: &egui::Painter,
    transform: &CanvasTransform,
    _paper: &PaperConfig,
) {
    let center = transform.world_to_screen(Point::ZERO);
    let arm = 5.5_f32;
    let stroke = egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(46, 194, 126));
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y - arm),
            egui::pos2(center.x + arm, center.y + arm),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y + arm),
            egui::pos2(center.x + arm, center.y - arm),
        ],
        stroke,
    );
}

/// Draws the background paper pattern (clipped to pages in paged mode) with LOD fading.
pub fn draw_grid(
    painter: &egui::Painter,
    screen_rect: egui::Rect,
    transform: &CanvasTransform,
    paper: &PaperConfig,
    page_clips: &[(Rect, egui::Rect)],
) {
    if paper.grid_style == GridStyle::None {
        return;
    }

    let lod_alpha = ((transform.zoom - 0.15) / 0.35).clamp(0.0, 1.0);
    if lod_alpha <= 0.01 {
        return;
    }

    if !matches!(paper.layout, DocumentLayout::Infinite) {
        for &(world_clip, screen_clip) in page_clips {
            let clipped = painter.with_clip_rect(screen_clip);
            draw_grid_region(
                &clipped,
                world_clip,
                screen_clip,
                transform,
                paper,
                lod_alpha,
            );
        }
    } else {
        let world = transform.visible_world_rect(screen_rect);
        draw_grid_region(painter, world, screen_rect, transform, paper, lod_alpha);
    }
}

fn draw_grid_region(
    painter: &egui::Painter,
    world: Rect,
    screen_rect: egui::Rect,
    transform: &CanvasTransform,
    paper: &PaperConfig,
    lod_alpha: f32,
) {
    let spacing = paper.grid_spacing.max(4.0);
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
            let radius = (1.25 * transform.zoom).clamp(0.75, 2.2);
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
        GridStyle::IsometricGrid => {
            let row_h = spacing * 3.0_f64.sqrt() * 0.5;
            let start_row = (world.y0 / row_h).floor() * row_h;
            let mut y = start_row;
            while y <= world.y1 {
                let sy = transform.world_to_screen(Point::new(0.0, y)).y;
                painter.line_segment(
                    [
                        egui::pos2(screen_rect.min.x, sy),
                        egui::pos2(screen_rect.max.x, sy),
                    ],
                    stroke,
                );
                y += row_h;
            }
            let dx = (world.y1 - world.y0) / 3.0_f64.sqrt();
            let mut x = ((world.x0 - dx) / spacing).floor() * spacing;
            while x <= world.x1 + dx {
                let p0 = transform.world_to_screen(Point::new(x, world.y0));
                let p1 = transform.world_to_screen(Point::new(x + dx, world.y1));
                painter.line_segment([p0, p1], stroke);
                let p2 = transform.world_to_screen(Point::new(x, world.y0));
                let p3 = transform.world_to_screen(Point::new(x - dx, world.y1));
                painter.line_segment([p2, p3], stroke);
                x += spacing;
            }
        }
        GridStyle::IsometricDots => {
            let row_h = spacing * 3.0_f64.sqrt() * 0.5;
            let radius = (1.25 * transform.zoom).clamp(0.75, 2.2);
            let first_row = (world.y0 / row_h).floor() as i64;
            let last_row = (world.y1 / row_h).ceil() as i64;
            for row in first_row..=last_row {
                let y = (row as f64) * row_h;
                let offset_x = if row.rem_euclid(2) == 1 {
                    spacing * 0.5
                } else {
                    0.0
                };
                let mut x = start_x - spacing + offset_x;
                while x <= world.x1 + spacing {
                    let pos = transform.world_to_screen(Point::new(x, y));
                    painter.circle_filled(pos, radius, color);
                    x += spacing;
                }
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
