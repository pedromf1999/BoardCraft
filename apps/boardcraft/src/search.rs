//! Finding words on the page.

use board_core::board::{Board, Item};
use board_core::find::{Found, Place, Query, Stamped, find};
use board_core::stamps::STAMP_KINDS;
use board_render::Camera;
use eframe::egui::{self, Area, ComboBox, Id, Key, Modifiers, Order};

use crate::app::App;
use crate::icons::Icon;
use crate::language::{fill, tc, tl};
use crate::theme;
use crate::widgets::icon_button;

/// A found line of words is this high on the screen.
const LINE_HEIGHT: f64 = 30.0;
/// But what was found takes no more than this of the window.
const MOST_OF_WINDOW: f64 = 0.8;

#[derive(Default)]
pub struct Search {
    pub is_open: bool,
    is_new: bool,
    query: Query,
    /// What was asked for and found last, and which of it is shown.
    asked: Option<(Query, u64)>,
    found: Vec<Found>,
    at: Option<usize>,
    /// What was seen and chosen before the first jump.
    before: Option<(Camera, Vec<i64>)>,
    /// The words found last are pinned, and have to come into view.
    follows_pin: bool,
}

impl Search {
    pub fn can_go_on(&self) -> bool {
        !self.query.words.trim().is_empty() || self.query.stamped != Stamped::Any
    }
}

impl App {
    pub fn open_search(&mut self) {
        let search = &mut self.panels.search;
        search.is_open = true;
        search.is_new = true;
        search.before = None;
        search.at = None;
    }

    pub fn close_search(&mut self) {
        self.panels.search.is_open = false;
        self.panels.search.before = None;
    }

    /// Another page or board: what was found is not there.
    pub fn forget_search(&mut self) {
        let search = &mut self.panels.search;
        search.asked = None;
        search.found.clear();
        search.at = None;
        search.before = None;
    }

    /// Goes to the next or previous place with the words.
    pub fn find(&mut self, ctx: &egui::Context, forward: bool) {
        if !self.panels.search.can_go_on() {
            self.open_search();
            return;
        }
        self.look_for_words();
        let count = self.panels.search.found.len();
        if count == 0 {
            if !self.panels.search.is_open {
                self.say(tl("Nothing found."));
            }
            return;
        }
        let at = match self.panels.search.at {
            None if forward => 0,
            None => count - 1,
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
        };
        self.panels.search.at = Some(at);
        self.show_found(ctx, at);
    }

    fn look_for_words(&mut self) {
        let now = (self.panels.search.query.clone(), self.doc.editor.revision());
        if self.panels.search.asked.as_ref() == Some(&now) {
            return;
        }
        let is_same = self
            .panels
            .search
            .asked
            .as_ref()
            .is_some_and(|(query, _)| *query == now.0);
        let board = self.doc.editor.board();
        let found = find(board, self.doc.editor.page_id(), &now.0);
        if !is_same {
            self.panels.search.at = None;
        }
        if let Some(at) = &mut self.panels.search.at {
            *at = (*at).min(found.len().saturating_sub(1));
        }
        self.panels.search.found = found;
        self.panels.search.asked = Some(now);
    }

    fn show_found(&mut self, ctx: &egui::Context, at: usize) {
        let found = self.panels.search.found[at].clone();
        let area = self.canvas_area;
        if self.panels.search.before.is_none() {
            let camera = self.doc.camera(ctx, area);
            let chosen = self.doc.editor.selection().to_vec();
            self.panels.search.before = Some((camera, chosen));
        }
        self.finish_writing(ctx);
        self.doc.editor.select(vec![found.id]);
        let is_pinned = self
            .doc
            .editor
            .board()
            .item(found.id)
            .is_some_and(Item::is_pinned);
        if is_pinned {
            self.show_pin(found.id);
            self.panels.search.follows_pin = true;
            return;
        }
        let scene = self.doc.scene(ctx);
        let Some(place) = found.place(&scene) else {
            return;
        };
        let (width, height) = (f64::from(area.width()), f64::from(area.height()));
        let most = |side: f64, room: f64| room * MOST_OF_WINDOW / side.max(f64::MIN_POSITIVE);
        let fits = most(place.bounds.width(), width).min(most(place.bounds.height(), height));
        let zoom = match place.line {
            Some(line) => (LINE_HEIGHT / line).min(most(place.words.width(), width)),
            None => fits,
        };
        self.doc.look_at(Camera {
            center: place.words.center(),
            zoom,
        });
    }

    /// Back to where one was before the search.
    fn go_back(&mut self) {
        if let Some((camera, chosen)) = self.panels.search.before.take() {
            self.doc.look_at(camera);
            self.doc.editor.select(chosen);
            self.panels.search.at = None;
        }
    }

    pub fn search_bar(&mut self, ctx: &egui::Context) {
        if !self.panels.search.is_open {
            return;
        }
        let place = self.canvas_area.center_top() + egui::vec2(0.0, 62.0);
        let mut jump = None;
        Area::new(Id::unique("search"))
            .order(Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(place)
            .show(ctx, |ui| {
                theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let before = self.panels.search.query.clone();
                        let search = &mut self.panels.search;
                        let field = egui::TextEdit::singleline(&mut search.query.words)
                            .hint_text(tl("Find…"))
                            .desired_width(200.0);
                        let field = field.show(ui);
                        if std::mem::take(&mut search.is_new) {
                            // What was looked for before can be written over.
                            let all = egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(search.query.words.chars().count()),
                            );
                            let mut state = field.state;
                            state.cursor.set_char_range(Some(all));
                            state.store(ui.ctx(), field.response.id);
                            field.response.request_focus();
                        }
                        let field = field.response;
                        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let back = ui.input(|i| i.modifiers.contains(Modifiers::SHIFT));
                            jump = Some(!back);
                            field.request_focus();
                        }
                        let where_to = &mut search.query.place;
                        let names = [
                            (Place::Everywhere, "Everywhere"),
                            (Place::Pinned, "Only Pinned"),
                            (Place::NotPinned, "Not Pinned"),
                        ];
                        choice(ui, "where", where_to, &names);
                        let mut stamps = vec![
                            (Stamped::Any, "No Filter"),
                            (Stamped::Mail, "Emails"),
                            (Stamped::Stamp, "Any Stamp"),
                        ];
                        let kinds = [
                            "Question",
                            "Seen",
                            "No",
                            "Done",
                            "Attention",
                            "Waiting",
                            "Words",
                        ];
                        for (kind, name) in STAMP_KINDS.into_iter().zip(kinds) {
                            stamps.push((Stamped::Kind(kind), name));
                        }
                        choice(ui, "stamps", &mut search.query.stamped, &stamps);
                        let is_changed = search.query != before;
                        let is_other_filter = search.query.place != before.place
                            || search.query.stamped != before.stamped;
                        if is_changed {
                            self.look_for_words();
                        }
                        if is_other_filter && self.panels.search.can_go_on() {
                            jump = Some(true);
                        }
                        let search = &self.panels.search;
                        if search.can_go_on() {
                            let count = search.found.len();
                            ui.label(match (count, search.at) {
                                (0, _) => tl("Nothing found").to_owned(),
                                (_, Some(at)) => fill(
                                    "{number} of {count}",
                                    &[
                                        ("number", &(at + 1).to_string()),
                                        ("count", &count.to_string()),
                                    ],
                                ),
                                (_, None) => {
                                    fill("{count} found", &[("count", &count.to_string())])
                                }
                            });
                        }
                        let can = search.can_go_on();
                        ui.add_enabled_ui(can, |ui| {
                            if icon_button(ui, Icon::Previous, false, tl("Previous (Shift+F3)"))
                                .clicked()
                            {
                                jump = Some(false);
                            }
                            if icon_button(ui, Icon::Next, false, tl("Next (F3)")).clicked() {
                                jump = Some(true);
                            }
                        });
                        let back = egui::Button::new(tl("Go Back"));
                        let hint = tl("Back to where you were before searching");
                        if ui
                            .add_enabled(self.panels.search.before.is_some(), back)
                            .on_hover_text(hint)
                            .clicked()
                        {
                            self.go_back();
                        }
                        if icon_button(ui, Icon::Close, false, tl("Close (Esc)")).clicked()
                            || ui.input(|i| i.key_pressed(Key::Escape))
                        {
                            self.close_search();
                        }
                    });
                });
            });
        if let Some(forward) = jump {
            self.find(ctx, forward);
        }
    }

    /// Marks the words that were found: on the board, or in the pins.
    pub fn paint_found(
        &mut self,
        painter: &egui::Painter,
        scene: &board_core::scene::Scene,
        sight: &crate::sight::Sight,
        in_pins: bool,
    ) {
        let search = &self.panels.search;
        let Some(found) = search.at.and_then(|at| search.found.get(at)) else {
            return;
        };
        let id = found.id;
        if !search.is_open || self.is_in_panel(id) != in_pins {
            return;
        }
        let place = self.node_now(scene, id).map(|node| found.place_in(&node));
        if let Some(place) = place.filter(|place| place.line.is_some()) {
            let area = sight.rect(&place.words).expand(3.0);
            let yellow = egui::Color32::from_rgb(255, 214, 64);
            painter.rect_filled(area, 3.0, yellow.gamma_multiply(0.22));
            let line = egui::Stroke::new(1.5, yellow);
            painter.rect_stroke(area, 3.0, line, egui::StrokeKind::Outside);
            if in_pins && std::mem::take(&mut self.panels.search.follows_pin) {
                self.scroll_to(id, area);
                painter.ctx().request_repaint();
            }
        }
    }
}

fn choice<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id: &str,
    now: &mut T,
    names: &[(T, &'static str)],
) {
    let name = names.iter().find(|(value, _)| value == now);
    ComboBox::from_id_salt(id)
        .selected_text(name.map_or("", |(_, name)| tl(name)))
        .width(104.0)
        .show_ui(ui, |ui| {
            for (value, name) in names {
                ui.selectable_value(now, *value, tl(name));
            }
        });
}

/// What an element is called in lists.
pub fn name_of(board: &Board, id: i64) -> String {
    let Some(item) = board.item(id) else {
        return String::new();
    };
    let words = [
        item.text("title"),
        item.text("caption"),
        item.text("link_title"),
        item.text("text"),
    ];
    let first = words
        .into_iter()
        .filter(|words| item.kind != "stamp" || words.len() < 20)
        .find_map(|words| words.lines().map(str::trim).find(|line| !line.is_empty()));
    let first = first.or_else(|| {
        let name = item.picture_name.as_str();
        // `0012-house.png` is house.png.
        let name = name.split_once('-').map_or(name, |(_, rest)| rest);
        (!name.is_empty()).then_some(name)
    });
    match first {
        Some(words) => words.chars().take(60).collect(),
        None => match item.kind.as_str() {
            "pixmap" => tl("Picture"),
            "text" => tl("Note"),
            "group" => tc("kind", "Group"),
            "draw" => tl("Drawing"),
            "stamp" => tl("Stamp"),
            _ => tl("Element"),
        }
        .to_owned(),
    }
}
