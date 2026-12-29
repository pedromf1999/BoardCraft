//! The clock: a small panel over the board with a timer, a stopwatch and
//! alarms. They go on when it is closed.

use std::time::{Duration, SystemTime};

use board_bell::Bell;
use board_core::blk::local_time;
use board_core::clock::{Alarm, Stopwatch, Timer, left_written, written};
use eframe::egui::{
    self, Align, Align2, Area, FontId, Id, Layout, RichText, Sense, Ui, Vec2, ViewportCommand, vec2,
};

use crate::app::App;
use crate::floater::Floater;
use crate::icons::{self, Icon};
use crate::language::{decimal_mark, fill, tl};
use crate::theme;
use crate::widgets::icon_button;

const WIDTH: f32 = 236.0;
const PAGE_HEIGHT: f32 = 168.0;
const BUTTON: Vec2 = vec2(0.0, 32.0);
/// Lengths that are set with one click, in minutes.
const USUAL: [u64; 6] = [1, 5, 10, 15, 30, 60];
/// The longest timer: a little under a hundred hours.
const LONGEST: u64 = 99 * 3600 + 59 * 60 + 59;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Timer,
    Stopwatch,
    Alarm,
}

#[derive(Default)]
pub struct Clock {
    floater: Floater,
    page: Page,
    timer: Option<Timer>,
    watch: Stopwatch,
    /// The time of the alarm that is being made.
    new_alarm: Option<[u8; 2]>,
    /// What is over, until somebody saw it.
    over: Vec<String>,
    bell: Option<Bell>,
    /// The time here, and the second in which it was asked for.
    here: String,
    asked: u64,
    /// The alarms were looked at once.
    has_begun: bool,
}

/// The time since 1970.
fn now() -> Duration {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default()
}

impl App {
    /// The timer as it was set last, or as it runs.
    fn timer(&mut self) -> &mut Timer {
        let length = Duration::from_secs(self.settings.timer_seconds);
        self.clock.timer.get_or_insert_with(|| Timer::new(length))
    }

    /// Rings when it is time. Runs also while the window is minimised.
    pub fn keep_time(&mut self, ctx: &egui::Context) {
        let now = now();
        let timer = self.timer();
        let length = timer.length();
        if timer.is_over(now) {
            let words = fill(
                "The timer of {time} is over.",
                &[("time", &written(length))],
            );
            self.ring(ctx, words, true);
        } else if timer.is_running() {
            ctx.request_repaint_after(timer.left(now));
        }

        if self.settings.alarms.iter().all(|alarm| alarm.due.is_none()) {
            self.clock.has_begun = true;
            return;
        }
        let here = self.time_here(now);
        let is_late = !std::mem::replace(&mut self.clock.has_begun, true);
        let over: Vec<String> = self
            .settings
            .alarms
            .iter_mut()
            .filter_map(|alarm| {
                let due = alarm.due.clone()?;
                alarm.is_over(&here).then_some(due)
            })
            .collect();
        for due in over {
            self.settings_changed = true;
            let time = due.get(11..16).unwrap_or_default().to_owned();
            if is_late {
                let words = fill(
                    "The alarm of {time} came while BoardCraft was closed.",
                    &[("time", &time)],
                );
                self.ring(ctx, words, false);
            } else if self.is_mine(&due) {
                self.ring(ctx, fill("Alarm: {time}", &[("time", &time)]), true);
            }
        }
        // They ring when a minute begins.
        let second: u64 = here.get(17..19).map_or(0, |two| two.parse().unwrap_or(0));
        let rest = 60_u64.saturating_sub(second).max(1);
        ctx.request_repaint_after(Duration::from_secs(rest));
    }

    /// The time here, asked for once a second at most.
    fn time_here(&mut self, now: Duration) -> String {
        if self.clock.asked != now.as_secs() || self.clock.here.is_empty() {
            self.clock.asked = now.as_secs();
            self.clock.here = local_time();
        }
        self.clock.here.clone()
    }

    /// Every window has the same alarms, and only the first one rings.
    fn is_mine(&self, due: &str) -> bool {
        let Some(folder) = crate::settings::folder().filter(|_| !self.is_alone) else {
            return true;
        };
        let file = folder.join("last-alarm");
        if std::fs::read_to_string(&file).is_ok_and(|last| last == due) {
            return false;
        }
        // Rather twice than never.
        let _ = std::fs::write(&file, due);
        true
    }

    fn ring(&mut self, ctx: &egui::Context, words: String, is_loud: bool) {
        self.clock.over.push(words);
        if is_loud && !self.is_alone {
            self.clock.bell = Some(Bell::ring());
            let attention = egui::UserAttentionType::Critical;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(attention));
        }
        ctx.request_repaint();
    }

    /// What is over, in the middle of the board until somebody stops it.
    pub fn over_bar(&mut self, ctx: &egui::Context) {
        if self.clock.over.is_empty() {
            return;
        }
        let words = self.clock.over.join("\n");
        let down = self.canvas_area.height() * 0.28;
        let mut is_seen = false;
        Area::new(Id::unique("time is over"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(self.canvas_area.center_top() + vec2(0.0, down))
            .show(ctx, |ui| {
                let frame = theme::floating()
                    .inner_margin(egui::Margin::symmetric(18, 14))
                    .stroke(egui::Stroke::new(2.0, theme::accent()));
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        let (area, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                        icons::draw(Icon::Clock, ui.painter(), area, theme::accent());
                        ui.label(RichText::new(words).size(17.0).strong());
                        let stop = egui::Button::new(tl("Stop")).min_size(vec2(72.0, 32.0));
                        is_seen = ui.add(stop).clicked();
                    });
                });
            });
        if is_seen {
            self.clock.over.clear();
            self.clock.bell = None;
        }
    }

    /// What the timer or the stopwatch shows, for the button of the clock.
    pub fn clock_hint(&mut self, name: String) -> String {
        let now = now();
        let mut words = name;
        if !self.timer().is_ready() {
            let left = left_written(self.timer().left(now));
            words = format!("{words}\n{}: {left}", tl("Timer"));
        }
        if self.clock.watch.is_running() {
            let total = written(self.clock.watch.total(now));
            words = format!("{words}\n{}: {total}", tl("Stopwatch"));
        }
        words
    }

    pub fn clock_panel(&mut self, ctx: &egui::Context) {
        if !self.settings.clock {
            return;
        }
        let at = self.clock.floater.place(
            self.canvas_area,
            vec2(WIDTH + 18.0, PAGE_HEIGHT + 90.0),
            self.settings.clock_place,
            &[self.panels.bars.tools, self.pins.panel],
        );
        let mut closes = false;
        let shown = Area::new(Id::unique("clock"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .sense(Sense::click_and_drag())
            .show(ctx, |ui| {
                let frame = theme::floating().inner_margin(egui::Margin::same(8));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    ui.horizontal(|ui| {
                        let name = RichText::new(tl("Clock")).color(theme::faint());
                        ui.add(egui::Label::new(name).selectable(false));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            closes = icon_button(ui, Icon::Close, false, tl("Close")).clicked();
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (page, name) in [
                            (Page::Timer, tl("Timer")),
                            (Page::Stopwatch, tl("Stopwatch")),
                            (Page::Alarm, tl("Alarm")),
                        ] {
                            ui.selectable_value(&mut self.clock.page, page, name);
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_min_height(PAGE_HEIGHT);
                        match self.clock.page {
                            Page::Timer => self.timer_page(ui),
                            Page::Stopwatch => self.stopwatch_page(ui),
                            Page::Alarm => self.alarm_page(ui),
                        }
                    });
                });
            });
        let place = self
            .clock
            .floater
            .drag(&shown.response, at, self.canvas_area);
        if let Some(place) = place {
            self.switch(|settings| settings.clock_place = place);
        }
        if closes {
            self.switch(|settings| settings.clock = false);
        }
    }

    fn timer_page(&mut self, ui: &mut Ui) {
        let now = now();
        let timer = self.timer().clone();
        ui.add_space(4.0);
        if timer.is_ready() {
            let mut seconds = timer.length().as_secs();
            let mut parts = [seconds / 3600, seconds / 60 % 60, seconds % 60];
            let gap = 6.0;
            let each = (WIDTH - 2.0 * gap) / 3.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (part, (most, name)) in
                    parts
                        .iter_mut()
                        .zip([(99, tl("h")), (59, tl("min")), (59, tl("s"))])
                {
                    ui.vertical(|ui| {
                        ui.set_width(each);
                        two_digits(ui, part, most, vec2(each, 44.0));
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(name).color(theme::faint()));
                        });
                    });
                }
            });
            seconds = parts[0] * 3600 + parts[1] * 60 + parts[2];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let each = (WIDTH - 5.0 * 4.0) / 6.0;
                for minutes in USUAL {
                    let hint = format!("{minutes} {}", tl("min"));
                    let is_set = seconds == minutes * 60;
                    let button = egui::Button::selectable(is_set, minutes.to_string())
                        .frame_when_inactive(true)
                        .min_size(vec2(each, 26.0));
                    if ui.add(button).on_hover_text(hint).clicked() {
                        seconds = minutes * 60;
                    }
                }
            });
            ui.add_space(4.0);
            if seconds != timer.length().as_secs() {
                self.clock.timer = Some(Timer::new(Duration::from_secs(seconds)));
                self.switch(|settings| settings.timer_seconds = seconds.min(LONGEST));
            }
            let is_possible = seconds > 0;
            if wide_button(ui, tl("Start"), WIDTH, true, is_possible) {
                self.timer().start(now);
            }
            return;
        }
        let left = timer.left(now);
        big_number(ui, &left_written(left), 44.0);
        let part = left.as_secs_f32() / timer.length().as_secs_f32().max(1.0);
        let (line, _) = ui.allocate_exact_size(vec2(WIDTH, 6.0), Sense::hover());
        ui.painter().rect_filled(line, 3.0, theme::tint(26));
        let mut done = line;
        done.set_width(line.width() * part.clamp(0.0, 1.0));
        ui.painter().rect_filled(done, 3.0, theme::accent());
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let half = (WIDTH - 6.0) / 2.0;
            let (is_running, name) = match timer.is_running() {
                true => (true, tl("Pause")),
                false => (false, tl("Continue")),
            };
            if wide_button(ui, name, half, !is_running, true) {
                match is_running {
                    true => self.timer().pause(now),
                    false => self.timer().start(now),
                }
            }
            if wide_button(ui, tl("Cancel"), half, false, true) {
                self.timer().reset();
            }
        });
        if timer.is_running() {
            // When the next second begins.
            let rest = left.subsec_millis().max(1);
            ui.ctx()
                .request_repaint_after(Duration::from_millis(rest.into()));
        }
    }

    fn stopwatch_page(&mut self, ui: &mut Ui) {
        let now = now();
        let watch = &mut self.clock.watch;
        ui.add_space(4.0);
        big_number(ui, &with_tenths(watch.total(now)), 44.0);
        ui.horizontal(|ui| {
            let half = (WIDTH - 6.0) / 2.0;
            let is_running = watch.is_running();
            let has_begun = !watch.total(now).is_zero();
            let name = match (is_running, has_begun) {
                (true, _) => tl("Pause"),
                (false, true) => tl("Continue"),
                (false, false) => tl("Start"),
            };
            if wide_button(ui, name, half, !is_running, true) {
                match is_running {
                    true => watch.pause(now),
                    false => watch.start(now),
                }
            }
            if is_running {
                if wide_button(ui, tl("Lap"), half, false, true) {
                    watch.lap(now);
                }
            } else if wide_button(ui, tl("Set to Zero"), half, false, has_begun) {
                watch.reset();
            }
        });
        egui::ScrollArea::vertical()
            .max_height(74.0)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let laps = watch.laps().enumerate();
                for (at, (length, end)) in laps.collect::<Vec<_>>().into_iter().rev() {
                    ui.horizontal(|ui| {
                        let faint = |words: String| RichText::new(words).color(theme::faint());
                        ui.add_sized([26.0, 16.0], egui::Label::new(faint((at + 1).to_string())));
                        ui.add_sized([90.0, 16.0], egui::Label::new(with_tenths(length)));
                        ui.add_sized([90.0, 16.0], egui::Label::new(faint(with_tenths(end))));
                    });
                }
            });
        if watch.is_running() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    fn alarm_page(&mut self, ui: &mut Ui) {
        let here = self.time_here(now());
        let part = |from: usize| here.get(from..from + 2).and_then(|two| two.parse().ok());
        // The next full hour is a start.
        let first = [part(11).map_or(8, |hour: u8| (hour + 1) % 24), 0];
        let [mut hour, mut minute] = self.clock.new_alarm.unwrap_or(first).map(u64::from);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            two_digits(ui, &mut hour, 23, vec2(56.0, 36.0));
            ui.label(RichText::new(":").size(22.0));
            two_digits(ui, &mut minute, 59, vec2(56.0, 36.0));
            let room = ui.available_width();
            if wide_button(ui, tl("Add"), room, true, true) {
                let alarm = Alarm::new(hour as u8, minute as u8, &here);
                self.switch(|settings| {
                    settings.alarms.retain(|other| other.time() != alarm.time());
                    settings.alarms.push(alarm);
                    settings.alarms.sort_by_key(Alarm::time);
                });
            }
        });
        let new = [hour as u8, minute as u8];
        if self.clock.new_alarm.is_some() || new != first {
            self.clock.new_alarm = Some(new);
        }

        let mut removed = None;
        let mut switched = None;
        egui::ScrollArea::vertical()
            .max_height(84.0)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (at, alarm) in self.settings.alarms.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut is_on = alarm.due.is_some();
                        if ui.checkbox(&mut is_on, "").changed() {
                            switched = Some((at, is_on));
                        }
                        let (color, day) = match &alarm.due {
                            Some(due) if due.get(..10) == here.get(..10) => {
                                (theme::strong(), tl("Today"))
                            }
                            Some(_) => (theme::strong(), tl("Tomorrow")),
                            None => (theme::faint(), tl("Off")),
                        };
                        ui.label(RichText::new(alarm.time()).size(17.0).color(color));
                        ui.label(RichText::new(day).color(theme::faint()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Close, false, tl("Remove")).clicked() {
                                removed = Some(at);
                            }
                        });
                    });
                }
            });
        if let Some((at, is_on)) = switched {
            self.switch(|settings| settings.alarms[at].switch(is_on, &here));
        }
        if let Some(at) = removed {
            self.switch(|settings| {
                settings.alarms.remove(at);
            });
        }
        let words = tl("They ring once, and only while BoardCraft is open.");
        ui.label(RichText::new(words).size(11.0).color(theme::faint()));
    }
}

/// `05:09.3`
fn with_tenths(time: Duration) -> String {
    let tenth = time.subsec_millis() / 100;
    format!("{}{}{tenth}", written(time), decimal_mark())
}

fn big_number(ui: &mut Ui, words: &str, height: f32) {
    let (area, response) = ui.allocate_exact_size(vec2(WIDTH, height), Sense::hover());
    let middle = area.center();
    // Each letter has its own place, so that nothing trembles.
    let font = FontId::proportional(34.0);
    let measure = |letter: char| {
        let galley = ui
            .painter()
            .layout_no_wrap(letter.to_string(), font.clone(), theme::strong());
        galley.size().x
    };
    let digit = measure('0');
    let wide = |letter: char| match letter {
        '0'..='9' => digit,
        other => measure(other),
    };
    let mut left = middle.x - words.chars().map(wide).sum::<f32>() / 2.0;
    for letter in words.chars() {
        let side = wide(letter);
        ui.painter().text(
            egui::pos2(left + side / 2.0, middle.y),
            Align2::CENTER_CENTER,
            letter,
            font.clone(),
            theme::strong(),
        );
        left += side;
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// A number that is dragged up and down, or typed after a click.
fn two_digits(ui: &mut Ui, number: &mut u64, most: u64, size: Vec2) {
    ui.scope(|ui| {
        for style in [egui::TextStyle::Button, egui::TextStyle::Body] {
            if let Some(font) = ui.style_mut().text_styles.get_mut(&style) {
                font.size = size.y * 0.55;
            }
        }
        let field = egui::DragValue::new(number)
            .range(0..=most)
            .speed(0.15)
            .custom_formatter(|number, _| format!("{number:02.0}"));
        ui.add_sized(size, field);
    });
}

fn wide_button(ui: &mut Ui, name: &str, width: f32, is_main: bool, is_possible: bool) -> bool {
    let mut words = RichText::new(name);
    if is_main && is_possible {
        words = words.color(egui::Color32::WHITE);
    }
    let mut button = egui::Button::new(words);
    if is_main && is_possible {
        button = button.fill(theme::accent());
    }
    let size = vec2(width, BUTTON.y);
    ui.add_enabled_ui(is_possible, |ui| ui.add_sized(size, button).clicked())
        .inner
}
