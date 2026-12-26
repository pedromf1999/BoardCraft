//! The colours and shapes of the window around the board.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, vec2,
};

pub const ACCENT: Color32 = Color32::from_rgb(74, 158, 255);
pub const PANEL: Color32 = Color32::from_rgb(36, 38, 42);
pub const EDGE: Color32 = Color32::from_rgb(62, 65, 71);
pub const INK: Color32 = Color32::from_rgb(228, 230, 233);
pub const FAINT: Color32 = Color32::from_rgb(150, 154, 161);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    // Ctrl and + zoom the board; the interface has a size in the settings.
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, EDGE);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.window_shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        };
        visuals.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(100),
        };
        visuals.extreme_bg_color = Color32::from_rgb(25, 26, 29);
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.hyperlink_color = ACCENT;
        let radius = CornerRadius::same(6);
        for (widget, fill, ink) in [
            (&mut visuals.widgets.noninteractive, PANEL, INK),
            (
                &mut visuals.widgets.inactive,
                Color32::from_rgb(52, 55, 60),
                INK,
            ),
            (
                &mut visuals.widgets.hovered,
                Color32::from_rgb(66, 70, 77),
                Color32::WHITE,
            ),
            (
                &mut visuals.widgets.active,
                Color32::from_rgb(80, 85, 94),
                Color32::WHITE,
            ),
            (
                &mut visuals.widgets.open,
                Color32::from_rgb(60, 64, 70),
                Color32::WHITE,
            ),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.fg_stroke = Stroke::new(1.0, ink);
            widget.bg_stroke = Stroke::NONE;
            widget.corner_radius = radius;
            widget.expansion = 0.0;
        }
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(9.0, 4.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.window_margin = Margin::same(14);
        let family = FontFamily::Proportional;
        for (kind, size) in [
            (TextStyle::Small, 11.0),
            (TextStyle::Body, 13.5),
            (TextStyle::Button, 13.5),
            (TextStyle::Heading, 18.0),
        ] {
            style
                .text_styles
                .insert(kind, FontId::new(size, family.clone()));
        }
    });
}

/// Everything that is pressed, larger for fingers or as usual.
pub fn set_large(ctx: &egui::Context, is_large: bool) {
    ctx.all_styles_mut(|style| {
        let usual = egui::Spacing::default();
        let spacing = &mut style.spacing;
        if is_large {
            spacing.interact_size = vec2(48.0, 34.0);
            spacing.icon_width = 22.0;
            spacing.icon_width_inner = 13.0;
            spacing.button_padding = vec2(12.0, 8.0);
            spacing.slider_rail_height = 12.0;
        } else {
            spacing.interact_size = usual.interact_size;
            spacing.icon_width = usual.icon_width;
            spacing.icon_width_inner = usual.icon_width_inner;
            spacing.button_padding = vec2(9.0, 4.0);
            spacing.slider_rail_height = usual.slider_rail_height;
        }
    });
}

/// The box of bars and panels that float over the board.
pub fn floating() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, EDGE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(5))
        .shadow(Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(90),
        })
}
