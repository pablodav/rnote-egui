//! Headless `wgpu` visual regression tests that also generate public showcase screenshots.

use eframe::egui;
use egui_kittest::{Harness, SnapshotOptions};
use ink_core::{
    BrushPreset, Color, DocumentLayout, GridStyle, PdfBitmap, PdfError, PdfProvider, ShapeKind,
    Stroke, StrokePoint, import_rnote_bytes,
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
    // Golden PNG images in docs/screenshots/ are rendered with Linux Mesa Lavapipe.
    // DX12 (Windows) and Metal (macOS) differ by a few subpixel AA boundary pixels (~2-12).
    let threshold = if cfg!(target_os = "linux") { 1.2 } else { 24.0 };
    SnapshotOptions::new()
        .output_path(screenshots_dir())
        .threshold(threshold)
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

fn setup_rnote_tabs(app: &mut RnoteApp, active_title: &str, subtitle: &str) {
    app.active_title = active_title.to_owned();
    app.active_subtitle = subtitle.to_owned();
    for (t, s) in [
        ("overview", "~/notes/rnote-egui"),
        ("lecture_note_1", "~/notes/algebra"),
        ("pdf_annotation", "~/study/textbook.pdf"),
    ] {
        if t != active_title {
            app.add_tab_label(t, s);
        }
    }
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
    let fixture = include_bytes!("../../../tests/fixtures/v0-15-0-test.rnote");
    app.document = import_rnote_bytes(fixture).expect("v0.15 fixture imports");
    app.document.paper.layout = DocumentLayout::a4_vertical();
    app.document.paper.grid_style = GridStyle::Dots;
    app.document.paper.grid_color = Color::DEFAULT_GRID_LIGHT;
    setup_rnote_tabs(&mut app, "overview", "~/notes/rnote-egui");
    app.transform.zoom = 0.85;
    app.transform.offset = egui::vec2(175.0, 92.0);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("01_light_square_grid_ink", &snapshot_options());
}

#[test]
fn screenshot_02_dark_dot_grid_ink() {
    let mut app = RnoteApp::new();
    app.toggle_dark_mode();
    app.document.paper.grid_style = GridStyle::Square;
    app.input.active_tool = ActiveTool::Selector(ink_ui::input::SelectorMode::Rectangle);
    setup_rnote_tabs(&mut app, "lecture_note_1", "~/notes/algebra");
    app.transform.zoom = 0.88;
    app.transform.offset = egui::vec2(162.0, 92.0);

    let k1 = app.document.add_stroke(sample_wave_stroke(
        180.0,
        150.0,
        Color::new(0.55, 0.78, 0.98, 1.0),
        5.0,
        BrushPreset::FountainPen,
    ));
    let k2 = app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Line {
            start: Point::new(260.0, 240.0),
            end: Point::new(380.0, 370.0),
        },
        Color::new(0.95, 0.96, 0.98, 1.0),
        3.0,
    ));
    let k3 = app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Line {
            start: Point::new(380.0, 370.0),
            end: Point::new(500.0, 240.0),
        },
        Color::new(0.95, 0.96, 0.98, 1.0),
        3.0,
    ));
    let k4 = app.document.add_stroke(Stroke::new_shape(
        ShapeKind::Ellipse {
            p0: Point::new(260.0, 210.0),
            p1: Point::new(500.0, 275.0),
        },
        Color::new(0.35, 0.65, 0.98, 1.0),
        2.5,
    ));
    app.document.add_stroke(sample_wave_stroke(
        210.0,
        455.0,
        Color::new(0.95, 0.96, 0.98, 1.0),
        3.5,
        BrushPreset::Fineliner,
    ));
    app.selected_strokes = vec![k1, k2, k3, k4];

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("02_dark_dot_grid_ink", &snapshot_options());
}

#[test]
fn screenshot_03_lined_zoomed_canvas() {
    let mut app = RnoteApp::new();
    app.focus_mode = true;
    app.document.paper.grid_style = GridStyle::Lined;
    app.input.active_tool = ActiveTool::Eraser;
    setup_rnote_tabs(&mut app, "lecture_note_2", "~/notes/physics");
    app.transform.zoom = 0.95;
    app.transform.offset = egui::vec2(135.0, 68.0);
    app.document.add_stroke(sample_wave_stroke(
        220.0,
        190.0,
        Color::new(0.18, 0.76, 0.49, 1.0),
        5.5,
        BrushPreset::FountainPen,
    ));
    let _ = app
        .document
        .erase_at(Point::new(220.0 + 320.0 / 3.0, 190.0), 22.0, true);
    app.document.add_stroke(sample_wave_stroke(
        220.0,
        320.0,
        Color::new(0.90, 0.38, 0.0, 1.0),
        4.0,
        BrushPreset::FountainPen,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("03_lined_zoomed_canvas", &snapshot_options());
}

#[test]
fn screenshot_04_isometric_a4_lasso_selection() {
    let mut app = RnoteApp::new();
    app.toggle_dark_mode();
    app.sidebar_open = true;
    app.document.paper.grid_style = GridStyle::IsometricGrid;
    app.document.paper.layout = DocumentLayout::a4_vertical();
    app.input.active_tool = ActiveTool::Shape(ink_ui::input::ShapeToolMode::CoordSystem2D);
    setup_rnote_tabs(&mut app, "document_settings", "~/notes/geometry");
    app.transform.zoom = 0.80;
    app.transform.offset = egui::vec2(345.0, 92.0);

    app.document.add_stroke(Stroke::new_filled_shape(
        ShapeKind::Ellipse {
            p0: Point::new(160.0, 170.0),
            p1: Point::new(420.0, 350.0),
        },
        Color::new(0.45, 0.75, 0.98, 1.0),
        Some(Color::new(0.20, 0.50, 0.85, 0.22)),
        4.0,
    ));
    app.document.add_stroke(Stroke::new_shape(
        ShapeKind::CoordSystem2D {
            p0: Point::new(470.0, 160.0),
            p1: Point::new(630.0, 320.0),
        },
        Color::new(0.95, 0.96, 0.98, 1.0),
        3.0,
    ));
    app.document.add_stroke(Stroke::new_text(
        Point::new(175.0, 240.0),
        "A4 Isometric Study".to_owned(),
        Color::new(0.95, 0.96, 0.98, 1.0),
        22.0,
    ));
    app.document.add_stroke(sample_wave_stroke(
        140.0,
        430.0,
        Color::new(0.96, 0.76, 0.07, 1.0),
        5.5,
        BrushPreset::Textured,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("04_isometric_a4_lasso_selection", &snapshot_options());
}

#[test]
fn screenshot_05_pdf_study_mode() {
    let mut app = RnoteApp::new();
    app.sidebar_open = true;
    app.document.paper.grid_style = GridStyle::None;
    setup_rnote_tabs(&mut app, "pdf_annotation", "~/study/textbook.pdf");
    app.set_pdf_provider(Arc::new(TextbookMockPdf))
        .expect("mock pdf loads");
    app.transform.zoom = 0.82;
    app.transform.offset = egui::vec2(620.0, 115.0);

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
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("05_pdf_study_mode", &snapshot_options());
}

#[test]
fn screenshot_06_semi_infinite_a4_settings() {
    let mut app = RnoteApp::new();
    app.sidebar_open = true;
    app.sidebar_tab = ink_ui::SidebarTab::Settings;
    app.document.paper.apply_format(
        ink_core::PageFormat::A4,
        ink_core::PageOrientation::Portrait,
    );
    app.document
        .paper
        .apply_layout(ink_core::LayoutKind::SemiInfinite);
    app.document.paper.grid_style = GridStyle::Lined;
    app.document.paper.grid_spacing = 28.0;
    app.document.paper.show_format_borders = true;
    setup_rnote_tabs(&mut app, "semi_infinite_a4", "~/notes/semi-infinite-a4");
    app.transform.zoom = 0.50;
    app.transform.offset = egui::vec2(360.0, 108.0);

    // Draw ink & notes spanning multiple tiled A4 pages horizontally & vertically
    app.document.add_stroke(Stroke::new_text(
        Point::new(36.0, 42.0),
        "Semi-Infinite A4 (Lined + Page Borders)".to_owned(),
        Color::BLACK,
        36.0,
    ));
    app.document.add_stroke(sample_wave_stroke(
        60.0,
        220.0,
        Color::BLUE,
        6.0,
        BrushPreset::FountainPen,
    ));
    app.document.add_stroke(sample_wave_stroke(
        620.0,
        420.0,
        Color::RED,
        6.0,
        BrushPreset::FountainPen,
    ));
    app.document.add_stroke(Stroke::new_filled_shape(
        ShapeKind::Rectangle {
            p0: Point::new(830.0, 140.0),
            p1: Point::new(1180.0, 340.0),
        },
        Color::GREEN,
        Some(Color::new(0.18, 0.76, 0.49, 0.16)),
        4.0,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("06_semi_infinite_a4_settings", &snapshot_options());
}

#[test]
fn screenshot_07_workspace_sidebar_tab() {
    let mut app = RnoteApp::new();
    app.sidebar_open = true;
    app.sidebar_tab = ink_ui::SidebarTab::Workspace;
    app.workspace_dir = Some(PathBuf::from("/home/notes/calculus-fall"));
    app.workspace_files = vec![
        PathBuf::from("/home/notes/calculus-fall/01-limits.inkbook"),
        PathBuf::from("/home/notes/calculus-fall/02-derivatives.inkbook"),
        PathBuf::from("/home/notes/calculus-fall/overview-sample.rnote"),
        PathBuf::from("/home/notes/calculus-fall/textbook-ch3.pdf"),
    ];
    app.active_file_path = Some(PathBuf::from("/home/notes/calculus-fall/01-limits.inkbook"));
    app.document.paper.apply_format(
        ink_core::PageFormat::A4,
        ink_core::PageOrientation::Portrait,
    );
    app.document
        .paper
        .apply_layout(ink_core::LayoutKind::SemiInfinite);
    app.document.paper.grid_style = GridStyle::Square;
    setup_rnote_tabs(&mut app, "01-limits", "~/notes/calculus-fall");
    app.transform.zoom = 0.72;
    app.transform.offset = egui::vec2(360.0, 108.0);
    app.document.add_stroke(sample_wave_stroke(
        80.0,
        240.0,
        Color::BLUE,
        4.5,
        BrushPreset::FountainPen,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("07_workspace_sidebar_tab", &snapshot_options());
}

#[test]
fn screenshot_08_spanish_i18n_settings() {
    let mut app = RnoteApp::new();
    app.set_locale("es");
    app.sidebar_open = true;
    app.sidebar_tab = ink_ui::SidebarTab::Settings;
    app.document.paper.apply_format(
        ink_core::PageFormat::A4,
        ink_core::PageOrientation::Portrait,
    );
    app.document
        .paper
        .apply_layout(ink_core::LayoutKind::SemiInfinite);
    app.document.paper.grid_style = GridStyle::Square;
    app.document.paper.show_format_borders = true;
    app.add_tab_label("geometría", "~/notas/geometría");
    app.add_tab_label("apuntes", "~/notas/apuntes");
    app.transform.zoom = 0.72;
    app.transform.offset = egui::vec2(360.0, 108.0);
    app.document.add_stroke(sample_wave_stroke(
        90.0,
        220.0,
        Color::BLUE,
        5.0,
        BrushPreset::FountainPen,
    ));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(|ui, state: &mut RnoteApp| state.ui(ui), app);
    harness.run();
    harness.snapshot_options("08_spanish_i18n_settings", &snapshot_options());
}
