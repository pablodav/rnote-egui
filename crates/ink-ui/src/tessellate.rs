//! Converts `ink_core::Stroke` paths and shapes into GPU-ready `egui::Mesh` triangles via `lyon`.

use crate::canvas::CanvasTransform;
use crate::theme::to_egui_color;
use eframe::egui;
use ink_core::{BrushPreset, Color, ShapeKind, Stroke, StrokeKey, StrokePoint};
use kurbo::{Point, Vec2};
use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct CachedWorldMesh {
    point_count: usize,
    color: Color,
    fill_color: Option<Color>,
    preset: BrushPreset,
    base_width: f32,
    bounds: kurbo::Rect,
    world_mesh: egui::Mesh,
    aa_offsets: Vec<egui::Vec2>,
}

#[derive(Default)]
struct WorldAaMesh {
    mesh: egui::Mesh,
    aa_offsets: Vec<egui::Vec2>,
}

impl WorldAaMesh {
    fn append(&mut self, other: Self) {
        self.mesh.append(other.mesh);
        self.aa_offsets.extend(other.aa_offsets);
    }
}

/// Caches world-space tessellated meshes per [`StrokeKey`] so pan/zoom avoids `lyon` rebuilds.
#[derive(Debug, Default)]
pub struct StrokeMeshCache {
    entries: HashMap<StrokeKey, CachedWorldMesh>,
}

impl StrokeMeshCache {
    /// Invalidates cached tessellations for `keys` after non-translation geometry mutations.
    pub fn invalidate_keys(&mut self, keys: &[StrokeKey]) {
        for key in keys {
            self.entries.remove(key);
        }
    }

    /// Returns a screen-space [`egui::Mesh`] for `stroke`, reusing its cached world mesh when unchanged.
    pub fn get_or_build(
        &mut self,
        key: StrokeKey,
        stroke: &Stroke,
        transform: &CanvasTransform,
    ) -> egui::Mesh {
        let needs_rebuild = match self.entries.get(&key) {
            Some(c) => {
                c.point_count != stroke.points.len()
                    || c.color != stroke.color
                    || c.fill_color != stroke.fill_color
                    || c.preset != stroke.preset
                    || (c.base_width - stroke.base_width).abs() > f32::EPSILON
                    || c.bounds != stroke.bounds()
            }
            None => true,
        };

        if needs_rebuild {
            let built = tessellate_stroke_world_with_aa(stroke);
            self.entries.insert(
                key,
                CachedWorldMesh {
                    point_count: stroke.points.len(),
                    color: stroke.color,
                    fill_color: stroke.fill_color,
                    preset: stroke.preset,
                    base_width: stroke.base_width,
                    bounds: stroke.bounds(),
                    world_mesh: built.mesh,
                    aa_offsets: built.aa_offsets,
                },
            );
        }

        let Some(cached) = self.entries.get(&key) else {
            return egui::Mesh::default();
        };
        transform_world_aa_mesh_to_screen(&cached.world_mesh, &cached.aa_offsets, transform)
    }

    /// Removes stale entries not present in active keys (keeps memory bounded).
    pub fn retain_keys(&mut self, mut is_alive: impl FnMut(&StrokeKey) -> bool) {
        self.entries.retain(|k, _| is_alive(k));
    }

    /// Number of cached stroke meshes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the cache is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn transform_world_aa_mesh_to_screen(
    world_mesh: &egui::Mesh,
    aa_offsets: &[egui::Vec2],
    transform: &CanvasTransform,
) -> egui::Mesh {
    let mut out = world_mesh.clone();
    for (idx, v) in out.vertices.iter_mut().enumerate() {
        let aa = aa_offsets.get(idx).copied().unwrap_or(egui::Vec2::ZERO);
        v.pos = egui::pos2(
            v.pos.x * transform.zoom + transform.offset.x + aa.x,
            v.pos.y * transform.zoom + transform.offset.y + aa.y,
        );
    }
    out
}

/// Transforms a cached world-space mesh into screen-space coordinates.
#[must_use]
pub fn transform_world_mesh_to_screen(
    world_mesh: &egui::Mesh,
    transform: &CanvasTransform,
) -> egui::Mesh {
    transform_world_aa_mesh_to_screen(world_mesh, &[], transform)
}

/// Tessellates a [`Stroke`] directly into screen coordinates (used for live active strokes).
#[must_use]
pub fn tessellate_stroke(stroke: &Stroke, transform: &CanvasTransform) -> egui::Mesh {
    let built = tessellate_stroke_world_with_aa(stroke);
    transform_world_aa_mesh_to_screen(&built.mesh, &built.aa_offsets, transform)
}

/// Tessellates a [`Stroke`] in world coordinates.
#[must_use]
pub fn tessellate_stroke_world(stroke: &Stroke) -> egui::Mesh {
    tessellate_stroke_world_with_aa(stroke).mesh
}

fn tessellate_stroke_world_with_aa(stroke: &Stroke) -> WorldAaMesh {
    if stroke.text.is_some() {
        return WorldAaMesh::default();
    }
    let color = to_egui_color(stroke.color);

    if let Some(shape) = &stroke.shape {
        let fill = stroke.fill_color.map(to_egui_color);
        return tessellate_shape_world(*shape, stroke.base_width, color, fill);
    }

    if stroke.points.is_empty() {
        return WorldAaMesh::default();
    }

    let pts = stroke.smoothed_points();
    if pts.len() == 1 {
        let p = pts[0].pos;
        let r = (stroke.base_width * 0.5).max(0.5);
        return fill_circle_world(p, r, color);
    }

    tessellate_ribbon_with_aa(&pts, stroke.base_width, stroke.preset, color)
}

fn tessellate_shape_world(
    shape: ShapeKind,
    width: f32,
    color: egui::Color32,
    fill_color: Option<egui::Color32>,
) -> WorldAaMesh {
    let polylines = shape.to_polylines();
    if polylines.is_empty() {
        return WorldAaMesh::default();
    }

    let mut combined = WorldAaMesh::default();
    if let Some(fill) = fill_color
        && matches!(
            shape,
            ShapeKind::Rectangle { .. } | ShapeKind::Ellipse { .. }
        )
        && let Some(pts) = polylines.first()
        && pts.len() >= 3
    {
        let mut fill_builder = Path::builder();
        fill_builder.begin(point(pts[0].x as f32, pts[0].y as f32));
        for pt in pts.iter().skip(1) {
            fill_builder.line_to(point(pt.x as f32, pt.y as f32));
        }
        fill_builder.close();
        let mut mesh = fill_lyon_path(&fill_builder.build(), fill);
        let mut aa_offsets = vec![egui::Vec2::ZERO; mesh.vertices.len()];
        append_polygon_aa_skirt(pts, fill, 0.75, &mut mesh, &mut aa_offsets);
        combined.append(WorldAaMesh { mesh, aa_offsets });
    }

    let mut builder = Path::builder();
    let mut has_subpath = false;
    for pts in &polylines {
        if pts.len() < 2 {
            continue;
        }
        has_subpath = true;
        builder.begin(point(pts[0].x as f32, pts[0].y as f32));
        for pt in pts.iter().skip(1) {
            builder.line_to(point(pt.x as f32, pt.y as f32));
        }
        builder.end(false);
    }
    if !has_subpath {
        return combined;
    }
    let outline = stroke_lyon_path(&builder.build(), width.max(0.5), color);
    let aa_offsets = vec![egui::Vec2::ZERO; outline.vertices.len()];
    combined.append(WorldAaMesh {
        mesh: outline,
        aa_offsets,
    });
    combined
}

fn ribbon_half_width(preset: BrushPreset, base_width: f32, pressure: f32, idx: usize) -> f64 {
    let w = f64::from(base_width.max(0.5));
    match preset {
        BrushPreset::FountainPen => w * (0.28 + 0.92 * f64::from(pressure)) * 0.5,
        BrushPreset::Textured => {
            let grain = 0.72 + 0.36 * (idx as f64 * 1.9).sin().abs();
            w * (0.28 + 0.92 * f64::from(pressure)) * 0.5 * grain
        }
        BrushPreset::Fineliner | BrushPreset::Highlighter => w * 0.5,
    }
}

fn tessellate_ribbon_with_aa(
    pts: &[StrokePoint],
    base_width: f32,
    preset: BrushPreset,
    color: egui::Color32,
) -> WorldAaMesh {
    let n = pts.len();
    let mut tangents: Vec<Vec2> = Vec::with_capacity(n);
    let mut left_side: Vec<Point> = Vec::with_capacity(n);
    let mut right_side: Vec<Point> = Vec::with_capacity(n);
    let mut half_widths: Vec<f64> = Vec::with_capacity(n);

    for (idx, pt) in pts.iter().enumerate() {
        let dir = if idx == 0 {
            pts[1].pos - pt.pos
        } else if idx + 1 == n {
            pt.pos - pts[idx - 1].pos
        } else {
            pts[idx + 1].pos - pts[idx - 1].pos
        };
        let len = dir.hypot();
        let tangent = if len > 1e-6 {
            dir / len
        } else if let Some(&prev_t) = tangents.last() {
            prev_t
        } else {
            Vec2::new(1.0, 0.0)
        };
        let normal = Vec2::new(-tangent.y, tangent.x);
        let half_w = ribbon_half_width(preset, base_width, pt.pressure, idx);
        tangents.push(tangent);
        half_widths.push(half_w);
        left_side.push(pt.pos + normal * half_w);
        right_side.push(pt.pos - normal * half_w);
    }

    // Build closed contour with rounded semicircular end & start caps.
    const CAP_STEPS: usize = 6;
    let mut contour: Vec<Point> = Vec::with_capacity(n * 2 + CAP_STEPS * 2);
    contour.extend_from_slice(&left_side);

    if let (Some(&end_pt), Some(&end_t), Some(&end_r)) =
        (pts.last(), tangents.last(), half_widths.last())
    {
        let end_n = Vec2::new(-end_t.y, end_t.x);
        for s in 1..CAP_STEPS {
            let theta = (s as f64 / CAP_STEPS as f64) * std::f64::consts::PI;
            let offset = end_n * (theta.cos() * end_r) + end_t * (theta.sin() * end_r);
            contour.push(end_pt.pos + offset);
        }
    }

    contour.extend(right_side.iter().rev().copied());

    let start_t = tangents[0];
    let start_n = Vec2::new(-start_t.y, start_t.x);
    let start_r = half_widths[0];
    for s in 1..CAP_STEPS {
        let theta = (s as f64 / CAP_STEPS as f64) * std::f64::consts::PI;
        let offset = -start_n * (theta.cos() * start_r) - start_t * (theta.sin() * start_r);
        contour.push(pts[0].pos + offset);
    }

    let mut builder = Path::builder();
    builder.begin(point(contour[0].x as f32, contour[0].y as f32));
    for p in contour.iter().skip(1) {
        builder.line_to(point(p.x as f32, p.y as f32));
    }
    builder.close();

    let mut mesh = fill_lyon_path(&builder.build(), color);
    if mesh.is_empty() {
        let mut fallback = Path::builder();
        fallback.begin(point(pts[0].pos.x as f32, pts[0].pos.y as f32));
        for pt in pts.iter().skip(1) {
            fallback.line_to(point(pt.pos.x as f32, pt.pos.y as f32));
        }
        fallback.end(false);
        mesh = stroke_lyon_path(&fallback.build(), base_width.max(0.5), color);
        let aa_offsets = vec![egui::Vec2::ZERO; mesh.vertices.len()];
        return WorldAaMesh { mesh, aa_offsets };
    }

    let mut aa_offsets = vec![egui::Vec2::ZERO; mesh.vertices.len()];
    append_polygon_aa_skirt(&contour, color, 0.75, &mut mesh, &mut aa_offsets);
    WorldAaMesh { mesh, aa_offsets }
}

fn fill_circle_world(center: Point, radius: f32, color: egui::Color32) -> WorldAaMesh {
    const SEGMENTS: usize = 24;
    let r = f64::from(radius.max(0.5));
    let mut ring = Vec::with_capacity(SEGMENTS);
    let mut builder = Path::builder();
    for i in 0..SEGMENTS {
        let theta = (i as f64 / SEGMENTS as f64) * std::f64::consts::TAU;
        let pt = Point::new(center.x + r * theta.cos(), center.y + r * theta.sin());
        ring.push(pt);
        if i == 0 {
            builder.begin(point(pt.x as f32, pt.y as f32));
        } else {
            builder.line_to(point(pt.x as f32, pt.y as f32));
        }
    }
    builder.close();
    let mut mesh = fill_lyon_path(&builder.build(), color);
    let mut aa_offsets = vec![egui::Vec2::ZERO; mesh.vertices.len()];
    append_polygon_aa_skirt(&ring, color, 0.75, &mut mesh, &mut aa_offsets);
    WorldAaMesh { mesh, aa_offsets }
}

/// Appends a zoom-invariant outward translucent anti-aliasing fringe skirt around a closed polygon.
fn append_polygon_aa_skirt(
    contour: &[Point],
    solid_color: egui::Color32,
    feather_px: f32,
    mesh: &mut egui::Mesh,
    aa_offsets: &mut Vec<egui::Vec2>,
) {
    let n = contour.len();
    if n < 3 || feather_px <= 0.0 {
        return;
    }
    let mut signed_area2 = 0.0_f64;
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        signed_area2 += a.x * b.y - b.x * a.y;
    }
    if signed_area2.abs() < 1e-6 {
        return;
    }
    let orient = if signed_area2 > 0.0 { 1.0 } else { -1.0 };

    let base_idx = mesh.vertices.len() as u32;
    let outer_start = base_idx + (n as u32);
    mesh.vertices.reserve(n * 2);
    aa_offsets.reserve(n * 2);
    mesh.indices.reserve(n * 6);

    for p in contour {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(p.x as f32, p.y as f32),
            uv: egui::epaint::WHITE_UV,
            color: solid_color,
        });
        aa_offsets.push(egui::Vec2::ZERO);
    }

    for i in 0..n {
        let prev = contour[(i + n - 1) % n];
        let cur = contour[i];
        let next = contour[(i + 1) % n];

        let e1 = cur - prev;
        let e2 = next - cur;
        let n1 = if e1.hypot2() > 1e-9 {
            Vec2::new(e1.y, -e1.x).normalize() * orient
        } else {
            Vec2::ZERO
        };
        let n2 = if e2.hypot2() > 1e-9 {
            Vec2::new(e2.y, -e2.x).normalize() * orient
        } else {
            Vec2::ZERO
        };
        let sum = n1 + n2;
        let out_dir = if sum.hypot2() > 1e-9 {
            let scale = (1.0 / sum.hypot()).clamp(0.5, 1.5);
            egui::vec2((sum.x * scale) as f32, (sum.y * scale) as f32)
        } else {
            egui::vec2(n1.x as f32, n1.y as f32)
        };

        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(cur.x as f32, cur.y as f32),
            uv: egui::epaint::WHITE_UV,
            color: egui::Color32::TRANSPARENT,
        });
        aa_offsets.push(out_dir * feather_px);
    }

    for i in 0..n {
        let next = (i + 1) % n;
        let i_in = base_idx + (i as u32);
        let n_in = base_idx + (next as u32);
        let i_out = outer_start + (i as u32);
        let n_out = outer_start + (next as u32);
        mesh.indices.extend_from_slice(&[
            i_in, n_in, n_out, //
            i_in, n_out, i_out,
        ]);
    }
}

fn fill_lyon_path(path: &Path, color: egui::Color32) -> egui::Mesh {
    let mut buffers: VertexBuffers<egui::epaint::Vertex, u32> = VertexBuffers::new();
    let mut tessellator = FillTessellator::new();
    let options =
        FillOptions::tolerance(0.05).with_fill_rule(lyon::tessellation::FillRule::NonZero);
    let _ = tessellator.tessellate_path(
        path,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| egui::epaint::Vertex {
            pos: egui::pos2(v.position().x, v.position().y),
            uv: egui::epaint::WHITE_UV,
            color,
        }),
    );
    egui::Mesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
        ..Default::default()
    }
}

fn stroke_lyon_path(path: &Path, width: f32, color: egui::Color32) -> egui::Mesh {
    let options = StrokeOptions::tolerance(0.05)
        .with_line_width(width)
        .with_line_cap(lyon::tessellation::LineCap::Round)
        .with_line_join(lyon::tessellation::LineJoin::Round);

    let mut buffers: VertexBuffers<egui::epaint::Vertex, u32> = VertexBuffers::new();
    let mut tessellator = StrokeTessellator::new();
    let _ = tessellator.tessellate_path(
        path,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| egui::epaint::Vertex {
            pos: egui::pos2(v.position().x, v.position().y),
            uv: egui::epaint::WHITE_UV,
            color,
        }),
    );

    egui::Mesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_core::{Color, Document, StrokePoint};

    fn assert_valid_mesh(mesh: &egui::Mesh) {
        assert!(!mesh.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        for &idx in &mesh.indices {
            assert!((idx as usize) < mesh.vertices.len());
        }
        for v in &mesh.vertices {
            assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
        }
    }

    #[test]
    fn tessellated_mesh_has_valid_indices_and_finite_vertices() {
        let stroke = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.2, 0.0),
                StrokePoint::new(15.0, 25.0, 0.9, 0.01),
                StrokePoint::new(40.0, 10.0, 0.5, 0.02),
            ],
            Color::BLACK,
            5.0,
            BrushPreset::FountainPen,
        );
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
        assert_valid_mesh(&mesh);
    }

    #[test]
    fn tessellated_single_point_dot_has_valid_mesh() {
        let stroke = Stroke::new(
            vec![StrokePoint::new(12.0, -8.0, 0.8, 0.0)],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        );
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
        assert_valid_mesh(&mesh);
    }

    #[test]
    fn tessellated_shapes_produce_valid_meshes() {
        for shape in [
            ShapeKind::Line {
                start: Point::new(0.0, 0.0),
                end: Point::new(40.0, 20.0),
            },
            ShapeKind::Rectangle {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(30.0, 30.0),
            },
            ShapeKind::Ellipse {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(30.0, 20.0),
            },
            ShapeKind::Arrow {
                start: Point::new(0.0, 0.0),
                end: Point::new(50.0, 0.0),
            },
            ShapeKind::CoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(60.0, 60.0),
            },
            ShapeKind::QuadrantCoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(60.0, 60.0),
            },
            ShapeKind::CoordSystem3D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(60.0, 60.0),
            },
            ShapeKind::Grid {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(64.0, 64.0),
            },
        ] {
            let s = Stroke::new_shape(shape, Color::BLUE, 3.0);
            let mesh = tessellate_stroke(&s, &CanvasTransform::default());
            assert_valid_mesh(&mesh);
        }
    }

    #[test]
    fn empty_stroke_tessellates_to_empty_mesh() {
        let stroke = Stroke::new(vec![], Color::BLACK, 4.0, BrushPreset::Fineliner);
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
        assert!(mesh.is_empty());
    }

    #[test]
    fn stroke_mesh_cache_reuses_and_transforms_vertices() {
        let mut doc = Document::new();
        let key = doc.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.5, 0.0),
                StrokePoint::new(20.0, 0.0, 0.8, 0.01),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        ));
        let stroke = doc.get_stroke(key).expect("stroke exists");
        let mut cache = StrokeMeshCache::default();
        let m1 = cache.get_or_build(key, stroke, &CanvasTransform::default());
        assert_eq!(cache.len(), 1);
        let zoomed = CanvasTransform {
            offset: egui::vec2(100.0, 50.0),
            zoom: 2.0,
        };
        let m2 = cache.get_or_build(key, stroke, &zoomed);
        assert_eq!(m1.vertices.len(), m2.vertices.len());
        assert!((m2.vertices[0].pos.x - (m1.vertices[0].pos.x * 2.0 + 100.0)).abs() < 1e-3);
    }

    #[test]
    fn filled_shapes_and_textured_brush_produce_valid_meshes() {
        let filled_rect = Stroke::new_filled_shape(
            ShapeKind::Rectangle {
                p0: Point::new(10.0, 10.0),
                p1: Point::new(90.0, 60.0),
            },
            Color::BLUE,
            Some(Color::HIGHLIGHTER_YELLOW),
            2.5,
        );
        assert_valid_mesh(&tessellate_stroke(
            &filled_rect,
            &CanvasTransform::default(),
        ));

        let filled_ellipse = Stroke::new_filled_shape(
            ShapeKind::Ellipse {
                p0: Point::new(10.0, 10.0),
                p1: Point::new(80.0, 70.0),
            },
            Color::RED,
            Some(Color::new(0.9, 0.2, 0.2, 0.2)),
            2.0,
        );
        assert_valid_mesh(&tessellate_stroke(
            &filled_ellipse,
            &CanvasTransform::default(),
        ));

        let textured = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.3, 0.0),
                StrokePoint::new(15.0, 12.0, 0.7, 0.01),
                StrokePoint::new(35.0, 5.0, 0.6, 0.02),
                StrokePoint::new(60.0, 20.0, 0.8, 0.03),
            ],
            Color::BLACK,
            6.0,
            BrushPreset::Textured,
        );
        assert_valid_mesh(&tessellate_stroke(&textured, &CanvasTransform::default()));
    }

    #[test]
    fn ribbon_aa_skirt_has_transparent_fringe_and_fineliner_smoothing() {
        for preset in [
            BrushPreset::FountainPen,
            BrushPreset::Fineliner,
            BrushPreset::Highlighter,
            BrushPreset::Textured,
        ] {
            let stroke = Stroke::new(
                vec![
                    StrokePoint::new(0.0, 0.0, 0.4, 0.0),
                    StrokePoint::new(25.0, 18.0, 0.8, 0.01),
                    StrokePoint::new(60.0, 8.0, 0.5, 0.02),
                ],
                Color::BLUE,
                5.0,
                preset,
            );
            let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
            assert_valid_mesh(&mesh);
            assert!(
                mesh.vertices
                    .iter()
                    .any(|v| v.color == egui::Color32::TRANSPARENT),
                "preset {preset:?} should emit transparent AA fringe vertices"
            );
        }
    }
}
