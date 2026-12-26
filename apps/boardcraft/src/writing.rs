//! Writing in the notes of the board.

use board_core::board::Color;
use board_core::geom::{Point, Rect, Transform};
use board_core::layout::{Laid, Place};
use board_core::ops;
use board_core::scene::{Look, Scene};
use board_core::text::{Align, ListKind, Table};
use board_core::typing::{Move, Typing, grow};
use eframe::egui::{
    self, Color32, Event, ImeEvent, Key, Modifiers, Painter, Pos2, Response, Shape, Stroke, vec2,
};

use crate::app::App;
use crate::canvas::{Drag, Unit, holds, write_typing};
use crate::commands::Command;
use crate::sight::Sight;
use crate::spelling::{Mark, ends_word};
use crate::theme;

/// A note being written.
pub struct Writing {
    pub id: i64,
    pub typing: Typing,
    before: Typing,
    /// It was made for writing: without words it goes away without a trace.
    pub is_new: bool,
    /// When the cursor last moved, so that it does not blink meanwhile.
    moved: f64,
    /// Scroll the board so that the cursor is seen.
    follow: bool,
    /// The words that are not known, once they were looked for.
    pub marks: Option<Vec<Mark>>,
}

impl App {
    pub fn start_writing(&mut self, ctx: &egui::Context, id: i64) {
        self.finish_naming();
        self.finish_writing(ctx);
        let Some(typing) = self.words_of(id) else {
            return;
        };
        self.doc.editor.select(vec![id]);
        let before = typing.clone();
        self.writing = Some(Writing {
            id,
            typing,
            before,
            is_new: false,
            moved: ctx.input(|input| input.time),
            follow: false,
            marks: None,
        });
        if let Some(writing) = &mut self.writing {
            writing
                .typing
                .put_cursor(Place::new(usize::MAX, usize::MAX), false);
        }
    }

    /// Makes a note where the mouse is and starts writing in it.
    pub fn new_note(&mut self, ctx: &egui::Context, prepare: impl FnOnce(&mut Typing)) {
        if let Some((at, sight)) = self.place_for_new(ctx) {
            self.new_note_at(ctx, at, &sight, prepare);
        }
    }

    /// Makes a note at a place of the board and starts writing in it.
    pub fn new_note_at(
        &mut self,
        ctx: &egui::Context,
        at: Point,
        sight: &Sight,
        prepare: impl FnOnce(&mut Typing),
    ) {
        self.finish_writing(ctx);
        let scene = self.doc.scene(ctx);
        let holder = board_core::hit::group_at(self.doc.editor.board(), &scene, at, &[]);
        let mut item = ops::new_note(self.settings.note_color);
        item.position = at;
        item.scale = sight.pixel();
        let id = self.add_new("New Note", item, holder);
        self.start_writing(ctx, id);
        if let Some(writing) = &mut self.writing {
            writing.is_new = true;
            writing.follow = true;
            prepare(&mut writing.typing);
        }
        self.show_writing();
    }

    /// Puts the words as they are now on the board.
    pub fn show_writing(&mut self) {
        self.notice_finished_writing();
        let Some(writing) = &self.writing else {
            return;
        };
        let (id, typing) = (writing.id, &writing.typing);
        if typing.says_the_same(&writing.before) {
            self.doc.editor.cancel();
        } else {
            self.doc
                .editor
                .live("Write", |edit| write_typing(edit, id, typing));
        }
    }

    /// Something made a step of what was written so far, such as saving. What
    /// comes next starts from there.
    fn notice_finished_writing(&mut self) {
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        if self.doc.editor.is_live() {
            return;
        }
        let now = self.words_of(id);
        if let Some(writing) = &mut self.writing
            && let Some(now) = now.filter(|now| !now.says_the_same(&writing.before))
        {
            writing.before = now;
            if std::mem::take(&mut writing.is_new) {
                self.doc.editor.join_last_two();
            }
        }
    }

    /// Everything that was written becomes one step. A note without words
    /// goes away.
    pub fn finish_writing(&mut self, ctx: &egui::Context) {
        self.notice_finished_writing();
        let Some(writing) = self.writing.take() else {
            return;
        };
        let id = writing.id;
        let is_empty = writing.typing.text().to_plain().trim().is_empty()
            && self
                .doc
                .editor
                .board()
                .item(id)
                .is_some_and(|item| item.text("title").is_empty());
        if is_empty && writing.is_new {
            self.doc.editor.cancel();
            self.doc.editor.forget_last();
            return;
        }
        if is_empty {
            self.doc.editor.cancel();
            let scene = self.doc.scene(ctx);
            self.doc
                .editor
                .change("Write", |edit| ops::delete(edit, &scene, &[id]));
            return;
        }
        let has_changed = !writing.typing.says_the_same(&writing.before);
        self.doc.editor.finish();
        if writing.is_new && has_changed {
            self.doc.editor.join_last_two();
        }
    }

    /// The title of the note being written is next. Without words, the note
    /// stays for it, and this says whether it was just made.
    pub fn leave_words_for_title(&mut self, id: i64) -> Option<bool> {
        self.notice_finished_writing();
        let is_empty = |writing: &Writing| writing.typing.text().to_plain().trim().is_empty();
        let writing = self
            .writing
            .take_if(|writing| writing.id == id && is_empty(writing))?;
        let is_new = writing.is_new;
        // An empty table or list of tasks is part of making the note.
        if self.doc.editor.finish() && is_new {
            self.doc.editor.join_last_two();
        }
        let item = self.doc.editor.board().item(id)?;
        item.text("title").is_empty().then_some(is_new)
    }

    /// A press while a note is written: in the note it puts the cursor.
    /// `false` when it was elsewhere.
    pub fn press_in_writing(
        &mut self,
        ctx: &egui::Context,
        scene: &Scene,
        mouse: &super::canvas::Mouse,
        sight: &Sight,
        _response: &Response,
    ) -> bool {
        self.clicked_in_writing = false;
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return false;
        };
        let found = board_core::hit::hit(
            self.doc.editor.board(),
            scene,
            mouse.on_board,
            sight.pixel(),
        );
        let Some(found) = found.filter(|found| found.id == id) else {
            return false;
        };
        if found.part != board_core::hit::Part::Body {
            return false;
        }
        if mouse.modifiers.command
            && let Some(link) = board_core::hit::link_at(
                scene,
                self.doc.editor.board(),
                mouse.on_board,
                sight.pixel(),
            )
        {
            self.open_link(&link);
            self.clicked_in_writing = true;
            return true;
        }
        self.clicked_in_writing = true;
        if self.grab_in_note(scene, found, mouse, sight) {
            return true;
        }
        let Some(look) = self.node_now(scene, id).map(|node| node.look) else {
            return false;
        };
        let Look::Note { body, .. } = &*look else {
            return false;
        };
        let Some(at) = self.in_element(ctx, id, mouse.on_board) else {
            return false;
        };
        if let Some(task) = body.tasks.iter().find(|task| holds(&task.rect, at)) {
            let line = task.line;
            self.with_writing(ctx, |typing| typing.toggle_task(line));
            return true;
        }
        if body.finished.as_ref().is_some_and(|f| holds(&f.rect, at)) {
            self.show_writing();
            self.toggle_finished(id);
            return true;
        }
        let place = body.place_at(at);
        let count = self.count_presses(ctx, mouse.at);
        let Some(writing) = &mut self.writing else {
            return false;
        };
        writing.moved = ctx.input(|input| input.time);
        let drag = press_words(&mut writing.typing, place, count, mouse.modifiers.shift);
        self.drag = Some(drag);
        true
    }

    /// Whether this press is the first, second or third at one place.
    pub fn count_presses(&mut self, ctx: &egui::Context, at: Pos2) -> u32 {
        let (now, origin) = ctx.input(|input| (input.time, input.pointer.press_origin()));
        let count = match (origin, self.last_press) {
            (Some(origin), Some((last, time, count)))
                if origin.distance(last) < 6.0 && now - time < 0.4 =>
            {
                count % 3 + 1
            }
            _ => 1,
        };
        self.last_press = Some((at, now, count));
        count
    }

    pub fn put_cursor_at(&mut self, ctx: &egui::Context, at: Point) {
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        let Some(at) = self.in_element(ctx, id, at) else {
            return;
        };
        let scene = self.doc.scene(ctx);
        if let Some(look) = self.node_now(&scene, id).map(|node| node.look)
            && let Look::Note { body, .. } = &*look
            && let Some(writing) = &mut self.writing
        {
            writing.typing.put_cursor(body.place_at(at), false);
        }
    }

    /// Dragging over words chooses them.
    pub fn choose_words(
        &mut self,
        ctx: &egui::Context,
        from: (Place, Place),
        unit: Unit,
        mouse: &super::canvas::Mouse,
    ) {
        if self.choose_in_name(ctx, from, unit, mouse) {
            return;
        }
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        let Some(at) = self.in_element(ctx, id, mouse.on_board) else {
            return;
        };
        let scene = self.doc.scene(ctx);
        let Some(look) = self.node_now(&scene, id).map(|node| node.look) else {
            return;
        };
        let Look::Note { body, .. } = &*look else {
            return;
        };
        let place = body.place_at(at);
        let Some(writing) = &mut self.writing else {
            return;
        };
        drag_over_words(&mut writing.typing, from, unit, place);
    }

    /// Changes the note being written and shows it.
    pub fn with_writing<T>(
        &mut self,
        ctx: &egui::Context,
        change: impl FnOnce(&mut Typing) -> T,
    ) -> Option<T> {
        let writing = self.writing.as_mut()?;
        writing.moved = ctx.input(|input| input.time);
        writing.follow = true;
        writing.marks = None;
        let result = change(&mut writing.typing);
        self.show_writing();
        ctx.request_repaint();
        Some(result)
    }

    /// The keys go to the note being written.
    pub fn type_keys(&mut self, ctx: &egui::Context) {
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        let has_focus = ctx.memory(|memory| {
            memory
                .focused()
                .is_none_or(|focused| Some(focused) == self.canvas_id)
        });
        // In the settings, the next keys may be those of a shortcut.
        if !has_focus || self.panels.new_keys.is_some() {
            return;
        }
        let is_in_menu = egui::Popup::is_any_open(ctx);
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            match event {
                // It closes the menu, not the note.
                Event::Key {
                    key: Key::Escape, ..
                } if is_in_menu => {}
                Event::Text(text) => {
                    self.write_and_correct(ctx, ends_word(&text), |typing| typing.write(&text));
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    self.with_writing(ctx, |typing| typing.write(&text));
                }
                Event::Copy => self.copy_note(),
                Event::Cut => {
                    if self.copy_words() {
                        self.with_writing(ctx, |typing| typing.erase_before(false));
                    }
                }
                Event::Paste(told) => self.paste_in_writing(ctx, &told),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => self.type_key(ctx, id, key, modifiers),
                _ => {}
            }
            if self.writing.is_none() {
                return;
            }
        }
    }

    fn type_key(&mut self, ctx: &egui::Context, id: i64, key: Key, modifiers: Modifiers) {
        let word = modifiers.command;
        if let Some(to) = way_to_go(key, word) {
            let scene = self.doc.scene(ctx);
            if let Some(look) = self.node_now(&scene, id).map(|node| node.look)
                && let Look::Note { body, .. } = &*look
            {
                self.with_writing(ctx, |typing| typing.go(to, modifiers.shift, body));
            }
            return;
        }
        match key {
            Key::Enter if modifiers.shift => {
                self.write_and_correct(ctx, true, Typing::write_line_break);
            }
            Key::Enter => {
                self.write_and_correct(ctx, true, Typing::enter);
            }
            Key::Backspace => {
                self.with_writing(ctx, |typing| typing.erase_before(word));
            }
            Key::Delete if !modifiers.shift => {
                self.with_writing(ctx, |typing| typing.erase_after(word));
            }
            Key::Tab => {
                self.with_writing(ctx, |typing| {
                    if !typing.next_cell(modifiers.shift) {
                        typing.indent(!modifiers.shift);
                    }
                });
            }
            // It only closes a menu that is open.
            Key::Escape if egui::Popup::is_any_open(ctx) => {}
            Key::Escape => self.finish_writing(ctx),
            _ => {}
        }
    }

    /// Commands that change words: those being written, or all of the
    /// chosen notes. `false` when there are none.
    pub fn change_words(
        &mut self,
        ctx: &egui::Context,
        name: &'static str,
        change: impl Fn(&mut Typing),
    ) -> bool {
        if self.writing.is_some() {
            self.with_writing(ctx, |typing| change(typing));
            return true;
        }
        if self.naming.is_some() {
            self.with_naming(ctx, |typing| change(typing));
            return true;
        }
        let notes = self.chosen_of("text");
        if notes.is_empty() {
            return false;
        }
        let words: Vec<(i64, Typing)> = notes
            .into_iter()
            .filter_map(|id| Some((id, self.words_of(id)?)))
            .map(|(id, mut typing)| {
                typing.select_all();
                change(&mut typing);
                (id, typing)
            })
            .collect();
        self.doc.editor.change(name, |edit| {
            for (id, typing) in &words {
                write_typing(edit, *id, typing);
            }
        });
        true
    }

    /// What is being written: a note, a title or a caption.
    pub fn typing_now(&self) -> Option<&Typing> {
        let writing = self.writing.as_ref().map(|writing| &writing.typing);
        writing.or_else(|| self.naming.as_ref().map(|naming| &naming.typing))
    }

    /// The words that a command of the text menu would change, and what
    /// they are like.
    pub fn words_have(&self, has: impl Fn(&Typing) -> bool) -> bool {
        if let Some(typing) = self.typing_now() {
            return has(typing);
        }
        let notes = self.chosen_of("text");
        !notes.is_empty()
            && notes.iter().take(20).all(|id| {
                self.words_of(*id).is_some_and(|mut typing| {
                    typing.select_all();
                    has(&typing)
                })
            })
    }

    /// Runs a command of the text menu. `false` when it is not one of
    /// these, or has nothing to change.
    pub fn run_on_words(&mut self, ctx: &egui::Context, command: Command) -> bool {
        const STEP: f64 = 1.1;
        type Change = Box<dyn Fn(&mut Typing)>;
        let (name, change): (&'static str, Change) = match command {
            Command::Bold => {
                let on = !self.words_have(|t| t.all_have(board_core::text::Look::is_bold));
                (
                    "Bold",
                    Box::new(move |t| t.restyle(|look| look.set_bold(on))),
                )
            }
            Command::Italic => {
                let on = !self.words_have(|t| t.all_have(|look| look.italic));
                (
                    "Italic",
                    Box::new(move |t| t.restyle(|look| look.italic = on)),
                )
            }
            Command::Underline => {
                let on = !self.words_have(|t| t.all_have(|look| look.underline));
                (
                    "Underline",
                    Box::new(move |t| t.restyle(|look| look.underline = on)),
                )
            }
            Command::Strike => {
                let on = !self.words_have(|t| t.all_have(|look| look.strike));
                (
                    "Strikethrough",
                    Box::new(move |t| t.restyle(|look| look.strike = on)),
                )
            }
            Command::Larger => (
                "Larger Text",
                Box::new(|t| t.restyle(|look| grow(look, STEP))),
            ),
            Command::Smaller => (
                "Smaller Text",
                Box::new(|t| t.restyle(|look| grow(look, 1.0 / STEP))),
            ),
            Command::AlignLeft => ("Align", Box::new(|t| t.align(Align::Left))),
            Command::AlignCenter => ("Align", Box::new(|t| t.align(Align::Center))),
            Command::AlignRight => ("Align", Box::new(|t| t.align(Align::Right))),
            Command::List => ("List", Box::new(|t| t.toggle_list(ListKind::Dash))),
            Command::NumberedList => ("List", Box::new(|t| t.toggle_list(ListKind::Number))),
            Command::Tasks => (
                "Tasks",
                Box::new(|t| t.toggle_list(ListKind::Task { is_done: false })),
            ),
            Command::NumberTasks => {
                let on = !self.words_have(Typing::numbers_tasks);
                ("Number the Tasks", Box::new(move |t| t.number_tasks(on)))
            }
            Command::SpaceOut => ("Space Out Lines", Box::new(Typing::space_out)),
            _ => return false,
        };
        self.change_words(ctx, name, change)
    }

    pub fn color_words(&mut self, ctx: &egui::Context, color: Color) {
        self.change_words(ctx, "Text Colour", |typing| {
            typing.restyle(|look| look.color = Some(color));
        });
    }

    /// `None` takes the highlight away.
    pub fn highlight_words(&mut self, ctx: &egui::Context, color: Option<Color>) {
        self.change_words(ctx, "Highlight", |typing| {
            typing.restyle(|look| look.background = color);
        });
    }

    pub fn insert_table(&mut self, ctx: &egui::Context, rows: usize, columns: usize) {
        let table = Table::new(rows, columns);
        if self.writing.is_some() {
            self.with_writing(ctx, |typing| typing.insert_table(table));
        } else {
            self.new_note(ctx, |typing| typing.insert_table(table));
        }
    }

    /// The selection and the cursor of the note being written.
    pub fn paint_writing(
        &mut self,
        ctx: &egui::Context,
        painter: &Painter,
        scene: &Scene,
        sight: &Sight,
    ) {
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        let Some(node) = self.node_now(scene, id) else {
            return;
        };
        self.paint_marks(painter, &node, sight);
        let Some(writing) = &mut self.writing else {
            return;
        };
        let Look::Note { body, title, .. } = &*node.look else {
            return;
        };
        if let Some(title) = title.as_ref().filter(|_| writing.typing.has_chosen_all()) {
            // It is copied with the words.
            let corners = title.shape.rect.corners();
            painter.add(Shape::convex_polygon(
                corners
                    .map(|corner| sight.screen(node.to_board.apply(corner)))
                    .to_vec(),
                theme::accent().gamma_multiply(0.35),
                Stroke::NONE,
            ));
        }
        let ink = caret_color(self.doc.editor.board(), id, self.settings.canvas);
        let cursor = paint_cursor(
            ctx,
            painter,
            sight,
            &node.to_board,
            body,
            &writing.typing,
            writing.moved,
            ink,
        );
        if std::mem::take(&mut writing.follow) {
            self.show_cursor_of(id, scene, cursor, sight);
        }
    }

    /// Moves the board, or the pins, when the cursor is out of sight.
    pub fn show_cursor_of(&mut self, id: i64, scene: &Scene, cursor: egui::Rect, sight: &Sight) {
        if scene.node(id).is_some() {
            self.keep_in_view(cursor, sight);
        } else {
            self.scroll_to(id, cursor);
        }
    }

    /// Moves the board when the cursor leaves the window.
    fn keep_in_view(&mut self, cursor: egui::Rect, sight: &Sight) {
        let room = sight.area.shrink(24.0);
        if cursor.height() > room.height() || room.contains_rect(cursor) {
            return;
        }
        let by = |low: f32, high: f32, from: f32, to: f32| {
            if low < from {
                from - low
            } else if high > to {
                to - high
            } else {
                0.0
            }
        };
        let by = vec2(
            by(cursor.left(), cursor.right(), room.left(), room.right()),
            by(cursor.top(), cursor.bottom(), room.top(), room.bottom()),
        );
        let mut camera = sight.camera;
        camera.drag(Point::new(by.x.into(), by.y.into()));
        self.doc.look_at(camera);
    }
}

/// Where an arrow or another such key moves the cursor.
pub fn way_to_go(key: Key, word: bool) -> Option<Move> {
    Some(match key {
        Key::ArrowLeft if word => Move::WordLeft,
        Key::ArrowRight if word => Move::WordRight,
        Key::ArrowLeft => Move::Left,
        Key::ArrowRight => Move::Right,
        Key::ArrowUp => Move::Up,
        Key::ArrowDown => Move::Down,
        Key::Home if word => Move::Start,
        Key::End if word => Move::End,
        Key::Home => Move::RowStart,
        Key::End => Move::RowEnd,
        _ => return None,
    })
}

/// A press puts the cursor at a place, a second chooses the word there and
/// a third the line. What follows if the mouse now moves.
pub fn press_words(typing: &mut Typing, place: Place, count: u32, keep: bool) -> Drag {
    let unit = match count {
        2 => {
            typing.select_word(place);
            Unit::Word
        }
        3 => {
            typing.select_line(place.line);
            Unit::Line
        }
        _ => {
            typing.put_cursor(place, keep);
            Unit::Letter
        }
    };
    let (from, to) = typing.selection();
    let from = if unit == Unit::Letter && keep {
        let other = if typing.cursor() == from { to } else { from };
        (other, other)
    } else {
        (from, to)
    };
    Drag::Words { from, unit }
}

/// Chooses from where the mouse was pressed to where it is.
pub fn drag_over_words(typing: &mut Typing, from: (Place, Place), unit: Unit, to: Place) {
    // By words or lines: from the start of the first to the end of the
    // last.
    match unit {
        Unit::Letter => {
            typing.select(from.0, to);
            return;
        }
        Unit::Word => typing.select_word(to),
        Unit::Line => typing.select_line(to.line),
    }
    let (start, end) = typing.selection();
    if start < from.0 {
        typing.select(from.1, start);
    } else {
        typing.select(from.0, end.max(from.1));
    }
}

/// Draws what is selected and the cursor, and tells where the cursor is on
/// the screen.
#[allow(clippy::too_many_arguments)]
pub fn paint_cursor(
    ctx: &egui::Context,
    painter: &Painter,
    sight: &Sight,
    to_board: &Transform,
    laid: &Laid,
    typing: &Typing,
    moved: f64,
    ink: Color32,
) -> egui::Rect {
    let place = |rect: &Rect| -> Vec<Pos2> {
        rect.corners()
            .map(|corner| sight.screen(to_board.apply(corner)))
            .to_vec()
    };
    let (from, to) = typing.selection();
    let blocks = typing.box_of_cells();
    // The cell that colours go to, when it is only one.
    if let Some((block, at)) = typing.cell().filter(|_| blocks.is_none())
        && let Some(cell) = laid
            .cells
            .iter()
            .find(|cell| cell.block == block && cell.cell == at)
    {
        let line = egui::epaint::PathStroke::new(2.0, theme::accent());
        painter.add(Shape::closed_line(place(&cell.rect), line));
    }
    let chosen = match blocks {
        Some((block, cells)) => {
            let is_in = |cell: &&board_core::layout::CellBox| {
                cell.block == block && cells.contains(&cell.cell)
            };
            laid.cells
                .iter()
                .filter(is_in)
                .map(|cell| cell.rect)
                .collect()
        }
        None => laid.between(from, to),
    };
    for rect in chosen {
        painter.add(Shape::convex_polygon(
            place(&rect),
            theme::accent().gamma_multiply(0.35),
            Stroke::NONE,
        ));
    }
    let corners = place(&laid.caret(typing.cursor()));
    let (top, bottom) = (corners[0], corners[3]);
    let time = ctx.input(|input| input.time) - moved;
    if time < 0.5 || (time * 1.9) as i64 % 2 == 0 {
        painter.line_segment([top, bottom], Stroke::new(1.6, ink));
    }
    ctx.request_repaint_after_secs(0.26);
    let cursor = egui::Rect::from_two_pos(top, bottom);
    ctx.output_mut(|output| {
        output.ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect: cursor,
            cursor_rect: cursor,
            should_interrupt_composition: false,
        });
    });
    cursor
}

/// Black or white, whichever is seen on a colour.
pub fn ink_on(color: Color) -> Color32 {
    if color.ink() == Color::BLACK {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// The same on a note, which may be almost clear.
fn caret_color(board: &board_core::board::Board, id: i64, canvas: Color) -> Color32 {
    let color = board.item(id).and_then(|item| item.color("box_color"));
    let behind = board_core::scene::behind(board, id, canvas);
    ink_on(color.unwrap_or(Color::BLACK).over(behind))
}

/// The right button asks for a menu about what is chosen. Elsewhere it is
/// about the place that was clicked, so the cursor goes there.
pub fn put_cursor_for_menu(typing: &mut Typing, words: &Laid, at: Point) {
    let (from, to) = typing.selection();
    let is_chosen = typing.box_of_cells().is_some()
        || typing.has_selection() && words.between(from, to).iter().any(|row| holds(row, at));
    if !is_chosen {
        typing.put_cursor(words.place_at(at), false);
    }
}
