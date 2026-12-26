//! Writing a title or a caption, in its own place on the board: the words
//! are seen in the letters, the size and the rows they will have.

use std::collections::BTreeMap;
use std::sync::Arc;

use board_core::board::{Color, Item};
use board_core::edit::Editor;
use board_core::geom::{Point, Transform};
use board_core::names;
use board_core::ops;
use board_core::scene::{Look, Scene};
use board_core::text::{Align, Text};
use board_core::typing::{Move, Typing, one_line};
use eframe::egui::{self, Event, ImeEvent, Key, Modifiers, Painter};
use serde_json::Value;

use crate::app::App;
use crate::canvas::{Mouse, Unit, holds};
use crate::commands::Command;
use crate::sight::Sight;
use crate::writing::{
    drag_over_words, ink_on, paint_cursor, press_words, put_cursor_for_menu, way_to_go,
};

/// What was set on the element meanwhile, such as the colour behind the
/// words: its keys in the file.
type Dress = BTreeMap<&'static str, Value>;

/// A title or caption being written.
pub struct Naming {
    pub id: i64,
    kind: String,
    pub typing: Typing,
    /// All that can change here, as it was at first.
    first: Vec<(&'static str, Option<Value>)>,
    dress: Dress,
    /// The dress before each change of it, with the words of that moment:
    /// undo goes through both in the order they were made.
    done: Vec<(Dress, Text)>,
    undone: Vec<(Dress, Text)>,
    /// When the cursor last moved, so that it does not blink meanwhile.
    moved: f64,
    /// Move the board so that the cursor is seen.
    follow: bool,
    /// The keys came here, so when they go elsewhere it is finished.
    had_keys: bool,
    /// The note has no words of its own yet, so without a title it goes
    /// away: whether it was just made.
    starts_note: Option<bool>,
}

impl Naming {
    /// Puts everything as it is now on the element.
    fn write(&self, item: &mut Item, words: &Text) {
        self.put_back(item);
        for (key, value) in &self.dress {
            ops::set_value(item, key, value.clone());
        }
        names::set_name(item, words);
    }

    fn put_back(&self, item: &mut Item) {
        for (key, value) in &self.first {
            if item.data.get(*key) != value.as_ref() {
                item.set(key, value.clone());
            }
        }
    }

    fn set(&mut self, key: &'static str, value: Value) {
        let words = self.typing.text();
        // A colour that is still being chosen is one step.
        let goes_on = self.done.last().is_some_and(|(before, then)| {
            then == words && before.get(key) != self.dress.get(key) && key.ends_with("color")
        });
        if !goes_on {
            self.done.push((self.dress.clone(), words.clone()));
        }
        self.undone.clear();
        self.dress.insert(key, value);
    }

    fn undo(&mut self) -> bool {
        step(
            &mut self.dress,
            &mut self.done,
            &mut self.undone,
            &self.typing,
        ) || self.typing.undo()
    }

    fn redo(&mut self) -> bool {
        step(
            &mut self.dress,
            &mut self.undone,
            &mut self.done,
            &self.typing,
        ) || self.typing.redo()
    }
}

/// Changes the dress to the last one of `from`, if it was left when the
/// words were these.
fn step(
    dress: &mut Dress,
    from: &mut Vec<(Dress, Text)>,
    to: &mut Vec<(Dress, Text)>,
    typing: &Typing,
) -> bool {
    let Some((other, words)) = from.pop_if(|(_, words)| words == typing.text()) else {
        return false;
    };
    to.push((std::mem::replace(dress, other), words));
    true
}

impl App {
    /// Opens the title of a note or group, or the caption of a picture, for
    /// writing.
    pub fn start_naming(&mut self, ctx: &egui::Context, id: i64) {
        self.finish_naming();
        let starts_note = self.leave_words_for_title(id);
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
        let mut typing = Typing::new(names::name_of(item));
        let kind = item.kind.clone();
        let keys = names::keys_of(&item.kind);
        let first = keys.map(|key| (key, item.data.get(key).cloned())).to_vec();
        typing.select_all();
        self.doc.editor.select(vec![id]);
        self.doc.open_band = Some(id);
        self.naming = Some(Naming {
            id,
            kind,
            typing,
            first,
            dress: Dress::new(),
            done: Vec::new(),
            undone: Vec::new(),
            moved: ctx.input(|input| input.time),
            follow: true,
            had_keys: false,
            starts_note,
        });
        ctx.request_repaint();
    }

    /// Everything that was written becomes one step.
    pub fn finish_naming(&mut self) {
        let Some(naming) = self.stop_naming() else {
            return;
        };
        let words = names::trimmed(naming.typing.text());
        if naming.starts_note.is_some() && words.to_plain().is_empty() {
            self.drop_note_of(&naming);
            return;
        }
        self.doc.editor.live("Title", |edit| {
            edit.update(naming.id, |item| naming.write(item, &words));
        });
        if self.doc.editor.finish() && naming.starts_note == Some(true) {
            self.doc.editor.join_last_two();
        }
    }

    /// Neither a title nor words: there is no such note.
    fn drop_note_of(&mut self, naming: &Naming) {
        let is_new = naming.starts_note == Some(true);
        let scene = self.doc.drawn();
        drop_note(&mut self.doc.editor, &scene, naming.id, is_new);
    }

    /// Everything goes back to how it was.
    fn cancel_naming(&mut self) {
        if let Some(naming) = self.stop_naming() {
            if naming.starts_note.is_some() {
                self.drop_note_of(&naming);
                return;
            }
            self.doc.editor.cancel();
            // Saving meanwhile may have made a step of some of it.
            self.doc.editor.change("Title", |edit| {
                edit.update(naming.id, |item| naming.put_back(item));
            });
        }
    }

    fn stop_naming(&mut self) -> Option<Naming> {
        self.doc.open_band = None;
        self.naming.take()
    }

    /// Gives a note or group its title, or a picture its caption. The words
    /// look like the first of those before.
    pub fn set_name(&mut self, id: i64, words: &str) {
        self.doc.editor.change("Title", |edit| {
            edit.update(id, |item| {
                let now = names::name_of(item);
                if one_line(&now.to_plain()) != words {
                    let look = now.lines().next().map(|line| line.look_before(0));
                    let look = look.cloned().unwrap_or_default();
                    names::set_name(item, &Text::plain(words, &look));
                }
            });
        });
    }

    /// Changes the title or caption being written and shows it.
    pub fn with_naming<T>(
        &mut self,
        ctx: &egui::Context,
        change: impl FnOnce(&mut Typing) -> T,
    ) -> Option<T> {
        let naming = self.naming.as_mut()?;
        naming.moved = ctx.input(|input| input.time);
        naming.follow = true;
        let result = change(&mut naming.typing);
        self.show_naming();
        ctx.request_repaint();
        Some(result)
    }

    /// Puts it on the board as it is now.
    fn show_naming(&mut self) {
        if let Some(naming) = &self.naming {
            self.doc.editor.live("Title", |edit| {
                edit.update(naming.id, |item| naming.write(item, naming.typing.text()));
            });
        }
    }

    /// Sets something else of the element whose title or caption is written.
    pub fn dress_naming(&mut self, key: &'static str, value: Value) {
        if let Some(naming) = &mut self.naming {
            naming.set(key, value);
            self.show_naming();
        }
    }

    /// Makes all of the title or caption larger or smaller.
    fn resize_naming(&mut self, larger: bool) {
        let naming = self.naming.as_ref();
        let item = naming.and_then(|naming| self.doc.editor.board().item(naming.id));
        if let Some((key, size)) = item.map(|item| names::resized(item, larger)) {
            self.dress_naming(key, size.into());
        }
    }

    /// Which side of its band the title or caption being written is at.
    pub fn naming_side(&self) -> Option<Align> {
        let id = self.naming.as_ref()?.id;
        self.doc.editor.board().item(id).map(names::side_of)
    }

    /// The colour of the band that is written in.
    pub fn naming_color(&self) -> Option<(&'static str, Option<Color>)> {
        let item = self.doc.editor.board().item(self.naming.as_ref()?.id)?;
        let key = names::color_key_of(&item.kind);
        Some((key, item.color(key)))
    }

    /// Where in the window the band is that is written in.
    pub fn naming_place(&self, scene: &Scene, sight: &Sight) -> Option<egui::Rect> {
        let (to_board, look) = self.name_now(scene)?;
        Some(sight.rect(&to_board.bounds_of(&look.band()?.shape.rect)))
    }

    /// Commands for the words, while a title or caption is written. `false`
    /// when it is not one of these.
    pub fn run_on_naming(&mut self, ctx: &egui::Context, command: Command) -> bool {
        let Some(naming) = &mut self.naming else {
            return false;
        };
        let side_key = names::side_key_of(&naming.kind);
        match command {
            Command::Undo => {
                if naming.undo() {
                    self.with_naming(ctx, |_| ());
                } else {
                    self.finish_naming();
                }
            }
            Command::Redo => {
                naming.redo();
                self.with_naming(ctx, |_| ());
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
                self.paste_in_name(ctx, "");
            }
            Command::Bold | Command::Italic | Command::Underline | Command::Strike => {
                self.run_on_words(ctx, command);
            }
            Command::Larger | Command::Smaller => self.resize_naming(command == Command::Larger),
            Command::AlignLeft | Command::AlignCenter | Command::AlignRight => {
                let side = match command {
                    Command::AlignLeft => "left",
                    Command::AlignRight => "right",
                    _ => "center",
                };
                self.dress_naming(side_key, side.into());
            }
            // One line has no lists, and the note under it is not meant.
            Command::List
            | Command::NumberedList
            | Command::Tasks
            | Command::NumberTasks
            | Command::SpaceOut => {}
            _ => return false,
        }
        true
    }

    fn paste_in_name(&mut self, ctx: &egui::Context, told: &str) {
        if let Some((text, _)) = self.words_to_paste(told) {
            let words = one_line(&text.to_plain());
            self.with_naming(ctx, |typing| typing.write_in_line(&words));
        } else {
            self.paste_below(ctx);
        }
    }

    /// The keys go to the title or caption being written.
    pub fn type_name(&mut self, ctx: &egui::Context) {
        // The colours of its bar have a field too, and close with Escape.
        if egui::Popup::is_any_open(ctx) {
            return;
        }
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
                Event::Paste(told) => self.paste_in_name(ctx, &told),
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
            Key::Enter => {
                let note = self.naming.as_ref().filter(|n| n.starts_note.is_some());
                let note = note.map(|naming| naming.id);
                self.finish_naming();
                // From the title of a new note to its words.
                if let Some(id) = note.filter(|id| self.doc.editor.board().item(*id).is_some()) {
                    self.start_writing(ctx, id);
                }
            }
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

    /// Puts the cursor among the words, if the place is on them. An empty
    /// name that was just opened may be somewhere else.
    pub fn put_cursor_in_name(&mut self, ctx: &egui::Context, at: Point) {
        let scene = self.doc.scene(ctx);
        let Some((to_board, look)) = self.name_now(&scene) else {
            return;
        };
        if let Some(band) = look.band()
            && let Some(at) = to_board.inverse().map(|inside| inside.apply(at))
            && holds(&band.shape.rect, at)
            && let Some(naming) = &mut self.naming
        {
            naming.typing.put_cursor(band.words.place_at(at), false);
        }
    }

    /// The right button on the words being written: the cursor goes there,
    /// unless they are chosen.
    pub fn press_right_in_name(&mut self, scene: &Scene, at: Point) {
        if let Some((to_board, look)) = self.name_now(scene)
            && let Some(band) = look.band()
            && let Some(at) = to_board.inverse().map(|inside| inside.apply(at))
            && let Some(naming) = &mut self.naming
        {
            put_cursor_for_menu(&mut naming.typing, &band.words, at);
        }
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
            ink_on(band.shape.color.over(board_core::scene::behind(
                self.doc.editor.board(),
                naming.id,
                self.settings.canvas,
            ))),
        );
        if std::mem::take(&mut naming.follow) {
            let id = naming.id;
            self.show_cursor_of(id, scene, cursor, sight);
        }
    }
}

/// Takes away a note that got neither a title nor words. One that was just
/// made leaves no step of undo.
fn drop_note(editor: &mut Editor, scene: &Scene, id: i64, is_new: bool) {
    editor.cancel();
    let item = editor.board().item(id);
    // Saving meanwhile may have made a step of a title.
    let is_as_made = item.is_some_and(|item| item.text("title").is_empty());
    if is_new && is_as_made {
        editor.forget_last();
    } else {
        editor.change("Write", |edit| ops::delete(edit, scene, &[id]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_without_a_title_or_words_goes_away() {
        let titled = |edit: &mut board_core::edit::Edit<'_>, id: i64, title: &str| {
            edit.update(id, |item| item.set("title", Some(title.into())));
        };
        let scene = Scene::default();
        let mut editor = Editor::new(board_core::board::Board::default());
        let new = |editor: &mut Editor| {
            editor.change("New Note", |edit| edit.add(ops::new_note(Color::BLACK)))
        };
        // A title that was begun and not kept.
        let id = new(&mut editor);
        editor.live("Title", |edit| titled(edit, id, "Tam"));
        drop_note(&mut editor, &scene, id, true);
        assert!(editor.board().item(id).is_none());
        assert_eq!(editor.next_steps(), (None, None));
        // The board was saved in the middle of it.
        let id = new(&mut editor);
        editor.change("Title", |edit| titled(edit, id, "Tam"));
        drop_note(&mut editor, &scene, id, true);
        assert!(editor.board().item(id).is_none());
        // One that was there before comes back.
        let id = new(&mut editor);
        drop_note(&mut editor, &scene, id, false);
        assert!(editor.board().item(id).is_none());
        editor.undo();
        assert!(editor.board().item(id).is_some());
    }

    fn naming(item: &Item) -> Naming {
        let keys = names::keys_of(&item.kind);
        let mut typing = Typing::new(names::name_of(item));
        typing.select_all();
        Naming {
            id: item.id,
            kind: item.kind.clone(),
            typing,
            first: keys.map(|key| (key, item.data.get(key).cloned())).to_vec(),
            dress: Dress::new(),
            done: Vec::new(),
            undone: Vec::new(),
            moved: 0.0,
            follow: false,
            had_keys: true,
            starts_note: None,
        }
    }

    fn group() -> Item {
        let mut item = Item::new("group");
        item.set("title", Some("Tampa".into()));
        item.set("box_color", Some(Color::BLACK.to_json()));
        item
    }

    #[test]
    fn undo_takes_words_and_colours_back_in_their_order() {
        let item = group();
        let mut naming = naming(&item);
        let red = Color([200, 0, 0, 255]).to_json();
        let shown = |naming: &Naming| {
            let mut item = item.clone();
            naming.write(&mut item, naming.typing.text());
            (
                item.text("title").to_owned(),
                item.data.contains_key("header_color"),
                item.number("band_scale"),
            )
        };
        naming.typing.write_in_line("Fundo");
        naming.set("header_color", red);
        naming.set("band_scale", 1.1.into());
        naming.set("band_scale", 1.21.into());
        naming.typing.go(Move::End, false, &Default::default());
        naming.typing.write_in_line(" novo");
        let steps = [
            ("Fundo novo", true, Some(1.21)),
            ("Fundo", true, Some(1.21)),
            ("Fundo", true, Some(1.1)),
            ("Fundo", true, None),
            ("Fundo", false, None),
            ("Tampa", false, None),
        ];
        let is = |naming: &Naming, step: (&str, bool, Option<f64>)| {
            assert_eq!(shown(naming), (step.0.to_owned(), step.1, step.2));
        };
        is(&naming, steps[0]);
        for step in &steps[1..] {
            assert!(naming.undo());
            is(&naming, *step);
        }
        assert!(!naming.undo());
        for step in steps[..5].iter().rev() {
            assert!(naming.redo());
            is(&naming, *step);
        }
        assert!(!naming.redo());
    }

    #[test]
    fn a_colour_being_chosen_is_one_step() {
        let mut naming = naming(&group());
        for red in [10, 20, 30] {
            naming.set("header_color", Color([red, 0, 0, 255]).to_json());
        }
        assert!(naming.undo());
        assert!(naming.dress.is_empty());
        assert!(!naming.undo());
    }

    #[test]
    fn giving_up_leaves_the_element_as_it_was() {
        let item = group();
        let mut naming = naming(&item);
        naming.typing.write_in_line("Fundo");
        naming.set("box_color", Color::WHITE.to_json());
        naming.set("title_align", "right".into());
        let mut changed = item.clone();
        naming.write(&mut changed, naming.typing.text());
        assert_ne!(changed.data, item.data);
        naming.put_back(&mut changed);
        changed.set("modified", None);
        assert_eq!(changed.data, item.data);
    }
}
