//! The menus, the toolbar, and the bar beside what is chosen.

use board_core::board::Color;
use board_core::ops;
use board_core::scene;
use board_core::stamps::STAMP_KINDS;
use board_core::text::ListKind;
use board_core::typing::Typing;
use eframe::egui::{
    self, Area, Color32, Id, MenuBar, Order, Popup, Pos2, Rect, RichText, Sense, Ui, Vec2, pos2,
    vec2,
};

use crate::app::App;
use crate::canvas::{Drawing, Tool, beside, color32};
use crate::commands::{COMMANDS, Command, Menu, entry};
use crate::icons::{self, Icon};
use crate::language::{fill, step_of, tl};
use crate::questions::Question;
use crate::theme;
use crate::tutorial::{self, Spot};
use crate::widgets::{Picked, button_side, color_button, divider, icon_button, named_button};

/// Near the left or right of the window the toolbar stands upright.
const UPRIGHT_WITHIN: f32 = 60.0;

/// The toolbar and what hangs from it.
#[derive(Default)]
pub struct Bars {
    /// Where the toolbar was in the last frame.
    pub tools: Option<Rect>,
    grabbed: Option<Vec2>,
    pub strip: Option<Strip>,
    strip_size: Vec2,
    selection_size: Vec2,
}

impl Bars {
    pub fn selection_size(&self) -> Vec2 {
        self.selection_size
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    Drawings,
    Stamps,
}

const DRAWINGS: [(Drawing, Icon, Command); 10] = [
    (Drawing::Sketch, Icon::Draw, Command::Sketch),
    (Drawing::Line, Icon::Line, Command::Line),
    (Drawing::Curve, Icon::Curve, Command::Curve),
    (Drawing::Arrow, Icon::Arrow, Command::Arrow),
    (
        Drawing::CurvedArrow,
        Icon::CurvedArrow,
        Command::CurvedArrow,
    ),
    (Drawing::Circle, Icon::Circle, Command::Circle),
    (Drawing::Square, Icon::Square, Command::Square),
    (Drawing::Triangle, Icon::Triangle, Command::Triangle),
    (Drawing::Pentagon, Icon::Pentagon, Command::Pentagon),
    (Drawing::Hexagon, Icon::Hexagon, Command::Hexagon),
];

/// The name of a page as it shows. In the file, the ones that nobody named
/// are `Page 1` or `Sketch 1` in every language.
pub fn page_name(name: &str) -> String {
    let is_number = |count: &&str| count.parse::<u32>().is_ok();
    if let Some(count) = name.strip_prefix("Page ").filter(is_number) {
        fill("Page {count}", &[("count", count)])
    } else if let Some(count) = name.strip_prefix("Sketch ").filter(is_number) {
        fill("Sketch {count}", &[("count", count)])
    } else if let Some((original, count)) = name.rsplit_once(" (")
        && count
            .strip_suffix(')')
            .is_some_and(|count| is_number(&count))
    {
        // A copy of a page.
        format!("{} ({count}", page_name(original))
    } else {
        name.to_owned()
    }
}

type Change = Box<dyn FnOnce(&mut App)>;

/// What a new page can be.
fn new_page_menu(ui: &mut Ui) -> Option<Change> {
    let mut change: Option<Change> = None;
    ui.set_min_width(190.0);
    if ui.button(tl("New Page")).clicked() {
        change = Some(Box::new(|app| app.add_page()));
        ui.close();
    }
    ui.separator();
    ui.label(RichText::new(tl("Sketch Page")).color(theme::faint()));
    for (name, size) in crate::sketching::PAPERS {
        let numbers = format!("{} × {}", size[0], size[1]);
        let button = egui::Button::new(tl(name)).shortcut_text(numbers);
        if ui.add(button).clicked() {
            change = Some(Box::new(move |app| app.add_sketch(size)));
            ui.close();
        }
    }
    change
}

impl App {
    /// The same on a sketch page.
    fn can_run_on_sketch(&self, command: Command) -> bool {
        let Some(session) = self.doc.sketch() else {
            return true;
        };
        let sketch = &session.sketch;
        let (undo, redo) = sketch.next_steps();
        let is_empty = sketch.active_layer().pixels.is_empty();
        match command {
            Command::Undo => undo.is_some(),
            Command::Redo => redo.is_some(),
            Command::Cut
            | Command::CopyLayer
            | Command::Delete
            | Command::FlipHorizontal
            | Command::FlipVertical
            | Command::TurnLeft
            | Command::TurnRight => !is_empty,
            Command::SelectNone | Command::TurnChoice => sketch.choice().is_some(),
            Command::DeleteLayer => sketch.layers().len() > 1,
            Command::MergeLayer | Command::ToBottom => sketch.active() > 0,
            Command::ToTop => sketch.active() + 1 < sketch.layers().len(),
            _ => true,
        }
    }

    pub fn menu_bar(&mut self, ui: &mut Ui) {
        let mut run = None;
        egui::Panel::top("menu").show(ui, |ui| {
            MenuBar::new().ui(ui, |ui| {
                let on_sketch = self.doc.is_sketch();
                for (menu, name) in Menu::ALL {
                    let is_there = match menu {
                        Menu::Images | Menu::Text => !on_sketch,
                        Menu::Sketch => on_sketch,
                        _ => true,
                    };
                    if !is_there {
                        continue;
                    }
                    let button = ui.menu_button(tl(name), |ui| {
                        ui.set_min_width(230.0);
                        run = run.or(self.menu(ui, menu));
                    });
                    tutorial::mark(ui.ctx(), Spot::Menu(menu), button.response.rect);
                }
            });
        });
        if let Some(command) = run {
            self.run(ui.ctx(), command);
        }
    }

    fn menu(&mut self, ui: &mut Ui, menu: Menu) -> Option<Command> {
        let mut run = None;
        let mut group = None;
        for entry in COMMANDS.iter().filter(|entry| entry.menu == menu) {
            if group.is_some_and(|group| group != entry.group) {
                ui.separator();
            }
            group = Some(entry.group);
            if self.menu_entry(ui, entry.command) {
                run = Some(entry.command);
            }
            if entry.command == Command::Open {
                self.recent_menu(ui);
            }
        }
        run
    }

    /// One line of a menu. `true` when it was clicked.
    pub fn menu_entry(&mut self, ui: &mut Ui, command: Command) -> bool {
        let name = match command {
            Command::Undo | Command::Redo => {
                let (undo, redo) = self.doc.next_steps();
                let step = if command == Command::Undo { undo } else { redo };
                match step {
                    Some(step) => step_of(tl(entry(command).name), step),
                    None => tl(entry(command).name).to_owned(),
                }
            }
            Command::Lock if self.is_on(command) => tl("Unlock Group").to_owned(),
            _ => tl(entry(command).name).to_owned(),
        };
        let mark = if self.is_on(command) { "✔ " } else { "" };
        let button = egui::Button::new(format!("{mark}{name}"))
            .shortcut_text(self.shortcuts.text_on_page(command, self.doc.is_sketch()));
        ui.add_enabled(self.can_run(command), button).clicked()
    }

    fn recent_menu(&mut self, ui: &mut Ui) {
        let recent = self.settings.recent.clone();
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button(tl("Open Recent"), |ui| {
                for path in recent {
                    let name = crate::document::file_name(&path);
                    let button = ui.button(name).on_hover_text(path.to_string_lossy());
                    if button.clicked() {
                        ui.close();
                        self.leave_board(ui.ctx(), crate::questions::After::Open(path));
                    }
                }
            });
        });
    }

    /// Whether a command that switches something is on.
    pub fn is_on(&self, command: Command) -> bool {
        let settings = &self.settings;
        let groups = || self.chosen_of("group");
        if self.doc.is_sketch() {
            match command {
                Command::Layers => return settings.sketch_layers,
                Command::Mirror => return self.hand.is_mirrored,
                _ if self.hand.tool.command() == command => return true,
                _ => {}
            }
        }
        match command {
            Command::Grid => settings.grid,
            Command::SnapToGrid => settings.snap_to_grid,
            Command::Reading => settings.reading,
            Command::TextSize => self.has_one_size(),
            Command::Layers => self.panels.layers,
            Command::Legend => self.panels.legend,
            Command::Pdfs => self.panels.pdfs,
            Command::EditText => self.tool == Tool::Text,
            Command::Music => settings.music,
            Command::Calculator => settings.calculator,
            Command::Clock => settings.clock,
            Command::Assistant => self.assistant.is_open,
            Command::OnTop => settings.always_on_top,
            Command::HideMenu => settings.hide_menu,
            Command::MoveWindow => self.panels.moves_window,
            Command::Lock => {
                let groups = groups();
                !groups.is_empty() && groups.iter().all(|id| self.has_flag(*id, "locked"))
            }
            Command::Gray => self.all_pictures("grayscale"),
            Command::LinkCard => self.all_pictures("link_card"),
            Command::NumberTasks => self.words_have(board_core::typing::Typing::numbers_tasks),
            Command::PinsPanel => {
                let board = self.doc.editor.board();
                board.pages[self.doc.editor.page()].pins.minimized
            }
            _ => false,
        }
    }

    fn all_pictures(&self, key: &str) -> bool {
        let pictures = self.chosen_of("pixmap");
        !pictures.is_empty() && pictures.iter().all(|id| self.has_flag(*id, key))
    }

    /// Whether a command has something to work on now.
    pub fn can_run(&self, command: Command) -> bool {
        let chosen = self.doc.editor.selection().len();
        let has = |kind: &str| !self.chosen_of(kind).is_empty();
        let (undo, redo) = self.doc.next_steps();
        if self.doc.is_sketch() {
            return crate::commands::is_on_sketches(command) && self.can_run_on_sketch(command);
        }
        let writes = self.writing.is_some() || self.naming.is_some();
        if writes && matches!(command, Command::Cut | Command::Copy) {
            return self.typing_now().is_some_and(Typing::has_selection);
        }
        match command {
            Command::NextPage => self.doc.editor.page() + 1 < self.doc.editor.board().pages.len(),
            Command::PreviousPage => self.doc.editor.page() > 0,
            Command::Undo => undo.is_some() || writes,
            Command::Redo => redo.is_some() || writes,
            Command::Cut
            | Command::Copy
            | Command::Delete
            | Command::SelectNone
            | Command::SeeSelection
            | Command::Group
            | Command::ToTop
            | Command::ToBottom
            | Command::FlipHorizontal
            | Command::FlipVertical
            | Command::TurnLeft
            | Command::TurnRight
            | Command::Reset => chosen > 0,
            Command::Ungroup | Command::Lock => has("group"),
            Command::ArrangeOptimal
            | Command::ArrangeRow
            | Command::ArrangeColumn
            | Command::ArrangeGrid
            | Command::SameHeight
            | Command::SameWidth
            | Command::SameSize => chosen > 1,
            Command::Crop | Command::Caption => self.chosen_of("pixmap").len() == 1 && chosen == 1,
            Command::Gray
            | Command::ThickerOutline
            | Command::ThinnerOutline
            | Command::MoreOpaque
            | Command::LessOpaque => has("pixmap"),
            Command::LinkCard | Command::LinkText => !self.chosen_links().is_empty(),
            Command::NextPdfPage | Command::PreviousPdfPage => self.chosen_pdf().is_some(),
            Command::SaveOriginal => self.chosen_file().is_some(),
            Command::LinkPreview => !self.chosen_link_notes().is_empty(),
            Command::Larger | Command::Smaller if self.has_one_size() => !writes && has("pixmap"),
            Command::Larger | Command::Smaller => writes || has("text") || has("pixmap"),
            Command::Bold
            | Command::Italic
            | Command::Underline
            | Command::Strike
            | Command::AlignLeft
            | Command::AlignCenter
            | Command::AlignRight
            | Command::List
            | Command::NumberedList
            | Command::Tasks
            | Command::NumberTasks
            | Command::SpaceOut => writes || has("text"),
            Command::Title => chosen == 1 && (has("text") || has("group")),
            Command::Pin => has("text") || has("pixmap"),
            Command::FindNext | Command::FindPrevious => self.panels.search.can_go_on(),
            _ => true,
        }
    }

    /// The menu of the right mouse button.
    pub fn context_menu(&mut self, response: &egui::Response) {
        if self.writing.is_some() || (self.naming.is_some() && self.panels.name_menu) {
            self.writing_menu(response);
            return;
        }
        if self.cropping.is_some() {
            return;
        }
        if response.long_touched() && !self.waits_for_menu() {
            // Drawing slowly is not asking for the menu.
            return;
        }
        let ctx = response.ctx.clone();
        let mut run = None;
        let mut in_cell = None;
        let shown = Popup::context_menu(response).show(|ui| {
            ui.set_min_width(230.0);
            let chosen = self.doc.editor.selection().len();
            in_cell = self.cell_menu(ui);
            let mut lines: Vec<&[Command]> = Vec::new();
            if chosen > 0 {
                lines.push(&[Command::Cut, Command::Copy, Command::Paste, Command::Delete]);
                if chosen == 1 && !self.chosen_of("pixmap").is_empty() {
                    lines.push(&[Command::Crop, Command::Caption, Command::Gray, Command::Pin]);
                    lines.push(&[Command::SaveOriginal]);
                } else if chosen == 1 && !self.chosen_of("text").is_empty() {
                    lines.push(&[Command::Title, Command::Pin]);
                } else if chosen == 1 && !self.chosen_of("group").is_empty() {
                    lines.push(&[Command::Title, Command::Lock]);
                }
                lines.push(&[Command::Group, Command::Ungroup]);
                lines.push(&[Command::ToTop, Command::ToBottom]);
                if chosen > 1 {
                    lines.push(&[
                        Command::ArrangeOptimal,
                        Command::ArrangeRow,
                        Command::ArrangeColumn,
                        Command::ArrangeGrid,
                    ]);
                }
            } else {
                lines.push(&[Command::Paste, Command::SelectAll]);
                lines.push(&[
                    Command::InsertNote,
                    Command::InsertTasks,
                    Command::InsertTable,
                    Command::InsertPictures,
                ]);
                lines.push(&[Command::SeeAll, Command::Grid, Command::Find]);
                lines.push(&[Command::Open, Command::Save, Command::Settings]);
            }
            if self.settings.hide_menu {
                lines.push(&[Command::HideMenu]);
            }
            for (at, commands) in lines.into_iter().enumerate() {
                if at > 0 {
                    ui.separator();
                }
                for command in commands {
                    if self.menu_entry(ui, *command) {
                        run = Some(*command);
                    }
                }
            }
        });
        if let Some(command) = run {
            self.run(&ctx, command);
            self.menu_at = None;
        } else if let Some(change) = in_cell {
            self.change_cell(&ctx, change);
        } else if shown.is_none() && !response.secondary_clicked() {
            self.menu_at = None;
            self.panels.cell_at = None;
        }
    }

    pub fn page_tabs(&mut self, ui: &mut Ui) {
        let count = self.doc.editor.board().pages.len();
        if self.measurement.is_some() {
            return;
        }
        let current = self.doc.editor.page();
        let ctx = ui.ctx().clone();
        let mut show = None;
        let mut change: Option<Change> = None;
        egui::Panel::top("pages").show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .scroll_source(egui::scroll_area::ScrollSource::MOUSE_WHEEL)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let mut places = Vec::new();
                        for at in 0..count {
                            let page = &self.doc.editor.board().pages[at];
                            let (name, color) = (page_name(&page.name), page.color);
                            let is_sketch = page.sketch().is_some();
                            if let Some((naming, text)) = &mut self.panels.page_name
                                && *naming == at
                            {
                                let field = egui::TextEdit::singleline(text).desired_width(120.0);
                                let field = ui.add(field);
                                if self.panels.is_new_name {
                                    field.request_focus();
                                    self.panels.is_new_name = false;
                                } else if field.lost_focus() {
                                    let text = text.trim().to_owned();
                                    let keep = !ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    self.panels.page_name = None;
                                    if keep && !text.is_empty() && text != name {
                                        change = Some(Box::new(move |app| {
                                            app.doc.editor.change_pages(|board| {
                                                board.pages[at].name = text;
                                            });
                                        }));
                                    }
                                }
                                continue;
                            }
                            let tab = tab(ui, &name, color, at == current, is_sketch);
                            places.push((at, tab.rect));
                            if tab.clicked() {
                                show = Some(at);
                            }
                            if tab.double_clicked() {
                                self.panels.page_name = Some((at, name.clone()));
                                self.panels.is_new_name = true;
                            }
                            if tab.drag_started() {
                                self.panels.dragged_tab = Some(at);
                            }
                            tab.context_menu(|ui| {
                                if ui.button(tl("Rename")).clicked() {
                                    self.panels.page_name = Some((at, name.clone()));
                                    self.panels.is_new_name = true;
                                    ui.close();
                                }
                                ui.menu_button(tl("Tab Colour"), |ui| {
                                    let legend = &self.legend_colors();
                                    let picked = crate::widgets::color_menu(
                                        ui,
                                        color,
                                        legend,
                                        Some(tl("No Colour")),
                                    );
                                    if let Some(picked) = picked {
                                        let color = match picked {
                                            Picked::Color(color) => Some(color),
                                            Picked::None => None,
                                        };
                                        change = Some(Box::new(move |app| {
                                            app.doc.editor.change_pages(|board| {
                                                board.pages[at].color = color;
                                            });
                                        }));
                                    }
                                });
                                if ui.button(tl("Duplicate Page")).clicked() {
                                    let ctx = ctx.clone();
                                    change =
                                        Some(Box::new(move |app| app.duplicate_page(&ctx, at)));
                                    ui.close();
                                }
                                ui.menu_button(tl("New Page"), |ui| {
                                    if let Some(new) = new_page_menu(ui) {
                                        change = Some(new);
                                    }
                                });
                                ui.separator();
                                let delete = egui::Button::new(tl("Delete Page…"));
                                if ui.add_enabled(count > 1, delete).clicked() {
                                    change = Some(Box::new(move |app| app.ask_to_delete_page(at)));
                                    ui.close();
                                }
                            });
                        }
                        self.panels.tab_places = places;
                        if !ctx.input(|input| input.pointer.primary_down()) {
                            self.panels.dragged_tab = None;
                        }
                        // The page being dragged is remembered: tabs are told
                        // apart by their place, which it leaves on the way.
                        if let Some(at) = self.panels.dragged_tab
                            && let Some(mouse) = ctx.input(|input| input.pointer.interact_pos())
                            && let Some(to) = tab_moves_to(at, mouse.x, &self.panels.tab_places)
                        {
                            self.panels.dragged_tab = Some(to);
                            change = Some(Box::new(move |app| {
                                app.doc.editor.change_pages(|board| {
                                    let page = board.pages.remove(at);
                                    board.pages.insert(to, page);
                                });
                            }));
                        }
                        let plus = icon_button(ui, Icon::Plus, false, tl("New page"));
                        let tabs = self.panels.tab_places.iter().map(|(_, tab)| *tab);
                        let tabs = tabs.fold(plus.rect, Rect::union);
                        tutorial::mark(ui.ctx(), Spot::Tabs, tabs);
                        Popup::menu(&plus).show(|ui| {
                            if let Some(new) = new_page_menu(ui) {
                                change = Some(new);
                            }
                        });
                    });
                });
        });
        if let Some(page) = show {
            self.show_page(&ctx, page);
        }
        if let Some(change) = change {
            self.finish_writing(&ctx);
            change(self);
        }
    }

    fn ask_to_delete_page(&mut self, at: usize) {
        let board = self.doc.editor.board();
        let id = board.pages[at].id;
        if board.items.values().any(|item| item.page == id) {
            self.question = Some(Question::DeletePage(at));
        } else {
            self.doc.editor.delete_page(at);
        }
    }

    pub fn new_page(&mut self, ctx: &egui::Context) {
        self.finish_writing(ctx);
        self.add_page();
    }

    /// Puts a copy of a page beside it, and shows it.
    pub fn duplicate_page(&mut self, ctx: &egui::Context, at: usize) {
        self.finish_naming();
        self.finish_writing(ctx);
        self.finish_crop(true);
        self.let_hand_go();
        self.doc.write_sketches();
        let mut copy = None;
        self.doc.editor.change_pages(|board| {
            copy = board_core::clip::copy_page(board, at);
        });
        if let Some(copy) = copy {
            self.show_page(ctx, copy);
        }
    }

    fn add_page(&mut self) {
        self.doc.editor.change_pages(|board| {
            let id = board.new_page_id();
            let name = (board.pages.len() + 1..)
                .map(|count| format!("Page {count}"))
                .find(|name| board.pages.iter().all(|page| page.name != *name));
            let page = board_core::board::Page::new(id, &name.unwrap_or_default());
            board.pages.push(page);
        });
        let last = self.doc.editor.board().pages.len() - 1;
        self.forget_search();
        self.doc.editor.show_page(last);
    }

    /// The toolbar, which can be dragged by its grip.
    pub fn tool_bar(&mut self, ctx: &egui::Context) {
        let window = self.canvas_area;
        let size = self
            .panels
            .bars
            .tools
            .map_or(vec2(440.0, 40.0), |rect| rect.size());
        let place = |corner: f32, offset: f32, low: f32, high: f32, side: f32| {
            let at = if corner < 0.5 {
                low + offset
            } else {
                high - offset - side
            };
            at.min(high - side - 4.0).max(low + 4.0)
        };
        let [right, bottom] = self.settings.bar_corner;
        let [x, y] = self.settings.bar_offset;
        let at = pos2(
            place(right, x, window.left(), window.right(), size.x),
            place(bottom, y, window.top(), window.bottom(), size.y),
        );
        let is_upright = self.settings.bar_upright;
        let shown = Area::new(Id::unique("tools"))
            .order(Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .show(ctx, |ui| {
                theme::floating().show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                    let layout = if is_upright {
                        egui::Layout::top_down(egui::Align::Center)
                    } else {
                        egui::Layout::left_to_right(egui::Align::Center)
                    };
                    // What a small window has no room for goes on beside it.
                    let side = button_side(ui);
                    let most = window.size() - Vec2::splat(24.0);
                    let room = if is_upright {
                        vec2(side, most.y.max(side))
                    } else {
                        vec2(most.x.max(side), side)
                    };
                    let layout = layout.with_main_wrap(true);
                    ui.allocate_ui_with_layout(room, layout, |ui| self.tool_buttons(ui));
                });
            });
        self.panels.bars.tools = Some(shown.response.rect);
        self.strip(ctx, shown.response.rect);
    }

    fn tool_buttons(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        tutorial::forget_buttons(&ctx);
        self.grip(ui);
        let mut run = None;
        let is_free = self.tool == Tool::Select && self.panels.bars.strip.is_none();
        if icon_button(ui, Icon::Select, is_free, tl("Select (Esc)")).clicked() {
            self.tool = Tool::Select;
            self.panels.bars.strip = None;
            self.last_stamp = None;
        }
        self.icon_buttons(ui, &mut run, &[(Icon::EditText, Command::EditText)]);
        divider(ui);
        for (icon, command) in [
            (Icon::Picture, Command::InsertPictures),
            (Icon::Note, Command::InsertNote),
            (Icon::Tasks, Command::InsertTasks),
        ] {
            if icon_button(ui, icon, false, &self.hint(command)).clicked() {
                run = Some(command);
            }
        }
        self.new_table_button(ui);
        let is_drawing = matches!(self.tool, Tool::Draw(_));
        if icon_button(ui, Icon::Draw, is_drawing, tl("Draw lines and shapes")).clicked() {
            self.finish_writing(&ctx);
            if is_drawing {
                self.tool = Tool::Select;
            } else {
                self.tool = Tool::Draw(self.panels.last_drawing);
                self.panels.bars.strip = Some(Strip::Drawings);
            }
        }
        let is_stamping = matches!(self.tool, Tool::Stamp { .. });
        let is_open = self.panels.bars.strip == Some(Strip::Stamps);
        if icon_button(ui, Icon::Stamp, is_stamping || is_open, tl("Stamps")).clicked() {
            self.finish_writing(&ctx);
            self.last_stamp = None;
            if is_stamping || is_open {
                self.tool = Tool::Select;
                self.panels.bars.strip = None;
            } else {
                self.panels.bars.strip = Some(Strip::Stamps);
            }
        }
        divider(ui);
        for (icon, command) in [
            (Icon::Grid, Command::Grid),
            (Icon::Snap, Command::SnapToGrid),
            (Icon::Reading, Command::Reading),
            (Icon::Search, Command::Find),
            (Icon::Layers, Command::Layers),
            (Icon::Legend, Command::Legend),
            (Icon::Pdfs, Command::Pdfs),
        ] {
            let is_on = self.is_on(command);
            if icon_button(ui, icon, is_on, &self.hint(command)).clicked() {
                run = Some(command);
            }
        }
        divider(ui);
        for (icon, command) in [(Icon::Undo, Command::Undo), (Icon::Redo, Command::Redo)] {
            let hint = self.hint(command);
            ui.add_enabled_ui(self.can_run(command), |ui| {
                if icon_button(ui, icon, false, &hint).clicked() {
                    run = Some(command);
                }
            });
        }
        divider(ui);
        let has_music = self.is_on(Command::Music);
        if icon_button(ui, Icon::Music, has_music, &self.hint(Command::Music)).clicked() {
            run = Some(Command::Music);
        }
        let reckons = self.is_on(Command::Calculator);
        if icon_button(
            ui,
            Icon::Calculator,
            reckons,
            &self.hint(Command::Calculator),
        )
        .clicked()
        {
            run = Some(Command::Calculator);
        }
        let hint = self.hint(Command::Clock);
        let hint = self.clock_hint(hint);
        if icon_button(ui, Icon::Clock, self.is_on(Command::Clock), &hint).clicked() {
            run = Some(Command::Clock);
        }
        let asks = self.is_on(Command::Assistant);
        if icon_button(ui, Icon::Assistant, asks, &self.hint(Command::Assistant)).clicked() {
            run = Some(Command::Assistant);
        }
        if let Some(command) = run {
            self.run(&ctx, command);
        }
    }

    /// `Crop (Shift+C)`
    pub fn hint(&self, command: Command) -> String {
        let name = tl(entry(command).name).trim_end_matches('…');
        match self.shortcuts.text_on_page(command, self.doc.is_sketch()) {
            keys if keys.is_empty() => name.to_owned(),
            keys => format!("{name} ({keys})"),
        }
    }

    fn grip(&mut self, ui: &mut Ui) {
        let is_upright = self.settings.bar_upright;
        let side = button_side(ui);
        let size = if is_upright {
            vec2(side, side / 2.0)
        } else {
            vec2(side / 2.0, side)
        };
        let (area, response) = ui.allocate_exact_size(size, Sense::drag());
        let color = if response.hovered() || response.dragged() {
            theme::ink()
        } else {
            theme::faint()
        };
        for long in [-6.0, 0.0, 6.0] {
            for short in [-2.0, 2.0] {
                let by = if is_upright {
                    vec2(long, short)
                } else {
                    vec2(short, long)
                };
                ui.painter().circle_filled(area.center() + by, 1.2, color);
            }
        }
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        let Some(mouse) = response
            .interact_pointer_pos()
            .filter(|_| response.dragged())
        else {
            self.panels.bars.grabbed = None;
            return;
        };
        let bar = self.panels.bars.tools.unwrap_or(area);
        let held = *self
            .panels
            .bars
            .grabbed
            .get_or_insert(mouse - bar.left_top());
        let window = self.canvas_area;
        let near_side =
            mouse.x - window.left() < UPRIGHT_WITHIN || window.right() - mouse.x < UPRIGHT_WITHIN;
        if near_side != is_upright {
            // Turned over, it is held by the middle of its grip again.
            self.panels.bars.grabbed = Some(vec2(16.0, 16.0));
            self.settings.bar_upright = near_side;
            self.panels.bars.tools = Some(Rect::from_min_size(
                mouse - vec2(16.0, 16.0),
                vec2(bar.height(), bar.width()),
            ));
        }
        let bar = Rect::from_min_size(
            mouse - self.panels.bars.grabbed.unwrap_or(held),
            self.panels.bars.tools.map_or(bar.size(), |bar| bar.size()),
        );
        let middle = window.center();
        let is_right = bar.center().x > middle.x;
        let is_below = bar.center().y > middle.y;
        self.settings.bar_corner = [f32::from(is_right), f32::from(is_below)];
        self.settings.bar_offset = [
            if is_right {
                window.right() - bar.right()
            } else {
                bar.left() - window.left()
            }
            .max(0.0),
            if is_below {
                window.bottom() - bar.bottom()
            } else {
                bar.top() - window.top()
            }
            .max(0.0),
        ];
        self.settings_changed = true;
    }

    /// The strip that a button of the toolbar opens: drawings or stamps.
    fn strip(&mut self, ctx: &egui::Context, bar: Rect) {
        match &self.tool {
            Tool::Draw(drawing) => {
                self.panels.last_drawing = *drawing;
                self.panels.bars.strip = Some(Strip::Drawings);
            }
            Tool::Stamp { .. } => self.panels.bars.strip = Some(Strip::Stamps),
            _ if self.panels.bars.strip == Some(Strip::Drawings) => {
                self.panels.bars.strip = None;
            }
            _ => {}
        }
        let Some(strip) = self.panels.bars.strip else {
            return;
        };
        if strip == Strip::Stamps && self.last_stamp.is_some() {
            // It is beside the stamp instead.
            return;
        }
        let window = self.canvas_area;
        let size = self.panels.bars.strip_size;
        let at = if self.settings.bar_upright {
            let is_left = bar.center().x < window.center().x;
            let x = if is_left {
                bar.right() + 8.0
            } else {
                bar.left() - 8.0 - size.x
            };
            pos2(x, bar.top())
        } else {
            let is_high = bar.center().y < window.center().y;
            let y = if is_high {
                bar.bottom() + 8.0
            } else {
                bar.top() - 8.0 - size.y
            };
            pos2(bar.left(), y)
        };
        self.show_strip(ctx, strip, at);
    }

    fn show_strip(&mut self, ctx: &egui::Context, strip: Strip, at: Pos2) {
        let shown = Area::new(Id::unique("strip"))
            .order(Order::Middle)
            .fixed_pos(at)
            .show(ctx, |ui| {
                theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                        match strip {
                            Strip::Drawings => self.drawing_buttons(ui),
                            Strip::Stamps => self.stamp_buttons(ui),
                        }
                    });
                });
            });
        self.panels.bars.strip_size = shown.response.rect.size();
    }

    fn drawing_buttons(&mut self, ui: &mut Ui) {
        for (at, (drawing, icon, command)) in DRAWINGS.into_iter().enumerate() {
            if at == 5 {
                divider(ui);
            }
            let is_on = self.tool == Tool::Draw(drawing);
            if icon_button(ui, icon, is_on, &self.hint(command)).clicked() {
                self.tool = Tool::Draw(drawing);
            }
        }
        divider(ui);
        let legend = self.legend_colors();
        let is_shape = matches!(&self.tool, Tool::Draw(drawing) if drawing.is_shape());
        if is_shape {
            let (now, icon) = (self.settings.fill_color, Some(Icon::FillColor));
            let without = Some(tl("No Fill"));
            let picked = color_button(ui, icon, now, &legend, tl("Fill colour"), without);
            if let Some(picked) = picked {
                self.settings.fill_color = match picked {
                    Picked::Color(color) => Some(color),
                    Picked::None => None,
                };
                self.settings_changed = true;
            }
        }
        let now = Some(self.settings.line_color);
        let (icon, hint) = if is_shape {
            (Some(Icon::OutlineColor), tl("Outline colour"))
        } else {
            (None, tl("Line colour"))
        };
        if let Some(Picked::Color(color)) = color_button(ui, icon, now, &legend, hint, None) {
            self.settings.line_color = color;
            self.settings_changed = true;
        }
        let mut width = self.settings.line_width;
        if width_field(ui, &mut width) {
            self.settings.line_width = width;
            self.settings_changed = true;
        }
    }

    /// While stamps are put one after the other, their buttons are beside
    /// the last one.
    pub fn stamp_bar(&mut self, ctx: &egui::Context) {
        let Some(id) = self.last_stamp else {
            return;
        };
        if !matches!(self.tool, Tool::Stamp { .. }) {
            self.last_stamp = None;
            return;
        }
        let scene = self.doc.scene(ctx);
        let bounds = self.node_now(&scene, id).map(|node| node.board_bounds());
        let (Some(bounds), Some(sight)) = (bounds, self.sight) else {
            return;
        };
        let size = self.panels.bars.strip_size;
        let at = beside(sight.rect(&bounds), self.canvas_area, size);
        self.show_strip(ctx, Strip::Stamps, at);
    }

    fn stamp_buttons(&mut self, ui: &mut Ui) {
        let hints = [
            tl("Question"),
            tl("Seen"),
            tl("No"),
            tl("Done"),
            tl("Attention"),
            tl("Waiting"),
            tl("Words"),
        ];
        for (kind, hint) in STAMP_KINDS.into_iter().zip(hints) {
            let is_on = matches!(&self.tool, Tool::Stamp { kind: now, .. } if now == kind);
            let (area, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            let fill = if is_on {
                theme::accent().gamma_multiply(0.45)
            } else if response.hovered() {
                theme::tint(22)
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(area, 6.0, fill);
            if kind == "text" {
                let font = egui::FontId::proportional(15.0);
                let at = area.center();
                ui.painter()
                    .text(at, egui::Align2::CENTER_CENTER, "Aa", font, theme::strong());
            } else {
                let painter = ui.painter().with_clip_rect(area);
                let scale = 24.0 / board_core::scene::STAMP_SIZE;
                let place = board_core::geom::Transform {
                    a: scale,
                    d: scale,
                    ..board_core::geom::Transform::IDENTITY
                };
                self.doc.painter.paint_stamp(&painter, kind, None, &place);
            }
            let response = response.on_hover_text(hint);
            if kind == "text" {
                self.word_stamps(&response);
            } else if response.clicked() {
                self.tool = Tool::Stamp {
                    kind: kind.to_owned(),
                    words: String::new(),
                };
            }
        }
    }

    /// The words this board keeps for stamps, or the question for new ones.
    fn word_stamps(&mut self, button: &egui::Response) {
        let kept = self.doc.editor.board().stamp_words.clone();
        let ask = |app: &mut Self| {
            let words = Some(app.panels.last_words.clone()).filter(|words| !kept.contains(words));
            app.question = Some(Question::StampWords {
                words: words.unwrap_or_default(),
                keep: true,
            });
        };
        if kept.is_empty() {
            if button.clicked() {
                ask(self);
            }
            return;
        }
        Popup::menu(button).show(|ui| {
            for words in &kept {
                let is_on = matches!(&self.tool, Tool::Stamp { words: now, .. } if now == words);
                let mark = if is_on { "✔ " } else { "" };
                if ui.button(format!("{mark}{words}")).clicked() {
                    self.tool = Tool::Stamp {
                        kind: "text".to_owned(),
                        words: words.clone(),
                    };
                }
            }
            ui.separator();
            if ui.button(tl("New Word Stamp…")).clicked() {
                ask(self);
            }
            ui.menu_button(tl("Remove Saved Stamp"), |ui| {
                for words in &kept {
                    if ui.button(words).clicked() {
                        self.doc
                            .editor
                            .change_pages(|board| board.stamp_words.retain(|w| w != words));
                    }
                }
            });
        });
    }

    /// The bar beside what is chosen, with what can be done to it.
    pub fn selection_bar(&mut self, ctx: &egui::Context) {
        if self.drag.is_some() && !matches!(self.drag, Some(crate::canvas::Drag::Pressed))
            || !matches!(self.tool, Tool::Select | Tool::Draw(_))
            || self.is_waiting()
        {
            return;
        }
        let chosen = self.doc.editor.selection().to_vec();
        if chosen.is_empty() {
            return;
        }
        let Some(sight) = self.sight else {
            return;
        };
        let around = if let Some(place) = self.pinned_bar_place(&chosen) {
            place
        } else {
            let scene = self.doc.scene(ctx);
            let place = match scene.bounds_of_all(&chosen) {
                // Beside the words, which can be far from the other end.
                Some(_) if self.naming.is_some() => self.naming_place(&scene, &sight),
                Some(bounds) => {
                    let mut around = sight.rect(&bounds);
                    // The handles of a curve can be far beside it.
                    let pulls = self.frame(&scene).and_then(|frame| frame.pulls);
                    for pull in pulls.iter().flatten() {
                        around.extend_with(sight.screen(*pull));
                    }
                    Some(around)
                }
                None => None,
            };
            let Some(around) = place else {
                return;
            };
            if !around.intersects(self.canvas_area) {
                return;
            }
            around
        };
        let size = self.panels.bars.selection_size;
        let mut at = beside(around, self.canvas_area, size);
        if let Some(tools) = self.panels.bars.tools {
            let bar = Rect::from_min_size(at, size);
            if bar.intersects(tools) && !self.settings.bar_upright {
                at.y = tools.bottom() + 8.0;
            }
        }
        let widest = self.canvas_area.width() - 24.0;
        let shown = Area::new(Id::unique("selection bar"))
            .order(Order::Middle)
            .fixed_pos(at)
            .show(ctx, |ui| {
                ui.set_max_width(widest);
                theme::floating().show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                    ui.horizontal_wrapped(|ui| self.selection_buttons(ui, &chosen));
                });
            });
        self.panels.bars.selection_size = shown.response.rect.size();
    }

    /// A button for each command. The one pressed goes into `run`.
    fn icon_buttons(&self, ui: &mut Ui, run: &mut Option<Command>, list: &[(Icon, Command)]) {
        for (icon, command) in list {
            if matches!(command, Command::Larger | Command::Smaller) && !self.can_run(*command) {
                continue;
            }
            let is_on = self.is_on(*command);
            if icon_button(ui, *icon, is_on, &self.hint(*command)).clicked() {
                *run = Some(*command);
            }
        }
    }

    fn selection_buttons(&mut self, ui: &mut Ui, chosen: &[i64]) {
        let ctx = ui.ctx().clone();
        let mut run = None;
        if self.cropping.is_some() {
            ui.label(tl("Drag the corners."));
            if ui.button(tl("Crop")).clicked() {
                self.finish_crop(true);
            }
            if ui.button(tl("Cancel")).clicked() {
                self.finish_crop(false);
            }
            return;
        }
        let (notes, pictures, groups, lines) = (
            self.chosen_of("text"),
            self.chosen_of("pixmap"),
            self.chosen_of("group"),
            self.chosen_of("draw"),
        );
        let has_several = chosen.len() > 1 && self.writing.is_none() && self.naming.is_none();
        if has_several {
            let hint = self.hint(Command::Group);
            if named_button(ui, Icon::Group, tl("Group"), &hint).clicked() {
                run = Some(Command::Group);
            }
            divider(ui);
        }
        if self.naming.is_some() {
            self.look_buttons(ui, &mut run);
            divider(ui);
            self.side_buttons(ui, &mut run);
            divider(ui);
            self.name_colors(ui, chosen);
        } else if self.writing.is_some() || notes.len() == chosen.len() {
            self.word_buttons(ui, &mut run);
        } else if pictures.len() == chosen.len() {
            if let Some((page, pages)) = self.chosen_pdf() {
                self.icon_buttons(ui, &mut run, &[(Icon::Previous, Command::PreviousPdfPage)]);
                ui.label(format!("{} / {pages}", page + 1));
                self.icon_buttons(ui, &mut run, &[(Icon::Next, Command::NextPdfPage)]);
                divider(ui);
            }
            self.icon_buttons(
                ui,
                &mut run,
                &[
                    (Icon::Smaller, Command::Smaller),
                    (Icon::Larger, Command::Larger),
                    (Icon::FlipHorizontal, Command::FlipHorizontal),
                    (Icon::FlipVertical, Command::FlipVertical),
                ],
            );
            divider(ui);
            if pictures.len() == 1 {
                self.icon_buttons(
                    ui,
                    &mut run,
                    &[
                        (Icon::Crop, Command::Crop),
                        (Icon::Caption, Command::Caption),
                    ],
                );
            }
            self.icon_buttons(
                ui,
                &mut run,
                &[(Icon::Gray, Command::Gray), (Icon::Pin, Command::Pin)],
            );
            if self.chosen_file().is_some() {
                self.icon_buttons(ui, &mut run, &[(Icon::SaveFile, Command::SaveOriginal)]);
            }
            self.element_color(ui, &pictures, "caption_color", tl("Caption colour"));
            self.element_color(ui, &pictures, "outline_color", tl("Outline colour"));
            if !self.chosen_links().is_empty() {
                divider(ui);
                self.icon_buttons(
                    ui,
                    &mut run,
                    &[
                        (Icon::Card, Command::LinkCard),
                        (Icon::Link, Command::LinkText),
                    ],
                );
            }
        } else if groups.len() == chosen.len() {
            self.element_color(ui, &groups, "box_color", tl("Group colour"));
            if groups.len() == 1 {
                self.icon_buttons(ui, &mut run, &[(Icon::Title, Command::Title)]);
                self.title_buttons(ui, &groups);
            }
            let is_locked = self.is_on(Command::Lock);
            let icon = if is_locked { Icon::Lock } else { Icon::Unlock };
            self.icon_buttons(
                ui,
                &mut run,
                &[(icon, Command::Lock), (Icon::Ungroup, Command::Ungroup)],
            );
        } else if lines.len() == chosen.len() {
            let board = self.doc.editor.board();
            let is_shape = |id: &i64| board.item(*id).is_some_and(scene::is_shape);
            if lines.iter().all(is_shape) {
                self.element_color(ui, &lines, "fill", tl("Fill colour"));
                self.element_color(ui, &lines, "color", tl("Outline colour"));
            } else {
                self.element_color(ui, &lines, "color", tl("Line colour"));
            }
            let first = self.doc.editor.board().item(lines[0]);
            let mut width = first.and_then(|item| item.number("width")).unwrap_or(1.0);
            if width_field(ui, &mut width) {
                self.settings.line_width = width;
                self.doc.editor.live("Line Width", |edit| {
                    for id in &lines {
                        edit.update(*id, |item| item.set("width", Some(width.into())));
                    }
                });
            }
            if !ui.input(|input| input.pointer.any_down()) {
                self.doc.editor.finish();
            }
            self.icon_buttons(ui, &mut run, &[(Icon::Delete, Command::Delete)]);
        } else {
            self.icon_buttons(ui, &mut run, &[(Icon::Delete, Command::Delete)]);
        }
        if has_several {
            divider(ui);
            let arrange = icon_button(ui, Icon::Arrange, false, tl("Arrange"));
            Popup::menu(&arrange).show(|ui| {
                for command in [
                    Command::ArrangeOptimal,
                    Command::ArrangeRow,
                    Command::ArrangeColumn,
                    Command::ArrangeGrid,
                    Command::SameHeight,
                    Command::SameWidth,
                    Command::SameSize,
                ] {
                    if self.menu_entry(ui, command) {
                        run = Some(command);
                    }
                }
            });
        }
        if let Some(command) = run {
            self.run(&ctx, command);
        }
    }

    /// The colours behind a title or caption while it is written, and of the
    /// note or group it belongs to.
    fn name_colors(&mut self, ui: &mut Ui, ids: &[i64]) {
        let Some((key, now)) = self.naming_color() else {
            return;
        };
        if key == "caption_color" {
            self.element_color(ui, ids, key, tl("Caption colour"));
            return;
        }
        let is_note = !self.chosen_of("text").is_empty();
        self.title_color(ui, ids, now);
        let hint = if is_note {
            tl("Note colour")
        } else {
            tl("Group colour")
        };
        self.element_color(ui, ids, "box_color", hint);
    }

    /// How letters look: what a title or caption has in common with a note.
    fn look_buttons(&mut self, ui: &mut Ui, run: &mut Option<Command>) {
        use board_core::text::Look;
        let ctx = ui.ctx().clone();
        let states = [
            (
                Icon::Bold,
                Command::Bold,
                self.words_have(|t| t.all_have(Look::is_bold)),
            ),
            (
                Icon::Italic,
                Command::Italic,
                self.words_have(|t| t.all_have(|look| look.italic)),
            ),
            (
                Icon::Underline,
                Command::Underline,
                self.words_have(|t| t.all_have(|look| look.underline)),
            ),
            (
                Icon::Strike,
                Command::Strike,
                self.words_have(|t| t.all_have(|look| look.strike)),
            ),
            (Icon::Smaller, Command::Smaller, false),
            (Icon::Larger, Command::Larger, false),
        ];
        for (icon, command, is_on) in states {
            if !self.can_run(command) {
                continue;
            }
            if icon_button(ui, icon, is_on, &self.hint(command)).clicked() {
                *run = Some(command);
            }
        }
        let legend = self.legend_colors();
        let mut ink = None;
        let mut behind = None;
        if let Some(typing) = self.typing_now() {
            let look = typing.look();
            ink = look.color;
            behind = look.background;
        }
        match color_button(ui, Some(Icon::Ink), ink, &legend, tl("Text colour"), None) {
            Some(Picked::Color(color)) => {
                self.color_words(&ctx, color);
                self.settings_changed = true;
            }
            Some(Picked::None) | None => {}
        }
        let without = Some(tl("No Highlight"));
        match color_button(
            ui,
            Some(Icon::Highlight),
            behind,
            &legend,
            tl("Highlight"),
            without,
        ) {
            Some(Picked::Color(color)) => {
                self.highlight_words(&ctx, Some(color));
                self.settings_changed = true;
            }
            Some(Picked::None) => self.highlight_words(&ctx, None),
            None => {}
        }
    }

    fn side_buttons(&mut self, ui: &mut Ui, run: &mut Option<Command>) {
        use board_core::text::Align;
        let now = self.naming_side();
        for (icon, command, side) in [
            (Icon::AlignLeft, Command::AlignLeft, Align::Left),
            (Icon::AlignCenter, Command::AlignCenter, Align::Center),
            (Icon::AlignRight, Command::AlignRight, Align::Right),
        ] {
            if icon_button(ui, icon, now == Some(side), &self.hint(command)).clicked() {
                *run = Some(command);
            }
        }
    }

    fn word_buttons(&mut self, ui: &mut Ui, run: &mut Option<Command>) {
        let ids = self.written_or_chosen();
        self.look_buttons(ui, run);
        divider(ui);
        self.side_buttons(ui, run);
        let lists = [
            (Icon::List, Command::List, ListKind::Dash),
            (Icon::Numbers, Command::NumberedList, ListKind::Number),
            (
                Icon::Tasks,
                Command::Tasks,
                ListKind::Task { is_done: false },
            ),
        ];
        for (icon, command, kind) in lists {
            let is_on = self.words_have(|typing| typing.is_list(kind));
            if icon_button(ui, icon, is_on, &self.hint(command)).clicked() {
                *run = Some(command);
            }
        }
        let is_spaced = self.words_have(board_core::typing::Typing::is_spaced_out);
        if icon_button(ui, Icon::SpaceOut, is_spaced, &self.hint(Command::SpaceOut)).clicked() {
            *run = Some(Command::SpaceOut);
        }
        divider(ui);
        // In a table the square colours the cells that are chosen. The note
        // has it back when no cell is.
        if self.is_in_cell() {
            self.cell_color(ui);
        } else {
            self.element_color(ui, &ids, "box_color", tl("Note colour"));
        }
        if ids.len() == 1 {
            if icon_button(ui, Icon::Title, false, &self.hint(Command::Title)).clicked() {
                *run = Some(Command::Title);
            }
            self.title_buttons(ui, &ids);
        }
        if icon_button(ui, Icon::Pin, false, &self.hint(Command::Pin)).clicked() {
            *run = Some(Command::Pin);
        }
        if !self.chosen_link_notes().is_empty()
            && icon_button(ui, Icon::Card, false, &self.hint(Command::LinkPreview)).clicked()
        {
            *run = Some(Command::LinkPreview);
        }
        self.table_buttons(ui);
    }

    /// The colour and side of a title, once there is one.
    fn title_buttons(&mut self, ui: &mut Ui, ids: &[i64]) {
        let &[id] = ids else {
            return;
        };
        let Some(item) = self.doc.editor.board().item(id) else {
            return;
        };
        if item.text("title").is_empty() {
            return;
        }
        let is_left = item.text("title_align") == "left";
        let now = item.color("header_color");
        self.title_color(ui, ids, now);
        let icon = if is_left {
            Icon::AlignLeft
        } else {
            Icon::AlignCenter
        };
        if icon_button(ui, icon, false, tl("Title to the left or in the middle")).clicked() {
            let side = if is_left { "center" } else { "left" };
            self.set_on(ids, "Title Side", "title_align", side.into());
        }
    }

    fn title_color(&mut self, ui: &mut Ui, ids: &[i64], now: Option<Color>) {
        let legend = self.legend_colors();
        let without = Some(tl("Like the Rest"));
        let picked = color_button(ui, None, now, &legend, tl("Title colour"), without);
        if let Some(picked) = picked {
            let value = match picked {
                Picked::Color(color) => color.to_json(),
                Picked::None => serde_json::Value::Null,
            };
            self.set_live(ui, ids, "Title Colour", "header_color", value);
        }
    }

    /// Sets something while the mouse may still be choosing it: one step of
    /// undo in the end.
    fn set_live(
        &mut self,
        ui: &Ui,
        ids: &[i64],
        name: &'static str,
        key: &'static str,
        value: serde_json::Value,
    ) {
        if self.writing.is_some() {
            self.show_writing();
        }
        if self.writing.is_some() || self.naming.is_some() {
            self.set_on(ids, name, key, value);
            return;
        }
        self.doc.editor.live(name, |edit| {
            for id in ids {
                edit.update(*id, |item| ops::set_value(item, key, value.clone()));
            }
        });
        if !ui.input(|input| input.pointer.any_down()) {
            self.doc.editor.finish();
        }
    }

    fn element_color(&mut self, ui: &mut Ui, ids: &[i64], key: &'static str, hint: &str) {
        let board = self.doc.editor.board();
        let now = ids.first().and_then(|id| board.item(*id)?.color(key));
        let legend = self.legend_colors();
        let without = match key {
            "outline_color" => Some(tl("No Outline")),
            "fill" => Some(tl("No Fill")),
            _ => None,
        };
        let icon = match key {
            "fill" => Some(Icon::FillColor),
            "color" if board.item(ids[0]).is_some_and(scene::is_shape) => Some(Icon::OutlineColor),
            _ => None,
        };
        match color_button(ui, icon, now, &legend, hint, without) {
            Some(Picked::Color(color)) => {
                match key {
                    "box_color" if !self.chosen_of("text").is_empty() => {
                        self.settings.note_color = color;
                    }
                    "color" => self.settings.line_color = color,
                    "fill" => self.settings.fill_color = Some(color),
                    _ => {}
                }
                self.set_live(ui, ids, "Colour", key, color.to_json());
                if key == "outline_color" {
                    self.show_outlines(ids);
                }
                self.settings_changed = true;
            }
            Some(Picked::None) if key == "fill" => {
                self.settings.fill_color = None;
                self.settings_changed = true;
                self.set_on(ids, "No Fill", "fill", serde_json::Value::Null);
            }
            Some(Picked::None) => {
                self.set_on(ids, "No Outline", "outline_width", 0.into());
            }
            None => {}
        }
    }
}

fn width_field(ui: &mut Ui, width: &mut f64) -> bool {
    let field = egui::DragValue::new(width)
        .range(0.5..=100.0)
        .speed(0.15)
        .max_decimals(1)
        .suffix(" px");
    ui.add(field).on_hover_text(tl("Line width")).changed()
}

fn tab(
    ui: &mut Ui,
    name: &str,
    color: Option<Color>,
    is_current: bool,
    is_sketch: bool,
) -> egui::Response {
    let ink = if is_current {
        theme::strong()
    } else {
        theme::faint()
    };
    let words = RichText::new(name).color(ink);
    let galley = egui::WidgetText::from(words).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        220.0,
        egui::TextStyle::Body,
    );
    let mark = if is_sketch { 18.0 } else { 0.0 };
    let size = galley.size() + vec2(22.0 + mark, 10.0);
    let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let fill = if is_current {
        theme::shade(0.13)
    } else if response.hovered() {
        theme::shade(0.075)
    } else {
        theme::shade(0.03)
    };
    ui.painter().rect_filled(area, 6.0, fill);
    if let Some(color) = color {
        let line = Rect::from_min_max(
            pos2(area.left() + 8.0, area.bottom() - 3.5),
            pos2(area.right() - 8.0, area.bottom() - 1.5),
        );
        ui.painter().rect_filled(line, 1.0, color32(color));
    }
    if is_sketch {
        let at = pos2(area.left() + 17.0, area.center().y);
        let pencil = Rect::from_center_size(at, Vec2::splat(16.0));
        icons::draw(Icon::Pencil, ui.painter(), pencil, ink);
    }
    let from = area.min + vec2(11.0 + mark, 5.0);
    ui.painter().galley(from, galley, ink);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_current, name));
    response
}

/// Where the dragged tab goes: past every tab whose middle the mouse passed,
/// so that tabs of different widths do not go back and forth.
fn tab_moves_to(at: usize, mouse: f32, places: &[(usize, egui::Rect)]) -> Option<usize> {
    let after = places
        .iter()
        .rfind(|(to, place)| *to > at && mouse > place.center().x);
    let before = places
        .iter()
        .find(|(to, place)| *to < at && mouse < place.center().x);
    after.or(before).map(|(to, _)| *to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_tab_stays_where_it_was_taken() {
        let tab = |at, left, right| {
            let place = egui::Rect::from_x_y_ranges(left..=right, 0.0..=20.0);
            (at, place)
        };
        let places = [
            tab(0, 0.0, 200.0),
            tab(1, 200.0, 240.0),
            tab(2, 240.0, 300.0),
        ];
        assert_eq!(tab_moves_to(1, 150.0, &places), None);
        assert_eq!(tab_moves_to(1, 90.0, &places), Some(0));
        // The wide one is second now, and the mouse is still on it.
        let places = [tab(0, 0.0, 40.0), tab(1, 40.0, 240.0), tab(2, 240.0, 300.0)];
        assert_eq!(tab_moves_to(0, 90.0, &places), None);
        assert_eq!(tab_moves_to(0, 280.0, &places), Some(2));
    }
}
