//! The calculator: a small panel over the board, with a page for sums, one
//! for percentages, one for the rule of three and one for units.

use board_core::calc::{self, Calculator, Key, Sum};
use board_core::units::{Kind, Unit};
use eframe::egui::{
    self, Align, Align2, Area, Event, FontId, Id, Layout, RichText, Sense, Ui, Vec2, vec2,
};

use crate::app::App;
use crate::floater::Floater;
use crate::icons::Icon;
use crate::language::{decimal_mark, tl};
use crate::theme;
use crate::widgets::sized_icon_button;

/// All of these at its usual size.
const WIDTH: f32 = 272.0;
const KEY_HEIGHT: f32 = 38.0;
const KEY_GAP: f32 = 4.0;
const DISPLAY_HEIGHT: f32 = 58.0;
const PAGE_HEIGHT: f32 = DISPLAY_HEIGHT + 6.0 + 5.0 * KEY_HEIGHT + 4.0 * KEY_GAP;
const FIELD_HEIGHT: f32 = 24.0;
const BUTTON: f32 = 28.0;
/// All of it: what it needs of the board.
const HEIGHT: f32 = 380.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Classic,
    Percentages,
    RuleOfThree,
    Units,
}

#[derive(Default)]
pub struct Panel {
    floater: Floater,
    page: Page,
    sums: Calculator,
    /// It was just opened, or one of its keys was pressed.
    wants_keys: bool,
    /// The two numbers of each sentence.
    percentages: [[String; 2]; 5],
    three: [String; 3],
    is_inverse: bool,
    amount: String,
    unit_kind: Kind,
    /// What each kind is given in, when it was chosen.
    units: [Option<&'static Unit>; 3],
    /// How large it is now, 1 as usual.
    scale: f32,
}

/// The keys in rows of four.
const KEYS: [(&str, Key); 20] = [
    ("C", Key::Clear),
    ("CE", Key::ClearEntry),
    ("%", Key::Percent),
    ("÷", Key::Do(Sum::Divide)),
    ("7", Key::Digit(7)),
    ("8", Key::Digit(8)),
    ("9", Key::Digit(9)),
    ("×", Key::Do(Sum::Multiply)),
    ("4", Key::Digit(4)),
    ("5", Key::Digit(5)),
    ("6", Key::Digit(6)),
    ("−", Key::Do(Sum::Subtract)),
    ("1", Key::Digit(1)),
    ("2", Key::Digit(2)),
    ("3", Key::Digit(3)),
    ("+", Key::Do(Sum::Add)),
    ("±", Key::Sign),
    ("0", Key::Digit(0)),
    (".", Key::Point),
    ("=", Key::Equals),
];

impl App {
    pub fn switch_calculator(&mut self) {
        self.switch(|settings| settings.calculator = !settings.calculator);
        self.calculator.wants_keys = self.settings.calculator;
    }

    pub fn calculator_panel(&mut self, ctx: &egui::Context) {
        if !self.settings.calculator {
            return;
        }
        let music = self.music.panel.filter(|_| self.settings.music);
        // A low window makes it smaller, but only for now.
        let room = (self.canvas_area.height() / (HEIGHT + 30.0)).max(0.7);
        let scale = (self.settings.calculator_size as f32).min(room);
        self.calculator.scale = scale;
        let at = self.calculator.floater.place(
            self.canvas_area,
            vec2(WIDTH + 18.0, HEIGHT) * scale,
            self.settings.calculator_place,
            &[self.panels.bars.tools, self.pins.panel, music],
        );
        let mut closes = false;
        let shown = Area::new(Id::unique("calculator"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .sense(Sense::click_and_drag())
            .show(ctx, |ui| {
                let frame = theme::floating().inner_margin(egui::Margin::same(8));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH * scale);
                    enlarge(ui, scale);
                    ui.horizontal(|ui| {
                        let name = RichText::new(tl("Calculator")).color(theme::faint());
                        ui.add(egui::Label::new(name).selectable(false));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let close = tl("Close");
                            let side = BUTTON * scale;
                            closes =
                                sized_icon_button(ui, side, Icon::Close, false, close).clicked();
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (page, name) in [
                            (Page::Classic, tl("Classic")),
                            (Page::Percentages, tl("Percentages")),
                            (Page::RuleOfThree, tl("Rule of Three")),
                            (Page::Units, tl("Conversions")),
                        ] {
                            let is_on = self.calculator.page == page;
                            if ui.selectable_label(is_on, name).clicked() {
                                self.calculator.page = page;
                                self.calculator.wants_keys = page == Page::Classic;
                            }
                        }
                    });
                    ui.vertical(|ui| {
                        // All pages are as high, so that nothing jumps.
                        ui.set_min_height(PAGE_HEIGHT * scale);
                        ui.spacing_mut().interact_size.y = FIELD_HEIGHT * scale;
                        match self.calculator.page {
                            Page::Classic => self.classic(ui),
                            Page::Percentages => self.percentages(ui),
                            Page::RuleOfThree => self.rule_of_three(ui),
                            Page::Units => self.unit_page(ui),
                        }
                    });
                });
            });
        let place = self
            .calculator
            .floater
            .drag(&shown.response, at, self.canvas_area);
        if let Some(place) = place {
            self.switch(|settings| settings.calculator_place = place);
        }
        if closes {
            self.switch(|settings| settings.calculator = false);
        }
    }

    fn classic(&mut self, ui: &mut Ui) {
        let by = self.calculator.scale;
        let size = vec2(WIDTH, DISPLAY_HEIGHT) * by;
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let copy =
            egui::Rect::from_min_size(area.min + Vec2::splat(4.0 * by), Vec2::splat(26.0 * by));
        let display = ui.interact(area, Id::unique("calculator keys"), Sense::click());
        if display.clicked() || std::mem::take(&mut self.calculator.wants_keys) {
            display.request_focus();
        }
        if display.has_focus() {
            self.press_keys(ui.ctx());
        }
        let edge = if display.has_focus() {
            theme::accent()
        } else {
            theme::edge()
        };
        let sums = &self.calculator.sums;
        let (line, number) = (with_mark(&sums.line()), grouped(&sums.shown()));
        let is_number = sums.value().is_finite();
        let number = if is_number {
            number
        } else {
            tl("Not possible").to_owned()
        };
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 6.0, theme::deep());
        painter.rect_stroke(
            area,
            6.0,
            egui::Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        let right = area.right() - 10.0 * by;
        painter.text(
            egui::pos2(right, area.top() + 15.0 * by),
            Align2::RIGHT_CENTER,
            &line,
            FontId::proportional(12.0 * by),
            theme::faint(),
        );
        // A long number gets smaller, and never loses a digit.
        let mut size = 26.0 * by;
        let galley = loop {
            let font = FontId::proportional(size);
            let galley = painter.layout_no_wrap(number.clone(), font, theme::strong());
            if galley.size().x <= area.width() - 20.0 * by || size <= 8.0 {
                break galley;
            }
            size -= 2.0;
        };
        let at = egui::pos2(
            right - galley.size().x,
            area.bottom() - 20.0 * by - galley.size().y / 2.0,
        );
        painter.galley(at, galley, theme::strong());
        display.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{line} {number}"))
        });
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(copy));
        let hint = tl("Copy the Result");
        let is_copied =
            sized_icon_button(&mut corner, 26.0 * by, Icon::Copy, false, hint).clicked();
        if is_copied && is_number {
            self.copy_result(self.calculator.sums.value());
        }

        let size = vec2((WIDTH - 3.0 * KEY_GAP) / 4.0, KEY_HEIGHT) * by;
        ui.spacing_mut().item_spacing = Vec2::splat(KEY_GAP * by);
        for row in KEYS.chunks(4) {
            ui.horizontal(|ui| {
                for (name, key) in row {
                    let mark = decimal_mark().to_string();
                    let name = if *key == Key::Point { &mark } else { *name };
                    if key_button(ui, name, *key, size) {
                        self.calculator.sums.press(*key);
                        self.calculator.wants_keys = true;
                    }
                }
            });
        }
    }

    /// The keyboard, while the calculator has it.
    fn press_keys(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            let sums = &mut self.calculator.sums;
            match event {
                Event::Text(text) => {
                    for key in text.chars().filter_map(Key::of_letter) {
                        sums.press(key);
                    }
                }
                Event::Key {
                    key, pressed: true, ..
                } => match key {
                    egui::Key::Enter => sums.press(Key::Equals),
                    egui::Key::Backspace => sums.press(Key::Back),
                    egui::Key::Delete => sums.press(Key::Clear),
                    _ => {}
                },
                Event::Paste(text) => {
                    if let Some(number) = calc::read(&text) {
                        sums.put(number);
                    }
                }
                Event::Copy => {
                    let number = sums.value();
                    if number.is_finite() {
                        self.copy_result(number);
                    }
                }
                _ => {}
            }
        }
    }

    fn copy_result(&mut self, number: f64) {
        let words = with_mark(&calc::written(number));
        self.clipboard.set_text(&words);
        self.say(&crate::language::fill(
            "Copied: {number}",
            &[("number", &words)],
        ));
    }

    fn percentages(&mut self, ui: &mut Ui) {
        type Reckon = fn(f64, f64) -> f64;
        let sentences: [(&str, Reckon, bool); 5] = [
            (tl("{a} % of {b}"), calc::part_of, false),
            (tl("{a} is what % of {b}"), calc::share_of, true),
            (tl("{a} plus {b} %"), |a, b| a + calc::part_of(b, a), false),
            (tl("{a} minus {b} %"), |a, b| a - calc::part_of(b, a), false),
            (tl("From {a} to {b}"), calc::change, true),
        ];
        let mut copied = None;
        let by = self.calculator.scale;
        for (at, (words, reckon, is_percent)) in sentences.into_iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            let numbers = &mut self.calculator.percentages[at];
            ui.horizontal_wrapped(|ui| {
                sentence(ui, words, numbers, by);
                let [a, b] = [0, 1].map(|i| calc::read(&numbers[i]));
                let number = a.zip(b).map(|(a, b)| reckon(a, b));
                copied = result(ui, number, is_percent, by).or(copied);
            });
        }
        if let Some(number) = copied {
            self.copy_result(number);
        }
    }

    fn rule_of_three(&mut self, ui: &mut Ui) {
        let calculator = &mut self.calculator;
        let by = calculator.scale;
        ui.radio_value(
            &mut calculator.is_inverse,
            false,
            tl("Direct: more of one is more of the other"),
        );
        ui.radio_value(
            &mut calculator.is_inverse,
            true,
            tl("Inverse: more of one is less of the other"),
        );
        ui.separator();
        let [a, b, c] = &mut calculator.three;
        let numbers = [&*a, &*b, &*c].map(|text| calc::read(text));
        let number = match numbers {
            [Some(a), Some(b), Some(c)] => {
                Some(calc::rule_of_three(a, b, c, calculator.is_inverse))
            }
            _ => None,
        };
        let is_for = |ui: &mut Ui| ui.label(RichText::new("→").color(theme::faint()));
        ui.horizontal(|ui| {
            number_field(ui, a, "3", 100.0 * by);
            is_for(ui);
            number_field(ui, b, "12", 100.0 * by);
        });
        let copied = ui
            .horizontal(|ui| {
                number_field(ui, c, "5", 100.0 * by);
                is_for(ui);
                result(ui, number, false, by)
            })
            .inner;
        if let Some(number) = copied {
            self.copy_result(number);
        }
    }

    /// An amount, and what it is in every other unit of its kind.
    fn unit_page(&mut self, ui: &mut Ui) {
        let calculator = &mut self.calculator;
        let by = calculator.scale;
        let bottom = ui.cursor().top() + PAGE_HEIGHT * by;
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in
                Kind::ALL
                    .into_iter()
                    .zip([tl("Length"), tl("Volume"), tl("Weight and Mass")])
            {
                ui.selectable_value(&mut calculator.unit_kind, kind, name);
            }
        });
        let kind = calculator.unit_kind;
        let from = calculator.units[kind as usize].get_or_insert(kind.usual());
        ui.horizontal(|ui| {
            number_field(ui, &mut calculator.amount, "1", 130.0 * by);
            egui::ComboBox::from_id_salt("unit")
                .selected_text(from.sign)
                .width(100.0 * by)
                .height(320.0 * by)
                .show_ui(ui, |ui| {
                    for unit in kind.units() {
                        ui.selectable_value(from, unit, unit.sign);
                    }
                });
        });
        // An empty field shows what one is, as its hint says.
        let amount = match calculator.amount.trim() {
            "" => Some(1.0),
            text => calc::read(text),
        };
        let from = *from;
        let mut copied = None;
        let left = bottom - ui.cursor().top();
        egui::ScrollArea::vertical()
            .id_salt(("units", kind as u8))
            .max_height(left)
            .min_scrolled_height(left)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for to in kind.units().filter(|to| **to != *from) {
                    let number = amount.map(|amount| from.into(amount, to));
                    copied = unit_row(ui, number, to.sign, by).or(copied);
                }
            });
        if let Some(number) = copied {
            self.copy_result(number);
        }
    }
}

/// `25.4 mm`, the numbers above each other. A click copies the number.
fn unit_row(ui: &mut Ui, number: Option<f64>, sign: &str, by: f32) -> Option<f64> {
    let size = vec2(ui.available_width(), 24.0 * by);
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let number = number.filter(|number| number.is_finite());
    if response.hovered() && number.is_some() {
        ui.painter().rect_filled(area, 4.0, theme::tint(18));
    }
    let middle = area.left() + area.width() * 0.6;
    let words = number.map_or("…".to_owned(), |number| grouped(&calc::written(number)));
    let font = |size: f32| FontId::proportional(size * by);
    let painter = ui.painter();
    let at = egui::pos2(middle, area.center().y);
    painter.text(
        at,
        Align2::RIGHT_CENTER,
        &words,
        font(15.0),
        theme::strong(),
    );
    let at = egui::pos2(middle + 8.0 * by, area.center().y);
    painter.text(at, Align2::LEFT_CENTER, sign, font(13.0), theme::faint());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{words} {sign}"))
    });
    number?;
    let is_clicked = response.clicked();
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tl("Copy the Result"));
    number.filter(|_| is_clicked)
}

/// Words, fields and the room between them as large as the panel is.
fn enlarge(ui: &mut Ui, by: f32) {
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

fn key_button(ui: &mut Ui, name: &str, key: Key, size: Vec2) -> bool {
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let is_down = response.is_pointer_button_down_on();
    let (fill, ink) = match key {
        Key::Equals => (theme::accent(), egui::Color32::WHITE),
        Key::Digit(_) | Key::Point | Key::Sign => (theme::tint(26), theme::strong()),
        _ => (theme::tint(12), theme::ink()),
    };
    let fill = match (is_down, response.hovered()) {
        (true, _) => fill.gamma_multiply(0.6),
        (_, true) if key == Key::Equals => fill.gamma_multiply(0.85),
        (_, true) => fill.gamma_multiply(1.4),
        _ => fill,
    };
    ui.painter().rect_filled(area, 6.0, fill);
    let is_sign = matches!(key, Key::Do(_) | Key::Equals | Key::Sign);
    let font = FontId::proportional(size.y / KEY_HEIGHT * if is_sign { 22.0 } else { 17.0 });
    ui.painter()
        .text(area.center(), Align2::CENTER_CENTER, name, font, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response.clicked()
}

fn number_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    let is_wrong = !text.trim().is_empty() && calc::read(text).is_none();
    let hint = RichText::new(with_mark(hint)).color(theme::faint().gamma_multiply(0.7));
    let mut field = egui::TextEdit::singleline(text)
        .hint_text(hint)
        .desired_width(width)
        .align(egui::Align2::RIGHT_CENTER);
    if is_wrong {
        field = field.text_color(theme::warning());
    }
    ui.add(field);
}

/// Words with a field where each number goes, in the order of the language.
fn sentence(ui: &mut Ui, words: &str, numbers: &mut [String; 2], by: f32) {
    let mut rest = words;
    while !rest.is_empty() {
        let next = ["{a}", "{b}"]
            .iter()
            .enumerate()
            .filter_map(|(i, mark)| Some((rest.find(mark)?, i)))
            .min();
        let (before, field) = match next {
            Some((at, i)) => (&rest[..at], Some(i)),
            None => (rest, None),
        };
        if !before.trim().is_empty() {
            ui.label(before.trim());
        }
        let Some(i) = field else {
            return;
        };
        number_field(ui, &mut numbers[i], "0", 62.0 * by);
        rest = &rest[before.len() + 3..];
    }
}

/// `= 30`. A click copies it.
fn result(ui: &mut Ui, number: Option<f64>, is_percent: bool, by: f32) -> Option<f64> {
    let (words, color) = match number {
        None => ("= …".to_owned(), theme::faint()),
        Some(number) if !number.is_finite() => (tl("Not possible").to_owned(), theme::faint()),
        Some(number) => {
            let sign = if is_percent { "\u{a0}%" } else { "" };
            let number = grouped(&calc::written(number));
            // It does not break after the sign.
            (format!("=\u{a0}{number}{sign}"), theme::strong())
        }
    };
    let words = RichText::new(words).size(17.0 * by).strong().color(color);
    let label = egui::Label::new(words)
        .selectable(false)
        .sense(Sense::click());
    let number = number.filter(|number| number.is_finite());
    let response = ui.add(label);
    number?;
    let is_clicked = response.clicked();
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tl("Copy the Result"));
    number.filter(|_| is_clicked)
}

/// The numbers in some words with the decimal mark of the language.
fn with_mark(words: &str) -> String {
    words.replace('.', &decimal_mark().to_string())
}

/// `1234567.5` with its thousands apart, and the mark of the language.
fn grouped(number: &str) -> String {
    let (sign, digits) = match number.strip_prefix('-') {
        Some(digits) => ("−", digits),
        None => ("", number),
    };
    let end = digits.find(['.', 'e']).unwrap_or(digits.len());
    let mut whole = String::new();
    for (at, digit) in digits[..end].chars().enumerate() {
        // Four digits are read without help.
        if at > 0 && end > 4 && (end - at).is_multiple_of(3) {
            whole.push('\u{a0}');
        }
        whole.push(digit);
    }
    format!("{sign}{whole}{}", with_mark(&digits[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_numbers_have_their_thousands_apart() {
        assert_eq!(grouped("1234"), "1234");
        assert_eq!(grouped("12345"), "12\u{a0}345");
        assert_eq!(grouped("-1234567.25"), "−1\u{a0}234\u{a0}567.25");
        assert_eq!(grouped("0."), "0.");
        assert_eq!(grouped("2e20"), "2e20");
    }
}
