//! Rnote-faithful HeaderBar, Document Tabs, Sidebar, ColorPicker, PenOptions, and PenPicker overlays.

use crate::RnoteApp;
use crate::icons::{Icon, icon_button};
use crate::input::{ActiveTool, ShapeToolMode};
use crate::theme::{RNOTE_SWATCHES, floating_pill_frame, to_egui_color};
use eframe::egui;
use ink_core::{BrushPreset, Color, DocumentLayout, GridStyle};

/// Renders the Libadwaita-style top HeaderBar and returns its bottom Y coordinate.
pub fn draw_headerbar(app: &mut RnoteApp, ctx: &egui::Context) -> f32 {
    let resp = egui::TopBottomPanel::top("rnote_headerbar")
        .exact_height(40.0)
        .frame(
            egui::Frame::NONE
                .fill(ctx.style().visuals.panel_fill)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if app.dark_mode {
                        egui::Color32::from_gray(52)
                    } else {
                        egui::Color32::from_gray(222)
                    },
                )),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            ui.horizontal(|ui| {
                if icon_button(
                    ui,
                    Icon::SidebarReveal,
                    app.sidebar_open,
                    "Show/Hide Document Sidebar",
                )
                .clicked()
                {
                    app.sidebar_open = !app.sidebar_open;
                }
                if icon_button(ui, Icon::TabNew, false, "New Tab").clicked() {
                    app.add_new_tab();
                }
                if icon_button(ui, Icon::FocusMode, app.focus_mode, "Focus Mode").clicked() {
                    app.focus_mode = !app.focus_mode;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let zoom_pct = (app.transform.zoom * 100.0).round() as u32;
                    let canvas_menu = ui.menu_button(format!("{zoom_pct}%"), |ui| {
                        ui.label(egui::RichText::new("Canvas & View").strong());
                        ui.horizontal(|ui| {
                            if ui.button("−").clicked() {
                                app.transform.zoom = (app.transform.zoom * 0.8).max(0.1);
                            }
                            if ui.button("100%").clicked() {
                                app.transform.zoom = 1.0;
                            }
                            if ui.button("+").clicked() {
                                app.transform.zoom = (app.transform.zoom * 1.25).min(8.0);
                            }
                        });
                        ui.separator();
                        if ui
                            .button(if app.dark_mode {
                                "Light Paper"
                            } else {
                                "Dark Paper"
                            })
                            .clicked()
                        {
                            app.toggle_dark_mode();
                            ui.close_menu();
                        }
                    });
                    canvas_menu.response.on_hover_text("Canvas & Zoom Menu");

                    let _ = icon_button(ui, Icon::CanvasMenu, false, "Canvas Actions");
                    let _ = icon_button(ui, Icon::Save, false, "Save Document");
                });
            });

            // Paint centered title + subtitle without expanding panel height.
            let title_pos = egui::pos2(panel_rect.center().x, panel_rect.min.y + 13.0);
            let sub_pos = egui::pos2(panel_rect.center().x, panel_rect.min.y + 27.0);
            ui.painter().text(
                title_pos,
                egui::Align2::CENTER_CENTER,
                &app.active_title,
                egui::FontId::proportional(13.0),
                ui.visuals().strong_text_color(),
            );
            ui.painter().text(
                sub_pos,
                egui::Align2::CENTER_CENTER,
                &app.active_subtitle,
                egui::FontId::proportional(10.0),
                ui.visuals().weak_text_color(),
            );
        });
    resp.response.rect.bottom()
}

/// Renders the horizontal Document Tabs bar beneath the HeaderBar.
pub fn draw_tabs_bar(app: &mut RnoteApp, ctx: &egui::Context) -> f32 {
    if app.focus_mode {
        return 40.0;
    }
    let resp = egui::TopBottomPanel::top("rnote_tabs_bar")
        .exact_height(32.0)
        .frame(
            egui::Frame::NONE
                .fill(if app.dark_mode {
                    egui::Color32::from_rgb(32, 32, 36)
                } else {
                    egui::Color32::from_rgb(245, 245, 247)
                })
                .inner_margin(egui::Margin::symmetric(8, 4))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if app.dark_mode {
                        egui::Color32::from_gray(50)
                    } else {
                        egui::Color32::from_gray(224)
                    },
                )),
        )
        .show(ctx, |ui| {
            let count = app.tab_count();
            ui.columns(count.max(1), |cols| {
                for (idx, col) in cols.iter_mut().enumerate().take(count) {
                    let is_active = idx == app.active_tab_index();
                    let label = app.tab_title(idx).to_owned();
                    col.centered_and_justified(|ui| {
                        let fill = if is_active {
                            if app.dark_mode {
                                egui::Color32::from_rgb(56, 56, 64)
                            } else {
                                egui::Color32::from_rgb(225, 227, 232)
                            }
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        let btn = egui::Button::new(egui::RichText::new(label).size(12.0))
                            .fill(fill)
                            .corner_radius(egui::CornerRadius::same(6));
                        if ui.add(btn).clicked() && !is_active {
                            app.switch_tab(idx);
                        }
                    });
                }
            });
        });
    resp.response.rect.bottom()
}

/// Renders the collapsible Left Document & Settings Sidebar (`document-settings.png` layout).
pub fn draw_left_sidebar(app: &mut RnoteApp, ctx: &egui::Context) {
    if !app.sidebar_open || app.focus_mode {
        return;
    }
    egui::SidePanel::left("rnote_left_sidebar")
        .exact_width(248.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(ctx.style().visuals.panel_fill)
                .inner_margin(egui::Margin::same(12))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if app.dark_mode {
                        egui::Color32::from_gray(52)
                    } else {
                        egui::Color32::from_gray(222)
                    },
                )),
        )
        .show(ctx, |ui| {
            ui.heading("Settings");
            ui.add_space(8.0);

            sidebar_card(ui, app.dark_mode, "Page Format", |ui| {
                ui.horizontal(|ui| {
                    let is_a4 = matches!(
                        app.document.paper.layout,
                        DocumentLayout::ContinuousVerticalPages { .. }
                    );
                    if ui.selectable_label(is_a4, "A4 Pages").clicked() {
                        app.document.paper.layout = DocumentLayout::a4_vertical();
                    }
                    if ui.selectable_label(!is_a4, "Infinite").clicked() {
                        app.document.paper.layout = DocumentLayout::Infinite;
                    }
                });
            });

            ui.add_space(8.0);

            sidebar_card(ui, app.dark_mode, "Document", |ui| {
                ui.label("Pattern");
                ui.horizontal_wrapped(|ui| {
                    for (style, name) in [
                        (GridStyle::Square, "Grid"),
                        (GridStyle::Dots, "Dots"),
                        (GridStyle::Lined, "Lines"),
                        (GridStyle::IsometricGrid, "IsoGrid"),
                        (GridStyle::IsometricDots, "IsoDots"),
                        (GridStyle::None, "None"),
                    ] {
                        ui.selectable_value(&mut app.document.paper.grid_style, style, name);
                    }
                });
                ui.add_space(6.0);
                if ui
                    .button(if app.dark_mode {
                        "Switch to Light Paper"
                    } else {
                        "Switch to Dark Paper"
                    })
                    .clicked()
                {
                    app.toggle_dark_mode();
                }
            });

            if !app.pdf_doc.pages.is_empty() {
                ui.add_space(8.0);
                sidebar_card(ui, app.dark_mode, "PDF Textbook", |ui| {
                    let center_world = app.transform.screen_to_world(ctx.screen_rect().center());
                    let current = app.pdf_doc.page_at_y(center_world.y).unwrap_or(0);
                    ui.horizontal(|ui| {
                        if ui.button("<").clicked() && current > 0 {
                            app.jump_to_pdf_page(current - 1, ctx.screen_rect().size());
                        }
                        ui.label(format!(
                            "Page {} / {}",
                            current + 1,
                            app.pdf_doc.pages.len()
                        ));
                        if ui.button(">").clicked() && current + 1 < app.pdf_doc.pages.len() {
                            app.jump_to_pdf_page(current + 1, ctx.screen_rect().size());
                        }
                    });
                });
            }
        });
}

fn sidebar_card(
    ui: &mut egui::Ui,
    dark_mode: bool,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.label(egui::RichText::new(title).strong().size(13.0));
    ui.add_space(4.0);
    egui::Frame::NONE
        .fill(if dark_mode {
            egui::Color32::from_rgb(46, 46, 54)
        } else {
            egui::Color32::from_rgb(241, 242, 246)
        })
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, add_contents);
}

/// Renders Rnote's Top-Center Floating Color Picker Pill (`RnColorPicker`).
pub fn draw_color_picker_pill(app: &mut RnoteApp, ctx: &egui::Context, canvas_rect: egui::Rect) {
    if app.focus_mode {
        return;
    }
    let anchor_pos = egui::pos2(canvas_rect.center().x, canvas_rect.min.y + 14.0);
    egui::Area::new(egui::Id::new("rnote_color_picker"))
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(anchor_pos)
        .show(ctx, |ui| {
            floating_pill_frame(ui.style(), app.dark_mode).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // Active stroke color indicator button
                    let active_c32 = to_egui_color(app.active_color);
                    let lum = f32::from(active_c32.r()) * 0.299
                        + f32::from(active_c32.g()) * 0.587
                        + f32::from(active_c32.b()) * 0.114;
                    let icon_tint = if lum > 140.0 {
                        egui::Color32::BLACK
                    } else {
                        egui::Color32::WHITE
                    };
                    let nib = egui::Image::new(Icon::StrokeColor.source())
                        .fit_to_exact_size(egui::vec2(15.0, 15.0))
                        .tint(icon_tint);
                    let _ = ui.add(
                        egui::Button::image(nib)
                            .fill(active_c32)
                            .min_size(egui::vec2(26.0, 26.0))
                            .corner_radius(egui::CornerRadius::same(13)),
                    );

                    let fill_icon = egui::Image::new(Icon::FillColor.source())
                        .fit_to_exact_size(egui::vec2(15.0, 15.0))
                        .tint(ui.visuals().text_color());
                    let _ = ui.add(
                        egui::Button::image(fill_icon)
                            .min_size(egui::vec2(26.0, 26.0))
                            .corner_radius(egui::CornerRadius::same(13)),
                    );

                    ui.separator();

                    for swatch in RNOTE_SWATCHES {
                        let c32 = to_egui_color(swatch);
                        let is_selected = app.active_color == swatch;
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(5), c32);
                        let border_stroke = if is_selected {
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(53, 132, 228))
                        } else {
                            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(165))
                        };
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(5),
                            border_stroke,
                            egui::StrokeKind::Inside,
                        );
                        if resp.clicked() {
                            if !app.selected_strokes.is_empty() {
                                app.document.recolor_strokes(&app.selected_strokes, swatch);
                            } else {
                                app.active_color = swatch;
                            }
                        }
                    }

                    let wheel = egui::Image::new(Icon::ColorWheel.source())
                        .fit_to_exact_size(egui::vec2(16.0, 16.0))
                        .tint(ui.visuals().text_color());
                    let _ = ui.add(
                        egui::Button::image(wheel)
                            .min_size(egui::vec2(24.0, 24.0))
                            .corner_radius(egui::CornerRadius::same(6)),
                    );
                });
            });
        });
}

/// Renders Rnote's Vertical Left/Right Tool-Options Pill (`RnPensSideBar`).
pub fn draw_pen_options_sidebar(app: &mut RnoteApp, ctx: &egui::Context, canvas_rect: egui::Rect) {
    if app.focus_mode {
        return;
    }
    let anchor_pos =
        if app.right_handed_palette_on_right || app.input.active_tool == ActiveTool::Lasso {
            egui::pos2(canvas_rect.max.x - 14.0, canvas_rect.center().y)
        } else {
            egui::pos2(canvas_rect.min.x + 14.0, canvas_rect.center().y)
        };
    let pivot = if app.right_handed_palette_on_right || app.input.active_tool == ActiveTool::Lasso {
        egui::Align2::RIGHT_CENTER
    } else {
        egui::Align2::LEFT_CENTER
    };

    egui::Area::new(egui::Id::new("rnote_pens_sidebar"))
        .pivot(pivot)
        .fixed_pos(anchor_pos)
        .show(ctx, |ui| {
            floating_pill_frame(ui.style(), app.dark_mode).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    match app.input.active_tool {
                        ActiveTool::Pen => {
                            if icon_button(
                                ui,
                                Icon::BrushSolid,
                                app.active_preset != BrushPreset::Highlighter,
                                "Fountain / Solid Pen",
                            )
                            .clicked()
                            {
                                app.active_preset = BrushPreset::FountainPen;
                                if app.active_color == Color::HIGHLIGHTER_YELLOW {
                                    app.active_color = Color::BLACK;
                                }
                                app.active_width = 3.5;
                            }
                            if icon_button(
                                ui,
                                Icon::BrushMarker,
                                app.active_preset == BrushPreset::Highlighter,
                                "Highlighter Marker",
                            )
                            .clicked()
                            {
                                app.active_preset = BrushPreset::Highlighter;
                                app.active_color = Color::HIGHLIGHTER_YELLOW;
                                app.active_width = 16.0;
                            }
                            ui.separator();
                            draw_width_stepper_and_dots(app, ui);
                        }
                        ActiveTool::Shape(mode) => {
                            for (shape_mode, icon, tip) in [
                                (ShapeToolMode::Line, Icon::ShapeLine, "Line"),
                                (ShapeToolMode::Rectangle, Icon::ShapeRect, "Rectangle"),
                                (ShapeToolMode::Ellipse, Icon::ShapeEllipse, "Ellipse"),
                                (ShapeToolMode::Arrow, Icon::ShapeArrow, "Arrow"),
                            ] {
                                if icon_button(ui, icon, mode == shape_mode, tip).clicked() {
                                    app.input.active_tool = ActiveTool::Shape(shape_mode);
                                }
                            }
                            ui.separator();
                            draw_width_stepper_and_dots(app, ui);
                        }
                        ActiveTool::Eraser => {
                            if icon_button(
                                ui,
                                Icon::EraserSplit,
                                app.eraser_split_mode,
                                "Split Colliding Strokes",
                            )
                            .clicked()
                            {
                                app.eraser_split_mode = true;
                            }
                            if icon_button(
                                ui,
                                Icon::EraserTrash,
                                !app.eraser_split_mode,
                                "Delete Whole Colliding Strokes",
                            )
                            .clicked()
                            {
                                app.eraser_split_mode = false;
                            }
                        }
                        ActiveTool::Lasso => {
                            let _ = icon_button(ui, Icon::SelectorPolygon, true, "Lasso Polygon");
                            if icon_button(ui, Icon::Duplicate, false, "Duplicate Selection")
                                .clicked()
                                && !app.selected_strokes.is_empty()
                            {
                                let clones: Vec<_> = app
                                    .selected_strokes
                                    .iter()
                                    .filter_map(|&k| app.document.get_stroke(k).cloned())
                                    .map(|mut s| {
                                        s.translate(24.0, 24.0);
                                        s
                                    })
                                    .collect();
                                app.selected_strokes = clones
                                    .into_iter()
                                    .map(|s| app.document.add_stroke(s))
                                    .collect();
                            }
                            if icon_button(ui, Icon::Trash, false, "Delete Selection").clicked() {
                                let keys = std::mem::take(&mut app.selected_strokes);
                                for k in keys {
                                    app.document.remove_stroke(k);
                                }
                            }
                        }
                    }
                });
            });
        });
}

fn draw_width_stepper_and_dots(app: &mut RnoteApp, ui: &mut egui::Ui) {
    if icon_button(ui, Icon::Plus, false, "Increase Stroke Width").clicked() {
        app.active_width = (app.active_width + 0.5).min(36.0);
    }
    ui.allocate_ui_with_layout(
        egui::vec2(28.0, 18.0),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.label(egui::RichText::new(format!("{:.1}", app.active_width)).size(11.0));
        },
    );
    if icon_button(ui, Icon::Minus, false, "Decrease Stroke Width").clicked() {
        app.active_width = (app.active_width - 0.5).max(0.5);
    }
    ui.separator();

    for (preset_w, dot_r) in [(1.8_f32, 2.2_f32), (3.5, 4.0), (8.0, 6.2)] {
        let is_selected = (app.active_width - preset_w).abs() < 0.6;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 26.0), egui::Sense::click());
        if is_selected {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(7),
                ui.visuals().selection.bg_fill,
            );
        }
        ui.painter()
            .circle_filled(rect.center(), dot_r, ui.visuals().text_color());
        if resp.clicked() {
            app.active_width = preset_w;
        }
    }
}

/// Renders Rnote's Bottom-Center Floating Pen Picker Pill (`RnPenPicker`).
pub fn draw_pen_picker_pill(app: &mut RnoteApp, ctx: &egui::Context, canvas_rect: egui::Rect) {
    if app.focus_mode {
        return;
    }
    let anchor_pos = egui::pos2(canvas_rect.center().x, canvas_rect.max.y - 16.0);
    egui::Area::new(egui::Id::new("rnote_pen_picker"))
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(anchor_pos)
        .show(ctx, |ui| {
            floating_pill_frame(ui.style(), app.dark_mode).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if icon_button(
                        ui,
                        Icon::PenBrush,
                        app.input.active_tool == ActiveTool::Pen,
                        "Brush",
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Pen;
                    }
                    if icon_button(
                        ui,
                        Icon::PenShaper,
                        matches!(app.input.active_tool, ActiveTool::Shape(_)),
                        "Shaper",
                    )
                    .clicked()
                        && !matches!(app.input.active_tool, ActiveTool::Shape(_))
                    {
                        app.input.active_tool = ActiveTool::Shape(ShapeToolMode::Rectangle);
                    }
                    if icon_button(
                        ui,
                        Icon::PenEraser,
                        app.input.active_tool == ActiveTool::Eraser,
                        "Eraser",
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Eraser;
                    }
                    if icon_button(
                        ui,
                        Icon::PenSelector,
                        app.input.active_tool == ActiveTool::Lasso,
                        "Selector",
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Lasso;
                    }

                    ui.separator();

                    if icon_button(ui, Icon::Undo, false, "Undo").clicked() {
                        app.document.undo();
                        app.selected_strokes.clear();
                    }
                    if icon_button(ui, Icon::Redo, false, "Redo").clicked() {
                        app.document.redo();
                        app.selected_strokes.clear();
                    }
                });
            });
        });
}
