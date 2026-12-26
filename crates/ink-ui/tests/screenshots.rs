//! Headless `wgpu` visual regression tests that also generate public showcase screenshots.

use eframe::egui;
use egui_kittest::{Harness, SnapshotOptions};
use ink_core::{BrushPreset, Color, GridStyle, Stroke, StrokePoint};
use ink_ui::RnoteApp;
use ink_ui::input::ActiveTool;
use std::path::PathBuf;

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
        let pressure = (0.35 + 0.55 * (t * std::f64::consts::PI).sin()) as f32;
        points.push(StrokePoint::new(x, y, pressure, t * 0.4));
    }
    Stroke::new(points, color, width, preset)
}

#[test]
fn screenshot_01_light_square_grid_ink() {
    let mut app = RnoteApp::new();
    app.document.paper.grid_style = GridStyle::Square;
    app.document.add_stroke(sample_wave_stroke(
        -220.0,
        -40.0,
        Color::HIGHLIGHTER_YELLOW,
        18.0,
        BrushPreset::Highlighter,
    ));
    app.document.add_stroke(sample_wave_stroke(
        -220.0,
        -40.0,
        Color::BLACK,
        4.5,
        BrushPreset::FountainPen,
    ));
    app.document.add_stroke(sample_wave_stroke(
        -180.0,
        85.0,
        Color::new(0.12, 0.35, 0.78, 1.0),
        3.0,
        BrushPreset::Fineliner,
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
        4.5,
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
        Color::new(0.10, 0.50, 0.32, 1.0),
        4.0,
        BrushPreset::FountainPen,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .wgpu()
        .build_state(|ctx, state: &mut RnoteApp| state.ui(ctx), app);
    harness.run();
    harness.snapshot_options("03_lined_zoomed_canvas", &snapshot_options());
}
