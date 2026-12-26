//! Stroke primitives, pressure points, colors, and bounding-box calculation.

use kurbo::{Point, Rect};
use serde::{Deserialize, Serialize};
use slotmap::new_key_type;

new_key_type! {
    /// Unique identifier for a stroke stored in [`crate::Document`].
    pub struct StrokeKey;
}

/// RGBA color stored as normalized `f32` channels in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    /// Red channel (`0.0..=1.0`).
    pub r: f32,
    /// Green channel (`0.0..=1.0`).
    pub g: f32,
    /// Blue channel (`0.0..=1.0`).
    pub b: f32,
    /// Alpha channel (`0.0..=1.0`).
    pub a: f32,
}

impl Color {
    /// Solid black.
    pub const BLACK: Self = Self::new(0.08, 0.08, 0.10, 1.0);
    /// Crisp off-white paper background.
    pub const PAPER_LIGHT: Self = Self::new(0.985, 0.982, 0.968, 1.0);
    /// Deep slate dark-mode paper background.
    pub const PAPER_DARK: Self = Self::new(0.11, 0.12, 0.14, 1.0);
    /// Translucent yellow highlighter.
    pub const HIGHLIGHTER_YELLOW: Self = Self::new(1.0, 0.88, 0.20, 0.38);

    /// Creates a new color from normalized RGBA channels.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// A single sampled input point along a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    /// Position in world coordinates.
    pub pos: Point,
    /// Normalized stylus/mouse pressure in `0.0..=1.0`.
    pub pressure: f32,
    /// Timestamp in seconds relative to stroke start.
    pub timestamp_s: f64,
}

impl StrokePoint {
    /// Creates a new [`StrokePoint`] with clamped pressure.
    #[must_use]
    pub fn new(x: f64, y: f64, pressure: f32, timestamp_s: f64) -> Self {
        Self {
            pos: Point::new(x, y),
            pressure: pressure.clamp(0.0, 1.0),
            timestamp_s,
        }
    }
}

/// Brush style presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BrushPreset {
    /// Pressure-sensitive fountain/calligraphy pen.
    #[default]
    FountainPen,
    /// Constant-width fineliner.
    Fineliner,
    /// Semi-transparent highlighter rendered beneath regular ink.
    Highlighter,
}

/// Logical Z-ordering layer for a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum StrokeLayer {
    /// Highlighter ink drawn below standard user ink.
    Highlighter,
    /// Standard user handwriting/drawing layer.
    #[default]
    UserInk,
}

/// A complete vector ink stroke.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// Sampled points in world space.
    pub points: Vec<StrokePoint>,
    /// Stroke color.
    pub color: Color,
    /// Base stroke width in world units.
    pub base_width: f32,
    /// Brush preset used to render this stroke.
    pub preset: BrushPreset,
    /// Rendering layer.
    pub layer: StrokeLayer,
    /// Cached world-space axis-aligned bounding box.
    bounds: Rect,
}

impl Stroke {
    /// Creates a new stroke and computes its world-space bounding box.
    #[must_use]
    pub fn new(
        points: Vec<StrokePoint>,
        color: Color,
        base_width: f32,
        preset: BrushPreset,
    ) -> Self {
        let layer = match preset {
            BrushPreset::Highlighter => StrokeLayer::Highlighter,
            BrushPreset::FountainPen | BrushPreset::Fineliner => StrokeLayer::UserInk,
        };
        let mut stroke = Self {
            points,
            color,
            base_width: base_width.max(0.25),
            preset,
            layer,
            bounds: Rect::ZERO,
        };
        stroke.recompute_bounds();
        stroke
    }

    /// Appends a point to the stroke and expands its bounding box incrementally.
    pub fn push_point(&mut self, point: StrokePoint) {
        let pad = f64::from(self.base_width) * 0.75;
        let pt_rect = Rect::from_center_size(point.pos, (pad * 2.0, pad * 2.0));
        if self.points.is_empty() {
            self.bounds = pt_rect;
        } else {
            self.bounds = self.bounds.union(pt_rect);
        }
        self.points.push(point);
    }

    /// Returns the cached world-space bounding box.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Translates all points in the stroke by `(dx, dy)` and updates bounds.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        for pt in &mut self.points {
            pt.pos.x += dx;
            pt.pos.y += dy;
        }
        self.bounds = self.bounds + kurbo::Vec2::new(dx, dy);
    }

    /// Recomputes the bounding box from scratch.
    pub fn recompute_bounds(&mut self) {
        let Some(first) = self.points.first() else {
            self.bounds = Rect::ZERO;
            return;
        };
        let pad = f64::from(self.base_width) * 0.75;
        let mut rect = Rect::from_center_size(first.pos, (pad * 2.0, pad * 2.0));
        for pt in self.points.iter().skip(1) {
            rect = rect.union(Rect::from_center_size(pt.pos, (pad * 2.0, pad * 2.0)));
        }
        self.bounds = rect;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_bounds_contain_all_points() {
        let mut stroke = Stroke::new(vec![], Color::BLACK, 4.0, BrushPreset::FountainPen);
        stroke.push_point(StrokePoint::new(10.0, 20.0, 0.5, 0.0));
        stroke.push_point(StrokePoint::new(-5.0, 42.0, 0.8, 0.01));

        let b = stroke.bounds();
        for pt in &stroke.points {
            assert!(b.contains(pt.pos), "bounds {b:?} must contain {pt:?}");
        }
    }

    #[test]
    fn pressure_is_clamped() {
        let p_low = StrokePoint::new(0.0, 0.0, -0.5, 0.0);
        let p_high = StrokePoint::new(0.0, 0.0, 2.5, 0.0);
        assert_eq!(p_low.pressure, 0.0);
        assert_eq!(p_high.pressure, 1.0);
    }

    #[test]
    fn translate_shifts_points_and_bounds() {
        let mut stroke = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.5, 0.0),
                StrokePoint::new(10.0, 20.0, 0.5, 0.1),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::Fineliner,
        );
        let orig_bounds = stroke.bounds();
        stroke.translate(15.0, -5.0);
        assert_eq!(stroke.points[0].pos, Point::new(15.0, -5.0));
        assert_eq!(stroke.points[1].pos, Point::new(25.0, 15.0));
        assert_eq!(stroke.bounds(), orig_bounds + kurbo::Vec2::new(15.0, -5.0));
    }
}
