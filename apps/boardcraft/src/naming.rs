//! Writing a title or a caption, in its own place on the board: the words
//! are seen in the letters, the size and the rows they will have.

use std::sync::Arc;

use board_core::geom::Transform;
use board_core::ops;
use board_core::scene::{Look, Scene};
use board_core::text::{LINE_BREAK, Text};
use board_core::typing::{Move, Typing, one_line};
use eframe::egui::{self, Event, ImeEvent, Key, Modifiers, Painter};

use crate::app::App;
use crate::canvas::{Mouse, Unit};
use crate::commands::Command;
use crate::sight::Sight;
use crate::writing::{drag_over_words, ink_on, paint_cursor, press_words, way_to_go};

/// A title or caption being written.
pub struct Naming {
    pub id: i64,
    typing: Typing,
    before: Text,
    /// When the cursor last moved, so that it does not blink meanwhile.
    moved: f64,
    /// Move the board so that the cursor is seen.
    follow: bool,
    /// The keys came here, so when they go elsewhere it is finished.
    had_keys: bool,
}

/// The words as the file keeps them.
fn words_of(typing: &Typing) -> String {
    let words = typing.text().lines().next();
    let words = words.map(board_core::text::Line::text).unwrap_or_default();
    words.replace(LINE_BREAK, "\n")
}

/// What a title or caption is called in an element.
fn key_of(kind: &str) -> &'static str {
    if kind == "pixmap" { "caption" } else { "title" }
}

impl App {
    /// Opens the title of a note or group, or the caption of a picture, for
    /// writing.
    pub fn start_naming(&mut self, ctx: &egui::Context, id: i64) {
        self.finish_naming();
        self.finish_writing(ctx);
        let Some(item) = self.doc.editor.board().item(id) else {
            return;
        };
        let can = match item.kind.as_str() {
            "text" | "group" => true,
            "pixmap" => !item.flag("link_card"),
            _ => false,
        };
        if !can {
            return;
        }
        // All in one line, as it is laid out.
        let words = item.text(key_of(&item.kind));
        let words = words.replace('\n', &LINE_BREAK.to_string());
        let mut typing = Typing::new(Text::plain(&words, &board_core::text::Look::default()));
        let before = typing.text().clone();
        typing.select_all();
        self.doc.editor.select(vec![id]);
        self.doc.open_band = Some(id);
        self.naming = Some(Naming {
            id,
            typing,
            before,
            moved: ctx.input(|input| input.time),
            follow: true,
            had_keys: false,
        });
        ctx.request_repaint();
    }

    /// Everything that was written becomes one step.
    pub fn finish_naming(&mut self) {
        let Some(naming) = self.stop_naming() else {
            return;
        };
        let words = words_of(&naming.typing);
        if *naming.typing.text() == naming.before {
            self.doc.editor.cancel();
        } else if words.trim() == words {
            self.doc.editor.finish();
        } else {
            self.doc.editor.cancel();
            self.set_name(naming.id, words.trim());
        }
    }

    /// Everything goes back to how it was.
    fn cancel_naming(&mut self) {
        if self.stop_naming().is_some() {
            self.doc.editor.cancel();
        }
    }

    fn stop_naming(&mut self) -> Option<Naming> {
        self.doc.open_band = None;
        self.naming.take()
    }

    /// Gives a note or group its title, or a picture its caption.
    pub fn set_name(&mut self, id: i64, words: &str) {
        self.doc
            .editor
            .change("Title", |edit| write_name(edit, id, words));
    }

    /// Changes the title or caption being written and shows it.
    fn with_naming<T>(
        &mut self,
        ctx: &egui::Context,
        change: impl FnOnce(&mut Typing) -> T,
    ) -> Option<T> {
        let naming = self.naming.as_mut()?;
        naming.moved = ctx.input(|input| input.time);
        naming.follow = true;
        let result = change(&mut naming.typing);
        if *naming.typing.text() == naming.before {
            self.doc.editor.cancel();
        } else {
            let (id, words) = (naming.id, words_of(&naming.typing));
            self.doc
                .editor
                .live("Title", |edit| write_name(edit, id, &words));
        }
        ctx.request_repaint();
        Some(result)
    }

    /// Commands for the words, while a title or caption is written. `false`
    /// when it is not one of these.
    pub fn run_on_naming(&mut self, ctx: &egui::Context, command: Command) -> bool {
        if self.naming.is_none() {
            return false;
        }
        match command {
            Command::Undo => {
                if self.with_naming(ctx, Typing::undo) == Some(false) {
                    self.finish_naming();
                }
            }
            Command::Redo => {
                self.with_naming(ctx, Typing::redo);
            }
            Command::SelectAll => {
                self.with_naming(ctx, Typing::select_all);
            }
            Command::Copy => {
                self.copy_words();
            }
            Command::Cut => {
                if self.copy_words() {
                    self.with_naming(ctx, |typing| typing.erase_before(false));
                }
            }
            Command::Paste => {
                if let Some((text, _)) = self.words_to_paste() {
                    let words = one_line(&text.to_plain());
                    self.with_naming(ctx, |typing| typing.write_in_line(&words));
                }
            }
            // A title is bold as a whole, and a caption is not.
            Command::Bold | Command::Italic | Command::Underline | Command::Strike => {}
            _ => return false,
        }
        true
    }

    /// The chosen words of the title or caption being written.
    pub fn chosen_in_name(&self) -> Option<&Typing> {
        self.naming.as_ref().map(|naming| &naming.typing)
    }

    /// The keys go to the title or caption being written.
    pub fn type_name(&mut self, ctx: &egui::Context) {
        let has_keys = !self.is_in_field(ctx) && self.panels.new_keys.is_none();
        let Some(naming) = &mut self.naming else {
            return;
        };
        let is_chosen = self.doc.editor.selection() == [naming.id];
        if !is_chosen || (naming.had_keys && !has_keys) {
            self.finish_naming();
            return;
        }
        if !has_keys {
            return;
        }
        naming.had_keys = true;
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::Text(text) | Event::Ime(ImeEvent::Commit(text)) => {
                    self.with_naming(ctx, |typing| typing.write_in_line(&text));
                }
                Event::Copy => {
                    self.run_on_naming(ctx, Command::Copy);
                }
                Event::Cut => {
                    self.run_on_naming(ctx, Command::Cut);
                }
                Event::Paste(_) => {
                    self.run_on_naming(ctx, Command::Paste);
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => self.press_key_in_name(ctx, key, modifiers),
                _ => {}
            }
            if self.naming.is_none() {
                return;
            }
        }
    }

    fn press_key_in_name(&mut self, ctx: &egui::Context, key: Key, modifiers: Modifiers) {
        let word = modifiers.command;
        if let Some(to) = way_to_go(key, word) {
            self.go_in_name(ctx, to, modifiers.shift);
            return;
        }
        match key {
            Key::Enter => self.finish_naming(),
            Key::Escape => self.cancel_naming(),
            Key::Backspace => {
                self.with_naming(ctx, |typing| typing.erase_before(word));
            }
            Key::Delete if !modifiers.shift => {
                self.with_naming(ctx, |typing| typing.erase_after(word));
            }
            _ => {}
        }
    }

    fn go_in_name(&mut self, ctx: &egui::Context, to: Move, keep: bool) {
        let scene = self.doc.scene(ctx);
        if let Some((_, look)) = self.name_now(&scene)
            && let Some(band) = look.band()
        {
            self.with_naming(ctx, |typing| typing.go(to, keep, &band.words));
        }
    }

    /// The title or caption being written as it is drawn now, and how it
    /// lies on the board.
    fn name_now(&self, scene: &Scene) -> Option<(Transform, Arc<Look>)> {
        let node = self.node_now(scene, self.naming.as_ref()?.id)?;
        // A caption is turned so that it can be read. Titles never are.
        Some((node.caption_turn.then(&node.to_board), node.look))
    }

    /// A press on the words being written puts the cursor there. `false`
    /// when it was elsewhere.
    pub fn press_in_name(
        &mut self,
        ctx: &egui::Context,
        scene: &Scene,
        mouse: &Mouse,
        sight: &Sight,
    ) -> bool {
        if !self.is_on_name(scene, mouse, sight) {
            return false;
        }
        let Some((to_board, look)) = self.name_now(scene) else {
            return false;
        };
        let (Some(band), Some(inside)) = (look.band(), to_board.inverse()) else {
            return false;
        };
        let place = band.words.place_at(inside.apply(mouse.on_board));
        let count = self.count_presses(ctx, mouse.at);
        self.clicked_in_writing = true;
        if let Some(naming) = &mut self.naming {
            naming.moved = ctx.input(|input| input.time);
            let drag = press_words(&mut naming.typing, place, count, mouse.modifiers.shift);
            self.drag = Some(drag);
        }
        true
    }

    /// Whether the mouse is on the title or caption being written.
    pub fn is_on_name(&self, scene: &Scene, mouse: &Mouse, sight: &Sight) -> bool {
        let id = self.naming.as_ref().map(|naming| naming.id);
        self.hit_at(scene, mouse.on_board, sight)
            .is_some_and(|hit| Some(hit.id) == id && hit.part == board_core::hit::Part::Band)
    }

    /// Dragging over the words chooses them. `false` when no title or
    /// caption is written.
    pub fn choose_in_name(
        &mut self,
        ctx: &egui::Context,
        from: (board_core::layout::Place, board_core::layout::Place),
        unit: Unit,
        mouse: &Mouse,
    ) -> bool {
        let scene = self.doc.scene(ctx);
        let Some((to_board, look)) = self.name_now(&scene) else {
            return false;
        };
        if let Some(band) = look.band()
            && let Some(inside) = to_board.inverse()
            && let Some(naming) = &mut self.naming
        {
            let place = band.words.place_at(inside.apply(mouse.on_board));
            drag_over_words(&mut naming.typing, from, unit, place);
        }
        true
    }

    /// The selection and the cursor of the title or caption being written.
    pub fn paint_naming(
        &mut self,
        ctx: &egui::Context,
        painter: &Painter,
        scene: &Scene,
        sight: &Sight,
    ) {
        if self.naming.is_none() {
            return;
        }
        let Some((to_board, look)) = self.name_now(scene) else {
            // It is gone, or folded away.
            self.finish_naming();
            return;
        };
        let (Some(band), Some(naming)) = (look.band(), &mut self.naming) else {
            return;
        };
        let cursor = paint_cursor(
            ctx,
            painter,
            sight,
            &to_board,
            &band.words,
            &naming.typing,
            naming.moved,
            ink_on(band.shape.color),
        );
        if std::mem::take(&mut naming.follow) {
            let id = naming.id;
            self.show_cursor_of(id, scene, cursor, sight);
        }
    }
}

fn write_name(edit: &mut board_core::edit::Edit<'_>, id: i64, words: &str) {
    edit.update(id, |item| {
        let key = key_of(&item.kind);
        if item.text(key) != words {
            item.set(key, Some(words.into()));
            ops::note_edited(item);
        }
    });
}
