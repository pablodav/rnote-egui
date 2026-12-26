//! Headless `wgpu` visual regression tests that also generate public showcase screenshots.

use eframe::egui;
use egui_kittest::{Harness, SnapshotOptions};
use ink_core::{
    BrushPreset, Color, DocumentLayout, GridStyle, PdfBitmap, PdfError, PdfProvider, ShapeKind,
    Stroke, StrokePoint,
};
use ink_ui::RnoteApp;
use ink_ui::input::ActiveTool;
use kurbo::{Point, Size};
use std::path::PathBuf;
use std::sync::Arc;

fn screenshots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots")
}

fn snapshot_options() -> SnapshotOptions {
    SnapshotOptions::new()
        .output_path(screenshots_dir())
        .threshold(1.2)
}

fn sample_wave_stroke(
    start_x: f64,
    start_y: f64,
    color: Color,
    width: f32,
    preset: BrushPreset,
) -> Stroke {
    let mut points = Vec::new();
    for i in 0..=40 {
        let t = f64::from(i) / 40.0;
        let x = start_x + t * 320.0;
        let y = start_y + (t * std::f64::consts::TAU * 1.5).sin() * 36.0;
        let pressure = (0.2 + 0.75 * (t * std::f64::consts::PI).sin()) as f32;
        points.push(StrokePoint::new(x, y, pressure, t * 0.4));
    }
    Stroke::new(points, color, width, preset)
}

struct TextbookMockPdf;

impl PdfProvider for TextbookMockPdf {
    fn page_count(&self) -> usize {
        3
    }

    fn page_size(&self, page_index: usize) -> Result<Size, PdfError> {
        if page_index >= 3 {
            return Err(PdfError::PageOutOfBounds {
                index: page_index,
                total: 3,
            });
        }
        Ok(Size::new(520.0, 680.0))
    }

    fn render_page(
        &self,
        page_index: usize,
        target_width: u32,
        target_height: u32,
    ) -> Result<PdfBitmap, PdfError> {
        let _ = self.page_size(page_index)?;
        let w = target_width as usize;
        let h = target_height as usize;
        let mut rgba = vec![252_u8; w * h * 4];
        for py in 0..h {
            for px in 0..w {
                let idx = (py * w + px) * 4;
                let nx = (px as f32) / (w as f32);
                let ny = (py as f32) / (h as f32);
                let is_header = ny > 0.08 && ny < 0.13 && nx > 0.1 && nx < 0.72;
                let is_line = (ny > 0.19 && ny < 0.45 && ((ny * 26.0) as usize) % 2 == 0)
                    && nx > 0.1
                    && nx < 0.88;
                let is_diagram_box = nx > 0.14
                    && nx < 0.86
                    && ny > 0.52
                    && ny < 0.82
                    && (px % 24 == 0 || py % 24 == 0);
                if is_header {
                    rgba[idx] = 42;
                    rgba[idx + 1] = 68;
                    rgba[idx + 2] = 115;
                    rgba[idx + 3] = 255;
                } else if is_line {
                    rgba[idx] = 110;
                    rgba[idx + 1] = 116;
                    rgba[idx + 2] = 128;
                    rgba[idx + 3] = 255;
                } else if is_diagram_box {
                    rgba[idx] = 212;
                    rgba[idx + 1] = 224;
                    rgba[idx + 2] = 242;
                    rgba[idx + 3] = 255;
                }
            }
        }
        Ok(PdfBitmap {
            width: target_width,
            height: target_height,
            rgba,
        })
    }
}

#[test]
fn screenshot_01_light_square_grid_ink() {
    let mut app = RnoteApp::new();
    app.document.paper.grid_style = GridStyle::Square;
    app.document.add_stroke(sample_wave_stroke(
        -260.0,
        -60.0,
        Color::HIGHLIGHTER_YELLOW,
        18.0,
        BrushPreset::Highlighter,
    ));
    app.document.add_stroke(sample_wave_stroke(
        -260.0,
        -60.0,
        Color::BLACK,
        6.5,
        BrushPreset::FountainPen,
    ));
    app.document.add_stroke(sample_wave_stroke(
        -220.0,
        60.0,
        Color::BLUE,
        3.0,
        BrushPreset::Fineliner,
    ));
    app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Rectangle {
            p0: Point::new(120.0, -90.0),
            p1: Point::new(280.0, 20.0),
        },
        Color::RED,
        3.0,
    ));
    app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Arrow {
            start: Point::new(110.0, 90.0),
            end: Point::new(275.0, 45.0),
        },
        Color::GREEN,
        3.0,
    ));
    app.transform.offset = egui::vec2(512.0, 320.0);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("01_light_square_grid_ink", &snapshot_options());
}

#[test]
fn screenshot_02_dark_dot_grid_ink() {
    let mut app = RnoteApp::new();
    app.dark_mode = true;
    app.document.paper.background = Color::PAPER_DARK;
    app.document.paper.grid_style = GridStyle::Dots;
    app.document.paper.grid_color = Color::new(0.45, 0.50, 0.60, 0.55);
    app.document.add_stroke(sample_wave_stroke(
        -200.0,
        -30.0,
        Color::new(0.35, 0.85, 0.98, 1.0),
        6.0,
        BrushPreset::FountainPen,
    ));
    app.document.add_stroke(sample_wave_stroke(
        -160.0,
        70.0,
        Color::new(0.98, 0.55, 0.32, 1.0),
        3.5,
        BrushPreset::Fineliner,
    ));
    app.transform.offset = egui::vec2(512.0, 320.0);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("02_dark_dot_grid_ink", &snapshot_options());
}

#[test]
fn screenshot_03_lined_zoomed_canvas() {
    let mut app = RnoteApp::new();
    app.document.paper.grid_style = GridStyle::Lined;
    app.input.active_tool = ActiveTool::Eraser;
    app.transform.zoom = 1.75;
    app.transform.offset = egui::vec2(480.0, 300.0);
    app.document.add_stroke(sample_wave_stroke(
        -140.0,
        -20.0,
        Color::GREEN,
        5.5,
        BrushPreset::FountainPen,
    ));
    let _ = app
        .document
        .erase_at(Point::new(-140.0 + 320.0 / 3.0, -20.0), 22.0, true);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("03_lined_zoomed_canvas", &snapshot_options());
}

#[test]
fn screenshot_04_isometric_a4_lasso_selection() {
    let mut app = RnoteApp::new();
    app.document.paper.grid_style = GridStyle::IsometricGrid;
    app.document.paper.layout = DocumentLayout::a4_vertical();
    app.input.active_tool = ActiveTool::Lasso;
    app.transform.zoom = 0.72;
    app.transform.offset = egui::vec2(512.0, 80.0);

    let k1 = app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Ellipse {
            p0: Point::new(-180.0, 120.0),
            p1: Point::new(80.0, 300.0),
        },
        Color::BLUE,
        4.0,
    ));
    let k2 = app.document.add_stroke(sample_wave_stroke(
        -160.0,
        420.0,
        Color::RED,
        6.0,
        BrushPreset::FountainPen,
    ));
    app.selected_strokes = vec![k1, k2];

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("04_isometric_a4_lasso_selection", &snapshot_options());
}

#[test]
fn screenshot_05_pdf_study_mode() {
    let mut app = RnoteApp::new();
    app.document.paper.grid_style = GridStyle::None;
    app.set_pdf_provider(Arc::new(TextbookMockPdf))
        .expect("mock pdf loads");
    app.transform.zoom = 0.85;
    app.transform.offset = egui::vec2(512.0, 72.0);

    app.document.add_stroke(sample_wave_stroke(
        -180.0,
        110.0,
        Color::HIGHLIGHTER_YELLOW,
        20.0,
        BrushPreset::Highlighter,
    ));
    app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Arrow {
            start: Point::new(-190.0, 390.0),
            end: Point::new(-40.0, 360.0),
        },
        Color::RED,
        4.0,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("05_pdf_study_mode", &snapshot_options());
}
