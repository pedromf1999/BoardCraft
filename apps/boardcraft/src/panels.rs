//! The panels at the side and the windows over the board: layers, legend,
//! welcome, shortcuts, settings.

use std::collections::HashSet;

use board_core::board::{Board, Color, LegendEntry};
use board_core::letters;
use board_core::ops::{self, Beside};
use board_core::scene::drawing_order;
use board_core::text::USUAL_POINTS;
use eframe::egui::{
    self, Align2, Area, FontId, Id, Key, Order, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::app::App;
use crate::bars::Bars;
use crate::canvas::{Drawing, color32};
use crate::commands::{CTRL_NAME, Command, entry, with_key_names};
use crate::icons::Icon;
use crate::language::{fill, tl};
use crate::questions::After;
use crate::search::{Search, name_of};
use crate::theme;
use crate::widgets::{Picked, button_side, color_button, icon_button, strong_colors};

const ROW: f32 = 24.0;

/// What stays of each part of the side when the line between them is dragged
/// all the way.
const LEAST_LEGEND: f32 = 90.0;
const LEAST_LAYERS: f32 = 120.0;
const LEAST_PDFS: f32 = 130.0;

/// What is known of Ctrl+V when V goes up.
#[derive(Clone, Copy, Default)]
pub struct PasteKeys {
    /// It came as an event, so the key going up is not another one.
    pub is_done: bool,
    /// V went down as a letter.
    pub has_letter: bool,
    /// When Ctrl was last held.
    pub ctrl_at: f64,
}

pub struct Panels {
    pub hints: bool,
    pub settings: bool,
    pub settings_tab: crate::settings_window::Tab,
    /// Whether the letters of every language are there, to choose one.
    pub has_every_letter: bool,
    pub about: bool,
    /// What is new, since the version that ran here before.
    pub news: bool,
    pub news_since: String,
    /// The size in the window for one text size, while it is open.
    pub text_size: Option<f64>,
    pub layers: bool,
    pub legend: bool,
    pub pdfs: bool,
    /// Whether the right button was pressed in a cell being written.
    pub table_menu: bool,
    /// The right button was pressed on the title or caption being written.
    pub name_menu: bool,
    /// The cell under the right button, in a note that is only chosen.
    pub cell_at: Option<(i64, board_core::layout::Place)>,
    /// Dragging the board moves the window.
    pub moves_window: bool,
    pub paste: PasteKeys,
    /// Of the last word stamp.
    pub last_words: String,
    pub last_drawing: Drawing,
    pub search: Search,
    pub bars: Bars,

    /// The page whose name is being written, and the name.
    pub page_name: Option<(usize, String)>,
    pub is_new_name: bool,
    pub tab_places: Vec<(usize, egui::Rect)>,
    /// The page whose tab the mouse is dragging.
    pub dragged_tab: Option<usize>,

    open_groups: HashSet<i64>,
    layer_name: Option<(i64, String)>,
    is_new_layer_name: bool,
    /// What was chosen in the last frame, to show it in the list once.
    shown_layer: Option<i64>,
    legend_words: Option<(usize, String)>,
    /// The command that gets the next keys that are pressed.
    pub new_keys: Option<Command>,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            hints: false,
            settings: false,
            settings_tab: crate::settings_window::Tab::default(),
            has_every_letter: false,
            about: false,
            news: false,
            news_since: String::new(),
            text_size: None,
            layers: false,
            legend: false,
            pdfs: false,
            table_menu: false,
            name_menu: false,
            cell_at: None,
            moves_window: false,
            paste: PasteKeys::default(),
            last_words: String::new(),
            last_drawing: Drawing::Sketch,
            search: Search::default(),
            bars: Bars::default(),
            page_name: None,
            is_new_name: false,
            tab_places: Vec::new(),
            dragged_tab: None,
            open_groups: HashSet::new(),
            layer_name: None,
            is_new_layer_name: false,
            shown_layer: None,
            legend_words: None,
            new_keys: None,
        }
    }
}

/// One line of the list of layers.
struct Layer {
    id: i64,
    depth: usize,
    is_group: bool,
}

impl App {
    pub fn side_panels(&mut self, ui: &mut Ui) {
        let (layers, legend, pdfs) = (self.panels.layers, self.panels.legend, self.panels.pdfs);
        if !layers && !legend && !pdfs {
            return;
        }
        let side = egui::Panel::right("side")
            .default_size(self.settings.side_width)
            .size_range(180.0..=600.0)
            .show(ui, |ui| {
                if pdfs && !layers && !legend {
                    self.pdf_panel(ui);
                    return;
                }
                if pdfs {
                    // Room for what is above it stays.
                    let above = f32::from(layers) * LEAST_LAYERS + f32::from(legend) * LEAST_LEGEND;
                    let most = (ui.available_height() - above).max(LEAST_PDFS);
                    let below = egui::Panel::bottom("PDFs below")
                        .resizable(true)
                        .default_size(self.settings.pdfs_height)
                        .size_range(LEAST_PDFS..=most)
                        .frame(egui::Frame::new())
                        .show(ui, |ui| self.pdf_panel(ui));
                    let height = below.response.rect.height();
                    if height < most {
                        self.keep_side(|settings| &mut settings.pdfs_height, height);
                    }
                }
                if layers && legend {
                    let room = ui.available_height();
                    let most = (room - LEAST_LAYERS).max(LEAST_LEGEND);
                    let below = egui::Panel::bottom("legend below")
                        .resizable(true)
                        .default_size(self.settings.legend_height)
                        .size_range(LEAST_LEGEND..=most)
                        .frame(egui::Frame::new())
                        .show(ui, |ui| self.legend(ui));
                    // A low window makes it smaller only for now.
                    let height = below.response.rect.height();
                    if height < most {
                        self.keep_side(|settings| &mut settings.legend_height, height);
                    }
                    self.layers(ui);
                } else if layers {
                    self.layers(ui);
                } else {
                    self.legend(ui);
                }
            });
        let width = side.response.rect.width();
        self.keep_side(|settings| &mut settings.side_width, width);
    }

    /// Remembers how large a part of the side was made.
    pub fn keep_side(&mut self, part: fn(&mut crate::settings::Settings) -> &mut f32, size: f32) {
        let kept = part(&mut self.settings);
        if (*kept - size).abs() >= 1.0 {
            *kept = size;
            self.settings_changed = true;
        }
    }

    /// The colours that mean something on this page. They are offered first
    /// wherever a colour is chosen.
    pub fn legend_colors(&self) -> Vec<LegendEntry> {
        let page = &self.doc.editor.board().pages[self.doc.editor.page()];
        let mut entries: Vec<LegendEntry> = Vec::new();
        for entry in &page.legend {
            if entries.iter().all(|other| other.color != entry.color) {
                entries.push(entry.clone());
            }
        }
        entries
    }

    fn legend(&mut self, ui: &mut Ui) {
        panel_head(ui, tl("Legend"), &mut self.panels.legend);
        let page = self.doc.editor.page();
        let entries = self.doc.editor.board().pages[page].legend.clone();
        let mut new = None;
        if entries.is_empty() {
            ui.label(
                RichText::new(tl("Say what the colours of this board mean.")).color(theme::faint()),
            );
        }
        let all = egui::ScrollArea::vertical().auto_shrink(false);
        all.show(ui, |ui| {
            for (at, entry) in entries.iter().enumerate() {
                ui.horizontal(|ui| {
                    let now = Some(entry.color);
                    let picked = color_button(ui, None, now, &[], tl("Colour"), None);
                    if let Some(Picked::Color(color)) = picked {
                        let mut entries = entries.clone();
                        entries[at].color = color;
                        new = Some(entries);
                    }
                    let mut words = match &self.panels.legend_words {
                        Some((other, words)) if *other == at => words.clone(),
                        _ => entry.text.clone(),
                    };
                    // A line that is wider than the panel would make it grow
                    // with every frame.
                    let close = button_side(ui) + ui.spacing().item_spacing.x;
                    let room = vec2(
                        (ui.available_width() - close).max(40.0),
                        ui.spacing().interact_size.y,
                    );
                    let field = egui::TextEdit::singleline(&mut words).hint_text(tl("Meaning"));
                    let field = ui.add_sized(room, field);
                    if field.has_focus() {
                        self.panels.legend_words = Some((at, words.clone()));
                    }
                    if field.lost_focus() {
                        self.panels.legend_words = None;
                        if words != entry.text {
                            let mut entries = entries.clone();
                            entries[at].text = words;
                            new = Some(entries);
                        }
                    }
                    if icon_button(ui, Icon::Close, false, tl("Remove")).clicked() {
                        let mut entries = entries.clone();
                        entries.remove(at);
                        self.panels.legend_words = None;
                        new = Some(entries);
                    }
                });
            }
            if ui.button(tl("Add a Colour")).clicked() {
                let mut entries = entries.clone();
                let unused = |color: &Color| entries.iter().all(|entry| entry.color != *color);
                let color = strong_colors().find(unused);
                entries.push(LegendEntry {
                    color: color.unwrap_or(self.settings.line_color),
                    text: String::new(),
                });
                new = Some(entries);
            }
        });
        if let Some(entries) = new {
            self.doc
                .editor
                .change_pages(|board| board.pages[page].legend = entries);
        }
    }

    fn layers(&mut self, ui: &mut Ui) {
        panel_head(ui, tl("Layers"), &mut self.panels.layers);
        let ctx = ui.ctx().clone();
        let chosen = self.doc.editor.selection().to_vec();
        let mut scroll_to = None;
        if chosen.last().copied() != self.panels.shown_layer {
            self.panels.shown_layer = chosen.last().copied();
            if let Some(id) = chosen.last() {
                let over = self.doc.editor.board().holders(*id);
                self.panels.open_groups.extend(over);
                scroll_to = Some(*id);
            }
        }
        let page = self.doc.editor.page_id();
        let list = layers_of(self.doc.editor.board(), page, &self.panels.open_groups);
        if list.is_empty() {
            ui.label(RichText::new(tl("This page is empty.")).color(theme::faint()));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut scroll = egui::ScrollArea::vertical().auto_shrink(false);
        if let Some(at) = scroll_to.and_then(|id| list.iter().position(|layer| layer.id == id)) {
            let height = ui.available_height();
            let now = ctx.data(|data| data.get_temp::<f32>(Id::unique("layers at")));
            let now = now.unwrap_or(0.0);
            let top = at as f32 * ROW;
            if top < now || top + ROW > now + height {
                scroll = scroll.vertical_scroll_offset((top - height / 2.0).max(0.0));
            }
        }
        let mut dropped = None;
        let shown = scroll.show_rows(ui, ROW, list.len(), |ui, range| {
            for layer in &list[range] {
                if let Some(drop) = self.layer(ui, layer, &chosen) {
                    dropped = Some(drop);
                }
            }
        });
        ctx.data_mut(|data| {
            data.insert_temp(Id::unique("layers at"), shown.state.clamped_offset().y)
        });
        if let Some((moved, other, how)) = dropped {
            self.finish_writing(&ctx);
            self.doc.editor.change("Move Layer", |edit| {
                ops::put_beside(edit, &moved, other, how);
            });
        }
    }

    /// One line. Returns what was dropped on it.
    fn layer(
        &mut self,
        ui: &mut Ui,
        layer: &Layer,
        chosen: &[i64],
    ) -> Option<(Vec<i64>, i64, Beside)> {
        let id = layer.id;
        let size = vec2(ui.available_width(), ROW);
        let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let item = self.doc.editor.board().items.get(&id)?.clone();
        let is_chosen = chosen.contains(&id);
        let painter = ui.painter().clone();
        if is_chosen {
            painter.rect_filled(area, 4.0, theme::accent().gamma_multiply(0.35));
        } else if response.hovered() {
            painter.rect_filled(area, 4.0, theme::tint(12));
        }
        let mut left = area.left() + 4.0 + layer.depth as f32 * 14.0;
        if layer.is_group {
            let is_open = self.panels.open_groups.contains(&id);
            let place = egui::Rect::from_min_size(pos2(left, area.top()), vec2(16.0, ROW));
            let arrow = ui.interact(place, ui.scope_id().with(("open", id)), Sense::click());
            let c = place.center();
            let points = if is_open {
                vec![
                    c + vec2(-4.0, -2.0),
                    c + vec2(4.0, -2.0),
                    c + vec2(0.0, 3.5),
                ]
            } else {
                vec![
                    c + vec2(-2.0, -4.0),
                    c + vec2(3.5, 0.0),
                    c + vec2(-2.0, 4.0),
                ]
            };
            painter.add(egui::Shape::convex_polygon(
                points,
                theme::ink(),
                Stroke::NONE,
            ));
            if arrow.clicked() {
                if is_open {
                    self.panels.open_groups.remove(&id);
                } else {
                    self.panels.open_groups.insert(id);
                }
            }
        }
        left += 18.0;
        let color = ["header_color", "box_color", "caption_color", "color"]
            .iter()
            .find_map(|key| item.color(key))
            .unwrap_or(board_core::scene::USUAL_BAND);
        let swatch = egui::Rect::from_center_size(
            pos2(left + 6.0, area.center().y),
            egui::Vec2::splat(11.0),
        );
        painter.rect(
            swatch,
            2.0,
            color32(color),
            Stroke::new(1.0, theme::tint(70)),
            StrokeKind::Inside,
        );
        left += 18.0;
        let is_named = self
            .panels
            .layer_name
            .as_ref()
            .is_some_and(|(other, _)| *other == id);
        if is_named {
            self.name_layer(
                ui,
                id,
                egui::Rect::from_min_max(pos2(left, area.top()), area.max),
            );
            return None;
        }
        let name = name_of(self.doc.editor.board(), id);
        let ink = if is_chosen {
            theme::strong()
        } else {
            theme::ink()
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(name, FontId::proportional(13.0), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(area.right() - left - 4.0);
        let galley = painter.layout_job(job);
        let top = area.center().y - galley.size().y / 2.0;
        painter.galley(pos2(left, top), galley, ink);

        if response.clicked() {
            let ctx = ui.ctx().clone();
            self.finish_writing(&ctx);
            let modifiers = ui.input(|input| input.modifiers);
            let mut ids = chosen.to_vec();
            if modifiers.command || modifiers.shift {
                if is_chosen {
                    ids.retain(|other| *other != id);
                } else {
                    self.let_the_last_speak(&mut ids, id);
                    ids.push(id);
                }
            } else {
                ids = vec![id];
            }
            // Chosen here, it is already in view here.
            self.panels.shown_layer = ids.last().copied();
            self.doc.editor.select(ids);
        }
        if response.double_clicked() {
            if matches!(item.kind.as_str(), "text" | "group" | "pixmap") {
                let key = if item.kind == "pixmap" {
                    "caption"
                } else {
                    "title"
                };
                self.panels.layer_name = Some((id, item.text(key).to_owned()));
                self.panels.is_new_layer_name = true;
            } else {
                self.see_element(ui.ctx(), id);
            }
        }
        response.context_menu(|ui| {
            if ui.button(tl("See It")).clicked() {
                self.doc.editor.select(vec![id]);
                self.see_element(ui.ctx(), id);
                ui.close();
            }
            if ui.button(tl("Delete")).clicked() {
                let ctx = ui.ctx().clone();
                self.doc.editor.select(vec![id]);
                self.run(&ctx, Command::Delete);
                ui.close();
            }
        });
        let is_dragged = response.dragged();
        response.dnd_set_drag_payload(id);
        let mut dropped = None;
        if !is_dragged
            && let Some(moved) = response.dnd_hover_payload::<i64>()
            && let Some(mouse) = ui.input(|input| input.pointer.latest_pos())
        {
            let part = (mouse.y - area.top()) / ROW;
            let how = if layer.is_group && (0.3..0.7).contains(&part) {
                Beside::Inside
            } else if part < 0.5 {
                Beside::Above
            } else {
                Beside::Below
            };
            let line = Stroke::new(2.0, theme::accent());
            match how {
                Beside::Inside => {
                    painter.rect_stroke(area, 4.0, line, StrokeKind::Inside);
                }
                Beside::Above => {
                    painter.hline(area.x_range(), area.top() + 1.0, line);
                }
                Beside::Below => {
                    painter.hline(area.x_range(), area.bottom() - 1.0, line);
                }
            }
            if response.dnd_release_payload::<i64>().is_some() {
                let moved = if chosen.contains(&moved) {
                    chosen.to_vec()
                } else {
                    vec![*moved]
                };
                dropped = Some((moved, id, how));
            }
        }
        let date = |key: &str| match item.text(key) {
            "" => tl("unknown").to_owned(),
            date => date.replace('T', " "),
        };
        response.on_hover_ui(|ui| {
            ui.label(fill("Made: {date}", &[("date", &date("created"))]));
            ui.label(fill(
                "Words changed: {date}",
                &[("date", &date("modified"))],
            ));
        });
        dropped
    }

    fn name_layer(&mut self, ui: &mut Ui, id: i64, place: egui::Rect) {
        let Some((_, words)) = &mut self.panels.layer_name else {
            return;
        };
        let field = ui.put(place, egui::TextEdit::singleline(words));
        if std::mem::take(&mut self.panels.is_new_layer_name) {
            field.request_focus();
        } else if field.lost_focus() {
            let words = board_core::typing::one_line(words);
            self.panels.layer_name = None;
            if !ui.input(|input| input.key_pressed(Key::Escape)) {
                self.set_name(id, &words);
            }
        }
    }

    pub fn see_element(&mut self, ctx: &egui::Context, id: i64) {
        let bounds = self.doc.scene(ctx).bounds_of(id);
        self.see(bounds);
    }

    /// The boards opened last, on a board with nothing in it.
    pub fn welcome(&mut self, ctx: &egui::Context) {
        if self.opening.is_some() {
            return;
        }
        let middle = self.canvas_area.center();
        let is_first = self.doc.is_empty() && self.doc.editor.board().pages.len() == 1;
        let has_window = self.panels.hints
            || self.panels.settings
            || self.panels.about
            || self.panels.news
            || self.assistant.is_open;
        if self.doc.is_sketch()
            || !is_first
            || self.writing.is_some()
            || has_window
            || self.tool.is_busy()
        {
            return;
        }
        let mut open = None;
        let mut run = None;
        // Without its edges, and what is over the boards.
        let room = (self.canvas_area.size() - vec2(80.0, 292.0)).max(vec2(0.0, 150.0));
        Area::new(Id::unique("welcome"))
            .order(Order::Middle)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(middle)
            .show(ctx, |ui| {
                theme::floating()
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_width(self.welcome_width(room.x));
                        ui.label(RichText::new(board_core::APP_NAME).size(26.0).strong());
                        ui.label(
                            RichText::new(with_key_names(tl(
                                "Drop pictures here, paste, or press Ctrl+T to write.",
                            )))
                            .color(theme::faint()),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let is_first = self.settings.recent.is_empty();
                            for command in [
                                Command::Open,
                                Command::InsertPictures,
                                Command::Tutorial,
                                Command::Hints,
                            ] {
                                let mut button = egui::Button::new(tl(entry(command).name));
                                if is_first && command == Command::Tutorial {
                                    button = button.fill(theme::accent().gamma_multiply(0.6));
                                }
                                if ui.add(button).clicked() {
                                    run = Some(command);
                                }
                            }
                        });
                        if self.settings.recent.is_empty() {
                            return;
                        }
                        ui.add_space(14.0);
                        open = self.recent_boards(ui, room);
                    });
            });
        if let Some(command) = run {
            self.run(ctx, command);
        }
        if let Some(path) = open {
            self.leave_board(ctx, After::Open(path));
        }
    }

    /// The card with the shortcuts, as they are now.
    pub fn hints(&mut self, ctx: &egui::Context) {
        if !self.panels.hints {
            return;
        }
        let on_sketch = self.doc.is_sketch();
        let commands = [
            Command::Open,
            Command::Save,
            Command::Paste,
            Command::Undo,
            Command::Redo,
            Command::SeeAll,
            Command::SeeSelection,
            Command::ZoomIn,
            Command::ZoomOut,
            Command::Find,
            Command::LastTool,
            Command::EditText,
            Command::InsertNote,
            Command::InsertTasks,
            Command::InsertTable,
            Command::Group,
            Command::Ungroup,
            Command::Pin,
            Command::Crop,
            Command::Gray,
            Command::FlipHorizontal,
            Command::FlipVertical,
            Command::ToTop,
            Command::ToBottom,
            Command::SnapToGrid,
            Command::Reading,
            Command::Layers,
            Command::Legend,
            Command::Music,
            Command::NewPage,
            Command::NextPage,
            Command::PreviousPage,
            Command::FullScreen,
            Command::Settings,
        ];
        let (wheel, click, drag) = (tl("Wheel"), tl("Click"), tl("Drag"));
        let mouse = [
            (tl("Zoom"), wheel.to_owned()),
            (tl("Move around"), tl("Middle button").to_owned()),
            (tl("Move sideways"), format!("Shift+{wheel}")),
            (tl("Choose more"), format!("Shift+{click}")),
            (tl("Choose less"), format!("{CTRL_NAME}+{click}")),
            (tl("Snap to others"), format!("Shift+{drag}")),
            (tl("Out of a group"), format!("Alt+{drag}")),
            (tl("Open a link"), format!("{CTRL_NAME}+{click}")),
        ];
        let on_paper = [
            (tl("Zoom"), wheel.to_owned()),
            (tl("Move around"), format!("{}+{drag}", tl("Space"))),
            (tl("Pick a Colour"), format!("Alt+{click}")),
            (tl("Straight Line"), format!("Shift+{drag}")),
        ];
        let sketches = crate::commands::COMMANDS.iter().map(|entry| entry.command);
        let commands: Vec<Command> = if on_sketch {
            let own = sketches.filter(|other| entry(*other).menu == crate::commands::Menu::Sketch);
            let first = [
                Command::Undo,
                Command::Redo,
                Command::Paste,
                Command::SeeAll,
            ];
            first.into_iter().chain(own).collect()
        } else {
            commands.to_vec()
        };
        let mouse: &[(&str, String)] = if on_sketch { &on_paper } else { &mouse };
        let mut lines: Vec<(String, String)> = commands
            .into_iter()
            .map(|command| {
                let name = tl(entry(command).name).trim_end_matches('…').to_owned();
                (
                    name,
                    self.shortcuts.text_on_page(command, self.doc.is_sketch()),
                )
            })
            .filter(|(_, keys)| !keys.is_empty())
            .collect();
        lines.extend(
            mouse
                .iter()
                .map(|(name, keys)| ((*name).to_owned(), keys.clone())),
        );
        let mut is_open = true;
        egui::Window::new(tl("Shortcuts"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                let half = lines.len().div_ceil(2);
                ui.horizontal_top(|ui| {
                    for (at, column) in lines.chunks(half).enumerate() {
                        egui::Grid::new(("keys", at))
                            .num_columns(2)
                            .spacing(vec2(28.0, 6.0))
                            .show(ui, |ui| {
                                for (name, keys) in column {
                                    ui.label(name);
                                    ui.label(RichText::new(keys).color(theme::faint()));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(24.0);
                    }
                });
            });
        self.panels.hints &= is_open;
    }

    pub fn has_one_size(&self) -> bool {
        self.doc.editor.board().text_size.is_some()
    }

    /// Opens the window with the size of the chosen note, or else the one
    /// that most notes of the page have.
    pub fn open_text_size(&mut self, ctx: &egui::Context) {
        if self.panels.text_size.take().is_some() {
            return;
        }
        self.finish_naming();
        self.finish_writing(ctx);
        let editor = &self.doc.editor;
        let (board, page) = (editor.board(), editor.page_id());
        let chosen = self.chosen_of("text").first().copied();
        let mut sizes: Vec<f64> = board
            .items
            .values()
            .filter(|item| item.page == page && item.kind == "text" && !item.is_pinned())
            .map(|item| board.size_of_note(item.id))
            .filter(|size| size.is_finite())
            .collect();
        sizes.sort_by(f64::total_cmp);
        let size = board
            .text_size
            .or(chosen.map(|id| board.size_of_note(id)))
            .or(sizes.get(sizes.len() / 2).copied())
            .unwrap_or(USUAL_POINTS);
        let (least, most) = letters::SIZES;
        self.panels.text_size = Some(((size * 10.0).round() / 10.0).clamp(least, most));
    }

    /// Where all letters of the board get one size.
    pub fn text_size_window(&mut self, ctx: &egui::Context) {
        let Some(mut size) = self.panels.text_size.filter(|_| !self.doc.is_sketch()) else {
            return;
        };
        let mut is_on = self.has_one_size();
        let mut for_new = self.settings.text_size.is_some();
        let (mut stays_open, mut changed) = (true, false);
        egui::Window::new(tl("One Text Size"))
            .open(&mut stays_open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                ui.set_max_width(340.0);
                ui.horizontal(|ui| {
                    let all = ui.checkbox(&mut is_on, tl("All text on this board has the size"));
                    let speed = size / 100.0;
                    let field = egui::DragValue::new(&mut size)
                        .range(letters::SIZES.0..=letters::SIZES.1)
                        .speed(speed)
                        .max_decimals(1)
                        .suffix(" pt");
                    changed = ui.add(field).changed() || all.changed();
                });
                changed |= ui.checkbox(&mut for_new, tl("New boards too")).changed();
                ui.add_space(4.0);
                let about = tl(
                    "Notes and captions keep it, and titles are twice as large, at any zoom and in elements of any size. Turn it off, and all are as large as before.",
                );
                ui.label(RichText::new(about).color(theme::faint()));
            });
        if changed {
            self.finish_naming();
            self.finish_writing(ctx);
            let wanted = is_on.then_some(size);
            if self.doc.editor.board().text_size != wanted {
                let editor = &mut self.doc.editor;
                editor.change_pages(|board| board.set_text_size(wanted));
            }
            self.settings.text_size = for_new.then_some(size);
            self.settings_changed = true;
        }
        self.panels.text_size = stays_open.then_some(size);
    }

    pub fn about_window(&mut self, ctx: &egui::Context) {
        if !self.panels.about {
            return;
        }
        egui::Window::new(tl("About"))
            .open(&mut self.panels.about)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                ui.label(RichText::new(board_core::APP_NAME).size(22.0).strong());
                ui.label(fill(
                    "Version {number}",
                    &[("number", env!("CARGO_PKG_VERSION"))],
                ));
                ui.label(tl("An infinite board for pictures and notes."));
                ui.label(RichText::new("MIT or Apache-2.0").color(theme::faint()));
            });
    }
}

pub fn panel_head(ui: &mut Ui, name: &str, is_open: &mut bool) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, false, tl("Close")).clicked() {
                *is_open = false;
            }
        });
    });
    ui.separator();
}

/// The elements of a page as a list, the top one first, with what is in the
/// open groups. Stamps belong to what they are on.
fn layers_of(board: &Board, page: i64, open: &HashSet<i64>) -> Vec<Layer> {
    use std::collections::HashMap;
    let mut held: HashMap<Option<i64>, Vec<&board_core::board::Item>> = HashMap::new();
    for (id, item) in &board.items {
        if item.page == page && item.kind != "stamp" {
            held.entry(board.holder(*id)).or_default().push(item);
        }
    }
    for items in held.values_mut() {
        items.sort_by(|a, b| drawing_order(a, b));
    }
    let mut layers = Vec::new();
    let mut waiting: Vec<(i64, usize)> = Vec::new();
    let mut add = |waiting: &mut Vec<(i64, usize)>, holder: Option<i64>, depth: usize| {
        let items = held.remove(&holder).unwrap_or_default();
        waiting.extend(items.into_iter().map(|item| (item.id, depth)));
    };
    add(&mut waiting, None, 0);
    while let Some((id, depth)) = waiting.pop() {
        let is_group = board.item(id).is_some_and(|item| item.kind == "group");
        layers.push(Layer {
            id,
            depth,
            is_group,
        });
        if open.contains(&id) || !is_group {
            add(&mut waiting, Some(id), depth + 1);
        }
    }
    layers
}
