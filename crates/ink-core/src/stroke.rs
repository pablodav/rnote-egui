//! Stroke primitives, geometric shapes, pressure smoothing, hit-testing, and bounds.

use base64::Engine as _;
use kurbo::{Point, Rect, Vec2};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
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
    /// Solid ink black.
    pub const BLACK: Self = Self::new(0.08, 0.08, 0.10, 1.0);
    /// Ink blue.
    pub const BLUE: Self = Self::new(0.12, 0.35, 0.78, 1.0);
    /// Ink crimson red.
    pub const RED: Self = Self::new(0.78, 0.16, 0.18, 1.0);
    /// Ink forest green.
    pub const GREEN: Self = Self::new(0.10, 0.50, 0.32, 1.0);
    /// Crisp off-white paper background.
    pub const PAPER_LIGHT: Self = Self::new(0.985, 0.982, 0.968, 1.0);
    /// Deep slate dark-mode paper background.
    pub const PAPER_DARK: Self = Self::new(0.11, 0.12, 0.14, 1.0);
    /// Default light-paper grid line/dot color (`RGBA 149, 149, 149, 140`).
    pub const DEFAULT_GRID_LIGHT: Self =
        Self::new(149.0 / 255.0, 149.0 / 255.0, 149.0 / 255.0, 140.0 / 255.0);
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
    /// Highlighter preset (translucent stroke below standard ink).
    Highlighter,
    /// Textured bristle brush with organic edge modulation.
    Textured,
}

/// Logical Z-ordering layer for a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum StrokeLayer {
    /// Embedded bitmap or vector image layer rendered below user ink.
    Image,
    /// Highlighter ink drawn below standard user ink.
    Highlighter,
    /// Standard user handwriting/drawing layer.
    #[default]
    UserInk,
}

mod serde_bytes_base64 {
    use super::*;

    pub fn serialize<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        base64::engine::general_purpose::STANDARD
            .decode(encoded.as_bytes())
            .map_err(serde::de::Error::custom)
    }
}

/// Embedded raster image payload stored in world coordinates (premultiplied RGBA8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BitmapImageData {
    /// Width of the decoded bitmap in pixels.
    pub pixel_width: u32,
    /// Height of the decoded bitmap in pixels.
    pub pixel_height: u32,
    /// Premultiplied RGBA8 pixel buffer (`pixel_width * pixel_height * 4` bytes).
    #[serde(with = "serde_bytes_base64")]
    pub rgba_premul: Vec<u8>,
    /// Target world-space bounding rectangle.
    pub rect: Rect,
}

/// Embedded vector SVG image payload stored in world coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VectorImageData {
    /// Raw UTF-8 SVG document bytes/markup.
    pub svg_data: String,
    /// Intrinsic SVG canvas size `(width, height)`.
    pub intrinsic_size: (f64, f64),
    /// Target world-space bounding rectangle.
    pub rect: Rect,
}

/// Parametric geometric shape primitive (Rnote Shaper tool).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ShapeKind {
    /// Straight line segment from `start` to `end`.
    Line {
        /// Start point.
        start: Point,
        /// End point.
        end: Point,
    },
    /// Axis-aligned rectangle defined by two opposite corners.
    Rectangle {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
    /// Axis-aligned ellipse inscribed in the bounding box of `p0` and `p1`.
    Ellipse {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
    /// Directed arrow from `start` to `end`.
    Arrow {
        /// Tail point.
        start: Point,
        /// Tip point.
        end: Point,
    },
    /// 2D four-quadrant X-Y coordinate cross inscribed in the bounding box of `p0` and `p1`.
    CoordSystem2D {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
    /// 1st-quadrant 2D L-shaped X-Y axes inscribed in the bounding box of `p0` and `p1`.
    QuadrantCoordSystem2D {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
    /// 3D X-Y-Z coordinate axes inscribed in the bounding box of `p0` and `p1`.
    CoordSystem3D {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
    /// Uniform rectangular table/grid inscribed in the bounding box of `p0` and `p1`.
    Grid {
        /// First corner.
        p0: Point,
        /// Opposite corner.
        p1: Point,
    },
}

impl ShapeKind {
    /// Translates the shape by `(dx, dy)`.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        let delta = Vec2::new(dx, dy);
        match self {
            Self::Line { start, end } | Self::Arrow { start, end } => {
                *start += delta;
                *end += delta;
            }
            Self::Rectangle { p0, p1 }
            | Self::Ellipse { p0, p1 }
            | Self::CoordSystem2D { p0, p1 }
            | Self::QuadrantCoordSystem2D { p0, p1 }
            | Self::CoordSystem3D { p0, p1 }
            | Self::Grid { p0, p1 } => {
                *p0 += delta;
                *p1 += delta;
            }
        }
    }

    /// Scales the shape relative to `origin` by `(sx, sy)`.
    pub fn scale_from(&mut self, origin: Point, sx: f64, sy: f64) {
        match self {
            Self::Line { start, end } | Self::Arrow { start, end } => {
                *start = scale_point(*start, origin, sx, sy);
                *end = scale_point(*end, origin, sx, sy);
            }
            Self::Rectangle { p0, p1 }
            | Self::Ellipse { p0, p1 }
            | Self::CoordSystem2D { p0, p1 }
            | Self::QuadrantCoordSystem2D { p0, p1 }
            | Self::CoordSystem3D { p0, p1 }
            | Self::Grid { p0, p1 } => {
                *p0 = scale_point(*p0, origin, sx, sy);
                *p1 = scale_point(*p1, origin, sx, sy);
            }
        }
    }

    /// Rotates the shape by `angle_rad` radians around `center`.
    pub fn rotate_around(&mut self, center: Point, angle_rad: f64) {
        match self {
            Self::Line { start, end } | Self::Arrow { start, end } => {
                *start = rotate_point(*start, center, angle_rad);
                *end = rotate_point(*end, center, angle_rad);
            }
            Self::Rectangle { p0, p1 }
            | Self::Ellipse { p0, p1 }
            | Self::CoordSystem2D { p0, p1 }
            | Self::QuadrantCoordSystem2D { p0, p1 }
            | Self::CoordSystem3D { p0, p1 }
            | Self::Grid { p0, p1 } => {
                let rect = Rect::from_points(*p0, *p1);
                let old_center = rect.center();
                let new_center = rotate_point(old_center, center, angle_rad);
                let delta = new_center - old_center;
                *p0 += delta;
                *p1 += delta;
            }
        }
    }

    /// Samples the shape into disjoint polylines in world coordinates for rendering and hit-testing.
    #[must_use]
    pub fn to_polylines(&self) -> Vec<Vec<Point>> {
        match *self {
            Self::Line { start, end } => vec![vec![start, end]],
            Self::Arrow { start, end } => {
                let delta = end - start;
                if delta.hypot2() <= 1e-9 {
                    return vec![vec![start, end]];
                }
                let dir = delta.normalize();
                let head_len = delta.hypot().clamp(6.0, 18.0);
                let perp = Vec2::new(-dir.y, dir.x);
                let wing1 = end - dir * head_len + perp * (head_len * 0.55);
                let wing2 = end - dir * head_len - perp * (head_len * 0.55);
                vec![vec![start, end], vec![wing1, end, wing2]]
            }
            Self::Rectangle { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                vec![vec![
                    Point::new(rect.x0, rect.y0),
                    Point::new(rect.x1, rect.y0),
                    Point::new(rect.x1, rect.y1),
                    Point::new(rect.x0, rect.y1),
                    Point::new(rect.x0, rect.y0),
                ]]
            }
            Self::Ellipse { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let cx = (rect.x0 + rect.x1) * 0.5;
                let cy = (rect.y0 + rect.y1) * 0.5;
                let rx = rect.width() * 0.5;
                let ry = rect.height() * 0.5;
                vec![
                    (0..=64)
                        .map(|i| {
                            let theta = (f64::from(i) / 64.0) * std::f64::consts::TAU;
                            Point::new(cx + rx * theta.cos(), cy + ry * theta.sin())
                        })
                        .collect(),
                ]
            }
            Self::CoordSystem2D { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let cx = (rect.x0 + rect.x1) * 0.5;
                let cy = (rect.y0 + rect.y1) * 0.5;
                vec![
                    vec![Point::new(rect.x0, cy), Point::new(rect.x1, cy)],
                    vec![Point::new(cx, rect.y0), Point::new(cx, rect.y1)],
                ]
            }
            Self::QuadrantCoordSystem2D { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let origin = Point::new(rect.x0, rect.y1);
                vec![
                    vec![origin, Point::new(rect.x0, rect.y0)],
                    vec![origin, Point::new(rect.x1, rect.y1)],
                ]
            }
            Self::CoordSystem3D { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let cx = (rect.x0 + rect.x1) * 0.5;
                let cy = (rect.y0 + rect.y1) * 0.5;
                let x_off = (rect.width() + rect.height()) * 0.125;
                vec![
                    vec![Point::new(cx, rect.y0), Point::new(cx, rect.y1)],
                    vec![Point::new(rect.x0, cy), Point::new(rect.x1, cy)],
                    vec![
                        Point::new(cx - x_off, cy + x_off),
                        Point::new(cx + x_off, cy - x_off),
                    ],
                ]
            }
            Self::Grid { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let cols = ((rect.width() / 32.0).round() as usize).clamp(2, 12);
                let rows = ((rect.height() / 32.0).round() as usize).clamp(2, 12);
                let mut lines = Vec::with_capacity(cols + rows + 2);
                for c in 0..=cols {
                    let t = c as f64 / cols as f64;
                    let x = rect.x0 + rect.width() * t;
                    lines.push(vec![Point::new(x, rect.y0), Point::new(x, rect.y1)]);
                }
                for r in 0..=rows {
                    let t = r as f64 / rows as f64;
                    let y = rect.y0 + rect.height() * t;
                    lines.push(vec![Point::new(rect.x0, y), Point::new(rect.x1, y)]);
                }
                lines
            }
        }
    }

    /// Samples all shape points into a single flat vector in world coordinates.
    #[must_use]
    pub fn to_sample_points(&self) -> Vec<Point> {
        self.to_polylines().into_iter().flatten().collect()
    }
}

/// A complete vector ink stroke or parametric shape stroke.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// Sampled points in world space (empty if [`Self::shape`] is `Some`).
    pub points: Vec<StrokePoint>,
    /// Optional parametric shape override.
    #[serde(default)]
    pub shape: Option<ShapeKind>,
    /// Optional fill color for closed parametric shapes (Rectangle, Ellipse).
    #[serde(default)]
    pub fill_color: Option<Color>,
    /// Optional typewriter text block (anchor stored in `points[0]`, font size in `base_width`).
    #[serde(default)]
    pub text: Option<String>,
    /// Optional embedded raster bitmap image (rendered on [`StrokeLayer::Image`]).
    #[serde(default)]
    pub bitmap_image: Option<BitmapImageData>,
    /// Optional embedded vector SVG image (rendered on [`StrokeLayer::Image`]).
    #[serde(default)]
    pub vector_image: Option<VectorImageData>,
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
    /// Creates a new freehand stroke and computes its world-space bounding box.
    #[must_use]
    pub fn new(
        points: Vec<StrokePoint>,
        color: Color,
        base_width: f32,
        preset: BrushPreset,
    ) -> Self {
        let layer = match preset {
            BrushPreset::Highlighter => StrokeLayer::Highlighter,
            BrushPreset::FountainPen | BrushPreset::Fineliner | BrushPreset::Textured => {
                StrokeLayer::UserInk
            }
        };
        let mut stroke = Self {
            points,
            shape: None,
            fill_color: None,
            text: None,
            bitmap_image: None,
            vector_image: None,
            color,
            base_width: base_width.max(0.25),
            preset,
            layer,
            bounds: Rect::ZERO,
        };
        stroke.recompute_bounds();
        stroke
    }

    /// Creates a new parametric shape stroke.
    #[must_use]
    pub fn new_shape(shape: ShapeKind, color: Color, base_width: f32) -> Self {
        Self::new_filled_shape(shape, color, None, base_width)
    }

    /// Creates a new parametric shape stroke with an optional interior fill color.
    #[must_use]
    pub fn new_filled_shape(
        shape: ShapeKind,
        color: Color,
        fill_color: Option<Color>,
        base_width: f32,
    ) -> Self {
        let mut stroke = Self {
            points: Vec::new(),
            shape: Some(shape),
            fill_color,
            text: None,
            bitmap_image: None,
            vector_image: None,
            color,
            base_width: base_width.max(0.25),
            preset: BrushPreset::Fineliner,
            layer: StrokeLayer::UserInk,
            bounds: Rect::ZERO,
        };
        stroke.recompute_bounds();
        stroke
    }

    /// Creates a new typewriter text stroke anchored at `pos` with font size `font_size`.
    #[must_use]
    pub fn new_text(pos: Point, text: String, color: Color, font_size: f32) -> Self {
        let mut stroke = Self {
            points: vec![StrokePoint::new(pos.x, pos.y, 1.0, 0.0)],
            shape: None,
            fill_color: None,
            text: Some(text),
            bitmap_image: None,
            vector_image: None,
            color,
            base_width: font_size.clamp(8.0, 144.0),
            preset: BrushPreset::Fineliner,
            layer: StrokeLayer::UserInk,
            bounds: Rect::ZERO,
        };
        stroke.recompute_bounds();
        stroke
    }

    /// Creates a new raster bitmap image item on [`StrokeLayer::Image`].
    #[must_use]
    pub fn new_bitmap_image(image: BitmapImageData) -> Self {
        let bounds = image.rect;
        Self {
            points: Vec::new(),
            shape: None,
            fill_color: None,
            text: None,
            bitmap_image: Some(image),
            vector_image: None,
            color: Color::BLACK,
            base_width: 1.0,
            preset: BrushPreset::Fineliner,
            layer: StrokeLayer::Image,
            bounds,
        }
    }

    /// Creates a new vector SVG image item on [`StrokeLayer::Image`].
    #[must_use]
    pub fn new_vector_image(image: VectorImageData) -> Self {
        let bounds = image.rect;
        Self {
            points: Vec::new(),
            shape: None,
            fill_color: None,
            text: None,
            bitmap_image: None,
            vector_image: Some(image),
            color: Color::BLACK,
            base_width: 1.0,
            preset: BrushPreset::Fineliner,
            layer: StrokeLayer::Image,
            bounds,
        }
    }

    /// Appends a point to the stroke and expands its bounding box incrementally.
    pub fn push_point(&mut self, point: StrokePoint) {
        let pad = f64::from(self.base_width) * 0.75;
        let pt_rect = Rect::from_center_size(point.pos, (pad * 2.0, pad * 2.0));
        if self.points.is_empty() && self.shape.is_none() {
            self.bounds = pt_rect;
        } else {
            self.bounds = self.bounds.union(pt_rect);
        }
        self.points.push(point);
    }

    /// Returns smoothed and Catmull-Rom subdivided points (preserving exact endpoints).
    #[must_use]
    pub fn smoothed_points(&self) -> Vec<StrokePoint> {
        if self.points.len() <= 2 {
            return self.points.clone();
        }
        let mut denoised = self.points.clone();
        for _ in 0..2 {
            let mut next = Vec::with_capacity(denoised.len());
            next.push(denoised[0]);
            for win in denoised.windows(3) {
                let (a, b, c) = (win[0], win[1], win[2]);
                next.push(StrokePoint {
                    pos: Point::new(
                        a.pos.x * 0.2 + b.pos.x * 0.6 + c.pos.x * 0.2,
                        a.pos.y * 0.2 + b.pos.y * 0.6 + c.pos.y * 0.2,
                    ),
                    pressure: a.pressure * 0.2 + b.pressure * 0.6 + c.pressure * 0.2,
                    timestamp_s: b.timestamp_s,
                });
            }
            if let Some(&last) = denoised.last() {
                next.push(last);
            }
            denoised = next;
        }

        let n = denoised.len();
        let mut subdivided = Vec::with_capacity(n * 3);
        subdivided.push(denoised[0]);
        for i in 0..(n - 1) {
            let p0 = denoised[i.saturating_sub(1)].pos;
            let p1 = denoised[i];
            let p2 = denoised[i + 1];
            let p3 = denoised[(i + 2).min(n - 1)].pos;
            let chord = (p2.pos - p1.pos).hypot();
            let steps = ((chord / 2.5).ceil() as usize).clamp(1, 6);
            for step in 1..=steps {
                if i + 1 == n - 1 && step == steps {
                    subdivided.push(p2);
                    continue;
                }
                let t = step as f64 / steps as f64;
                let t2 = t * t;
                let t3 = t2 * t;
                // Uniform Catmull-Rom basis (alpha = 0.5 tension)
                let catmull = |v0: f64, v1: f64, v2: f64, v3: f64| -> f64 {
                    0.5 * ((2.0 * v1)
                        + (-v0 + v2) * t
                        + (2.0 * v0 - 5.0 * v1 + 4.0 * v2 - v3) * t2
                        + (-v0 + 3.0 * v1 - 3.0 * v2 + v3) * t3)
                };
                let x = catmull(p0.x, p1.pos.x, p2.pos.x, p3.x);
                let y = catmull(p0.y, p1.pos.y, p2.pos.y, p3.y);
                let pressure = p1.pressure + (p2.pressure - p1.pressure) * (t as f32);
                let timestamp_s = p1.timestamp_s + (p2.timestamp_s - p1.timestamp_s) * t;
                subdivided.push(StrokePoint::new(x, y, pressure, timestamp_s));
            }
        }
        subdivided
    }

    /// Returns the cached world-space bounding box.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Translates the stroke by `(dx, dy)` and updates bounds.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        for pt in &mut self.points {
            pt.pos.x += dx;
            pt.pos.y += dy;
        }
        if let Some(shape) = &mut self.shape {
            shape.translate(dx, dy);
        }
        if let Some(img) = &mut self.bitmap_image {
            img.rect = img.rect + Vec2::new(dx, dy);
        }
        if let Some(img) = &mut self.vector_image {
            img.rect = img.rect + Vec2::new(dx, dy);
        }
        self.bounds = self.bounds + Vec2::new(dx, dy);
    }

    /// Scales the stroke relative to `origin` by `(sx, sy)`.
    pub fn scale_from(&mut self, origin: Point, sx: f64, sy: f64) {
        let avg_scale = ((sx.abs() + sy.abs()) * 0.5).clamp(0.1, 10.0);
        if self.text.is_some() {
            if let Some(pt) = self.points.first_mut() {
                pt.pos = scale_point(pt.pos, origin, sx, sy);
            }
            self.base_width = (self.base_width * avg_scale as f32).clamp(8.0, 144.0);
            self.recompute_bounds();
            return;
        }
        for pt in &mut self.points {
            pt.pos = scale_point(pt.pos, origin, sx, sy);
        }
        if let Some(shape) = &mut self.shape {
            shape.scale_from(origin, sx, sy);
        }
        if let Some(img) = &mut self.bitmap_image {
            let p0 = scale_point(Point::new(img.rect.x0, img.rect.y0), origin, sx, sy);
            let p1 = scale_point(Point::new(img.rect.x1, img.rect.y1), origin, sx, sy);
            img.rect = Rect::from_points(p0, p1);
        }
        if let Some(img) = &mut self.vector_image {
            let p0 = scale_point(Point::new(img.rect.x0, img.rect.y0), origin, sx, sy);
            let p1 = scale_point(Point::new(img.rect.x1, img.rect.y1), origin, sx, sy);
            img.rect = Rect::from_points(p0, p1);
        }
        self.base_width = (self.base_width * avg_scale as f32).max(0.25);
        self.recompute_bounds();
    }

    /// Rotates the stroke by `angle_rad` radians around `center`.
    pub fn rotate_around(&mut self, center: Point, angle_rad: f64) {
        for pt in &mut self.points {
            pt.pos = rotate_point(pt.pos, center, angle_rad);
        }
        if let Some(shape) = &mut self.shape {
            shape.rotate_around(center, angle_rad);
        }
        if let Some(img) = &mut self.bitmap_image {
            let old_c = img.rect.center();
            let delta = rotate_point(old_c, center, angle_rad) - old_c;
            img.rect = img.rect + delta;
        }
        if let Some(img) = &mut self.vector_image {
            let old_c = img.rect.center();
            let delta = rotate_point(old_c, center, angle_rad) - old_c;
            img.rect = img.rect + delta;
        }
        self.recompute_bounds();
    }

    /// Tests whether a single pointer click/tap at `world` hits this stroke (including text & images).
    #[must_use]
    pub fn hit_test_point(&self, world: Point, tolerance: f64) -> bool {
        if self.bitmap_image.is_some() || self.vector_image.is_some() || self.text.is_some() {
            return self.bounds.inflate(tolerance, tolerance).contains(world);
        }
        self.intersects_circle(world, tolerance)
    }

    /// Tests whether this stroke intersects an arbitrary selection polyline `path`.
    #[must_use]
    pub fn intersects_polyline(&self, path: &[Point], tolerance: f64) -> bool {
        if path.is_empty() {
            return false;
        }
        if path.len() == 1 {
            return self.hit_test_point(path[0], tolerance);
        }
        if self.bitmap_image.is_some() || self.vector_image.is_some() || self.text.is_some() {
            return polyline_intersects_rect(path, self.bounds.inflate(tolerance, tolerance));
        }
        let eff = tolerance + f64::from(self.base_width) * 0.5;
        let r_sq = eff * eff;
        if let Some(shape) = &self.shape {
            return shape
                .to_polylines()
                .iter()
                .any(|poly| polylines_intersect(poly, path, r_sq));
        }
        let pts: Vec<Point> = self.points.iter().map(|p| p.pos).collect();
        polylines_intersect(&pts, path, r_sq)
    }

    /// Recomputes the bounding box from scratch.
    pub fn recompute_bounds(&mut self) {
        if let Some(img) = &self.bitmap_image {
            self.bounds = img.rect;
            return;
        }
        if let Some(img) = &self.vector_image {
            self.bounds = img.rect;
            return;
        }
        if let Some(text) = &self.text {
            let anchor = self.points.first().map_or(Point::ZERO, |p| p.pos);
            let font_sz = f64::from(self.base_width.clamp(8.0, 144.0));
            let line_count = text.lines().count().max(1) as f64;
            let max_chars = text
                .lines()
                .map(|l| l.chars().count())
                .max()
                .unwrap_or(1)
                .max(1) as f64;
            let w = (max_chars * font_sz * 0.60).max(font_sz * 1.5);
            let h = line_count * font_sz * 1.35;
            self.bounds = Rect::new(anchor.x, anchor.y, anchor.x + w, anchor.y + h);
            return;
        }
        let pad = f64::from(self.base_width) * 0.75;
        if let Some(shape) = &self.shape {
            let pts = shape.to_sample_points();
            if let Some(first) = pts.first() {
                let mut rect = Rect::from_center_size(*first, (pad * 2.0, pad * 2.0));
                for p in pts.iter().skip(1) {
                    rect = rect.union(Rect::from_center_size(*p, (pad * 2.0, pad * 2.0)));
                }
                self.bounds = rect;
                return;
            }
        }

        let Some(first) = self.points.first() else {
            self.bounds = Rect::ZERO;
            return;
        };
        let mut rect = Rect::from_center_size(first.pos, (pad * 2.0, pad * 2.0));
        for pt in self.points.iter().skip(1) {
            rect = rect.union(Rect::from_center_size(pt.pos, (pad * 2.0, pad * 2.0)));
        }
        self.bounds = rect;
    }

    /// Checks whether any segment or point of the stroke intersects a circular eraser cursor.
    #[must_use]
    pub fn intersects_circle(&self, center: Point, radius: f64) -> bool {
        if self.bitmap_image.is_some() || self.vector_image.is_some() {
            return false;
        }
        if self.text.is_some() {
            return self.bounds.inflate(radius, radius).contains(center);
        }
        let effective_r = radius + f64::from(self.base_width) * 0.5;
        let r_sq = effective_r * effective_r;

        if let Some(shape) = &self.shape {
            return shape
                .to_polylines()
                .iter()
                .any(|pts| polyline_intersects_circle(pts, center, r_sq));
        }

        if self.points.len() == 1 {
            return (self.points[0].pos - center).hypot2() <= r_sq;
        }
        let pts: Vec<Point> = self.points.iter().map(|p| p.pos).collect();
        polyline_intersects_circle(&pts, center, r_sq)
    }

    /// Splits a freehand stroke at points inside the eraser circle, returning remaining sub-strokes.
    /// Parametric shapes and typewriter text return empty if hit (deleted whole).
    #[must_use]
    pub fn split_by_eraser(&self, center: Point, radius: f64) -> Vec<Self> {
        if self.bitmap_image.is_some() || self.vector_image.is_some() {
            return vec![self.clone()];
        }
        if self.shape.is_some() || self.text.is_some() {
            return if self.intersects_circle(center, radius) {
                Vec::new()
            } else {
                vec![self.clone()]
            };
        }

        let effective_r = radius + f64::from(self.base_width) * 0.35;
        let r_sq = effective_r * effective_r;
        let mut chunks: Vec<Vec<StrokePoint>> = Vec::new();
        let mut current: Vec<StrokePoint> = Vec::new();

        for &pt in &self.points {
            if (pt.pos - center).hypot2() <= r_sq {
                if !current.is_empty() {
                    chunks.push(std::mem::take(&mut current));
                }
            } else {
                current.push(pt);
            }
        }
        if !current.is_empty() {
            chunks.push(current);
        }

        chunks
            .into_iter()
            .filter(|pts| !pts.is_empty())
            .map(|pts| {
                let mut s = Self::new(pts, self.color, self.base_width, self.preset);
                s.layer = self.layer;
                s
            })
            .collect()
    }

    /// Returns `true` if the stroke's representative points are inside `polygon`.
    #[must_use]
    pub fn is_enclosed_by_polygon(&self, polygon: &[Point]) -> bool {
        if polygon.len() < 3 {
            return false;
        }
        if self.text.is_some() || self.bitmap_image.is_some() || self.vector_image.is_some() {
            let corners = [
                Point::new(self.bounds.x0, self.bounds.y0),
                Point::new(self.bounds.x1, self.bounds.y0),
                Point::new(self.bounds.x1, self.bounds.y1),
                Point::new(self.bounds.x0, self.bounds.y1),
            ];
            return corners.iter().all(|&p| point_in_polygon(p, polygon));
        }
        if let Some(shape) = &self.shape {
            let polylines = shape.to_polylines();
            return !polylines.is_empty()
                && polylines.iter().all(|pts| {
                    !pts.is_empty() && pts.iter().all(|&p| point_in_polygon(p, polygon))
                });
        }
        !self.points.is_empty()
            && self
                .points
                .iter()
                .all(|pt| point_in_polygon(pt.pos, polygon))
    }
}

fn polyline_intersects_circle(pts: &[Point], center: Point, r_sq: f64) -> bool {
    if pts.is_empty() {
        return false;
    }
    if pts.len() == 1 {
        return (pts[0] - center).hypot2() <= r_sq;
    }
    for win in pts.windows(2) {
        if dist_sq_point_to_segment(center, win[0], win[1]) <= r_sq {
            return true;
        }
    }
    false
}

fn dist_sq_point_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = b - a;
    let len_sq = ab.hypot2();
    if len_sq <= f64::EPSILON {
        return (p - a).hypot2();
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p - proj).hypot2()
}

/// Ray-casting point-in-polygon test.
#[must_use]
pub fn point_in_polygon(pt: Point, polygon: &[Point]) -> bool {
    let mut inside = false;
    let n = polygon.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let pi = polygon[i];
        let pj = polygon[j];
        let intersects = ((pi.y > pt.y) != (pj.y > pt.y))
            && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / (pj.y - pi.y + 1e-12) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn scale_point(pt: Point, origin: Point, sx: f64, sy: f64) -> Point {
    Point::new(
        origin.x + (pt.x - origin.x) * sx,
        origin.y + (pt.y - origin.y) * sy,
    )
}

fn rotate_point(pt: Point, center: Point, angle_rad: f64) -> Point {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let dx = pt.x - center.x;
    let dy = pt.y - center.y;
    Point::new(
        center.x + dx * cos_a - dy * sin_a,
        center.y + dx * sin_a + dy * cos_a,
    )
}

fn polylines_intersect(a: &[Point], b: &[Point], r_sq: f64) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.len() == 1 {
        return polyline_intersects_circle(b, a[0], r_sq);
    }
    if b.len() == 1 {
        return polyline_intersects_circle(a, b[0], r_sq);
    }
    for wa in a.windows(2) {
        for wb in b.windows(2) {
            if segments_intersect(wa[0], wa[1], wb[0], wb[1])
                || dist_sq_point_to_segment(wa[0], wb[0], wb[1]) <= r_sq
                || dist_sq_point_to_segment(wa[1], wb[0], wb[1]) <= r_sq
                || dist_sq_point_to_segment(wb[0], wa[0], wa[1]) <= r_sq
                || dist_sq_point_to_segment(wb[1], wa[0], wa[1]) <= r_sq
            {
                return true;
            }
        }
    }
    false
}

fn polyline_intersects_rect(path: &[Point], rect: Rect) -> bool {
    if path.iter().any(|&p| rect.contains(p)) {
        return true;
    }
    let edges = [
        (Point::new(rect.x0, rect.y0), Point::new(rect.x1, rect.y0)),
        (Point::new(rect.x1, rect.y0), Point::new(rect.x1, rect.y1)),
        (Point::new(rect.x1, rect.y1), Point::new(rect.x0, rect.y1)),
        (Point::new(rect.x0, rect.y1), Point::new(rect.x0, rect.y0)),
    ];
    for w in path.windows(2) {
        for &(e0, e1) in &edges {
            if segments_intersect(w[0], w[1], e0, e1) {
                return true;
            }
        }
    }
    false
}

fn segments_intersect(p1: Point, p2: Point, q1: Point, q2: Point) -> bool {
    let cross = |a: Point, b: Point, c: Point| -> f64 {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let on_seg = |a: Point, b: Point, c: Point| -> bool {
        b.x >= a.x.min(c.x) - 1e-9
            && b.x <= a.x.max(c.x) + 1e-9
            && b.y >= a.y.min(c.y) - 1e-9
            && b.y <= a.y.max(c.y) + 1e-9
    };
    let d1 = cross(q1, q2, p1);
    let d2 = cross(q1, q2, p2);
    let d3 = cross(p1, p2, q1);
    let d4 = cross(p1, p2, q2);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1.abs() <= 1e-9 && on_seg(q1, p1, q2))
        || (d2.abs() <= 1e-9 && on_seg(q1, p2, q2))
        || (d3.abs() <= 1e-9 && on_seg(p1, q1, p2))
        || (d4.abs() <= 1e-9 && on_seg(p1, q2, p2))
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
                StrokePoint::new(10.0, 20.0, 0.7, 0.01),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        );
        let orig_bounds = stroke.bounds();
        stroke.translate(15.0, -5.0);

        assert_eq!(stroke.points[0].pos, Point::new(15.0, -5.0));
        assert_eq!(stroke.points[1].pos, Point::new(25.0, 15.0));
        assert_eq!(stroke.bounds(), orig_bounds + Vec2::new(15.0, -5.0));
    }

    #[test]
    fn split_by_eraser_divides_stroke_into_two_halves() {
        let pts = (0..=10)
            .map(|i| StrokePoint::new(f64::from(i) * 10.0, 0.0, 0.6, f64::from(i) * 0.01))
            .collect();
        let stroke = Stroke::new(pts, Color::BLACK, 2.0, BrushPreset::Fineliner);
        let split = stroke.split_by_eraser(Point::new(50.0, 0.0), 12.0);
        assert_eq!(split.len(), 2);
        assert!(split[0].points.last().is_some_and(|p| p.pos.x < 40.0));
        assert!(split[1].points.first().is_some_and(|p| p.pos.x > 60.0));
    }

    #[test]
    fn lasso_polygon_enclosure_and_shape_bounds_work() {
        let lasso = vec![
            Point::new(-10.0, -10.0),
            Point::new(50.0, -10.0),
            Point::new(50.0, 50.0),
            Point::new(-10.0, 50.0),
        ];
        let inside = Stroke::new_shape(
            ShapeKind::Rectangle {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(20.0, 20.0),
            },
            Color::BLUE,
            2.0,
        );
        let outside = Stroke::new_shape(
            ShapeKind::Line {
                start: Point::new(0.0, 0.0),
                end: Point::new(90.0, 90.0),
            },
            Color::RED,
            2.0,
        );
        assert!(inside.is_enclosed_by_polygon(&lasso));
        assert!(!outside.is_enclosed_by_polygon(&lasso));
    }

    #[test]
    fn zero_length_arrow_has_finite_bounds_and_sample_points() {
        let arrow = Stroke::new_shape(
            ShapeKind::Arrow {
                start: Point::new(42.0, -17.0),
                end: Point::new(42.0, -17.0),
            },
            Color::RED,
            3.0,
        );
        let bounds = arrow.bounds();
        assert!(bounds.x0.is_finite() && bounds.y0.is_finite());
        assert!(bounds.x1.is_finite() && bounds.y1.is_finite());
        let pts = arrow
            .shape
            .as_ref()
            .map(ShapeKind::to_sample_points)
            .unwrap_or_default();
        assert!(!pts.is_empty());
        assert!(pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }

    #[test]
    fn smoothed_points_subdivides_curves_and_preserves_endpoints() {
        let stroke = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.3, 0.0),
                StrokePoint::new(30.0, 20.0, 0.6, 0.01),
                StrokePoint::new(60.0, -10.0, 0.9, 0.02),
                StrokePoint::new(90.0, 15.0, 0.4, 0.03),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        );
        let smooth = stroke.smoothed_points();
        assert!(smooth.len() > stroke.points.len());
        assert_eq!(smooth.first().map(|p| p.pos), Some(Point::new(0.0, 0.0)));
        assert_eq!(smooth.last().map(|p| p.pos), Some(Point::new(90.0, 15.0)));
        assert!(
            smooth
                .iter()
                .all(|p| p.pos.x.is_finite() && p.pos.y.is_finite())
        );
    }

    #[test]
    fn default_light_grid_color_is_rgba_149_149_149_140() {
        let c = Color::DEFAULT_GRID_LIGHT;
        assert_eq!((c.r * 255.0).round() as u8, 149);
        assert_eq!((c.g * 255.0).round() as u8, 149);
        assert_eq!((c.b * 255.0).round() as u8, 149);
        assert_eq!((c.a * 255.0).round() as u8, 140);
    }

    #[test]
    fn disjoint_coordinate_shapes_avoid_phantom_diagonals_and_translate() {
        let cross = Stroke::new_shape(
            ShapeKind::CoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(100.0, 100.0),
            },
            Color::BLACK,
            2.0,
        );
        // Center intersection and both axes hit.
        assert!(cross.intersects_circle(Point::new(50.0, 50.0), 4.0));
        assert!(cross.intersects_circle(Point::new(10.0, 50.0), 4.0));
        assert!(cross.intersects_circle(Point::new(50.0, 90.0), 4.0));
        // Quadrant interior far from both axes must NOT hit.
        assert!(!cross.intersects_circle(Point::new(20.0, 20.0), 4.0));
        assert!(!cross.intersects_circle(Point::new(80.0, 20.0), 4.0));

        let mut quad = Stroke::new_shape(
            ShapeKind::QuadrantCoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(100.0, 100.0),
            },
            Color::BLUE,
            2.0,
        );
        assert!(quad.intersects_circle(Point::new(0.0, 100.0), 4.0));
        // Diagonal (0,0)-(100,100) has no stroke segment on QuadrantCoordSystem2D.
        assert!(!quad.intersects_circle(Point::new(50.0, 50.0), 4.0));
        quad.translate(25.0, -10.0);
        assert!(quad.intersects_circle(Point::new(25.0, 90.0), 4.0));

        let axes_3d = Stroke::new_shape(
            ShapeKind::CoordSystem3D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(80.0, 80.0),
            },
            Color::RED,
            2.0,
        );
        assert_eq!(
            axes_3d.shape.as_ref().map(|s| s.to_polylines().len()),
            Some(3)
        );
        assert!(axes_3d.intersects_circle(Point::new(40.0, 40.0), 3.0));

        let grid = Stroke::new_shape(
            ShapeKind::Grid {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(96.0, 64.0),
            },
            Color::GREEN,
            2.0,
        );
        // 96/32=3 cols -> 4 vertical lines, 64/32=2 rows -> 3 horizontal lines => 7 polylines.
        assert_eq!(grid.shape.as_ref().map(|s| s.to_polylines().len()), Some(7));
        let lasso = vec![
            Point::new(-10.0, -10.0),
            Point::new(110.0, -10.0),
            Point::new(110.0, 80.0),
            Point::new(-10.0, 80.0),
        ];
        assert!(grid.is_enclosed_by_polygon(&lasso));
    }

    #[test]
    fn scale_rotate_hit_test_and_intersecting_path_work() {
        let mut s = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.5, 0.0),
                StrokePoint::new(100.0, 0.0, 0.5, 0.02),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::Fineliner,
        );
        assert!(s.hit_test_point(Point::new(50.0, 1.0), 4.0));
        assert!(!s.hit_test_point(Point::new(50.0, 20.0), 4.0));
        assert!(s.intersects_polyline(&[Point::new(50.0, -20.0), Point::new(50.0, 20.0)], 2.0));
        assert!(!s.intersects_polyline(&[Point::new(50.0, 10.0), Point::new(80.0, 30.0)], 2.0));

        s.scale_from(Point::ZERO, 2.0, 1.5);
        assert!((s.points[1].pos.x - 200.0).abs() < 1e-6);

        s.rotate_around(Point::ZERO, std::f64::consts::FRAC_PI_2);
        assert!(s.points[1].pos.x.abs() < 1e-6);
        assert!((s.points[1].pos.y - 200.0).abs() < 1e-6);
    }
}
