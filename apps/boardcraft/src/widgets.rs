//! Small pieces that bars and panels are made of.

use board_core::board::Color;
use eframe::egui::{
    self, Color32, CornerRadius, Popup, PopupCloseBehavior, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2, vec2,
};

use crate::canvas::color32;
use crate::icons::{self, Icon};
use crate::language::tl;
use crate::theme::{ACCENT, EDGE, FAINT, INK};

/// How large a button with an icon is.
pub fn button_side(ui: &Ui) -> f32 {
    let is_large = ui.spacing().interact_size.y > 30.0;
    if is_large { 38.0 } else { 28.0 }
}

/// The colours that are always offered.
const PALETTE: [Color; 18] = [
    Color([255, 255, 255, 255]),
    Color([190, 190, 190, 255]),
    Color([120, 120, 120, 255]),
    Color([52, 52, 52, 255]),
    Color([30, 30, 30, 255]),
    Color([0, 0, 0, 255]),
    Color([235, 87, 87, 255]),
    Color([242, 153, 74, 255]),
    Color([242, 201, 76, 255]),
    Color([111, 207, 125, 255]),
    Color([47, 158, 143, 255]),
    Color([74, 144, 226, 255]),
    Color([120, 50, 50, 255]),
    Color([128, 82, 38, 255]),
    Color([117, 98, 32, 255]),
    Color([45, 96, 58, 255]),
    Color([35, 66, 110, 255]),
    Color([92, 58, 122, 255]),
];

pub fn icon_button(ui: &mut Ui, icon: Icon, is_on: bool, hint: &str) -> Response {
    let (area, response) = ui.allocate_exact_size(Vec2::splat(button_side(ui)), Sense::click());
    let is_enabled = ui.is_enabled();
    let fill = if is_on {
        ACCENT.gamma_multiply(0.45)
    } else if response.hovered() && is_enabled {
        Color32::from_white_alpha(22)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(area, 6.0, fill);
    if response.has_focus() {
        let ring = Stroke::new(1.5, ACCENT);
        ui.painter()
            .rect_stroke(area, 6.0, ring, StrokeKind::Inside);
    }
    let color = if is_enabled {
        INK
    } else {
        FAINT.gamma_multiply(0.5)
    };
    icons::draw(icon, ui.painter(), area.shrink(area.width() * 0.125), color);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, is_enabled, is_on, hint));
    response.on_hover_text(hint)
}

/// A button with an icon and its name, for what should be found at once.
pub fn named_button(ui: &mut Ui, icon: Icon, name: &str, hint: &str) -> Response {
    let side = button_side(ui);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui.painter().layout_no_wrap(name.to_owned(), font, INK);
    let size = vec2(side + words.size().x + 8.0, side);
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() {
        let fill = Color32::from_white_alpha(22);
        ui.painter().rect_filled(area, 6.0, fill);
    }
    if response.has_focus() {
        let ring = Stroke::new(1.5, ACCENT);
        ui.painter()
            .rect_stroke(area, 6.0, ring, StrokeKind::Inside);
    }
    let picture = Rect::from_min_size(area.min, Vec2::splat(side));
    icons::draw(icon, ui.painter(), picture.shrink(side * 0.125), INK);
    let at = egui::pos2(picture.right(), area.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, INK);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response.on_hover_text(hint)
}

/// A thin line between groups of buttons, whichever way they go.
pub fn divider(ui: &mut Ui) {
    let is_row = ui.layout().is_horizontal();
    let size = if is_row {
        vec2(5.0, 20.0)
    } else {
        vec2(20.0, 5.0)
    };
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let line = Stroke::new(1.0, EDGE);
    if is_row {
        ui.painter().vline(area.center().x, area.y_range(), line);
    } else {
        ui.painter().hline(area.x_range(), area.center().y, line);
    }
}

fn swatch(ui: &mut Ui, color: Option<Color>, side: f32) -> Response {
    let (area, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let painter = ui.painter();
    let inside = area.shrink(2.0);
    let radius = CornerRadius::same(4);
    match color {
        Some(color) => {
            painter.rect_filled(inside, radius, color32(color));
        }
        None => {
            let cross = Stroke::new(1.5, Color32::from_rgb(235, 87, 87));
            painter.line_segment([inside.left_bottom(), inside.right_top()], cross);
        }
    }
    let edge = if response.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(110)
    };
    painter.rect_stroke(inside, radius, Stroke::new(1.0, edge), StrokeKind::Inside);
    response
}

/// What was chosen in a colour menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picked {
    Color(Color),
    /// No colour, or the usual one.
    None,
}

/// A button that shows a colour and opens a menu to choose another one.
/// `without` is what choosing none is called, when that is possible.
pub fn color_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    now: Option<Color>,
    recent: &[Color],
    hint: &str,
    without: Option<&str>,
) -> Option<Picked> {
    let response = match icon {
        Some(icon) => {
            let response = icon_button(ui, icon, false, hint);
            let area = response.rect;
            let bar = Rect::from_min_max(
                egui::pos2(area.left() + 6.0, area.bottom() - 5.0),
                egui::pos2(area.right() - 6.0, area.bottom() - 2.0),
            );
            if let Some(now) = now {
                ui.painter().rect_filled(bar, 1.5, color32(now));
            }
            response
        }
        None => swatch(ui, now, button_side(ui) - 2.0).on_hover_text(hint),
    };
    let mut picked = None;
    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            picked = color_menu(ui, now, recent, without);
        });
    picked
}

pub fn color_menu(
    ui: &mut Ui,
    now: Option<Color>,
    recent: &[Color],
    without: Option<&str>,
) -> Option<Picked> {
    let mut picked = None;
    ui.spacing_mut().item_spacing = Vec2::splat(3.0);
    let mut row = |ui: &mut Ui, colors: &[Color]| {
        ui.horizontal(|ui| {
            for color in colors {
                let hint = color.to_hex();
                if swatch(ui, Some(*color), 26.0).on_hover_text(hint).clicked() {
                    picked = Some(Picked::Color(*color));
                }
            }
        });
    };
    for colors in PALETTE.chunks(6) {
        row(ui, colors);
    }
    if !recent.is_empty() {
        ui.label(RichText::new(tl("Used before")).small().color(FAINT));
        for colors in recent.chunks(6) {
            row(ui, colors);
        }
    }
    if let Some(without) = without
        && ui.button(without).clicked()
    {
        picked = Some(Picked::None);
    }
    if picked.is_some() {
        ui.close();
        return picked;
    }
    ui.add_space(4.0);
    let mut color = color32(now.unwrap_or(Color::WHITE));
    ui.spacing_mut().slider_width = 156.0;
    let opacity = egui::color_picker::Alpha::OnlyBlend;
    if egui::color_picker::color_picker_color32(ui, &mut color, opacity) {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        return Some(Picked::Color(Color([r, g, b, a])));
    }
    None
}
