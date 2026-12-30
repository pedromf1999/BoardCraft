//! The colours and shapes of the window around the board.

use std::sync::{PoisonError, RwLock};

use board_core::board::Color;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, vec2,
};

use crate::settings::{Settings, Theme as Kind};

/// The colours of everything but the board. The rest of the program asks for
/// them with the functions below, so that they can change while it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    accent: Color32,
    panel: Color32,
    edge: Color32,
    ink: Color32,
    faint: Color32,
    /// Words that stand out more than the others.
    strong: Color32,
    /// Buttons: as they are, under the mouse, pressed, and with a menu open.
    resting: Color32,
    hovered: Color32,
    active: Color32,
    open: Color32,
    /// Behind what is written in a field.
    deep: Color32,
    is_light: bool,
}

const DARK: Theme = Theme {
    accent: Color32::from_rgb(74, 158, 255),
    panel: Color32::from_rgb(36, 38, 42),
    edge: Color32::from_rgb(62, 65, 71),
    ink: Color32::from_rgb(228, 230, 233),
    faint: Color32::from_rgb(150, 154, 161),
    strong: Color32::WHITE,
    resting: Color32::from_rgb(52, 55, 60),
    hovered: Color32::from_rgb(66, 70, 77),
    active: Color32::from_rgb(80, 85, 94),
    open: Color32::from_rgb(60, 64, 70),
    deep: Color32::from_rgb(25, 26, 29),
    is_light: false,
};

const LIGHT: Theme = Theme {
    accent: Color32::from_rgb(38, 122, 230),
    panel: Color32::from_rgb(250, 250, 251),
    edge: Color32::from_rgb(209, 212, 217),
    ink: Color32::from_rgb(38, 41, 46),
    faint: Color32::from_rgb(101, 106, 114),
    strong: Color32::BLACK,
    resting: Color32::from_rgb(232, 234, 237),
    hovered: Color32::from_rgb(219, 222, 227),
    active: Color32::from_rgb(203, 207, 214),
    open: Color32::from_rgb(224, 227, 231),
    deep: Color32::from_rgb(237, 239, 242),
    is_light: true,
};

/// The one in use.
static NOW: RwLock<Theme> = RwLock::new(DARK);

fn now() -> Theme {
    *NOW.read().unwrap_or_else(PoisonError::into_inner)
}

/// What is chosen, in use or on.
pub fn accent() -> Color32 {
    now().accent
}

/// Behind bars and panels.
pub fn panel() -> Color32 {
    now().panel
}

pub fn edge() -> Color32 {
    now().edge
}

/// Words and icons.
pub fn ink() -> Color32 {
    now().ink
}

pub fn faint() -> Color32 {
    now().faint
}

pub fn strong() -> Color32 {
    now().strong
}

pub fn deep() -> Color32 {
    now().deep
}

pub fn warning() -> Color32 {
    if now().is_light {
        Color32::from_rgb(148, 92, 0)
    } else {
        Color32::from_rgb(242, 201, 76)
    }
}

/// A little lighter than what is under it, or darker in a light theme.
pub fn tint(opacity: u8) -> Color32 {
    if now().is_light {
        Color32::from_black_alpha(opacity)
    } else {
        Color32::from_white_alpha(opacity)
    }
}

/// Part of the way from the panels to the words.
pub fn shade(part: f32) -> Color32 {
    let now = now();
    mix(now.panel, now.ink, part)
}

fn mix(from: Color32, to: Color32, part: f32) -> Color32 {
    let one = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part).round() as u8;
    Color32::from_rgb(
        one(from.r(), to.r()),
        one(from.g(), to.g()),
        one(from.b(), to.b()),
    )
}

impl Theme {
    pub fn of(settings: &Settings) -> Self {
        match settings.theme {
            Kind::Dark => DARK,
            Kind::Light => LIGHT,
            Kind::Custom => Self::custom(settings.custom_colors()),
        }
    }

    /// Everything else follows from three colours. Words that could not be
    /// read on the panels are black or white instead.
    fn custom([panel, ink, accent]: [Color; 3]) -> Self {
        let solid = |Color([r, g, b, _]): Color| Color32::from_rgb(r, g, b);
        let strong = panel.ink();
        let ink = if ink.contrast(panel) < 3.0 {
            strong
        } else {
            ink
        };
        let [panel, ink, accent, strong] = [panel, ink, accent, strong].map(solid);
        let is_light = strong == Color32::BLACK;
        Self {
            accent,
            panel,
            edge: mix(panel, ink, 0.14),
            ink,
            faint: mix(panel, ink, 0.62),
            strong,
            resting: mix(panel, ink, 0.085),
            hovered: mix(panel, ink, 0.155),
            active: mix(panel, ink, 0.23),
            open: mix(panel, ink, 0.125),
            deep: if is_light {
                mix(panel, ink, 0.06)
            } else {
                mix(panel, Color32::BLACK, 0.35)
            },
            is_light,
        }
    }

    /// The three colours to begin a theme of one's own from.
    pub fn main_colors(kind: Kind) -> [Color; 3] {
        let theme = if kind == Kind::Light { LIGHT } else { DARK };
        [theme.panel, theme.ink, theme.accent].map(|color| {
            let [r, g, b, a] = color.to_array();
            Color([r, g, b, a])
        })
    }

    /// Uses it from now on.
    pub fn show(self, ctx: &egui::Context) {
        *NOW.write().unwrap_or_else(PoisonError::into_inner) = self;
        // The bar with the name of the window goes with it.
        ctx.set_theme(if self.is_light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        });
        ctx.all_styles_mut(|style| style.visuals = self.visuals());
    }

    fn visuals(&self) -> egui::Visuals {
        let (mut visuals, shadow) = if self.is_light {
            (egui::Visuals::light(), 45)
        } else {
            (egui::Visuals::dark(), 110)
        };
        visuals.panel_fill = self.panel;
        visuals.window_fill = self.panel;
        visuals.window_stroke = Stroke::new(1.0, self.edge);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.window_shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(shadow),
        };
        visuals.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(shadow - 10),
        };
        visuals.extreme_bg_color = self.deep;
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.45);
        visuals.selection.stroke = Stroke::new(1.0, self.strong);
        visuals.hyperlink_color = self.accent;
        let radius = CornerRadius::same(6);
        let widgets = &mut visuals.widgets;
        for (widget, fill, ink) in [
            (&mut widgets.noninteractive, self.panel, self.ink),
            (&mut widgets.inactive, self.resting, self.ink),
            (&mut widgets.hovered, self.hovered, self.strong),
            (&mut widgets.active, self.active, self.strong),
            (&mut widgets.open, self.open, self.strong),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.fg_stroke = Stroke::new(1.0, ink);
            widget.bg_stroke = Stroke::NONE;
            widget.corner_radius = radius;
            widget.expansion = 0.0;
        }
        if self.is_light {
            // Empty boxes to tick would hardly be seen.
            widgets.inactive.bg_fill = mix(self.panel, self.ink, 0.2);
        }
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.edge);
        visuals
    }
}

/// The shapes and sizes, which are the same in every theme.
pub fn apply(ctx: &egui::Context) {
    // Ctrl and + zoom the board; the interface has a size in the settings.
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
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
/// Over what is not spoken of now.
pub fn veil(part: f32) -> Color32 {
    Color32::from_black_alpha((part.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn floating() -> egui::Frame {
    egui::Frame::new()
        .fill(panel())
        .stroke(Stroke::new(1.0, edge()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(5))
        .shadow(Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(if now().is_light { 40 } else { 90 }),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_can_be_read_in_every_theme() {
        let color = |color: Color32| {
            let [r, g, b, a] = color.to_array();
            Color([r, g, b, a])
        };
        let mine = |panel, ink| Theme::custom([panel, ink, Color([74, 158, 255, 255])]);
        let gray = |v| Color([v, v, v, 255]);
        for theme in [
            DARK,
            LIGHT,
            mine(Color([20, 40, 90, 255]), Color([240, 220, 180, 255])),
            // Words in the colour of the panels.
            mine(gray(128), gray(128)),
            mine(gray(255), gray(250)),
        ] {
            let on = |ink, behind| color(ink).contrast(color(behind));
            assert!(on(theme.ink, theme.panel) >= 3.0, "{theme:?}");
            assert!(on(theme.faint, theme.panel) >= 2.0, "{theme:?}");
            for behind in [theme.hovered, theme.active, theme.open] {
                assert!(on(theme.strong, behind) >= 3.0, "{theme:?}");
            }
            assert!(on(theme.ink, theme.resting) >= 2.5, "{theme:?}");
        }
        assert!(mine(gray(255), gray(0)).is_light);
    }
}
