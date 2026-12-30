//! Small pieces that bars and panels are made of.

use board_core::board::{Color, LegendEntry};
use eframe::egui::{
    self, Color32, CornerRadius, Popup, PopupCloseBehavior, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2, vec2,
};

use crate::canvas::color32;
use crate::icons::{self, Icon};
use crate::language::tl;
use crate::theme;
use crate::tutorial::{self, Spot};

/// How large a button with an icon is.
pub fn button_side(ui: &Ui) -> f32 {
    let is_large = ui.spacing().interact_size.y > 30.0;
    if is_large { 38.0 } else { 28.0 }
}

/// The greys that are offered, among them the usual ones of groups and of
/// the board.
#[rustfmt::skip]
const GREYS: [u32; 12] = [
    0xffffff, 0xebebeb, 0xcccccc, 0xb3b3b3, 0x999999, 0x808080,
    0x666666, 0x4d4d4d, 0x343434, 0x272727, 0x1a1a1a, 0x000000,
];

/// The colours that are offered, a family in each column of the menu, from
/// light to dark. They are those of Jehkoba64, by Jehkoba, without four that
/// are almost grey or black, and with a dark red.
#[rustfmt::skip]
const FAMILIES: [[u32; 5]; 12] = [
    [0xfa9891, 0xff7070, 0xf53141, 0xc40c2e, 0x8a1028], // red
    [0xfaa032, 0xf58122, 0xf2621f, 0xdb4b16, 0x9e4c4c], // orange
    [0xfad937, 0xffb938, 0xe69b22, 0xcc8029, 0xad6a45], // yellow
    [0xccc73d, 0xb3b02d, 0x989c27, 0x8c8024, 0x7a5e37], // olive
    [0x94bf30, 0x55b33b, 0x179c43, 0x068051, 0x116061], // green
    [0xa0eba8, 0x7ccf9a, 0x5cb888, 0x3da17e, 0x20806c], // teal
    [0x49c2f2, 0x25acf5, 0x1793e6, 0x1c75bd, 0x195ba6], // blue
    [0xae88e3, 0x7e7ef2, 0x586ac4, 0x3553a6, 0x243966], // indigo
    [0xe29bfa, 0xca7ef2, 0xa35dd9, 0x773bbf, 0x4e278c], // purple
    [0xfabbaf, 0xeb758f, 0xd94c8e, 0xb32d7d, 0x852264], // pink
    [0xd9a798, 0xb58c7f, 0x9e7767, 0x875d58, 0x6e4250], // brown
    [0xf2f2da, 0xc4bbb3, 0xa69a9c, 0x807980, 0x495169], // stone
];

fn opaque(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color([r, g, b, 255])
}

/// The middle one of each family: easy to tell apart.
pub fn strong_colors() -> impl Iterator<Item = Color> {
    FAMILIES.into_iter().map(|family| opaque(family[2]))
}

/// Words, fields and the room between them as large as the panel is.
pub fn enlarge(ui: &mut Ui, by: f32) {
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= by;
    }
    let spacing = &mut style.spacing;
    spacing.item_spacing = Vec2::splat(6.0 * by);
    spacing.button_padding *= by;
    spacing.interact_size *= by;
    spacing.icon_width *= by;
    spacing.icon_width_inner *= by;
    spacing.icon_spacing *= by;
}

pub fn icon_button(ui: &mut Ui, icon: Icon, is_on: bool, hint: &str) -> Response {
    let side = button_side(ui);
    sized_icon_button(ui, side, icon, is_on, hint)
}

pub fn sized_icon_button(ui: &mut Ui, side: f32, icon: Icon, is_on: bool, hint: &str) -> Response {
    let (area, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    tutorial::mark(ui.ctx(), Spot::Button(icon), area);
    let is_enabled = ui.is_enabled();
    let fill = if is_on {
        theme::accent().gamma_multiply(0.45)
    } else if response.hovered() && is_enabled {
        theme::tint(22)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(area, 6.0, fill);
    if response.has_focus() {
        let ring = Stroke::new(1.5, theme::accent());
        ui.painter()
            .rect_stroke(area, 6.0, ring, StrokeKind::Inside);
    }
    let color = if is_enabled {
        theme::ink()
    } else {
        theme::faint().gamma_multiply(0.5)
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
    let words = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, theme::ink());
    let size = vec2(side + words.size().x + 8.0, side);
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    tutorial::mark(ui.ctx(), Spot::Button(icon), area);
    if response.hovered() {
        let fill = theme::tint(22);
        ui.painter().rect_filled(area, 6.0, fill);
    }
    if response.has_focus() {
        let ring = Stroke::new(1.5, theme::accent());
        ui.painter()
            .rect_stroke(area, 6.0, ring, StrokeKind::Inside);
    }
    let picture = Rect::from_min_size(area.min, Vec2::splat(side));
    icons::draw(
        icon,
        ui.painter(),
        picture.shrink(side * 0.125),
        theme::ink(),
    );
    let at = egui::pos2(picture.right(), area.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, theme::ink());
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
    let line = Stroke::new(1.0, theme::edge());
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
        theme::strong()
    } else {
        theme::shade(0.38)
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
    legend: &[LegendEntry],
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
            } else if icon == Icon::FillColor {
                let edge = Stroke::new(1.0, theme::faint());
                ui.painter().rect_stroke(bar, 1.5, edge, StrokeKind::Inside);
            }
            response
        }
        None => swatch(ui, now, button_side(ui) - 2.0).on_hover_text(hint),
    };
    let mut picked = None;
    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            picked = color_menu(ui, now, legend, without);
        });
    picked
}

pub fn color_menu(
    ui: &mut Ui,
    now: Option<Color>,
    legend: &[LegendEntry],
    without: Option<&str>,
) -> Option<Picked> {
    let mut picked = None;
    ui.spacing_mut().item_spacing = Vec2::splat(3.0);
    let is_now = |color: Color| now.is_some_and(|now| now.0[..3] == color.0[..3]);
    let mut choice = |ui: &mut Ui, color: Color, hint: &str| {
        let button = swatch(ui, Some(color), 24.0).on_hover_text(hint);
        if is_now(color) {
            let ring = Stroke::new(2.0, theme::strong());
            let around = button.rect.shrink(1.0);
            ui.painter()
                .rect_stroke(around, 5.0, ring, StrokeKind::Inside);
        }
        if button.clicked() {
            picked = Some(Picked::Color(with_opacity_of(color, now)));
        }
    };
    if !legend.is_empty() {
        ui.label(RichText::new(tl("Legend")).small().color(theme::faint()));
        for entries in legend.chunks(FAMILIES.len()) {
            ui.horizontal(|ui| {
                for entry in entries {
                    let meaning = entry.text.trim();
                    let hex = entry.color.to_hex();
                    let hint = if meaning.is_empty() { &hex } else { meaning };
                    choice(ui, entry.color, hint);
                }
            });
        }
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        for color in GREYS.map(opaque) {
            choice(ui, color, &color.to_hex());
        }
    });
    ui.add_space(4.0);
    for shade in 0..FAMILIES[0].len() {
        ui.horizontal(|ui| {
            for family in FAMILIES {
                let color = opaque(family[shade]);
                choice(ui, color, &color.to_hex());
            }
        });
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
    let Color([r, g, b, opacity]) = now?;
    ui.add_space(4.0);
    let mut percent = f32::from(opacity) / 2.55;
    let slider = egui::Slider::new(&mut percent, 0.0..=100.0);
    let slider = slider.fixed_decimals(0).suffix("%").text(tl("Opacity"));
    if ui.add(slider).changed() {
        let opacity = (percent * 2.55).round() as u8;
        return Some(Picked::Color(Color([r, g, b, opacity])));
    }
    None
}

/// Another colour lets through as much as the last one did, unless nothing
/// could be seen of it.
fn with_opacity_of(color: Color, now: Option<Color>) -> Color {
    let Color([r, g, b, opacity]) = color;
    match now {
        Some(Color([.., now])) if now > 0 => Color([r, g, b, now]),
        _ => Color([r, g, b, opacity]),
    }
}

/// The pointer for turning something: part of a circle around its middle,
/// with an arrow at both ends. White on dark, to be seen on every colour.
pub fn turn_pointer(painter: &egui::Painter, at: egui::Pos2, middle: egui::Pos2) {
    const RADIUS: f32 = 13.0;
    const REACH: f32 = 0.95;
    const HEAD: f32 = 6.0;
    let out = (at - middle).normalized();
    let out = if out == Vec2::ZERO {
        vec2(1.0, 0.0)
    } else {
        out
    };
    let center = at - out * RADIUS;
    let around = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        vec2(out.x * cos - out.y * sin, out.x * sin + out.y * cos)
    };
    let steps = (-8..=8).map(|step| step as f32 / 8.0 * REACH);
    let arc: Vec<egui::Pos2> = steps.map(|a| center + around(a) * RADIUS).collect();
    let heads = [-1.0, 1.0].map(|side: f32| {
        let outwards = around(side * REACH);
        let end = center + outwards * RADIUS;
        // A little inwards, to follow the circle.
        let ahead = around(side * (REACH + std::f32::consts::FRAC_PI_2 + 0.25));
        let across = vec2(-ahead.y, ahead.x) * (HEAD * 0.75);
        vec![end + ahead * HEAD, end + across, end - across]
    });
    let dark = Color32::from_black_alpha(210);
    for (color, more) in [(dark, 3.0), (Color32::WHITE, 0.0)] {
        painter.line(arc.clone(), Stroke::new(2.0 + more, color));
        for head in &heads {
            painter.add(egui::Shape::convex_polygon(
                head.clone(),
                color,
                Stroke::new(more, color),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_colour_keeps_the_opacity() {
        let red = Color([200, 0, 0, 255]);
        let clear = |opacity| Some(Color([1, 2, 3, opacity]));
        assert_eq!(with_opacity_of(red, clear(40)), Color([200, 0, 0, 40]));
        assert_eq!(with_opacity_of(red, clear(0)), red);
        assert_eq!(with_opacity_of(red, None), red);
    }

    #[test]
    fn no_colour_is_offered_twice() {
        let all: Vec<u32> = GREYS
            .into_iter()
            .chain(FAMILIES.into_iter().flatten())
            .collect();
        let different: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(different.len(), all.len());
    }

    #[test]
    fn every_column_goes_from_light_to_dark() {
        let light = |color: &u32| {
            let Color([r, g, b, _]) = opaque(*color);
            0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)
        };
        for column in FAMILIES
            .iter()
            .map(<[u32; 5]>::as_slice)
            .chain([GREYS.as_slice()])
        {
            let falls = column.windows(2).all(|two| light(&two[0]) > light(&two[1]));
            assert!(falls, "{column:06x?}");
        }
    }
}
