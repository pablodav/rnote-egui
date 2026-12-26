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
}

/// Caches world-space tessellated meshes per [`StrokeKey`] so pan/zoom avoids `lyon` rebuilds.
#[derive(Debug, Default)]
pub struct StrokeMeshCache {
    entries: HashMap<StrokeKey, CachedWorldMesh>,
}

impl StrokeMeshCache {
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
            let world_mesh = tessellate_stroke_world(stroke);
            self.entries.insert(
                key,
                CachedWorldMesh {
                    point_count: stroke.points.len(),
                    color: stroke.color,
                    fill_color: stroke.fill_color,
                    preset: stroke.preset,
                    base_width: stroke.base_width,
                    bounds: stroke.bounds(),
                    world_mesh,
                },
            );
        }

        let Some(cached) = self.entries.get(&key) else {
            return egui::Mesh::default();
        };
        transform_world_mesh_to_screen(&cached.world_mesh, transform)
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

/// Transforms a cached world-space mesh into screen-space coordinates.
#[must_use]
pub fn transform_world_mesh_to_screen(
    world_mesh: &egui::Mesh,
    transform: &CanvasTransform,
) -> egui::Mesh {
    let mut out = world_mesh.clone();
    for v in &mut out.vertices {
        v.pos = egui::pos2(
            v.pos.x * transform.zoom + transform.offset.x,
            v.pos.y * transform.zoom + transform.offset.y,
        );
    }
    out
}

/// Tessellates a [`Stroke`] directly into screen coordinates (used for live active strokes).
#[must_use]
pub fn tessellate_stroke(stroke: &Stroke, transform: &CanvasTransform) -> egui::Mesh {
    let world_mesh = tessellate_stroke_world(stroke);
    transform_world_mesh_to_screen(&world_mesh, transform)
}

/// Tessellates a [`Stroke`] in world coordinates.
#[must_use]
pub fn tessellate_stroke_world(stroke: &Stroke) -> egui::Mesh {
    if stroke.text.is_some() {
        return egui::Mesh::default();
    }
    let color = to_egui_color(stroke.color);

    if let Some(shape) = &stroke.shape {
        let fill = stroke.fill_color.map(to_egui_color);
        return tessellate_shape_world(*shape, stroke.base_width, color, fill);
    }

    if stroke.points.is_empty() {
        return egui::Mesh::default();
    }

    let pts = stroke.smoothed_points();
    if pts.len() == 1 {
        let p = pts[0].pos;
        let r = (stroke.base_width * 0.5).max(0.5);
        return fill_circle_world(p, r, color);
    }

    if stroke.preset == BrushPreset::FountainPen {
        return tessellate_variable_width_fountain(&pts, stroke.base_width, color, false);
    }
    if stroke.preset == BrushPreset::Textured {
        return tessellate_variable_width_fountain(&pts, stroke.base_width, color, true);
    }

    let mut builder = Path::builder();
    builder.begin(point(pts[0].pos.x as f32, pts[0].pos.y as f32));
    for pt in pts.iter().skip(1) {
        builder.line_to(point(pt.pos.x as f32, pt.pos.y as f32));
    }
    builder.end(false);
    let path = builder.build();

    stroke_lyon_path(&path, stroke.base_width.max(0.5), color)
}

fn tessellate_shape_world(
    shape: ShapeKind,
    width: f32,
    color: egui::Color32,
    fill_color: Option<egui::Color32>,
) -> egui::Mesh {
    let pts = shape.to_sample_points();
    if pts.len() < 2 {
        return egui::Mesh::default();
    }

    let mut combined = egui::Mesh::default();
    if let Some(fill) = fill_color
        && matches!(
            shape,
            ShapeKind::Rectangle { .. } | ShapeKind::Ellipse { .. }
        )
        && pts.len() >= 3
    {
        let mut fill_builder = Path::builder();
        fill_builder.begin(point(pts[0].x as f32, pts[0].y as f32));
        for pt in pts.iter().skip(1) {
            fill_builder.line_to(point(pt.x as f32, pt.y as f32));
        }
        fill_builder.close();
        combined.append(fill_lyon_path(&fill_builder.build(), fill));
    }

    let mut builder = Path::builder();
    builder.begin(point(pts[0].x as f32, pts[0].y as f32));
    for pt in pts.iter().skip(1) {
        builder.line_to(point(pt.x as f32, pt.y as f32));
    }
    builder.end(false);
    combined.append(stroke_lyon_path(&builder.build(), width.max(0.5), color));
    combined
}

fn tessellate_variable_width_fountain(
    pts: &[StrokePoint],
    base_width: f32,
    color: egui::Color32,
    textured: bool,
) -> egui::Mesh {
    let mut left_side: Vec<Point> = Vec::with_capacity(pts.len());
    let mut right_side: Vec<Point> = Vec::with_capacity(pts.len());

    for (idx, pt) in pts.iter().enumerate() {
        let dir = if idx == 0 {
            pts[1].pos - pt.pos
        } else if idx + 1 == pts.len() {
            pt.pos - pts[idx - 1].pos
        } else {
            pts[idx + 1].pos - pts[idx - 1].pos
        };
        let len = dir.hypot();
        let tangent = if len > 1e-6 {
            dir / len
        } else {
            Vec2::new(1.0, 0.0)
        };
        let normal = Vec2::new(-tangent.y, tangent.x);
        let mut half_w = f64::from(base_width) * (0.28 + 0.92 * f64::from(pt.pressure)) * 0.5;
        if textured {
            let grain = 0.72 + 0.36 * (idx as f64 * 1.9).sin().abs();
            half_w *= grain;
        }
        left_side.push(pt.pos + normal * half_w);
        right_side.push(pt.pos - normal * half_w);
    }

    let mut builder = Path::builder();
    builder.begin(point(left_side[0].x as f32, left_side[0].y as f32));
    for p in left_side.iter().skip(1) {
        builder.line_to(point(p.x as f32, p.y as f32));
    }
    for p in right_side.iter().rev() {
        builder.line_to(point(p.x as f32, p.y as f32));
    }
    builder.close();

    let mut mesh = fill_lyon_path(&builder.build(), color);
    if mesh.is_empty() {
        // Fallback for degenerate self-intersecting loops.
        let mut fallback = Path::builder();
        fallback.begin(point(pts[0].pos.x as f32, pts[0].pos.y as f32));
        for pt in pts.iter().skip(1) {
            fallback.line_to(point(pt.pos.x as f32, pt.pos.y as f32));
        }
        fallback.end(false);
        mesh = stroke_lyon_path(&fallback.build(), base_width.max(0.5), color);
    }
    mesh
}

fn fill_circle_world(center: Point, radius: f32, color: egui::Color32) -> egui::Mesh {
    let mut builder = Path::builder();
    builder.add_circle(
        point(center.x as f32, center.y as f32),
        radius,
        lyon::path::Winding::Positive,
    );
    fill_lyon_path(&builder.build(), color)
}

fn fill_lyon_path(path: &Path, color: egui::Color32) -> egui::Mesh {
    let mut buffers: VertexBuffers<egui::epaint::Vertex, u32> = VertexBuffers::new();
    let mut tessellator = FillTessellator::new();
    let _ = tessellator.tessellate_path(
        path,
        &FillOptions::default(),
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
    let options = StrokeOptions::default()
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
}
