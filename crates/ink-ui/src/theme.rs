//! Libadwaita / Rnote-inspired `egui` theme, headerbar, and floating overlay pill styling.

use eframe::egui;
use ink_core::Color;

/// Standard Rnote Adwaita color palette swatches.
pub const RNOTE_SWATCHES: [Color; 8] = [
    Color::new(0.0, 0.0, 0.0, 1.0),    // Black
    Color::new(1.0, 1.0, 1.0, 1.0),    // White
    Color::new(0.60, 0.76, 0.95, 1.0), // Sky Blue
    Color::new(0.11, 0.44, 0.85, 1.0), // Royal Blue
    Color::new(0.18, 0.76, 0.49, 1.0), // Emerald
    Color::new(0.96, 0.76, 0.07, 1.0), // Amber Yellow
    Color::new(0.90, 0.38, 0.0, 1.0),  // Orange
    Color::new(0.75, 0.11, 0.16, 1.0), // Crimson
];

/// Converts an `ink_core::Color` into an `egui::Color32`.
#[must_use]
pub fn to_egui_color(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Converts an `egui::Color32` into an `ink_core::Color`.
#[must_use]
pub fn from_egui_color(c: egui::Color32) -> Color {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Color::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        f32::from(a) / 255.0,
    )
}

/// Applies clean Libadwaita-inspired light or dark visuals to the `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    let mut visuals = if dark_mode {
        let mut v = egui::Visuals::dark();
        v.panel_fill = egui::Color32::from_rgb(36, 36, 40);
        v.window_fill = egui::Color32::from_rgb(44, 44, 50);
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(54, 54, 62);
        v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(68, 68, 78);
        v.selection.bg_fill = egui::Color32::from_rgb(53, 132, 228);
        v
    } else {
        let mut v = egui::Visuals::light();
        v.panel_fill = egui::Color32::from_rgb(250, 250, 252);
        v.window_fill = egui::Color32::from_rgb(255, 255, 255);
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(240, 241, 244);
        v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(228, 230, 235);
        v.selection.bg_fill = egui::Color32::from_rgb(218, 233, 250);
        v.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(53, 132, 228));
        v
    };
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(7);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(7);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(7);
    ctx.set_visuals(visuals);
}

/// Returns Rnote's floating overlay toolbar `egui::Frame` (`overlay_toolbar` style).
pub fn floating_pill_frame(style: &egui::Style, dark_mode: bool) -> egui::Frame {
    let fill = if dark_mode {
        egui::Color32::from_rgba_unmultiplied(46, 46, 52, 245)
    } else {
        egui::Color32::from_rgba_unmultiplied(252, 252, 253, 248)
    };
    let border = if dark_mode {
        egui::Color32::from_gray(72)
    } else {
        egui::Color32::from_gray(214)
    };
    egui::Frame::NONE
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: egui::Color32::from_black_alpha(if dark_mode { 110 } else { 36 }),
        })
        .multiply_with_opacity(style.visuals.window_fill.a() as f32 / 255.0)
}
