//! The window: the open board and everything around it.

use board_core::board::Color;
use board_core::geom::{Point, Rect};
use board_core::ops::{self, Arrangement, Match};
use board_core::text::ListKind;
use board_render::{BoardPainter, install_fonts};
use eframe::egui::{self, Event, Id, Key, Pos2, ViewportCommand};
use eframe::egui_wgpu::RenderState;

use crate::Options;
use crate::canvas::{Cropping, Drag, Drawing, Drop, Tool};
use crate::clipboard::Clipboard;
use crate::commands::{Command, Menu, Shortcuts, entry, is_on_sketches, with_key_names};
use crate::document::Document;
use crate::files::Opening;
use crate::language::{self, fill, tl};
use crate::measure::Measurement;
use crate::naming::Naming;
use crate::play::Play;
use crate::questions::{After, Question};
use crate::settings::Settings;
use crate::sight::Sight;
use crate::theme::{self, Theme};
use crate::window_picture::WindowPicture;
use crate::writing::Writing;

/// How long a message stays, in seconds.
const MESSAGE_TIME: f64 = 5.0;

pub struct App {
    pub render: RenderState,
    pub settings: Settings,
    pub settings_changed: bool,
    pub shortcuts: Shortcuts,
    pub doc: Document,
    pub opening: Option<Opening>,
    pub first_view: Option<board_render::Camera>,

    pub tool: Tool,
    pub drag: Option<Drag>,
    /// The drag is changing the board, in a change that is not finished.
    pub drag_is_live: bool,
    /// The press was for a button of the Pins panel. It folds at once, and
    /// the button goes up over whatever was behind it.
    pub pressed_in_pins: bool,
    pub writing: Option<Writing>,
    pub naming: Option<Naming>,
    pub cropping: Option<Cropping>,
    pub clipboard: Clipboard,

    /// Where the board is in the window, and what is seen of it.
    pub canvas_area: egui::Rect,
    pub canvas_id: Option<Id>,
    pub sight: Option<Sight>,
    /// Where the menu of the right button was opened, on the board.
    pub menu_at: Option<Point>,
    pub snap_lines: Vec<[Point; 2]>,
    /// The middle, on the screen, of what the mouse turns or would turn.
    pub turns_around: Option<egui::Pos2>,
    pub choosing: Option<Rect>,
    pub drop_target: Option<Drop>,
    /// The last press, to count clicks: where, when and which it was.
    pub last_press: Option<(Pos2, f64, u32)>,
    pub clicked_in_writing: bool,
    pub last_stamp: Option<i64>,
    /// The tool that was used last, for taking it again.
    pub last_tool: Option<Tool>,
    /// How large the interface is in this frame: 1 is its usual size.
    interface_size: f32,

    pub message: Option<(String, f64)>,
    pub question: Option<Question>,
    pub panels: crate::panels::Panels,
    pub links: crate::links::Links,
    pub spelling: crate::spelling::Spelling,
    pub watch: crate::files::Watch,
    /// Where AI apps come in.
    pub agent: crate::agent::Agent,
    pub autosave: crate::files::Autosave,
    pub dropping: crate::dropped::Dropping,
    may_close: bool,
    /// Asked to close, and not decided yet.
    is_closing: bool,
    /// Without the user's settings, clipboard and programs: for tests.
    pub is_alone: bool,
    pub pins: crate::pins::Pins,
    pub music: crate::music::Music,
    pub library: crate::library::Library,
    pub clock: crate::clock::Clock,
    pub calculator: crate::calculator::Panel,
    pub puck: crate::puck::Mouse,
    pub touch: crate::touch::Touch,
    /// What paints on sketch pages.
    pub hand: crate::sketching::Hand,
    shows_large: bool,
    shown_theme: Option<Theme>,
    shown_title: String,
    pub assistant: crate::assistant::Assistant,
    pub updates: crate::updates::Updates,
    pub tutorial: Option<crate::tutorial::Tutorial>,
    pub exporting: Option<crate::snapshot::Export>,
    pub recent: crate::recent::Recent,

    pub measurement: Option<Measurement>,
    picture: Option<WindowPicture>,
    play: Option<Play>,
}

impl App {
    pub fn new(
        creation: &eframe::CreationContext<'_>,
        options: Options,
        opening: Option<Opening>,
    ) -> Result<Self, &'static str> {
        let render = creation
            .wgpu_render_state
            .clone()
            .ok_or("there is no graphics card to draw with")?;
        let ctx = &creation.egui_ctx;
        theme::apply(ctx);
        let is_alone = options.is_alone();
        let settings = if is_alone {
            let mut settings = Settings::default();
            settings.language = "en".to_owned();
            // A test says itself when to save.
            settings.autosave = false;
            settings
        } else {
            Settings::load()
        };
        language::speak(&settings.language);
        install_fonts(ctx, &[language::spoken()]);
        if settings.always_on_top {
            let level = egui::WindowLevel::AlwaysOnTop;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        let mut app = Self {
            shortcuts: Shortcuts::new(&settings.shortcuts),
            doc: Document::new(settings.new_board(), BoardPainter::new(&render, ctx)),
            settings,
            settings_changed: false,
            render,
            opening,
            first_view: options.view,
            tool: Tool::Select,
            drag: None,
            drag_is_live: false,
            pressed_in_pins: false,
            writing: None,
            naming: None,
            cropping: None,
            clipboard: if is_alone {
                Clipboard::alone()
            } else {
                Clipboard::new()
            },
            canvas_area: egui::Rect::ZERO,
            canvas_id: None,
            sight: None,
            menu_at: None,
            snap_lines: Vec::new(),
            turns_around: None,
            choosing: None,
            drop_target: None,
            last_press: None,
            clicked_in_writing: false,
            last_stamp: None,
            last_tool: None,
            interface_size: 1.0,
            message: None,
            question: None,
            panels: crate::panels::Panels::default(),
            links: crate::links::Links::new(ctx),
            spelling: crate::spelling::Spelling::new(is_alone),
            watch: crate::files::Watch::default(),
            agent: crate::agent::Agent::default(),
            autosave: crate::files::Autosave::default(),
            dropping: crate::dropped::Dropping::default(),
            may_close: is_alone,
            is_closing: false,
            is_alone,
            pins: crate::pins::Pins::default(),
            music: crate::music::Music::default(),
            library: crate::library::Library::default(),
            clock: crate::clock::Clock::default(),
            calculator: crate::calculator::Panel::default(),
            puck: crate::puck::Mouse::default(),
            touch: crate::touch::Touch::default(),
            hand: crate::sketching::Hand::default(),
            shows_large: false,
            shown_theme: None,
            shown_title: String::new(),
            assistant: crate::assistant::Assistant::default(),
            updates: crate::updates::Updates::new(is_alone),
            tutorial: None,
            exporting: None,
            recent: crate::recent::Recent::default(),
            measurement: options.measure.then(|| Measurement::new(options.started)),
            picture: options
                .picture
                .map(|file| WindowPicture::new(file, options.size)),
            play: options.play.map(|script| Play::new(script, options.size)),
        };
        if let Some(version) = &options.after_update {
            app.tell_updated(version);
        }
        if !is_alone || options.after_update.is_some() {
            app.look_at_news();
        }
        Ok(app)
    }

    pub fn say(&mut self, message: &str) {
        self.message = Some((message.to_owned(), f64::NAN));
    }

    /// The chosen elements of one kind.
    pub fn chosen_of(&self, kind: &str) -> Vec<i64> {
        let board = self.doc.editor.board();
        let chosen = self.doc.editor.selection().iter().copied();
        chosen
            .filter(|id| board.item(*id).is_some_and(|item| item.kind == kind))
            .collect()
    }

    /// Keys that are commands, unless they are letters being written.
    fn run_shortcuts(&mut self, ctx: &egui::Context) {
        let has_field = self.is_in_field(ctx);
        if self.is_waiting() || self.panels.new_keys.is_some() {
            return;
        }
        let is_writing = has_field || self.writing.is_some() || self.naming.is_some();
        let on_sketch = self.doc.is_sketch();
        let events = ctx.input(|input| input.events.clone());
        let mut run = Vec::new();
        let now = ctx.input(|input| input.time);
        let modifiers = ctx.input(|input| input.modifiers);
        for event in &events {
            if on_sketch && !is_writing && self.sketch_key(event) {
                continue;
            }
            if let Event::Key {
                key: Key::V,
                pressed: true,
                ..
            } = event
            {
                self.panels.paste.has_letter = true;
            }
            match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => {
                    let is_function = matches!(key, Key::F1 | Key::F3 | Key::F11);
                    if is_writing && !modifiers.command && !modifiers.alt && !is_function {
                        continue;
                    }
                    let symbol = matches!(key, Key::Equals | Key::Plus | Key::Minus);
                    let matches = |keys: &egui::KeyboardShortcut| {
                        keys.logical_key == *key
                            && keys.modifiers.command == modifiers.command
                            && keys.modifiers.alt == modifiers.alt
                            && (symbol || keys.modifiers.shift == modifiers.shift)
                    };
                    // In words, arrows move the cursor, whatever is held.
                    let is_arrow = matches!(
                        key,
                        Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                    );
                    if is_writing && is_arrow {
                        continue;
                    }
                    let is_here = |command: Command| {
                        let is_own = entry(command).menu == Menu::Sketch;
                        if on_sketch {
                            is_on_sketches(command)
                        } else {
                            !is_own
                        }
                    };
                    let mine = self.shortcuts.all().iter();
                    let mine = mine.filter(|(keys, command)| matches(keys) && is_here(*command));
                    // Those of the sketch come before the others.
                    let found =
                        mine.max_by_key(|(_, command)| entry(*command).menu == Menu::Sketch);
                    if let Some((_, command)) = found {
                        let command = &match command {
                            Command::ZoomIn if self.has_words() => Command::Larger,
                            Command::ZoomOut if self.has_words() => Command::Smaller,
                            // Held down, it would come and go.
                            Command::LastTool if *repeat => continue,
                            command => *command,
                        };
                        // Fields know these themselves.
                        let is_theirs = matches!(
                            command,
                            Command::Undo
                                | Command::Redo
                                | Command::SelectAll
                                | Command::Bold
                                | Command::Underline
                        );
                        if !(has_field && is_theirs) {
                            run.push(*command);
                        }
                    } else if !is_writing && !modifiers.any() {
                        match key {
                            Key::ArrowLeft => run.push(Command::PreviousPdfPage),
                            Key::ArrowRight => run.push(Command::NextPdfPage),
                            Key::Enter => self.press_enter(ctx),
                            _ => {}
                        }
                    }
                }
                // These keys come as copying, whatever else is held.
                Event::Copy if !is_writing && on_sketch && modifiers.shift => {
                    run.push(Command::CopyLayer);
                }
                Event::Copy if !is_writing => run.push(Command::Copy),
                Event::Cut if !is_writing => run.push(Command::Cut),
                Event::Paste(_) | Event::PasteImage(_) => {
                    self.panels.paste.is_done = true;
                    // Words come to a note or a title with the other keys.
                    let has_words = matches!(event, Event::Paste(_));
                    if !has_field && !(is_writing && has_words) {
                        run.push(Command::Paste);
                    }
                }
                // Copied files are neither words nor a picture, so there is
                // no paste event for them: only the key that goes up.
                Event::Key {
                    key: Key::V,
                    pressed: false,
                    modifiers,
                    ..
                } => {
                    let paste = std::mem::take(&mut self.panels.paste);
                    // Ctrl may be let go a moment before V.
                    let with_ctrl = modifiers.command || now - paste.ctrl_at < 0.4;
                    if with_ctrl && !paste.is_done && !paste.has_letter && !has_field {
                        run.push(Command::Paste);
                    }
                }
                _ => {}
            }
        }
        if ctx.input(|input| input.modifiers.command) {
            self.panels.paste.ctrl_at = now;
        }
        for command in run {
            self.run(ctx, command);
        }
    }

    /// There are words chosen to make larger or smaller: some of those being
    /// written, a title or caption, or whole notes.
    fn has_words(&self) -> bool {
        if self.has_one_size() {
            return false;
        }
        match &self.writing {
            Some(writing) => writing.typing.has_selection(),
            None => self.naming.is_some() || !self.chosen_of("text").is_empty(),
        }
    }

    /// The keys go to a field or a button, not to the board.
    pub fn is_in_field(&self, ctx: &egui::Context) -> bool {
        let focused = ctx.memory(|memory| memory.focused());
        focused.is_some() && focused != self.canvas_id
    }

    fn press_enter(&mut self, ctx: &egui::Context) {
        if self.cropping.is_some() {
            self.finish_crop(true);
        } else if let &[id] = self.doc.editor.selection() {
            let kind = self
                .doc
                .editor
                .board()
                .item(id)
                .map(|item| item.kind.clone());
            match kind.as_deref() {
                Some("text") => self.start_writing(ctx, id),
                _ => self.start_naming(ctx, id),
            }
        }
    }

    fn press_escape(&mut self, ctx: &egui::Context) {
        if self.doc.is_sketch() && self.escape_on_sketch() {
            return;
        }
        if self.stop_dragging() {
            return;
        }
        if self.cropping.is_some() {
            self.finish_crop(false);
        } else if self.tool != Tool::Select || self.panels.bars.strip.is_some() {
            self.tool = Tool::Select;
            self.last_stamp = None;
            self.panels.bars.strip = None;
        } else if self.library.is_looking() {
            self.library.close_view();
        } else if self.panels.news {
            self.panels.news = false;
        } else if self.panels.hints || self.panels.about || self.panels.settings {
            self.panels.hints = false;
            self.panels.about = false;
            self.panels.settings = false;
        } else if self.assistant.is_open {
            self.assistant.is_open = false;
        } else if self.panels.search.is_open {
            self.close_search();
        } else if ctx.input(|input| input.viewport().fullscreen == Some(true)) {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        } else {
            self.doc.editor.select(Vec::new());
        }
    }

    /// Runs a command, from a menu, a button, a key or a script.
    pub fn run(&mut self, ctx: &egui::Context, command: Command) {
        if self.doc.is_sketch() && self.run_on_sketch(ctx, command) {
            return;
        }
        // What is being written comes first.
        if self.run_on_naming(ctx, command) {
            return;
        }
        if self.writing.is_some() {
            match command {
                Command::Undo => {
                    if self.with_writing(ctx, |t| t.undo()) == Some(false) {
                        let writing = self.writing.as_ref();
                        let new = writing.filter(|w| w.is_new).map(|w| w.id);
                        if new.is_some() {
                            // The note goes away with all its words, and
                            // comes back with them.
                            self.with_writing(ctx, |t| while t.redo() {});
                        }
                        self.finish_writing(ctx);
                        // Without words it is gone already.
                        if new.is_some_and(|id| self.doc.editor.board().item(id).is_some()) {
                            self.run(ctx, Command::Undo);
                        }
                    }
                    return;
                }
                Command::Redo => {
                    self.with_writing(ctx, |t| t.redo());
                    return;
                }
                Command::SelectAll => {
                    self.with_writing(ctx, |t| t.select_all());
                    return;
                }
                Command::Copy => {
                    self.copy_note();
                    return;
                }
                Command::Cut => {
                    // The title stays where it is.
                    if self.copy_words() {
                        self.with_writing(ctx, |t| t.erase_before(false));
                    }
                    return;
                }
                Command::Paste => {
                    self.paste_in_writing(ctx, "");
                    return;
                }
                Command::Title => {
                    let id = self.writing.as_ref().map(|writing| writing.id);
                    if let Some(id) = id {
                        self.start_naming(ctx, id);
                    }
                    return;
                }
                Command::InsertTasks => {
                    self.run_on_words(ctx, Command::Tasks);
                    return;
                }
                Command::InsertTable => {
                    self.insert_table(ctx, 3, 3);
                    return;
                }
                _ => {}
            }
        }
        if self.cropping.is_some() && command != Command::Crop {
            self.finish_crop(true);
        }
        if !matches!(command, Command::Undo | Command::Redo) && self.run_on_words(ctx, command) {
            return;
        }
        if self.run_on_pictures(ctx, command) {
            return;
        }
        let keeps_writing = matches!(
            command,
            Command::Save
                | Command::Reading
                | Command::Grid
                | Command::SnapToGrid
                | Command::FullScreen
                | Command::OnTop
                | Command::HideMenu
                | Command::Hints
                | Command::Layers
                | Command::Legend
                | Command::Music
                | Command::Assistant
                | Command::Updates
                | Command::Settings
                | Command::ZoomIn
                | Command::ZoomOut
                | Command::LinkPreview
        );
        if !keeps_writing {
            self.finish_naming();
            self.finish_writing(ctx);
        }
        let chosen = self.doc.editor.selection().to_vec();
        let scene = self.doc.scene(ctx);
        match command {
            Command::New => self.leave_board(ctx, After::New),
            Command::Open => self.leave_board(ctx, After::ChooseFile),
            Command::Save => {
                self.save(ctx);
            }
            Command::SaveAs => {
                self.save_as(ctx);
            }
            Command::Compact => self.question = Some(Question::Compact),
            Command::Export => self.export(ctx),
            Command::ExportPictures => self.export_pictures(),
            Command::SaveOriginal => self.save_original(),
            Command::TextSize => self.open_text_size(ctx),
            Command::Settings => self.panels.settings = !self.panels.settings,
            Command::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),

            Command::Undo => {
                self.drag = None;
                if let Some(name) = self.doc.editor.undo() {
                    self.after_undo(name, tl("Undone"));
                }
            }
            Command::Redo => {
                self.drag = None;
                if let Some(name) = self.doc.editor.redo() {
                    self.after_undo(name, tl("Done again"));
                }
            }
            Command::Copy => self.copy(ctx),
            Command::Cut => {
                self.copy(ctx);
                self.doc
                    .editor
                    .change("Cut", |edit| ops::delete(edit, &scene, &chosen));
            }
            Command::Paste => self.paste(ctx),
            Command::Delete => {
                self.doc
                    .editor
                    .change("Delete", |edit| ops::delete(edit, &scene, &chosen));
            }
            Command::SelectAll => {
                let all = scene.nodes.iter().filter(|node| node.parent.is_none());
                let all = all.map(|node| node.id).collect();
                self.doc.editor.select(all);
            }
            Command::SelectNone => self.doc.editor.select(Vec::new()),
            Command::Find => self.open_search(),
            Command::FindNext => self.find(ctx, true),
            Command::FindPrevious => self.find(ctx, false),

            Command::SeeAll => {
                let camera = crate::document::everything(&scene, self.canvas_area);
                self.doc.look_at(camera);
            }
            Command::SeeSelection => {
                let bounds = scene.bounds_of_all(&chosen);
                self.see(bounds);
            }
            Command::ZoomIn => self.zoom_by(1.25),
            Command::ZoomOut => self.zoom_by(1.0 / 1.25),
            Command::Grid => self.switch(|settings| settings.grid = !settings.grid),
            Command::SnapToGrid => {
                self.switch(|settings| settings.snap_to_grid = !settings.snap_to_grid);
                self.say(if self.settings.snap_to_grid {
                    tl("Snapping to the grid.")
                } else {
                    tl("No longer snapping to the grid.")
                });
            }
            Command::Reading => self.switch(|settings| settings.reading = !settings.reading),
            Command::Layers => self.panels.layers = !self.panels.layers,
            Command::Legend => self.panels.legend = !self.panels.legend,
            Command::Music => self.switch(|settings| settings.music = !settings.music),
            Command::Calculator => self.switch_calculator(),
            Command::Clock => self.switch(|settings| settings.clock = !settings.clock),
            Command::Pdfs => self.panels.pdfs = !self.panels.pdfs,
            Command::PinsPanel => self.fold_pins(),
            Command::FullScreen => {
                let is_full = ctx.input(|input| input.viewport().fullscreen == Some(true));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_full));
            }
            Command::OnTop => {
                self.switch(|settings| settings.always_on_top = !settings.always_on_top);
                let level = if self.settings.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                };
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            }
            Command::HideMenu => {
                self.switch(|settings| settings.hide_menu = !settings.hide_menu);
                if self.settings.hide_menu {
                    self.say(tl(
                        "The menu is hidden. Right-click the board to bring it back.",
                    ));
                }
            }
            Command::MoveWindow => {
                self.panels.moves_window = !self.panels.moves_window;
                if self.panels.moves_window {
                    self.say(&with_key_names(tl(
                        "Drag anywhere to move the window. Ctrl+M or Esc when done.",
                    )));
                }
            }

            Command::InsertPictures => self.choose_pictures(ctx),
            Command::EditText => {
                self.finish_naming();
                self.finish_writing(ctx);
                self.panels.bars.strip = None;
                self.tool = match self.tool {
                    Tool::Text => Tool::Select,
                    _ => Tool::Text,
                };
            }
            Command::InsertNote => self.new_note(ctx, |_| {}),
            Command::InsertTasks => self.new_note(ctx, |typing| {
                typing.toggle_list(ListKind::Task { is_done: false });
            }),
            Command::InsertTable => self.insert_table(ctx, 3, 3),
            Command::Sketch => self.tool = Tool::Draw(Drawing::Sketch),
            Command::Line => self.tool = Tool::Draw(Drawing::Line),
            Command::Curve => self.tool = Tool::Draw(Drawing::Curve),
            Command::Arrow => self.tool = Tool::Draw(Drawing::Arrow),
            Command::CurvedArrow => self.tool = Tool::Draw(Drawing::CurvedArrow),
            Command::Circle => self.tool = Tool::Draw(Drawing::Circle),
            Command::Square => self.tool = Tool::Draw(Drawing::Square),
            Command::Triangle => self.tool = Tool::Draw(Drawing::Triangle),
            Command::Pentagon => self.tool = Tool::Draw(Drawing::Pentagon),
            Command::Hexagon => self.tool = Tool::Draw(Drawing::Hexagon),
            Command::NewPage => self.new_page(ctx),
            Command::DuplicatePage => self.duplicate_page(ctx, self.doc.editor.page()),
            Command::NextPage | Command::PreviousPage => {
                self.turn_page(ctx, command == Command::NextPage);
            }
            Command::NewSketch => self.add_sketch(crate::sketching::PAPERS[0].1),

            Command::Title | Command::Caption => {
                if let &[id] = &chosen[..] {
                    self.start_naming(ctx, id);
                }
            }
            Command::Pin => self.toggle_pins(ctx),

            Command::Group => {
                if !chosen.is_empty() {
                    self.doc
                        .editor
                        .change("Group", |edit| ops::group(edit, &chosen));
                }
            }
            Command::Ungroup => {
                self.doc
                    .editor
                    .change("Ungroup", |edit| ops::ungroup(edit, &scene, &chosen));
            }
            Command::Lock => {
                let groups = self.chosen_of("group");
                let on = !groups.iter().all(|id| self.has_flag(*id, "locked"));
                self.set_on(&groups, "Lock Group", "locked", on.into());
            }
            Command::ToTop | Command::ToBottom => {
                let to_top = command == Command::ToTop;
                let name = if to_top {
                    "Bring to the Top"
                } else {
                    "Send to the Bottom"
                };
                self.doc
                    .editor
                    .change(name, |edit| ops::raise(edit, &chosen, to_top));
            }
            Command::FlipHorizontal | Command::FlipVertical => {
                let left_right = command == Command::FlipHorizontal;
                self.doc.change_places("Flip", &scene, |edit| {
                    ops::flip(edit, &scene, &chosen, left_right);
                });
            }
            Command::TurnRight | Command::TurnLeft => {
                let by = if command == Command::TurnRight {
                    90.0
                } else {
                    -90.0
                };
                if let Some(bounds) = scene.bounds_of_all(&chosen) {
                    self.doc.change_places("Turn", &scene, |edit| {
                        ops::rotate_around(edit, &chosen, bounds.center(), by);
                    });
                }
            }
            Command::Reset => {
                self.doc.change_places("Reset", &scene, |edit| {
                    ops::reset(edit, &scene, &chosen);
                });
            }
            Command::ArrangeOptimal => self.arrange(&scene, &chosen, Arrangement::Optimal),
            Command::ArrangeRow => self.arrange(&scene, &chosen, Arrangement::Row),
            Command::ArrangeColumn => self.arrange(&scene, &chosen, Arrangement::Column),
            Command::ArrangeGrid => self.arrange(&scene, &chosen, Arrangement::Grid),
            Command::SameHeight => self.make_equal(&scene, &chosen, Match::Height),
            Command::SameWidth => self.make_equal(&scene, &chosen, Match::Width),
            Command::SameSize => self.make_equal(&scene, &chosen, Match::Size),
            Command::LastTool => {
                if let Some(tool) = self.last_tool.clone() {
                    self.last_stamp = None;
                    self.panels.bars.strip = None;
                    self.tool = if self.tool == tool {
                        Tool::Select
                    } else {
                        tool
                    };
                }
            }

            Command::Assistant => self.open_assistant(),
            Command::Updates => self.look_for_update(ctx, true),
            Command::News => {
                self.panels.news = !self.panels.news;
                self.panels.news_since.clear();
            }
            Command::Tutorial if self.tutorial.is_some() => self.start_tutorial(ctx),
            Command::Tutorial => self.leave_board(ctx, After::Tutorial),
            Command::Hints => self.panels.hints = !self.panels.hints,
            Command::About => self.panels.about = !self.panels.about,
            _ => {}
        }
    }

    pub fn after_undo(&mut self, name: &'static str, done: &str) {
        self.say(&format!("{done}: {}", tl(name)));
        let is_there = self
            .last_stamp
            .is_some_and(|id| self.doc.editor.board().item(id).is_some());
        if !is_there {
            self.last_stamp = None;
        }
    }

    /// The colours that are set now, in the window and behind the notes.
    fn keep_theme(&mut self, ctx: &egui::Context) {
        self.doc.board_color = self.settings.canvas;
        let theme = Theme::of(&self.settings);
        if self.shown_theme != Some(theme) {
            self.shown_theme = Some(theme);
            theme.show(ctx);
        }
    }

    pub fn switch(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.settings_changed = true;
    }

    pub fn has_flag(&self, id: i64, key: &str) -> bool {
        self.doc
            .editor
            .board()
            .item(id)
            .is_some_and(|item| item.flag(key))
    }

    pub fn written_or_chosen(&self) -> Vec<i64> {
        match &self.writing {
            Some(writing) => vec![writing.id],
            None => self.doc.editor.selection().to_vec(),
        }
    }

    /// Sets one thing about elements, while a note or a title may be written.
    pub fn set_on(
        &mut self,
        ids: &[i64],
        name: &'static str,
        key: &'static str,
        value: serde_json::Value,
    ) {
        if self.naming.is_some() {
            self.dress_naming(key, value);
            return;
        }
        let color = Color::from_json(&value).filter(|_| key == "box_color");
        if let Some(writing) = &mut self.writing
            && let Some(item) = self.doc.editor.board().item(writing.id)
            && let Some(ink) = color.and_then(|color| ops::ink_to_free(item, color))
        {
            let free = |look: &mut _| ops::free_ink(look, ink);
            writing.typing.restyle_all(free);
        }
        self.doc.editor.change(name, |edit| {
            for id in ids {
                edit.update(*id, |item| ops::set_value(item, key, value.clone()));
            }
        });
    }

    /// The gap between arranged elements belongs to their size: at any
    /// scale of the board they look the same.
    fn arrange(&mut self, scene: &board_core::scene::Scene, ids: &[i64], how: Arrangement) {
        let sizes: Vec<f64> = ids
            .iter()
            .filter_map(|id| scene.bounds_of(*id))
            .map(|rect| (rect.width() * rect.height()).sqrt())
            .collect();
        if sizes.len() < 2 {
            return;
        }
        let usual = sizes.iter().sum::<f64>() / sizes.len() as f64;
        let gap = usual * self.settings.gap / 300.0;
        self.doc.change_places("Arrange", scene, |edit| {
            ops::arrange(edit, scene, ids, how, gap);
        });
    }

    fn make_equal(&mut self, scene: &board_core::scene::Scene, ids: &[i64], what: Match) {
        self.doc.change_places("Make Equal", scene, |edit| {
            ops::make_equal(edit, scene, ids, what);
        });
    }

    pub fn show_page(&mut self, ctx: &egui::Context, page: usize) {
        if page == self.doc.editor.page() {
            return;
        }
        self.finish_naming();
        self.finish_writing(ctx);
        self.finish_crop(true);
        self.let_hand_go();
        self.drag = None;
        self.last_stamp = None;
        self.forget_search();
        self.doc.editor.select(Vec::new());
        self.doc.editor.show_page(page);
    }

    /// Buttons and menus as large as the settings say, or as the window has
    /// room for. The board stays as it is on the screen.
    fn size_interface(&mut self, ctx: &egui::Context) {
        let now = ctx.zoom_factor();
        if self.interface_size != now {
            self.doc.zoom_views(f64::from(self.interface_size / now));
            self.interface_size = now;
        }
        let wanted = match self.settings.interface_size {
            Some(size) => size as f32,
            None => fitting_size(ctx.content_rect().size() * now, now),
        };
        ctx.set_zoom_factor(wanted);
    }

    fn turn_page(&mut self, ctx: &egui::Context, forward: bool) {
        let (page, count) = (self.doc.editor.page(), self.doc.editor.board().pages.len());
        let page = if forward {
            (page + 1).min(count - 1)
        } else {
            page.saturating_sub(1)
        };
        self.show_page(ctx, page);
    }

    fn title(&self) -> String {
        let star = if self.doc.has_unsaved_changes() {
            "*"
        } else {
            ""
        };
        let version = env!("CARGO_PKG_VERSION");
        let program = board_core::APP_NAME;
        format!("{}{star} — {program} {version}", self.doc.name())
    }

    fn message_box(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let Some((text, since)) = &mut self.message else {
            return;
        };
        if since.is_nan() {
            *since = now;
        }
        let left = MESSAGE_TIME - (now - *since);
        if left <= 0.0 {
            self.message = None;
            return;
        }
        ctx.request_repaint_after_secs(left.min(0.5) as f32);
        let text = text.clone();
        egui::Area::new(Id::unique("message"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -22.0])
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity((left as f32 * 3.0).min(1.0));
                theme::floating()
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(text).extend());
                    });
            });
    }
}

/// How large the interface should be in a window of this size, which is in
/// the units of the system: it knows about the density of the screen. Twice
/// the window is not twice the buttons, but room for more board too.
fn fitting_size(window: egui::Vec2, now: f32) -> f32 {
    if window.x < 1.0 || window.y < 1.0 {
        // It is minimised.
        return now;
    }
    let room = (window.x / 1440.0).min(window.y / 850.0);
    let size = room.powf(0.6).clamp(0.8, 1.75);
    // In steps, and not back and forth between two of them.
    if (size - now).abs() < 0.04 {
        now
    } else {
        (size * 20.0).round() / 20.0
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if let Some(mut play) = self.play.take() {
            play.feed(self, ctx, input);
            self.play = Some(play);
        }
        self.touch.read(&mut input.events, &self.settings);
    }

    /// Runs also while the window is minimised or covered, when `ui` does
    /// not. Closing from the taskbar then must not lose what was not saved.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|input| input.viewport().visible()) == Some(false) {
            self.save_by_itself(ctx, false);
        }
        self.answer_agents(ctx);
        self.keep_time(ctx);
        let is_asked = ctx.input(|input| input.viewport().close_requested());
        if !is_asked || self.may_close || self.measurement.is_some() {
            return;
        }
        if self.may_have_changes() {
            self.is_closing = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.shows_large != self.settings.large_buttons {
            self.shows_large = self.settings.large_buttons;
            crate::theme::set_large(&ctx, self.shows_large);
        }
        if !ctx.input(|input| input.focused) {
            self.forget_space();
        }
        self.keep_theme(&ctx);
        self.size_interface(&ctx);
        if self.tool.is_busy() && self.last_tool.as_ref() != Some(&self.tool) {
            self.last_tool = Some(self.tool.clone());
        }
        self.finish_opening(&ctx);
        self.take_links(&ctx);
        self.keep_spelling(&ctx);
        self.watch_file(&ctx);
        self.take_dropped(&ctx);

        if ctx.input(|input| input.key_pressed(Key::Escape))
            && !self.is_waiting()
            && self.writing.is_none()
            && self.naming.is_none()
            && !self.is_in_field(&ctx)
        {
            self.panels.moves_window = false;
            self.press_escape(&ctx);
        }
        // The key that starts a note is not its first letter.
        let (was_writing, was_naming) = (self.writing.is_some(), self.naming.is_some());
        self.run_shortcuts(&ctx);
        if was_writing && !self.is_waiting() {
            self.type_keys(&ctx);
        }
        if was_naming && !self.is_waiting() {
            self.type_name(&ctx);
        }

        if !self.settings.hide_menu {
            self.menu_bar(ui);
        }
        self.page_tabs(ui);
        if self.doc.is_sketch() {
            self.tool = Tool::Select;
            self.sketch_bar(ui);
            self.sketch_tools(ui);
            self.sketch_layers(ui);
        } else {
            self.side_panels(ui);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                // A button of a bar may have shown another page.
                if self.doc.is_sketch() {
                    self.sketch_canvas(ui);
                } else {
                    self.canvas(ui);
                }
            });
        // Keys go to the board unless a field has them.
        if let Some(id) = self.canvas_id {
            ctx.memory_mut(|memory| {
                if memory.focused().is_none() {
                    memory.request_focus(id);
                }
                let filter = egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                };
                memory.set_focus_lock_filter(id, filter);
            });
        }

        if self.measurement.is_none() {
            self.floating(&ctx);
        }
        self.save_by_itself(&ctx, true);
        self.keep_updates(&ctx);
        self.message_box(&ctx);
        self.ask(&ctx);
        self.keep_exporting(&ctx);
        self.doc.painter.finish(&ctx);

        // Every command to the window makes it draw itself again.
        let title = self.title();
        if self.shown_title != title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }
        if self.settings_changed && !ctx.input(|input| input.pointer.any_down()) {
            self.settings_changed = false;
            if let Err(error) = self.settings.save() {
                self.say(&fill(
                    "The settings could not be saved: {error}",
                    &[("error", &error.to_string())],
                ));
            }
        }
        if std::mem::take(&mut self.is_closing) {
            self.finish_naming();
            self.finish_writing(&ctx);
            if self.doc.has_unsaved_changes() {
                self.question = Some(Question::SaveFirst(After::Quit));
            } else {
                self.close(&ctx);
            }
        }
        let is_sharp = if self.doc.is_sketch() {
            self.is_sketch_sharp()
        } else {
            self.doc.painter.is_sharp()
        };
        if let Some(picture) = &mut self.picture {
            let sharp = self.opening.is_none() && is_sharp;
            picture.frame(&ctx, sharp);
        }
        if let Some(play) = &mut self.play {
            play.after_frame(&ctx, self.opening.is_none() && is_sharp);
        }
    }
}

impl App {
    /// Closes the window without asking again.
    pub fn close(&mut self, ctx: &egui::Context) {
        self.may_close = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// Everything that floats over the board.
    fn floating(&mut self, ctx: &egui::Context) {
        self.music_player(ctx);
        self.clock_panel(ctx);
        self.calculator_panel(ctx);
        if !self.doc.is_sketch() {
            self.tool_bar(ctx);
            self.selection_bar(ctx);
            self.stamp_bar(ctx);
            self.search_bar(ctx);
        }
        self.saved_elsewhere_bar(ctx);
        self.agent_bar(ctx);
        self.dictionary_bar(ctx);
        self.welcome(ctx);
        self.hints(ctx);
        self.pdf_window(ctx);
        self.settings_window(ctx);
        self.about_window(ctx);
        self.news_window(ctx);
        self.text_size_window(ctx);
        self.assistant_window(ctx);
        self.update_bar(ctx);
        self.over_bar(ctx);
        self.tutorial_card(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn the_interface_fits_the_window() {
        for (window, size) in [
            (vec2(480.0, 320.0), 0.8),
            (vec2(1440.0, 850.0), 1.0),
            (vec2(1920.0, 1010.0), 1.1),
            (vec2(2560.0, 1370.0), 1.35),
            (vec2(8000.0, 5000.0), 1.75),
        ] {
            assert_eq!(fitting_size(window, 0.5), size, "{window}");
        }
        assert_eq!(fitting_size(vec2(0.0, 0.0), 1.1), 1.1);
    }

    #[test]
    fn a_window_that_is_being_resized_keeps_its_size_between_steps() {
        let mut now = 1.0;
        let mut changes = 0;
        for width in 1400..1500 {
            let new = fitting_size(vec2(width as f32, 2000.0), now);
            changes += usize::from(new != now);
            now = new;
            assert_eq!(fitting_size(vec2(width as f32, 2000.0), now), now);
        }
        assert!(changes <= 1, "{changes}");
    }
}
