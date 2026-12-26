//! Converts `ink_core::Stroke` paths into GPU-ready `egui::Mesh` triangles via `lyon`.

use crate::canvas::CanvasTransform;
use crate::theme::to_egui_color;
use eframe::egui;
use ink_core::{BrushPreset, Stroke};
use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers,
};

/// Tessellates a [`Stroke`] into an [`egui::Mesh`] in screen coordinates.
#[must_use]
pub fn tessellate_stroke(stroke: &Stroke, transform: &CanvasTransform) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    if stroke.points.is_empty() {
        return mesh;
    }

    let color = to_egui_color(stroke.color);
    if stroke.points.len() == 1 {
        let p = transform.world_to_screen(stroke.points[0].pos);
        let r = (stroke.base_width * transform.zoom * 0.5).max(0.5);
        let mut builder = Path::builder();
        builder.add_circle(point(p.x, p.y), r, lyon::path::Winding::Positive);
        let path = builder.build();
        let mut buffers: VertexBuffers<egui::epaint::Vertex, u32> = VertexBuffers::new();
        let mut tessellator = lyon::tessellation::FillTessellator::new();
        let _ = tessellator.tessellate_path(
            &path,
            &lyon::tessellation::FillOptions::default(),
            &mut BuffersBuilder::new(&mut buffers, |v: lyon::tessellation::FillVertex| {
                egui::epaint::Vertex {
                    pos: egui::pos2(v.position().x, v.position().y),
                    uv: egui::epaint::WHITE_UV,
                    color,
                }
            }),
        );
        mesh.vertices = buffers.vertices;
        mesh.indices = buffers.indices;
        return mesh;
    }

    let mut builder = Path::builder();
    let first = transform.world_to_screen(stroke.points[0].pos);
    builder.begin(point(first.x, first.y));
    for pt in stroke.points.iter().skip(1) {
        let p = transform.world_to_screen(pt.pos);
        builder.line_to(point(p.x, p.y));
    }
    builder.end(false);
    let path = builder.build();

    let avg_pressure =
        stroke.points.iter().map(|p| p.pressure).sum::<f32>() / stroke.points.len() as f32;
    let width_scale = match stroke.preset {
        BrushPreset::FountainPen => 0.4 + avg_pressure * 0.9,
        BrushPreset::Fineliner | BrushPreset::Highlighter => 1.0,
    };

    let options = StrokeOptions::default()
        .with_line_width((stroke.base_width * transform.zoom * width_scale).max(0.75))
        .with_line_cap(lyon::tessellation::LineCap::Round)
        .with_line_join(lyon::tessellation::LineJoin::Round);

    let mut buffers: VertexBuffers<egui::epaint::Vertex, u32> = VertexBuffers::new();
    let mut tessellator = StrokeTessellator::new();
    let _ = tessellator.tessellate_path(
        &path,
        &options,
        &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| egui::epaint::Vertex {
            pos: egui::pos2(v.position().x, v.position().y),
            uv: egui::epaint::WHITE_UV,
            color,
        }),
    );

    mesh.vertices = buffers.vertices;
    mesh.indices = buffers.indices;
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_core::{Color, StrokePoint};

    #[test]
    fn tessellated_mesh_has_valid_indices_and_finite_vertices() {
        let stroke = Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.4, 0.0),
                StrokePoint::new(15.0, 25.0, 0.8, 0.01),
                StrokePoint::new(40.0, 10.0, 0.6, 0.02),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        );
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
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
    fn tessellated_single_point_dot_has_valid_mesh() {
        let stroke = Stroke::new(
            vec![StrokePoint::new(12.0, 24.0, 0.6, 0.0)],
            Color::BLACK,
            6.0,
            BrushPreset::Fineliner,
        );
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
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
    fn empty_stroke_tessellates_to_empty_mesh() {
        let stroke = Stroke::new(vec![], Color::BLACK, 4.0, BrushPreset::FountainPen);
        let mesh = tessellate_stroke(&stroke, &CanvasTransform::default());
        assert!(mesh.is_empty());
    }
}
