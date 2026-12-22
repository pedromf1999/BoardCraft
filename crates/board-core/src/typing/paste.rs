//! Words that come from somewhere else.

use super::{Kind, Typing};
use crate::layout::Place;
use crate::text::{Block, Line, Look, Size, Text};

impl Typing {
    /// Puts formatted words in place of what is selected. They take the size
    /// of the words they are put among. From another program they also lose
    /// its letters and backgrounds: the white of a web page is not a
    /// highlight.
    pub fn paste(&mut self, text: &Text, from_a_note: bool) {
        let mut text = text.clone();
        let here = self.look();
        fit_to(&mut text, &here, from_a_note);
        if self.paste_cells(&text) {
            return;
        }
        self.step(Kind::Other);
        self.erase_selection();
        let in_cell = self.spots()[self.cursor.line].cell.is_some();
        if in_cell {
            // No table inside a table: only its lines.
            let lines: Vec<Line> = text.lines().cloned().collect();
            text.blocks = lines.into_iter().map(Block::Line).collect();
        }
        let count = text.blocks.len();
        for (at, block) in text.blocks.into_iter().enumerate() {
            match block {
                Block::Line(line) => {
                    if at > 0 {
                        self.break_line();
                    }
                    self.paste_line(line, count > 1);
                }
                Block::Table(table) => {
                    self.break_line();
                    let spot = self.spots()[self.cursor.line];
                    let lines: usize = table.cells.iter().map(|cell| cell.lines.len()).sum();
                    self.text.blocks.insert(spot.block, Block::Table(table));
                    // The line above was made only to have a place to put it.
                    let above = self.cursor.line - 1;
                    let mut after = self.cursor.line + lines;
                    if self.line(above).is_some_and(Line::is_empty) {
                        self.remove_line(self.spots()[above]);
                        after -= 1;
                    }
                    self.cursor = Place::new(after, 0);
                }
            }
        }
        self.cursor = self.valid(self.cursor);
        self.anchor = self.cursor;
        self.look = Some(here);
    }

    fn paste_line(&mut self, pasted: Line, whole: bool) {
        let Place { line, at } = self.cursor;
        let length = pasted.len();
        let Some(target) = self.line_mut(line) else {
            return;
        };
        let was_empty = target.is_empty();
        let rest = target.split(at);
        target.runs.extend(pasted.runs);
        target.runs.extend(rest.runs);
        target.tidy();
        if was_empty {
            target.end = pasted.end;
            if whole || pasted.list.is_some() {
                target.list = pasted.list;
                target.nest = pasted.nest;
                target.align = pasted.align;
                target.is_spaced = pasted.is_spaced;
                target.indent = pasted.indent;
            }
        }
        self.cursor = Place::new(line, at + length);
        self.anchor = self.cursor;
    }
}

/// Makes words look like those they are put among.
fn fit_to(text: &mut Text, here: &Look, from_a_note: bool) {
    // The size that most letters have becomes the size here; the others
    // stay as much larger or smaller.
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for run in text.lines().flat_map(|line| &line.runs) {
        let (points, count) = (run.look.points(), run.text.chars().count());
        match sizes.iter_mut().find(|(size, _)| *size == points) {
            Some((_, total)) => *total += count,
            None => sizes.push((points, count)),
        }
    }
    let usual = sizes
        .iter()
        .max_by_key(|(_, count)| *count)
        .map_or(here.points(), |(size, _)| *size);
    let factor = here.points() / usual;
    let change = |look: &mut Look| {
        let points = look.points() * factor;
        look.size = if (points - here.points()).abs() < 0.01 {
            here.size
        } else {
            Some(Size::Points((points * 100.0).round() / 100.0))
        };
        look.color = here.color;
        look.family.clone_from(&here.family);
        if !from_a_note {
            look.background = None;
        }
        if look.link.is_some() {
            look.underline = true;
        }
    };
    for line in text.lines_mut() {
        line.runs.iter_mut().for_each(|run| change(&mut run.look));
        change(&mut line.end);
        line.tidy();
        if !from_a_note {
            line.background = None;
            line.margins = [0.0; 4];
            line.other.clear();
        }
    }
    if !from_a_note {
        // Web pages end with, and often are full of, empty paragraphs.
        let is_empty =
            |block: &Block| matches!(block, Block::Line(line) if line.text().trim().is_empty());
        while text.blocks.len() > 1 && text.blocks.last().is_some_and(is_empty) {
            text.blocks.pop();
        }
        while text.blocks.len() > 1 && text.blocks.first().is_some_and(is_empty) {
            text.blocks.remove(0);
        }
    }
}
