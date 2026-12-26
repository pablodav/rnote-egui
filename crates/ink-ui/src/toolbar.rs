//! Rnote-faithful HeaderBar, Document Tabs, Sidebar, ColorPicker, PenOptions, and PenPicker overlays.

use crate::i18n::{BUNDLED_LOCALES, I18n};
use crate::icons::{Icon, icon_button};
use crate::input::{ActiveTool, ShapeToolMode, ToolMode};
use crate::theme::{RNOTE_SWATCHES, floating_pill_frame, from_egui_color, to_egui_color};
use crate::{FileDialogRequest, RnoteApp, SecondaryButtonAction, SidebarTab};
use eframe::egui;
use ink_core::{BrushPreset, Color, GridStyle, LayoutKind, PageFormat, PageOrientation};

fn tr_compact<'a>(i18n: &'a I18n, en_label: &'a str, po_msgid: &'a str) -> &'a str {
    if i18n.locale() == "en" {
        en_label
    } else {
        i18n.tr(po_msgid)
    }
}

/// Renders the Libadwaita-style top HeaderBar and returns its bottom Y coordinate.
pub fn draw_headerbar(app: &mut RnoteApp, ctx: &egui::Context) -> f32 {
    let i18n = app.i18n.clone();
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
                if icon_button(ui, Icon::TabNew, false, i18n.tr("New Tab")).clicked() {
                    app.add_new_tab();
                }
                if icon_button(ui, Icon::FocusMode, app.focus_mode, i18n.tr("Focus Mode")).clicked()
                {
                    app.focus_mode = !app.focus_mode;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Rightmost: App Menu (MiscMenu)
                    let app_menu_resp = icon_button(ui, Icon::MiscMenu, false, "App Menu");
                    let app_popup_id = ui.make_persistent_id("rnote_app_menu_popup");
                    if app_menu_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(app_popup_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        app_popup_id,
                        &app_menu_resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(195.0);
                            ui.label(egui::RichText::new(i18n.tr("Application")).strong());
                            if ui
                                .button(if app.dark_mode {
                                    i18n.tr("Use _Light Colors")
                                } else {
                                    i18n.tr("Use _Dark Colors")
                                })
                                .clicked()
                            {
                                app.toggle_dark_mode();
                                ui.memory_mut(|m| m.close_popup());
                            }
                            ui.separator();
                            if ui.button(i18n.tr("New Tab")).clicked() {
                                app.add_new_tab();
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui.button(i18n.tr("Open Document…")).clicked() {
                                app.request_file_action(FileDialogRequest::OpenDocument);
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui.button(i18n.tr("Import PDF…")).clicked() {
                                app.request_file_action(FileDialogRequest::ImportPdf);
                                ui.memory_mut(|m| m.close_popup());
                            }
                            ui.separator();
                            if ui.button(i18n.tr("Save")).clicked() {
                                app.request_file_action(FileDialogRequest::SaveDocument);
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui.button(i18n.tr("Save As…")).clicked() {
                                app.request_file_action(FileDialogRequest::SaveDocumentAs);
                                ui.memory_mut(|m| m.close_popup());
                            }
                            ui.separator();
                            if ui.button(i18n.tr("Focus Mode")).clicked() {
                                app.focus_mode = !app.focus_mode;
                                ui.memory_mut(|m| m.close_popup());
                            }
                        },
                    );

                    // Canvas & View Menu (CanvasMenu icon + zoom percentage)
                    let canvas_menu_resp = icon_button(ui, Icon::CanvasMenu, false, "Canvas Menu");
                    let canvas_popup_id = ui.make_persistent_id("rnote_canvas_menu_popup");
                    if canvas_menu_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(canvas_popup_id));
                    }
                    let zoom_pct = (app.transform.zoom * 100.0).round() as u32;
                    let zoom_label_resp = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(format!("{zoom_pct}%")).size(12.0),
                            )
                            .min_size(egui::vec2(44.0, 26.0))
                            .corner_radius(egui::CornerRadius::same(7)),
                        )
                        .on_hover_text(i18n.tr("Reset Zoom"));
                    zoom_label_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Zoom Reset")
                    });
                    if zoom_label_resp.clicked() {
                        app.transform.zoom = 1.0;
                    }

                    egui::popup_below_widget(
                        ui,
                        canvas_popup_id,
                        &canvas_menu_resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(220.0);
                            ui.label(egui::RichText::new(i18n.tr("Zoom & Navigation")).strong());
                            ui.horizontal(|ui| {
                                if icon_button(ui, Icon::ZoomOut, false, i18n.tr("Zoom out"))
                                    .clicked()
                                {
                                    app.transform.zoom = (app.transform.zoom * 0.8).max(0.1);
                                }
                                if ui.button(format!("{zoom_pct}%")).clicked() {
                                    app.transform.zoom = 1.0;
                                }
                                if icon_button(ui, Icon::ZoomIn, false, i18n.tr("Zoom in"))
                                    .clicked()
                                {
                                    app.transform.zoom = (app.transform.zoom * 1.25).min(8.0);
                                }
                                if icon_button(
                                    ui,
                                    Icon::ZoomFitWidth,
                                    false,
                                    i18n.tr("Zoom to Page Width"),
                                )
                                .clicked()
                                {
                                    app.zoom_fit_width(ctx.screen_rect().width());
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            });
                            ui.separator();
                            ui.checkbox(
                                &mut app.input.touch_drawing,
                                i18n.tr("Draw With _Touch Input"),
                            );
                            ui.checkbox(
                                &mut app.input.block_pinch_zoom,
                                i18n.tr("Block Pinch to _Zoom"),
                            );
                            ui.checkbox(
                                &mut app.show_origin_indicator,
                                i18n.tr("Show Origin Indicator"),
                            );
                            ui.separator();
                            if ui
                                .add(egui::Button::image_and_text(
                                    egui::Image::new(Icon::ReturnOrigin.source())
                                        .fit_to_exact_size(egui::vec2(14.0, 14.0))
                                        .tint(ui.visuals().text_color()),
                                    i18n.tr("Return to Origin Page"),
                                ))
                                .clicked()
                            {
                                app.return_to_origin();
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui
                                .add(egui::Button::image_and_text(
                                    egui::Image::new(Icon::Trash.source())
                                        .fit_to_exact_size(egui::vec2(14.0, 14.0))
                                        .tint(ui.visuals().text_color()),
                                    i18n.tr("Clear Document"),
                                ))
                                .clicked()
                            {
                                app.clear_document();
                                ui.memory_mut(|m| m.close_popup());
                            }
                        },
                    );

                    // Save button
                    if icon_button(ui, Icon::Save, false, i18n.tr("Save Document")).clicked() {
                        app.request_file_action(FileDialogRequest::SaveDocument);
                    }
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
            let mut switch_target: Option<usize> = None;
            let mut close_target: Option<usize> = None;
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
                        ui.horizontal(|ui| {
                            let btn_w = if count > 1 {
                                (ui.available_width() - 26.0).max(40.0)
                            } else {
                                ui.available_width()
                            };
                            let btn = egui::Button::new(egui::RichText::new(&label).size(12.0))
                                .fill(fill)
                                .min_size(egui::vec2(btn_w, 22.0))
                                .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(btn).clicked() && !is_active {
                                switch_target = Some(idx);
                            }
                            if count > 1 {
                                let close_img = egui::Image::new(Icon::WindowClose.source())
                                    .fit_to_exact_size(egui::vec2(12.0, 12.0))
                                    .tint(ui.visuals().text_color());
                                let close_resp = ui.add(
                                    egui::Button::image(close_img)
                                        .frame(false)
                                        .min_size(egui::vec2(20.0, 20.0)),
                                );
                                close_resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("Close Tab {label}"),
                                    )
                                });
                                if close_resp.on_hover_text("Close Tab").clicked() {
                                    close_target = Some(idx);
                                }
                            }
                        });
                    });
                }
            });
            if let Some(idx) = close_target {
                app.close_tab(idx);
            } else if let Some(idx) = switch_target {
                app.switch_tab(idx);
            }
        });
    resp.response.rect.bottom()
}

/// Renders the collapsible Left Document & Settings Sidebar (`document-settings.png` layout).
pub fn draw_left_sidebar(app: &mut RnoteApp, ctx: &egui::Context) {
    if !app.sidebar_open || app.focus_mode {
        return;
    }
    let i18n = app.i18n.clone();
    egui::SidePanel::left("rnote_left_sidebar")
        .exact_width(248.0)
        .resizable(false)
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
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_max_width(228.0);
                ui.spacing_mut().item_spacing.y = 2.0;

                // Rnote-faithful segmented sidebar tab switcher: Workspace | Settings
                ui.horizontal(|ui| {
                    ui.columns(2, |cols| {
                        let ws_label = i18n.tr("Workspace");
                        let ws_resp = cols[0].centered_and_justified(|ui| {
                            ui.selectable_label(app.sidebar_tab == SidebarTab::Workspace, ws_label)
                        });
                        ws_resp.inner.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                "Workspace Tab",
                            )
                        });
                        if ws_resp.inner.clicked() {
                            app.sidebar_tab = SidebarTab::Workspace;
                            app.refresh_workspace_files();
                        }

                        let st_label = i18n.tr("Settings");
                        let st_resp = cols[1].centered_and_justified(|ui| {
                            ui.selectable_label(app.sidebar_tab == SidebarTab::Settings, st_label)
                        });
                        st_resp.inner.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                "Settings Tab",
                            )
                        });
                        if st_resp.inner.clicked() {
                            app.sidebar_tab = SidebarTab::Settings;
                        }
                    });
                });
                ui.add_space(2.0);

                match app.sidebar_tab {
                    SidebarTab::Workspace => {
                        draw_workspace_sidebar_tab(app, &i18n, ui);
                    }
                    SidebarTab::Settings => {
                        draw_settings_sidebar_tab(app, &i18n, ctx, ui);
                    }
                }
            });
        });
}

fn draw_workspace_sidebar_tab(app: &mut RnoteApp, i18n: &I18n, ui: &mut egui::Ui) {
    let dir_name = app
        .workspace_dir
        .as_ref()
        .and_then(|p| p.file_name().and_then(|n| n.to_str()))
        .unwrap_or("Workspace")
        .to_owned();
    let dir_path = app.workspace_dir.as_ref().map_or_else(
        || i18n.tr("No folder selected").to_owned(),
        |p| p.display().to_string(),
    );

    sidebar_card(ui, app.dark_mode, i18n.tr("Workspace Directory"), |ui| {
        ui.label(egui::RichText::new(dir_name).strong().size(12.5));
        ui.label(
            egui::RichText::new(dir_path)
                .size(10.0)
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(i18n.tr("Open Folder…")).clicked() {
                app.request_file_action(FileDialogRequest::SelectWorkspaceFolder);
            }
            if ui.button(i18n.tr("Refresh")).clicked() {
                app.refresh_workspace_files();
            }
        });
    });

    ui.add_space(8.0);

    sidebar_card(ui, app.dark_mode, i18n.tr("Notebooks & PDFs"), |ui| {
        if app.workspace_files.is_empty() {
            ui.label(
                egui::RichText::new(
                    i18n.tr("No .inkbook, .rnote, or .pdf files found in this folder."),
                )
                .size(11.0)
                .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(4.0);
            if ui.button(i18n.tr("Open Document…")).clicked() {
                app.request_file_action(FileDialogRequest::OpenDocument);
            }
        } else {
            let mut clicked_path = None;
            for path in &app.workspace_files {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Untitled");
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_uppercase();
                let is_active = app.active_file_path.as_ref() == Some(path);
                if ui
                    .selectable_label(is_active, format!("[{ext}] {name}"))
                    .clicked()
                {
                    clicked_path = Some(path.clone());
                }
            }
            if let Some(path) = clicked_path {
                app.request_file_action(FileDialogRequest::OpenPath(path));
            }
        }
    });
}

fn draw_settings_sidebar_tab(
    app: &mut RnoteApp,
    i18n: &I18n,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
) {
    sidebar_card(ui, app.dark_mode, i18n.tr("Page Format"), |ui| {
        let cur_format = app.document.paper.page_format;
        let cur_orient = app.document.paper.orientation;
        let (pw, ph) = cur_format.size_px(cur_orient);
        ui.horizontal(|ui| {
            ui.label(i18n.tr("Format"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{pw:.0} × {ph:.0} px"))
                        .size(10.0)
                        .color(ui.visuals().weak_text_color()),
                );
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let presets = [
                PageFormat::A4,
                PageFormat::A3,
                PageFormat::A5,
                PageFormat::A6,
                PageFormat::A2,
                PageFormat::UsLetter,
                PageFormat::UsLegal,
                PageFormat::Custom {
                    width: app.custom_format_width,
                    height: app.custom_format_height,
                },
            ];
            for fmt in presets {
                let selected = std::mem::discriminant(&cur_format) == std::mem::discriminant(&fmt);
                let label = match fmt {
                    PageFormat::UsLetter => tr_compact(i18n, "US Letter", "US letter"),
                    PageFormat::UsLegal => tr_compact(i18n, "US Legal", "US legal"),
                    PageFormat::Custom { .. } => i18n.tr("Custom"),
                    _ => fmt.label(),
                };
                if ui.selectable_label(selected, label).clicked() {
                    app.document.paper.apply_format(fmt, cur_orient);
                }
            }
        });

        ui.horizontal(|ui| {
            if ui
                .selectable_label(cur_orient == PageOrientation::Portrait, i18n.tr("Portrait"))
                .clicked()
            {
                app.document
                    .paper
                    .apply_format(cur_format, PageOrientation::Portrait);
            }
            if ui
                .selectable_label(
                    cur_orient == PageOrientation::Landscape,
                    i18n.tr("Landscape"),
                )
                .clicked()
            {
                app.document
                    .paper
                    .apply_format(cur_format, PageOrientation::Landscape);
            }
        });

        if matches!(app.document.paper.page_format, PageFormat::Custom { .. }) {
            ui.horizontal(|ui| {
                ui.label("W:");
                let w_chg = ui
                    .add(egui::DragValue::new(&mut app.custom_format_width).range(200.0..=4000.0))
                    .changed();
                ui.label("H:");
                let h_chg = ui
                    .add(egui::DragValue::new(&mut app.custom_format_height).range(200.0..=4000.0))
                    .changed();
                if w_chg || h_chg {
                    app.document.paper.apply_format(
                        PageFormat::Custom {
                            width: app.custom_format_width,
                            height: app.custom_format_height,
                        },
                        cur_orient,
                    );
                }
            });
        }

        ui.checkbox(
            &mut app.document.paper.show_format_borders,
            i18n.tr("Show Format Borders"),
        );
    });

    ui.add_space(2.0);

    sidebar_card(ui, app.dark_mode, i18n.tr("Document"), |ui| {
        ui.label(i18n.tr("Document Layout"));
        let cur_kind = app.document.paper.layout.kind();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (kind, en_label, msgid) in [
                (LayoutKind::SemiInfinite, "Semi-Infinite", "Semi Infinite"),
                (
                    LayoutKind::ContinuousVertical,
                    "Continuous",
                    "Continuous Vertical",
                ),
                (LayoutKind::FixedSize, "Fixed Size", "Fixed Size"),
                (LayoutKind::Infinite, "Infinite", "Infinite"),
            ] {
                if ui
                    .selectable_label(cur_kind == kind, tr_compact(i18n, en_label, msgid))
                    .clicked()
                {
                    app.document.paper.apply_layout(kind);
                }
            }
        });

        ui.label(i18n.tr("Pattern"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (style, en_label, msgid) in [
                (GridStyle::Square, "Grid", "Grid"),
                (GridStyle::Dots, "Dots", "Dots"),
                (GridStyle::Lined, "Lines", "Lines"),
                (GridStyle::IsometricGrid, "IsoGrid", "Isometric Grid"),
                (GridStyle::IsometricDots, "IsoDots", "Isometric Dots"),
                (GridStyle::None, "None", "None"),
            ] {
                ui.selectable_value(
                    &mut app.document.paper.grid_style,
                    style,
                    tr_compact(i18n, en_label, msgid),
                );
            }
        });
        ui.label(format!(
            "{}: {:.0} px",
            i18n.tr("Grid Spacing"),
            app.document.paper.grid_spacing
        ));
        ui.spacing_mut().slider_width = 204.0;
        ui.add(
            egui::Slider::new(&mut app.document.paper.grid_spacing, 16.0..=64.0).show_value(false),
        );
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut app.show_origin_indicator,
                tr_compact(i18n, "Origin ×", "Show Origin Indicator"),
            );
            if ui.button(i18n.tr("Invert Colors")).clicked() {
                app.invert_color_brightness();
            }
        });
    });

    ui.add_space(2.0);

    sidebar_card(ui, app.dark_mode, i18n.tr("Workspace & Input"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(i18n.tr("Language"));
            let mut next_locale: Option<&'static str> = None;
            egui::ComboBox::from_id_salt("rnote_language_combo")
                .width(118.0)
                .selected_text(i18n.locale_display_name())
                .show_ui(ui, |ui| {
                    for &(code, name, _) in BUNDLED_LOCALES {
                        if ui.selectable_label(i18n.locale() == code, name).clicked() {
                            next_locale = Some(code);
                        }
                    }
                });
            if let Some(code) = next_locale {
                app.set_locale(code);
            }
        });
        ui.checkbox(
            &mut app.right_handed_palette_on_right,
            i18n.tr("Right-handed Tools"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut app.input.touch_drawing,
                tr_compact(i18n, "Touch Draw", "Draw With _Touch Input"),
            );
            ui.checkbox(
                &mut app.input.block_pinch_zoom,
                tr_compact(i18n, "No Pinch", "Block Pinch to _Zoom"),
            );
        });
        ui.label(i18n.tr("Secondary Button"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (action, msgid) in [
                (SecondaryButtonAction::Eraser, "Eraser"),
                (SecondaryButtonAction::Pan, "Move"),
                (SecondaryButtonAction::None, "None"),
            ] {
                ui.selectable_value(&mut app.secondary_button_action, action, i18n.tr(msgid));
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n.tr("Origin (0,0)")).clicked() {
                app.return_to_origin();
            }
            if ui.button(i18n.tr("Clear Doc")).clicked() {
                app.clear_document();
            }
        });
    });

    if !app.pdf_doc.pages.is_empty() {
        ui.add_space(2.0);
        sidebar_card(ui, app.dark_mode, i18n.tr("PDF Textbook"), |ui| {
            let center_world = app.transform.screen_to_world(ctx.screen_rect().center());
            let current = app.pdf_doc.page_at_y(center_world.y).unwrap_or(0);
            ui.horizontal(|ui| {
                if ui.button("<").clicked() && current > 0 {
                    app.jump_to_pdf_page(current - 1, ctx.screen_rect().size());
                }
                ui.label(format!(
                    "{} {} / {}",
                    i18n.tr("Page"),
                    current + 1,
                    app.pdf_doc.pages.len()
                ));
                if ui.button(">").clicked() && current + 1 < app.pdf_doc.pages.len() {
                    app.jump_to_pdf_page(current + 1, ctx.screen_rect().size());
                }
            });
        });
    }
}

fn sidebar_card(
    ui: &mut egui::Ui,
    dark_mode: bool,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.label(egui::RichText::new(title).strong().size(12.0));
    egui::Frame::NONE
        .fill(if dark_mode {
            egui::Color32::from_rgb(46, 46, 54)
        } else {
            egui::Color32::from_rgb(241, 242, 246)
        })
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(210.0);
            ui.set_max_width(210.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            add_contents(ui);
        });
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
                    let stroke_btn = ui
                        .add(
                            egui::Button::image(nib)
                                .fill(active_c32)
                                .selected(!app.editing_fill_color)
                                .min_size(egui::vec2(26.0, 26.0))
                                .corner_radius(egui::CornerRadius::same(13)),
                        )
                        .on_hover_text("Select Stroke Color Target");
                    stroke_btn.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Stroke Color Target",
                        )
                    });
                    if stroke_btn.clicked() {
                        app.editing_fill_color = false;
                    }

                    let fill_bg = app
                        .active_fill_color
                        .map_or(egui::Color32::TRANSPARENT, to_egui_color);
                    let fill_tint = match app.active_fill_color {
                        Some(c) => {
                            let c32 = to_egui_color(c);
                            let fl = f32::from(c32.r()) * 0.299
                                + f32::from(c32.g()) * 0.587
                                + f32::from(c32.b()) * 0.114;
                            if fl > 140.0 {
                                egui::Color32::BLACK
                            } else {
                                egui::Color32::WHITE
                            }
                        }
                        None => ui.visuals().text_color(),
                    };
                    let fill_icon = egui::Image::new(Icon::FillColor.source())
                        .fit_to_exact_size(egui::vec2(15.0, 15.0))
                        .tint(fill_tint);
                    let fill_btn = ui
                        .add(
                            egui::Button::image(fill_icon)
                                .fill(fill_bg)
                                .selected(app.editing_fill_color)
                                .min_size(egui::vec2(26.0, 26.0))
                                .corner_radius(egui::CornerRadius::same(13)),
                        )
                        .on_hover_text("Toggle / Select Shape Fill Color");
                    fill_btn.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Fill Color Target",
                        )
                    });
                    if fill_btn.clicked() {
                        app.editing_fill_color = !app.editing_fill_color;
                        if app.editing_fill_color && app.active_fill_color.is_none() {
                            app.active_fill_color = Some(Color::new(
                                app.active_color.r,
                                app.active_color.g,
                                app.active_color.b,
                                0.25,
                            ));
                        }
                    }

                    ui.separator();

                    let current_target = if app.editing_fill_color {
                        app.active_fill_color
                    } else {
                        Some(app.active_color)
                    };
                    for swatch in RNOTE_SWATCHES {
                        let c32 = to_egui_color(swatch);
                        let is_selected = current_target == Some(swatch);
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
                            if app.editing_fill_color {
                                app.active_fill_color = Some(swatch);
                            } else if !app.selected_strokes.is_empty() {
                                app.document.recolor_strokes(&app.selected_strokes, swatch);
                            } else {
                                app.active_color = swatch;
                            }
                        }
                    }

                    let wheel = egui::Image::new(Icon::ColorWheel.source())
                        .fit_to_exact_size(egui::vec2(16.0, 16.0))
                        .tint(ui.visuals().text_color());
                    let wheel_resp = ui
                        .add(
                            egui::Button::image(wheel)
                                .selected(app.color_wheel_open)
                                .min_size(egui::vec2(24.0, 24.0))
                                .corner_radius(egui::CornerRadius::same(6)),
                        )
                        .on_hover_text("Custom RGBA Color Picker");
                    wheel_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Custom Color Picker",
                        )
                    });
                    if wheel_resp.clicked() {
                        app.color_wheel_open = !app.color_wheel_open;
                    }
                });
            });
        });

    if app.color_wheel_open {
        let popup_pos = egui::pos2(canvas_rect.center().x, canvas_rect.min.y + 60.0);
        egui::Area::new(egui::Id::new("rnote_custom_color_popover"))
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(popup_pos)
            .show(ctx, |ui| {
                floating_pill_frame(ui.style(), app.dark_mode).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut app.editing_fill_color, false, "Stroke");
                            ui.selectable_value(&mut app.editing_fill_color, true, "Fill");
                            if ui.small_button("No Fill").clicked() {
                                app.active_fill_color = None;
                            }
                            if ui.small_button("Done").clicked() {
                                app.color_wheel_open = false;
                            }
                        });
                        ui.add_space(4.0);
                        let mut c32 = to_egui_color(if app.editing_fill_color {
                            app.active_fill_color.unwrap_or(Color::HIGHLIGHTER_YELLOW)
                        } else {
                            app.active_color
                        });
                        if egui::color_picker::color_picker_color32(
                            ui,
                            &mut c32,
                            egui::color_picker::Alpha::OnlyBlend,
                        ) {
                            let converted = from_egui_color(c32);
                            if app.editing_fill_color {
                                app.active_fill_color = Some(converted);
                            } else {
                                app.active_color = converted;
                            }
                        }
                    });
                });
            });
    }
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
                                matches!(
                                    app.active_preset,
                                    BrushPreset::FountainPen | BrushPreset::Fineliner
                                ),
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
                            if icon_button(
                                ui,
                                Icon::BrushTextured,
                                app.active_preset == BrushPreset::Textured,
                                "Textured Brush",
                            )
                            .clicked()
                            {
                                app.active_preset = BrushPreset::Textured;
                                if app.active_color == Color::HIGHLIGHTER_YELLOW {
                                    app.active_color = Color::BLACK;
                                }
                                app.active_width = 5.0;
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
                        ActiveTool::Typewriter => {
                            if icon_button(ui, Icon::Plus, false, "Increase Font Size").clicked() {
                                app.typewriter_font_size =
                                    (app.typewriter_font_size + 2.0).min(96.0);
                            }
                            ui.allocate_ui_with_layout(
                                egui::vec2(28.0, 18.0),
                                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.0}",
                                            app.typewriter_font_size
                                        ))
                                        .size(11.0),
                                    );
                                },
                            );
                            if icon_button(ui, Icon::Minus, false, "Decrease Font Size").clicked() {
                                app.typewriter_font_size =
                                    (app.typewriter_font_size - 2.0).max(10.0);
                            }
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
                            ui.separator();
                            draw_eraser_size_stepper_and_dots(app, ui);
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
                        ActiveTool::Tools(mode) => {
                            for (tool_mode, icon, tip) in [
                                (
                                    ToolMode::VerticalSpace,
                                    Icon::ToolsVerticalSpace,
                                    "Vertical Space Tool",
                                ),
                                (ToolMode::Zoom, Icon::ToolsZoom, "Zoom Box Tool"),
                                (ToolMode::Laser, Icon::ToolsLaser, "Laser Pointer"),
                            ] {
                                if icon_button(ui, icon, mode == tool_mode, tip).clicked() {
                                    app.input.active_tool = ActiveTool::Tools(tool_mode);
                                }
                            }
                        }
                    }
                });
            });
        });
}

fn draw_eraser_size_stepper_and_dots(app: &mut RnoteApp, ui: &mut egui::Ui) {
    if icon_button(ui, Icon::Plus, false, "Increase Eraser Size").clicked() {
        app.eraser_width = (app.eraser_width + 4.0).min(64.0);
    }
    ui.allocate_ui_with_layout(
        egui::vec2(28.0, 18.0),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.label(egui::RichText::new(format!("{:.0}", app.eraser_width)).size(11.0));
        },
    );
    if icon_button(ui, Icon::Minus, false, "Decrease Eraser Size").clicked() {
        app.eraser_width = (app.eraser_width - 4.0).max(4.0);
    }
    ui.separator();

    for (preset_w, dot_r) in [(8.0_f32, 3.0_f32), (14.0, 4.8), (28.0, 7.0)] {
        let is_selected = (app.eraser_width - preset_w).abs() < 2.5;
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
            app.eraser_width = preset_w;
        }
    }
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
    let i18n = app.i18n.clone();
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
                        i18n.tr("Brush"),
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Pen;
                    }
                    if icon_button(
                        ui,
                        Icon::PenShaper,
                        matches!(app.input.active_tool, ActiveTool::Shape(_)),
                        i18n.tr("Shaper"),
                    )
                    .clicked()
                        && !matches!(app.input.active_tool, ActiveTool::Shape(_))
                    {
                        app.input.active_tool = ActiveTool::Shape(ShapeToolMode::Rectangle);
                    }
                    if icon_button(
                        ui,
                        Icon::PenTypewriter,
                        app.input.active_tool == ActiveTool::Typewriter,
                        i18n.tr("Typewriter"),
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Typewriter;
                    }
                    if icon_button(
                        ui,
                        Icon::PenEraser,
                        app.input.active_tool == ActiveTool::Eraser,
                        i18n.tr("Eraser"),
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Eraser;
                    }
                    if icon_button(
                        ui,
                        Icon::PenSelector,
                        app.input.active_tool == ActiveTool::Lasso,
                        i18n.tr("Selector"),
                    )
                    .clicked()
                    {
                        app.input.active_tool = ActiveTool::Lasso;
                    }
                    if icon_button(
                        ui,
                        Icon::PenTools,
                        matches!(app.input.active_tool, ActiveTool::Tools(_)),
                        i18n.tr("Tools"),
                    )
                    .clicked()
                        && !matches!(app.input.active_tool, ActiveTool::Tools(_))
                    {
                        app.input.active_tool = ActiveTool::Tools(ToolMode::VerticalSpace);
                    }

                    ui.separator();

                    if icon_button(ui, Icon::Undo, false, i18n.tr("Undo")).clicked() {
                        app.document.undo();
                        app.selected_strokes.clear();
                    }
                    if icon_button(ui, Icon::Redo, false, i18n.tr("Redo")).clicked() {
                        app.document.redo();
                        app.selected_strokes.clear();
                    }
                });
            });
        });
}
