//! Writing in a note: the cursor, what is selected, and every change the
//! keyboard and the buttons can make to its words.

mod paste;
mod table;

pub use table::{Cells, TableChange};

use crate::board::Color;
use crate::layout::{Laid, Place};
use crate::text::{
    Block, Cell, LINE_BREAK, Line, ListEntry, ListKind, Look, Run, Size, Text, byte_of,
};

/// A note being written.
#[derive(Clone, Debug)]
pub struct Typing {
    text: Text,
    cursor: Place,
    /// The other end of what is selected.
    anchor: Place,
    /// How the next letter looks, when a button changed that.
    look: Option<Look>,
    /// Where the cursor wants to be across, while it goes up and down.
    across: Option<f64>,
    done: Vec<Moment>,
    undone: Vec<Moment>,
    /// What the last change was, so that letters typed one after the other
    /// are one step.
    last: Kind,
    /// Where finished tasks were, by their words: a task that is not
    /// finished after all goes back there.
    task_places: Vec<(String, usize)>,
    /// All of it was chosen at once, and not by going over the words.
    chose_all: bool,
    /// Its tasks have their number beside them.
    numbers_tasks: bool,
}

#[derive(Clone, Debug)]
struct Moment {
    text: Text,
    numbers_tasks: bool,
    cursor: Place,
    anchor: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Letters,
    Erasing,
    /// A colour that is still being chosen, of cells or of lines.
    CellColor,
    LineColor,
    Other,
    /// The cursor moved since.
    Nothing,
}

/// Where a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    block: usize,
    /// The cell of a table, and which of its lines.
    cell: Option<(usize, usize)>,
}

impl Spot {
    /// What holds the line: the note, or a cell.
    fn holder(self) -> Option<(usize, usize)> {
        self.cell.map(|(cell, _)| (self.block, cell))
    }
}

/// Where the cursor goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    RowStart,
    RowEnd,
    Start,
    End,
}

impl Typing {
    pub fn new(mut text: Text) -> Self {
        end_with_line(&mut text);
        Self {
            text,
            cursor: Place::default(),
            anchor: Place::default(),
            look: None,
            across: None,
            done: Vec::new(),
            undone: Vec::new(),
            last: Kind::Nothing,
            task_places: Vec::new(),
            chose_all: false,
            numbers_tasks: false,
        }
    }

    pub fn with_numbered_tasks(mut self, on: bool) -> Self {
        self.numbers_tasks = on;
        self
    }

    pub fn numbers_tasks(&self) -> bool {
        self.numbers_tasks
    }

    /// Whether another one would write the same note.
    pub fn says_the_same(&self, other: &Self) -> bool {
        self.text == other.text && self.numbers_tasks == other.numbers_tasks
    }

    pub fn text(&self) -> &Text {
        &self.text
    }

    pub fn cursor(&self) -> Place {
        self.cursor
    }

    /// The first and last end of what is selected.
    pub fn selection(&self) -> (Place, Place) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }

    pub fn has_selection(&self) -> bool {
        self.cursor != self.anchor
    }

    /// Whether the last thing done was writing or erasing letters: the word
    /// at the cursor may not be finished.
    pub fn is_typing(&self) -> bool {
        matches!(self.last, Kind::Letters | Kind::Erasing)
    }

    fn line_count(&self) -> usize {
        self.text.lines().count()
    }

    fn line(&self, line: usize) -> Option<&Line> {
        self.text.lines().nth(line)
    }

    fn line_mut(&mut self, line: usize) -> Option<&mut Line> {
        self.text.lines_mut().into_iter().nth(line)
    }

    fn change_line(&mut self, line: usize, change: impl FnOnce(&mut Line)) {
        if let Some(line) = self.line_mut(line) {
            change(line);
        }
    }

    /// The closest place that exists.
    fn valid(&self, place: Place) -> Place {
        let line = place.line.min(self.line_count().saturating_sub(1));
        let length = self.line(line).map_or(0, Line::len);
        Place::new(line, place.at.min(length))
    }

    fn end(&self) -> Place {
        self.valid(Place::new(usize::MAX, usize::MAX))
    }

    /// Puts the cursor somewhere. `keep` leaves the other end of the
    /// selection where it is.
    pub fn put_cursor(&mut self, place: Place, keep: bool) {
        self.cursor = self.valid(place);
        if !keep {
            self.anchor = self.cursor;
        }
        self.look = None;
        self.across = None;
        self.last = Kind::Nothing;
        self.chose_all = false;
    }

    pub fn select(&mut self, from: Place, to: Place) {
        self.put_cursor(from, false);
        self.put_cursor(to, true);
    }

    pub fn select_all(&mut self) {
        self.select(Place::default(), self.end());
        self.chose_all = true;
    }

    /// Whether the whole note is meant, and its title with it.
    pub fn has_chosen_all(&self) -> bool {
        self.chose_all && self.selection() == (Place::default(), self.end())
    }

    /// Selects the word at a place.
    pub fn select_word(&mut self, place: Place) {
        let place = self.valid(place);
        let letters: Vec<char> = self
            .line(place.line)
            .map_or(String::new(), Line::text)
            .chars()
            .collect();
        // Between a word and a space, the word is meant.
        let at = if letters.get(place.at).is_none_or(|c| !is_word(*c)) && place.at > 0 {
            place.at - 1
        } else {
            place.at
        };
        let Some(&middle) = letters.get(at) else {
            return self.put_cursor(place, false);
        };
        let same = |c: &char| {
            is_word(*c) == is_word(middle) && c.is_whitespace() == middle.is_whitespace()
        };
        let start = at - letters[..at].iter().rev().take_while(|c| same(c)).count();
        let end = at + letters[at..].iter().take_while(|c| same(c)).count();
        self.select(Place::new(place.line, start), Place::new(place.line, end));
    }

    pub fn select_line(&mut self, line: usize) {
        self.select(Place::new(line, 0), Place::new(line, usize::MAX));
    }

    /// Moves the cursor. Up and down need to know how the text is laid out.
    pub fn go(&mut self, to: Move, keep: bool, laid: &Laid) {
        let (first, last) = self.selection();
        let across = self.across.unwrap_or_else(|| laid.caret(self.cursor).left);
        let place = match to {
            Move::Left if self.has_selection() && !keep => first,
            Move::Right if self.has_selection() && !keep => last,
            Move::Left => self.before(self.cursor),
            Move::Right => self.after(self.cursor),
            Move::WordLeft => self.word_before(self.cursor),
            Move::WordRight => self.word_after(self.cursor),
            Move::Up => laid
                .above_or_below(self.cursor, across, false)
                .unwrap_or_default(),
            Move::Down => laid
                .above_or_below(self.cursor, across, true)
                .unwrap_or_else(|| self.end()),
            Move::RowStart => laid.row_ends(self.cursor).0,
            Move::RowEnd => laid.row_ends(self.cursor).1,
            Move::Start => Place::default(),
            Move::End => self.end(),
        };
        self.put_cursor(place, keep);
        if matches!(to, Move::Up | Move::Down) {
            self.across = Some(across);
        }
    }

    fn before(&self, place: Place) -> Place {
        if place.at > 0 {
            Place::new(place.line, place.at - 1)
        } else if place.line > 0 {
            self.valid(Place::new(place.line - 1, usize::MAX))
        } else {
            place
        }
    }

    fn after(&self, place: Place) -> Place {
        let length = self.line(place.line).map_or(0, Line::len);
        if place.at < length {
            Place::new(place.line, place.at + 1)
        } else if place.line + 1 < self.line_count() {
            Place::new(place.line + 1, 0)
        } else {
            place
        }
    }

    fn word_before(&self, place: Place) -> Place {
        if place.at == 0 {
            return self.before(place);
        }
        let letters: Vec<char> = self
            .line(place.line)
            .map_or(String::new(), Line::text)
            .chars()
            .collect();
        let mut at = place.at;
        while at > 0 && !is_word(letters[at - 1]) {
            at -= 1;
        }
        while at > 0 && is_word(letters[at - 1]) {
            at -= 1;
        }
        Place::new(place.line, at)
    }

    fn word_after(&self, place: Place) -> Place {
        let letters: Vec<char> = self
            .line(place.line)
            .map_or(String::new(), Line::text)
            .chars()
            .collect();
        if place.at >= letters.len() {
            return self.after(place);
        }
        let mut at = place.at;
        while at < letters.len() && is_word(letters[at]) {
            at += 1;
        }
        while at < letters.len() && !is_word(letters[at]) {
            at += 1;
        }
        Place::new(place.line, at)
    }

    /// Remembers the text as it is, before a change.
    fn step(&mut self, kind: Kind) {
        if kind != Kind::Other && kind == self.last {
            return;
        }
        self.last = kind;
        self.done.push(self.moment());
        self.undone.clear();
        self.across = None;
    }

    fn moment(&self) -> Moment {
        Moment {
            text: self.text.clone(),
            numbers_tasks: self.numbers_tasks,
            cursor: self.cursor,
            anchor: self.anchor,
        }
    }

    /// Goes one step back. `false` when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(moment) = self.done.pop() else {
            return false;
        };
        let now = self.moment();
        self.undone.push(now);
        self.return_to(moment);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(moment) = self.undone.pop() else {
            return false;
        };
        let now = self.moment();
        self.done.push(now);
        self.return_to(moment);
        true
    }

    fn return_to(&mut self, moment: Moment) {
        self.text = moment.text;
        self.numbers_tasks = moment.numbers_tasks;
        self.cursor = moment.cursor;
        self.anchor = moment.anchor;
        self.look = None;
        self.across = None;
        self.last = Kind::Nothing;
    }

    fn spots(&self) -> Vec<Spot> {
        let mut spots = Vec::new();
        for (block, what) in self.text.blocks.iter().enumerate() {
            match what {
                Block::Line(_) => spots.push(Spot { block, cell: None }),
                Block::Table(table) => {
                    for (cell, what) in table.cells.iter().enumerate() {
                        spots.extend((0..what.lines.len()).map(|line| Spot {
                            block,
                            cell: Some((cell, line)),
                        }));
                    }
                }
            }
        }
        spots
    }

    fn cell_mut(&mut self, block: usize, cell: usize) -> Option<&mut Cell> {
        match self.text.blocks.get_mut(block)? {
            Block::Table(table) => table.cells.get_mut(cell),
            Block::Line(_) => None,
        }
    }

    /// Puts a line after another one, in the same cell if it is in one.
    fn insert_after(&mut self, spot: Spot, line: Line) {
        match spot.cell {
            None => self.text.blocks.insert(spot.block + 1, Block::Line(line)),
            Some((cell, at)) => {
                if let Some(cell) = self.cell_mut(spot.block, cell) {
                    cell.lines.insert(at + 1, line);
                }
            }
        }
    }

    /// Takes a line away. A cell keeps its last one.
    fn remove_line(&mut self, spot: Spot) -> Option<Line> {
        match spot.cell {
            None => match self.text.blocks.remove(spot.block) {
                Block::Line(line) => Some(line),
                table @ Block::Table(_) => {
                    self.text.blocks.insert(spot.block, table);
                    None
                }
            },
            Some((cell, at)) => {
                let cell = self.cell_mut(spot.block, cell)?;
                (cell.lines.len() > 1).then(|| cell.lines.remove(at))
            }
        }
    }

    /// How the next letter will look.
    pub fn look(&self) -> Look {
        if let Some(look) = &self.look {
            return look.clone();
        }
        let (first, last) = self.selection();
        let Some(line) = self.line(first.line) else {
            return Look::default();
        };
        let mut look = if line.is_empty() {
            // An empty line has only a size it was given long ago. The words
            // above tell better.
            let above = (0..first.line)
                .rev()
                .filter_map(|at| self.line(at))
                .find(|line| !line.is_empty());
            let mut look = line.end.clone();
            if let Some(last) = above.and_then(|line| line.runs.last()) {
                look.size = last.look.size;
            }
            look
        } else if first == last {
            line.look_before(first.at).clone()
        } else {
            line.look_before(first.at + 1).clone()
        };
        // Words after a link are not part of it.
        if look.link.is_some() {
            let inside = line.look_before(first.at + 1).link == look.link
                && first.at < line.len()
                && first.at > 0;
            if !inside {
                look.link = None;
                look.underline = false;
            }
        }
        look
    }

    /// Writes words in place of what is selected. Line breaks make new
    /// lines.
    pub fn write(&mut self, words: &str) {
        let kind = if words.chars().count() == 1 && !self.has_selection() && words != "\n" {
            Kind::Letters
        } else {
            Kind::Other
        };
        self.step(kind);
        let look = self.look();
        self.erase_selection();
        for (at, part) in words.split('\n').enumerate() {
            if at > 0 {
                self.break_line();
            }
            self.write_part(part.trim_end_matches('\r'), &look);
        }
        self.look = Some(look);
        if words == " " {
            self.start_list();
        }
    }

    /// Writes words in the line of the cursor, whatever they are: titles
    /// and captions have one line and no lists.
    pub fn write_in_line(&mut self, words: &str) {
        let is_letter = words.chars().count() == 1 && !self.has_selection();
        self.step(if is_letter {
            Kind::Letters
        } else {
            Kind::Other
        });
        let look = self.look();
        self.erase_selection();
        let words = words.replace("\r\n", " ").replace(['\n', '\r'], " ");
        self.write_part(&words, &look);
        self.look = Some(look);
    }

    fn write_part(&mut self, words: &str, look: &Look) {
        if words.is_empty() {
            return;
        }
        let Place { line, at } = self.cursor;
        let Some(target) = self.line_mut(line) else {
            return;
        };
        let was_empty = target.is_empty();
        let rest = target.split(at);
        target.runs.push(Run {
            text: words.to_owned(),
            look: look.clone(),
        });
        target.runs.extend(rest.runs);
        target.tidy();
        if was_empty {
            target.end = look.clone();
        }
        self.cursor.at += words.chars().count();
        self.anchor = self.cursor;
    }

    /// "- " at the start of a line makes it a list, and "1. " a numbered
    /// one.
    fn start_list(&mut self) {
        let line = self.cursor.line;
        let Some(target) = self.line_mut(line).filter(|line| line.list.is_none()) else {
            return;
        };
        let text = target.text();
        let (kind, length) = if text.starts_with("- ") {
            (ListKind::Dash, 2)
        } else if text.starts_with("1. ") {
            (ListKind::Number, 3)
        } else if text.starts_with("[] ") {
            (ListKind::Task { is_done: false }, 3)
        } else {
            return;
        };
        if self.cursor.at != length {
            return;
        }
        // Ctrl+Z brings the dash back.
        self.step(Kind::Other);
        let cut = |target: &mut Line| {
            let rest = target.split(length);
            target.runs = rest.runs;
            target.set_list(Some(ListEntry::new(kind, 1)));
        };
        self.change_line(line, cut);
        self.cursor.at = 0;
        self.anchor = self.cursor;
        self.last = Kind::Nothing;
    }

    /// Puts another word in the place of one, in its look. It is a step of
    /// its own, and the cursor stays where it was among the words.
    pub fn replace_word(&mut self, line: usize, from: usize, to: usize, word: &str) {
        if from >= to || self.line(line).is_none_or(|line| line.len() < to) {
            return;
        }
        self.step(Kind::Other);
        self.change_line(line, |line| {
            let look = line.look_before(from + 1).clone();
            let mut rest = line.split(from);
            let rest = rest.split(to - from);
            line.runs.push(Run {
                text: word.to_owned(),
                look,
            });
            line.runs.extend(rest.runs);
            line.tidy();
        });
        let end = from + word.chars().count();
        if self.cursor.line == line && self.cursor.at > from {
            self.cursor.at = end + self.cursor.at.saturating_sub(to);
        }
        self.anchor = self.cursor;
        self.last = Kind::Nothing;
    }

    /// The Enter key.
    pub fn enter(&mut self) {
        self.step(Kind::Other);
        let look = self.look();
        self.erase_selection();
        let line = self.cursor.line;
        let is_empty_entry = self
            .line(line)
            .is_some_and(|line| line.is_empty() && line.list.is_some());
        if is_empty_entry {
            // Enter on an empty entry leaves the list.
            self.change_line(line, step_left);
        } else {
            self.break_line();
        }
        self.look = Some(look);
    }

    /// Shift+Enter: a new row in the same paragraph or list entry.
    pub fn write_line_break(&mut self) {
        self.step(Kind::Other);
        let look = self.look();
        self.erase_selection();
        self.write_part(&LINE_BREAK.to_string(), &look);
        self.look = Some(look);
    }

    fn break_line(&mut self) {
        let Place { line, at } = self.cursor;
        let Some(&spot) = self.spots().get(line) else {
            return;
        };
        let Some(target) = self.line_mut(line) else {
            return;
        };
        let look = target.look_before(at).clone();
        let mut rest = target.split(at);
        if let Some(list) = &mut rest.list {
            list.starts_anew = false;
            if let ListKind::Task { is_done } = &mut list.kind {
                *is_done = false;
            }
        }
        if rest.is_empty() {
            rest.end = Look { link: None, ..look };
        }
        self.insert_after(spot, rest);
        self.cursor = Place::new(line + 1, 0);
        self.anchor = self.cursor;
    }

    /// Erases what is selected, without a step of its own.
    fn erase_selection(&mut self) {
        let (from, to) = self.selection();
        if from == to || self.erase_cells() {
            return;
        }
        let spots = self.spots();
        let (Some(first), Some(last)) = (spots.get(from.line), spots.get(to.line)) else {
            return;
        };
        if from.line == to.line {
            if let Some(line) = self.line_mut(from.line) {
                let mut rest = line.split(from.at);
                let rest = rest.split(to.at - from.at);
                line.runs.extend(rest.runs);
                line.tidy();
            }
        } else if first.holder() == last.holder() {
            let Some(rest) = self.line_mut(to.line).map(|line| line.split(to.at)) else {
                return;
            };
            if let Some(line) = self.line_mut(from.line) {
                line.split(from.at);
                line.runs.extend(rest.runs);
                line.tidy();
            }
            match first.cell {
                // Tables in between go whole.
                None => {
                    self.text.blocks.drain(first.block + 1..=last.block);
                }
                Some((cell, at)) => {
                    let end = last.cell.map_or(at, |(_, end)| end);
                    if let Some(cell) = self.cell_mut(first.block, cell) {
                        cell.lines.drain(at + 1..=end);
                    }
                }
            }
        } else {
            // From one cell to another, or into a table: the words go and
            // the table stays.
            for at in from.line..=to.line {
                let start = if at == from.line { from.at } else { 0 };
                if let Some(line) = self.line_mut(at) {
                    let mut rest = line.split(start);
                    if at == to.line {
                        line.runs
                            .extend(rest.split(to.at.saturating_sub(start)).runs);
                    }
                    line.tidy();
                }
            }
            for at in (from.line + 1..to.line).rev() {
                self.remove_line(spots[at]);
            }
        }
        self.cursor = self.valid(from);
        self.anchor = self.cursor;
    }

    /// Backspace, or Ctrl+Backspace for a whole word.
    pub fn erase_before(&mut self, word: bool) {
        if self.has_selection() {
            self.step(Kind::Other);
            self.erase_selection();
            return;
        }
        let Place { line, at } = self.cursor;
        if at == 0 {
            let is_moved_in = |line: &Line| line.list.is_some() || line.indent > 0;
            if self.line(line).is_some_and(is_moved_in) {
                self.step(Kind::Other);
                self.change_line(line, step_left);
                return;
            }
            self.join_with_above();
            return;
        }
        self.step(Kind::Erasing);
        let look = self.look();
        self.anchor = if word {
            self.word_before(self.cursor)
        } else {
            self.before(self.cursor)
        };
        self.erase_selection();
        if self.line(line).is_some_and(Line::is_empty) {
            self.look = Some(look);
        }
    }

    fn join_with_above(&mut self) {
        let line = self.cursor.line;
        let spots = self.spots();
        if line == 0 || spots[line].holder() != spots[line - 1].holder() {
            // An empty line right under a table can go, unless it is the
            // last one.
            let is_empty = self.line(line).is_some_and(Line::is_empty);
            let can_go = is_empty && spots[line].cell.is_none() && line + 1 < spots.len();
            if can_go && line > 0 {
                self.step(Kind::Other);
                self.remove_line(spots[line]);
                self.cursor = self.valid(Place::new(line - 1, usize::MAX));
                self.anchor = self.cursor;
            }
            return;
        }
        self.step(Kind::Other);
        self.anchor = self.before(self.cursor);
        self.erase_selection();
    }

    /// The Delete key.
    pub fn erase_after(&mut self, word: bool) {
        if self.has_selection() {
            self.step(Kind::Other);
            self.erase_selection();
            return;
        }
        let to = if word {
            self.word_after(self.cursor)
        } else {
            self.after(self.cursor)
        };
        let spots = self.spots();
        if to == self.cursor || spots[to.line].holder() != spots[self.cursor.line].holder() {
            return;
        }
        self.step(Kind::Erasing);
        self.anchor = to;
        self.erase_selection();
    }

    /// Changes how the selected words look, or the next ones without a
    /// selection.
    pub fn restyle(&mut self, change: impl FnMut(&mut Look)) {
        self.restyle_lines(|_| (), change);
    }

    /// Highlights words, or takes the highlight away. A colour behind a
    /// whole paragraph, which other programs make, goes to its words first,
    /// so that it can be taken from some or all of them.
    pub fn highlight(&mut self, color: Option<Color>) {
        let line = self.cursor.line;
        let has_color = |line: &Line| line.background.is_some();
        if !self.has_selection() && color.is_none() && self.line(line).is_some_and(has_color) {
            self.step(Kind::Other);
            self.change_line(line, |line| line.background = None);
            return;
        }
        let to_words = |line: &mut Line| {
            if let Some(behind) = line.background.take() {
                for run in &mut line.runs {
                    run.look.background.get_or_insert(behind);
                }
            }
        };
        self.restyle_lines(to_words, |look| look.background = color);
    }

    /// `prepare` gets every line with something selected in it.
    fn restyle_lines(&mut self, prepare: impl Fn(&mut Line), mut change: impl FnMut(&mut Look)) {
        if !self.has_selection() {
            let mut look = self.look();
            change(&mut look);
            let line = self.cursor.line;
            if self.line(line).is_some_and(Line::is_empty) {
                self.step(Kind::Other);
                self.change_line(line, |line| line.end.clone_from(&look));
            }
            self.look = Some(look);
            return;
        }
        self.step(Kind::Other);
        let (from, to) = self.selection();
        let has_cells = self.box_of_cells().is_some();
        for at in self.touched_lines() {
            if let Some(line) = self.line_mut(at) {
                prepare(line);
                let start = if at == from.line && !has_cells {
                    from.at
                } else {
                    0
                };
                let end = if at == to.line && !has_cells {
                    to.at
                } else {
                    line.len()
                };
                line.restyle(start, end, &mut change);
                // Empty lines keep the size of what is around them, and a
                // list's marker that of its words.
                if line.is_empty() || (start == 0 && end == line.len()) {
                    change(&mut line.end);
                }
            }
        }
        self.look = None;
    }

    /// Changes the look of all words, selected or not.
    pub fn restyle_all(&mut self, change: impl FnMut(&mut Look)) {
        let (cursor, anchor) = (self.cursor, self.anchor);
        self.select_all();
        self.restyle(change);
        (self.cursor, self.anchor) = (cursor, anchor);
    }

    /// Whether everything selected has something, such as bold.
    pub fn all_have(&self, has: impl Fn(&Look) -> bool) -> bool {
        if !self.has_selection() {
            return has(&self.look());
        }
        let (from, to) = self.selection();
        let has_cells = self.box_of_cells().is_some();
        let touched = self.touched_lines();
        let mut found = false;
        for (at, line) in self.text.lines().enumerate() {
            if !touched.contains(&at) {
                continue;
            }
            let first = if at == from.line && !has_cells {
                from.at
            } else {
                0
            };
            let last = if at == to.line && !has_cells {
                to.at
            } else {
                usize::MAX
            };
            let mut start = 0;
            for run in &line.runs {
                let end = start + run.text.chars().count();
                if start < last && end > first {
                    if !has(&run.look) {
                        return false;
                    }
                    found = true;
                }
                start = end;
            }
        }
        found
    }

    /// The lines with something selected in them.
    fn touched_lines(&self) -> Vec<usize> {
        if let Some((block, cells)) = self.box_of_cells() {
            let is_in = |spot: &Spot| {
                spot.block == block && spot.cell.is_some_and(|(cell, _)| cells.contains(&cell))
            };
            let spots = self.spots().into_iter().enumerate();
            return spots
                .filter(|(_, spot)| is_in(spot))
                .map(|(at, _)| at)
                .collect();
        }
        let (from, to) = self.selection();
        (from.line..=to.line).collect()
    }

    /// The lines the selection touches, or that of the cursor.
    fn chosen_lines(&self) -> Vec<usize> {
        if self.box_of_cells().is_some() {
            return self.touched_lines();
        }
        let (from, to) = self.selection();
        // One that ends at the start of a line does not touch it.
        let last = if to.at == 0 && to.line > from.line {
            to.line - 1
        } else {
            to.line
        };
        (from.line..=last).collect()
    }

    /// Makes the lines a list, or plain lines when they all are such a list
    /// already. Numbers and tasks go together: a task that gets a number
    /// stays a task, and a numbered line that becomes one keeps its number.
    pub fn toggle_list(&mut self, kind: ListKind) {
        let is_on = self.is_list(kind);
        self.step(Kind::Other);
        let chosen = self.chosen_lines();
        if matches!(kind, ListKind::Number) {
            let is_task = |at: &usize| self.line(*at).is_some_and(Line::is_task);
            if chosen.iter().any(is_task) {
                self.numbers_tasks = !is_on;
            }
        }
        for at in chosen {
            let numbers_tasks = self.numbers_tasks;
            let Some(line) = self.line_mut(at) else {
                continue;
            };
            let old = line.list.map(|list| list.kind);
            let new = match (kind, old) {
                (ListKind::Number, Some(ListKind::Task { .. })) => continue,
                (ListKind::Task { .. }, Some(ListKind::Task { is_done })) if is_on => {
                    if is_done {
                        strike(line, false);
                    }
                    numbers_tasks.then_some(ListKind::Number)
                }
                (_, Some(old)) if is_same_list(old, kind) && !is_on => continue,
                _ => (!is_on).then_some(kind),
            };
            let level = line.list.map_or(1, |list| list.level);
            line.set_list(new.map(|kind| ListEntry::new(kind, level)));
            line.margins[2] = 0.0;
            if matches!((kind, old), (ListKind::Task { .. }, Some(ListKind::Number))) {
                self.numbers_tasks = true;
            }
        }
        // The next ones begin without numbers.
        self.numbers_tasks &= self.text.has_tasks();
    }

    /// Numbers all tasks of the note, or none.
    pub fn number_tasks(&mut self, on: bool) {
        self.step(Kind::Other);
        self.numbers_tasks = on;
    }

    pub fn is_list(&self, kind: ListKind) -> bool {
        let is_it = |list: ListKind| {
            let has_number = matches!(kind, ListKind::Number)
                && matches!(list, ListKind::Task { .. })
                && self.numbers_tasks;
            is_same_list(list, kind) || has_number
        };
        self.chosen_lines().into_iter().all(|at| {
            let list = self.line(at).and_then(|line| line.list);
            list.is_some_and(|list| is_it(list.kind))
        })
    }

    /// Moves the lines a step to the right, or back.
    pub fn indent(&mut self, right: bool) {
        self.step(Kind::Other);
        for at in self.chosen_lines() {
            if let Some(line) = self.line_mut(at) {
                match (&mut line.list, right) {
                    (Some(list), true) => {
                        list.level = (list.level + 1).min(8);
                        line.nest = list.level;
                    }
                    (Some(list), false) => {
                        list.level = list.level.saturating_sub(1).max(1);
                        line.nest = list.level;
                    }
                    (None, true) => line.indent = (line.indent + 1).min(8),
                    (None, false) => line.indent = line.indent.saturating_sub(1),
                }
            }
        }
    }

    pub fn align(&mut self, align: crate::text::Align) {
        self.step(Kind::Other);
        for at in self.chosen_lines() {
            self.change_line(at, |line| line.align = align);
        }
    }

    /// Gives the lines the room of an empty one under them, or takes it away
    /// when they all have it.
    pub fn space_out(&mut self) {
        let lines = self.chosen_lines();
        let all = self.is_spaced_out();
        self.step(Kind::Other);
        for at in lines {
            self.change_line(at, |line| line.is_spaced = !all);
        }
    }

    pub fn is_spaced_out(&self) -> bool {
        self.chosen_lines()
            .into_iter()
            .all(|at| self.line(at).is_some_and(|line| line.is_spaced))
    }

    /// Finishes a task, or takes that back. Finished tasks go to the end of
    /// the note.
    pub fn toggle_task(&mut self, line: usize) {
        let spots = self.spots();
        let (Some(spot), Some(is_done)) = (
            spots.get(line).copied(),
            self.line(line).map(Line::is_done_task),
        ) else {
            return;
        };
        if !self.line(line).is_some_and(Line::is_task) {
            return;
        }
        self.step(Kind::Other);
        let words = self.line(line).map_or(String::new(), Line::text);
        if let Some(target) = self.line_mut(line) {
            strike(target, !is_done);
            let level = target.list.map_or(1, |list| list.level);
            target.set_list(Some(ListEntry::new(
                ListKind::Task { is_done: !is_done },
                level,
            )));
        }
        // In a cell, tasks stay where they are.
        if spot.cell.is_some() {
            return;
        }
        let block = self.text.blocks.remove(spot.block);
        let to = if is_done {
            let place = self
                .task_places
                .iter()
                .position(|(other, _)| *other == words);
            let place = place.map(|at| self.task_places.remove(at).1);
            // Among the tasks to do, or after the last of them.
            let to_do: Vec<usize> = self
                .text
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, block)| {
                    matches!(block, Block::Line(line) if line.is_task() && !line.is_done_task())
                })
                .map(|(at, _)| at)
                .collect();
            let first_done = self
                .text
                .blocks
                .iter()
                .position(|block| matches!(block, Block::Line(line) if line.is_done_task()));
            place
                .and_then(|place| to_do.get(place).copied())
                .or_else(|| to_do.last().map(|last| last + 1))
                .or(first_done)
                .unwrap_or(self.text.blocks.len())
        } else {
            let place = self.text.blocks[..spot.block]
                .iter()
                .filter(|block| {
                    matches!(block, Block::Line(line) if line.is_task() && !line.is_done_task())
                })
                .count();
            self.task_places.push((words, place));
            self.text.blocks.len()
        };
        self.text
            .blocks
            .insert(to.min(self.text.blocks.len()), block);
        self.cursor = self.valid(self.cursor);
        self.anchor = self.cursor;
    }

    /// Moves a line that is not in a table before another one.
    pub fn move_line(&mut self, line: usize, before: usize) {
        let spots = self.spots();
        let Some(from) = spots.get(line).filter(|spot| spot.cell.is_none()) else {
            return;
        };
        let to = spots
            .get(before)
            .map_or(self.text.blocks.len(), |spot| spot.block);
        if to == from.block || to == from.block + 1 {
            return;
        }
        self.step(Kind::Other);
        let moved = self.text.blocks.remove(from.block);
        let to = if to > from.block { to - 1 } else { to };
        self.text.blocks.insert(to, moved);
        end_with_line(&mut self.text);
        self.cursor = self.valid(self.cursor);
        self.anchor = self.cursor;
    }

    /// The words between the ends of the selection.
    pub fn selected_text(&self) -> Text {
        if let Some(cells) = self.selected_cells() {
            return cells;
        }
        let (from, to) = self.selection();
        self.part(from, to)
    }

    fn part(&self, from: Place, to: Place) -> Text {
        if from.line == to.line {
            // Part of a line is only words, not the task or entry they are
            // in.
            let line = self.line(from.line).cloned().unwrap_or_default();
            let mut start = line;
            let whole = from.at == 0 && to.at == start.len();
            let mut part = start.split(from.at);
            part.split(to.at - from.at);
            if !whole {
                part.set_list(None);
            }
            part.margins = [0.0; 4];
            return Text {
                blocks: vec![Block::Line(part)],
            };
        }
        let mut copy = self.clone();
        copy.done.clear();
        let end = copy.end();
        copy.select(to, end);
        copy.erase_selection();
        copy.select(Place::default(), from);
        copy.erase_selection();
        // What is erased at the start leaves its first line's kind.
        let first = self.line(from.line).cloned();
        if let (Some(first), Some(line)) = (first, copy.line_mut(0)) {
            line.list = first.list;
            line.nest = first.nest;
        }
        copy.text
    }
}

/// There is always a line to write on after a table.
fn end_with_line(text: &mut Text) {
    if !matches!(text.blocks.last(), Some(Block::Line(_))) {
        text.blocks.push(Block::Line(Line::default()));
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

fn strike(line: &mut Line, on: bool) {
    for run in &mut line.runs {
        run.look.strike = on;
    }
    line.end.strike = on;
    line.tidy();
}

/// One step out of a list, or to the left.
fn step_left(line: &mut Line) {
    match line.list {
        Some(mut list) if list.level > 1 => {
            list.level -= 1;
            line.set_list(Some(list));
        }
        Some(_) => {
            if line.is_done_task() {
                strike(line, false);
            }
            line.set_list(None);
            line.margins[2] = 0.0;
        }
        None => line.indent = line.indent.saturating_sub(1),
    }
}

/// Multiplies the size of letters, in steps that look the same at any size.
pub fn grow(look: &mut Look, factor: f64) {
    let points = (look.points() * factor * 100.0).round() / 100.0;
    look.size = Some(Size::Points(points.clamp(1.0, 2000.0)));
}

/// A text of one line, for titles and captions: without anything a title
/// cannot hold.
pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text
        .split(['\n', '\r', LINE_BREAK])
        .map(str::trim)
        .collect();
    words.join(" ").trim().to_owned()
}

/// Takes the part of a text between two characters.
pub fn part_of(text: &str, from: usize, to: usize) -> &str {
    &text[byte_of(text, from)..byte_of(text, to)]
}

/// Finished and unfinished tasks are the same kind of list.
fn is_same_list(a: ListKind, b: ListKind) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}
