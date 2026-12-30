//! Where every letter of a text goes: line breaks, lists, tasks, tables.
//!
//! This is done here and not by the window's text engine, so that lines
//! break in the same places at any zoom, on any computer, and where
//! Blackboard breaks them.

use crate::board::Color;
use crate::geom::{Point, Rect};
use crate::text::{Align, Block, Cell, LINE_BREAK, Line, ListKind, Look, Run, Table, Text};

/// How far Segoe UI reaches over and under the line it stands on, in ems.
pub const ASCENT: f64 = 1.079;
pub const DESCENT: f64 = 0.251;
/// The height of a row of letters, in ems.
pub const LINE_REACH: f64 = ASCENT + DESCENT;
/// A step to the right: of a list, or of a line moved in.
const INDENT: f64 = 40.0;
/// The room for the dash or number of a list, on top of its step.
const MARKER_ROOM: f64 = 14.0;
/// A task's step holds only its circle.
const TASK_INDENT: f64 = 20.0;
/// Between the number of a task and its words, in ems.
const NUMBER_GAP: f64 = 0.395;
/// Each cell has its own, so two are side by side between cells.
const BORDER: f64 = 1.0;
/// The contrast that small letters need on a web page (WCAG 2, level AA).
/// On any colour, black or white has it.
const READABLE: f64 = 4.5;
const PADDING: f64 = 4.0;
/// The narrowest column of a table.
pub const NARROWEST_COLUMN: f64 = 20.0;

/// What it takes to know how wide letters are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Font {
    /// The size, in units.
    pub em: f64,
    pub bold: bool,
    pub italic: bool,
}

/// Measures words. The board does not know about fonts, so whoever draws it
/// says how wide they are.
pub trait Measure {
    /// Where each character of `text` ends, from its left.
    fn ends(&mut self, text: &str, font: Font) -> Vec<f64>;
}

/// A place between two letters: before character `at` of line `line`,
/// counting the lines of tables too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub line: usize,
    pub at: usize,
}

impl Place {
    pub const fn new(line: usize, at: usize) -> Self {
        Self { line, at }
    }
}

/// A text with everything in its place.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub rows: Vec<Row>,
    /// Coloured boxes behind the words: cells and paragraphs.
    pub boxes: Vec<(Rect, Color)>,
    /// Lines of tables.
    pub borders: Vec<Rect>,
    pub border_color: Option<Color>,
    pub markers: Vec<Marker>,
    pub tasks: Vec<TaskBox>,
    pub cells: Vec<CellBox>,
    pub finished: Option<Finished>,
    pub width: f64,
    pub height: f64,
}

/// One row of words.
#[derive(Clone, Debug)]
pub struct Row {
    pub line: usize,
    /// The first character of the line that is on this row.
    pub start: usize,
    pub top: f64,
    pub height: f64,
    /// The left of each character, and the right of the last.
    pub edges: Vec<f64>,
    pub pieces: Vec<Piece>,
    pub highlights: Vec<(Rect, Color)>,
    align: Align,
    /// The left and right it is aligned between, if the width was set.
    between: Option<(f64, f64)>,
}

/// Neighbouring letters that look the same.
#[derive(Clone, Debug)]
pub struct Piece {
    pub text: String,
    pub font: Font,
    /// The top left of the letters.
    pub at: Point,
    pub width: f64,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    pub link: Option<String>,
}

/// The dash or number before a line.
#[derive(Clone, Debug)]
pub struct Marker {
    pub text: String,
    pub font: Font,
    pub at: Point,
    pub width: f64,
    pub color: Color,
}

/// The circle of a task.
#[derive(Clone, Debug)]
pub struct TaskBox {
    pub line: usize,
    pub rect: Rect,
    pub is_done: bool,
    pub color: Color,
}

impl TaskBox {
    /// Where the task is taken to move it among the others: a narrow place
    /// before its circle.
    pub fn grip(&self) -> Rect {
        let side = self.rect.width();
        let left = self.rect.left - 0.45 * side;
        Rect::from_size(left, self.rect.top, 0.42 * side, side)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CellBox {
    /// Which table of the text, and which of its cells.
    pub block: usize,
    pub cell: usize,
    pub rect: Rect,
}

/// The band over the finished tasks.
#[derive(Clone, Debug)]
pub struct Finished {
    pub rect: Rect,
    pub count: usize,
    pub is_open: bool,
    pub em: f64,
}

/// How to lay a text out.
#[derive(Clone, Debug)]
pub struct Options {
    /// Breaks lines at this width. `None`: only at the text's own breaks.
    pub wrap: Option<f64>,
    /// The colour behind the words. Letters that do not say their colour
    /// are black or white, whichever reads better on what is behind them.
    pub behind: Color,
    /// Tasks have their number beside them.
    pub tasks_numbered: bool,
    /// Finished tasks are shown under their band.
    pub shows_finished: bool,
    /// The space around the text. The first and last lines share their own
    /// with it.
    pub margin: f64,
    /// Rows are as high as whole units, as in notes. Titles are not.
    pub whole_units: bool,
    /// Letters are as high as they say, and not of whole units.
    pub exact_letters: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            wrap: None,
            behind: Color::BLACK,
            tasks_numbered: false,
            shows_finished: true,
            margin: 0.0,
            whole_units: true,
            exact_letters: false,
        }
    }
}

struct Layouter<'a> {
    measure: &'a mut dyn Measure,
    options: &'a Options,
    laid: Laid,
    /// The number of the next line.
    line: usize,
    /// Room under the last line, which is shared with that over the next.
    below: f64,
    y: f64,
    /// The colour behind the lines being laid out: a cell can have its own.
    behind: Color,
    /// The size of a task's circle, and the room for its number.
    task_em: f64,
    number_room: f64,
    align: Align,
    between: Option<(f64, f64)>,
}

/// Lays a text out from (0, 0).
pub fn lay_out(text: &Text, options: &Options, measure: &mut dyn Measure) -> Laid {
    let mut layouter = Layouter {
        measure,
        options,
        laid: Laid::default(),
        line: 0,
        below: 0.0,
        y: 0.0,
        behind: options.behind,
        task_em: 12.0,
        number_room: 0.0,
        align: Align::Left,
        between: None,
    };
    layouter.all(text);
    let mut laid = layouter.laid;
    laid.align(options.wrap);
    laid
}

impl Layouter<'_> {
    fn all(&mut self, text: &Text) {
        let numbers = text.numbers();
        self.prepare_tasks(text, &numbers);
        self.y = -self.options.margin;
        self.below = self.options.margin;
        let is_done = |block: &Block| matches!(block, Block::Line(line) if line.is_done_task());
        let finished = text.blocks.iter().filter(|block| is_done(block)).count();
        let last_shown = text.blocks.iter().rposition(|block| !is_done(block));

        let mut starts = Vec::with_capacity(text.blocks.len());
        let mut next = 0;
        for block in &text.blocks {
            starts.push(next);
            next += match block {
                Block::Line(_) => 1,
                Block::Table(table) => table.cells.iter().map(|cell| cell.lines.len()).sum(),
            };
        }
        let wrap = self.options.wrap;
        for (at, block) in text.blocks.iter().enumerate() {
            self.line = starts[at];
            match block {
                Block::Line(line) if line.is_done_task() => {}
                Block::Line(line) => {
                    self.line(line, numbers[at], 0.0, wrap, Some(at) != last_shown);
                }
                Block::Table(table) => self.table(table, at),
            }
        }
        self.y += (std::mem::take(&mut self.below) - self.options.margin).max(0.0);
        if finished > 0 {
            let em = (self.task_em * 0.85).max(1.0);
            let top = self.y + 0.25 * self.task_em;
            let height = 1.9 * self.task_em;
            let is_open = self.options.shows_finished;
            let words = format!("{finished} completed");
            let font = Font {
                em,
                ..Font::default()
            };
            let words_width = self.measure.ends(&words, font).last().copied();
            let width = words_width.unwrap_or(0.0) + 2.0 * em;
            if self.laid.rows.is_empty() {
                self.laid.width = width;
            }
            self.laid.finished = Some(Finished {
                rect: Rect::from_size(0.0, top, width, height),
                count: finished,
                is_open,
                em,
            });
            self.y = top + height;
            if is_open {
                for (at, block) in text.blocks.iter().enumerate() {
                    if let Block::Line(line) = block
                        && is_done(block)
                    {
                        self.line = starts[at];
                        self.line(line, 0, 0.0, wrap, at + 1 != text.blocks.len());
                    }
                }
                self.y += std::mem::take(&mut self.below);
            }
        }
        self.laid.height = self.y;
    }

    /// Circles are as large as the largest letters, and numbers get the room
    /// of the longest.
    fn prepare_tasks(&mut self, text: &Text, numbers: &[usize]) {
        let mut largest = 0.0_f64;
        let mut count = 0;
        for (block, number) in text.blocks.iter().zip(numbers) {
            if let Block::Line(line) = block
                && line.is_task()
            {
                largest = largest.max(self.em(first_look(line)));
                count = count.max(*number);
            }
        }
        if largest == 0.0 {
            return;
        }
        self.task_em = largest;
        if self.options.tasks_numbered && count > 0 {
            let font = Font {
                em: largest,
                ..Font::default()
            };
            let digits = format!("{}.", "0".repeat(count.to_string().len()));
            let width = self.measure.ends(&digits, font).last().copied();
            self.number_room = width.unwrap_or(0.0) + NUMBER_GAP * largest;
        }
    }

    /// One paragraph, with its marker. `wrap` counts from `left`.
    fn line(&mut self, line: &Line, number: usize, left: f64, wrap: Option<f64>, more: bool) {
        let around = self.behind;
        if let Some(color) = line.background {
            self.behind = color.over(around);
        }
        self.colored_line(line, number, left, wrap, more);
        self.behind = around;
    }

    fn colored_line(
        &mut self,
        line: &Line,
        number: usize,
        left: f64,
        wrap: Option<f64>,
        more: bool,
    ) {
        let [above, below, before, after] = line.margins;
        self.y += self.below.max(above);
        self.below = below;
        let step = INDENT * f64::from(line.indent);
        let level = line.list.map_or(0.0, |list| f64::from(list.level.max(1)));
        let start = match line.list.map(|list| list.kind) {
            None => before + step,
            Some(ListKind::Task { .. }) => {
                let room = TASK_INDENT * self.task_em / 12.0;
                step + room * level + self.number_room
            }
            Some(_) => step + INDENT * level + before.max(MARKER_ROOM),
        };
        let look = first_look(line);
        let em = self.em(look);
        let room = wrap.map(|wrap| (wrap - start - after).max(em));
        let top = self.y;
        self.align = line.align;
        self.between = room.map(|room| (left + start, left + start + room));
        self.rows(line, left + start, room);
        let first = self
            .laid
            .rows
            .iter()
            .rev()
            .take_while(|row| row.line == self.line)
            .last();
        let first_height = first.map_or(0.0, |row| row.height);
        if let Some(color) = line.background {
            let width = wrap.unwrap_or(self.laid.width);
            let rect = Rect::new(left, top, left + width, self.y);
            self.laid.boxes.push((rect, color));
        }
        if line.is_spaced && more {
            self.below += first_height;
        }

        let Some(list) = line.list else {
            return;
        };
        let color = marker_color(look, self.behind.ink());
        let font = Font {
            em,
            bold: look.is_bold(),
            italic: look.italic,
        };
        let ascent = self.extent(em).0;
        let base = top + first.map_or(ascent, |row| self.extent_of(row).0);
        let left = left + start;
        let mut mark = |text: String, right: bool| {
            let width = self.measure.ends(&text, font).last().copied();
            let width = width.unwrap_or(0.0);
            let x = if right {
                left - NUMBER_GAP * em - width
            } else {
                left - em
            };
            self.laid.markers.push(Marker {
                text,
                font,
                at: Point::new(x, base - ASCENT * em),
                width,
                color,
            });
        };
        match list.kind {
            ListKind::Dash => mark("-".to_owned(), false),
            ListKind::Number => mark(format!("{number}."), true),
            ListKind::Task { is_done } => {
                if self.options.tasks_numbered && !is_done {
                    mark(format!("{number}."), true);
                }
                let side = 1.05 * self.task_em;
                let right = left - self.number_room - 0.2 * self.task_em;
                let middle = base - 0.35 * em;
                self.laid.tasks.push(TaskBox {
                    line: self.line,
                    rect: Rect::from_size(right - side, middle - side / 2.0, side, side),
                    is_done,
                    color,
                });
            }
        }
    }

    /// How far letters of this size reach up and down.
    fn extent(&self, em: f64) -> (f64, f64) {
        if self.options.whole_units {
            // Qt rounds each, so 12 unit letters have rows of 16.
            ((ASCENT * em).round(), (DESCENT * em).round())
        } else {
            (ASCENT * em, DESCENT * em)
        }
    }

    fn extent_of(&self, row: &Row) -> (f64, f64) {
        let em = row
            .pieces
            .iter()
            .map(|piece| piece.font.em)
            .fold(0.0, f64::max);
        if em > 0.0 {
            self.extent(em)
        } else {
            (row.height * ASCENT / (ASCENT + DESCENT), 0.0)
        }
    }

    fn em(&self, look: &Look) -> f64 {
        if self.options.exact_letters {
            look.points() * 96.0 / 72.0
        } else {
            look.em()
        }
    }

    /// Breaks a paragraph into rows from `self.y` on.
    fn rows(&mut self, line: &Line, left: f64, room: Option<f64>) {
        let mut letters: Vec<Letter<'_>> = Vec::new();
        let links = find_links(&line.text());
        for run in &line.runs {
            let font = Font {
                em: self.em(&run.look),
                bold: run.look.is_bold(),
                italic: run.look.italic,
            };
            let ends = self.measure.ends(&run.text, font);
            let mut from = 0.0;
            for (at, c) in run.text.chars().enumerate() {
                let end = ends.get(at).copied().unwrap_or(from);
                let index = letters.len();
                let link = links
                    .iter()
                    .position(|link| (link.start..link.end).contains(&index));
                letters.push(Letter {
                    c,
                    width: if c == LINE_BREAK { 0.0 } else { end - from },
                    font,
                    look: &run.look,
                    link,
                });
                from = end;
            }
        }
        if letters.is_empty() {
            let (up, down) = self.extent(self.em(&line.end));
            self.push_row(0, left, up + down, up, &[], &links);
            return;
        }
        let mut start = 0;
        while start < letters.len() {
            let end = row_end(&letters, start, room);
            let row = &letters[start..end];
            // An empty row in the middle is as high as an empty line.
            let em = if row.len() == 1 && row[0].c == LINE_BREAK {
                self.em(&line.end)
            } else {
                row.iter().map(|letter| letter.font.em).fold(0.0, f64::max)
            };
            let (up, down) = self.extent(em);
            self.push_row(start, left, up + down, up, row, &links);
            start = end;
        }
        if letters.last().is_some_and(|last| last.c == LINE_BREAK) {
            let (up, down) = self.extent(self.em(&line.end));
            self.push_row(letters.len(), left, up + down, up, &[], &links);
        }
    }

    /// The colour of these letters. Those that do not say theirs are black or
    /// white. So are black, white and grey ones on a highlight that hides
    /// them: many boards have the colour that suited the note written down,
    /// as if it was chosen, and a highlight is another colour behind them.
    fn color_of(&self, look: &Look) -> Color {
        let highlight = look.highlight().map(|color| color.over(self.behind));
        let behind = highlight.unwrap_or(self.behind);
        match look.color {
            Some(color) if highlight.is_none() || !color.is_grey() => color,
            Some(color) if color.contrast(behind) >= READABLE => color,
            _ => behind.ink(),
        }
    }

    fn push_row(
        &mut self,
        start: usize,
        left: f64,
        height: f64,
        ascent: f64,
        letters: &[Letter<'_>],
        links: &[Link],
    ) {
        let mut edges = Vec::with_capacity(letters.len() + 1);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut last: Option<&Letter<'_>> = None;
        let mut x = left;
        let baseline = self.y + ascent;
        let mut boxes: Vec<(Rect, Color)> = Vec::new();
        for letter in letters {
            edges.push(x);
            if let Some(color) = letter.look.highlight() {
                match boxes.last_mut() {
                    Some((rect, other)) if rect.right == x && *other == color => {
                        rect.right += letter.width;
                    }
                    _ => boxes.push((Rect::from_size(x, self.y, letter.width, height), color)),
                }
            }
            if letter.c != LINE_BREAK {
                let joins = last.is_some_and(|last| {
                    std::ptr::eq(last.look, letter.look) && last.link == letter.link
                });
                if let Some(piece) = pieces.last_mut().filter(|_| joins) {
                    piece.text.push(letter.c);
                    piece.width += letter.width;
                } else {
                    let look = letter.look;
                    let link = look
                        .link
                        .clone()
                        .or_else(|| Some(links[letter.link?].address.clone()));
                    pieces.push(Piece {
                        text: letter.c.to_string(),
                        font: letter.font,
                        at: Point::new(x, baseline - ASCENT * letter.font.em),
                        width: letter.width,
                        color: self.color_of(look),
                        underline: look.underline || link.is_some(),
                        strike: look.strike,
                        link,
                    });
                }
                last = Some(letter);
            }
            x += letter.width;
        }
        edges.push(x);
        // Spaces at the end of a row hang over its edge.
        let hanging: f64 = letters
            .iter()
            .rev()
            .take_while(|letter| letter.c == ' ')
            .map(|letter| letter.width)
            .sum();
        self.laid.width = self.laid.width.max(x - hanging);
        self.laid.rows.push(Row {
            line: self.line,
            start,
            top: self.y,
            height,
            edges,
            pieces,
            highlights: boxes,
            align: self.align,
            between: self.between,
        });
        self.y += height;
    }

    fn table(&mut self, table: &Table, block: usize) {
        let first_line = self.line;
        self.y += std::mem::take(&mut self.below);
        let widths = self.column_widths(table);
        // Around the cells the table has a line of its own.
        let mut lefts = vec![BORDER];
        for width in &widths {
            lefts.push(lefts[lefts.len() - 1] + width + 2.0 * BORDER);
        }
        let top = self.y;
        let mut tops = vec![top + BORDER];
        // Each cell is laid out from the top of its row. A row is as high as
        // its highest cell, which is known once all that end in it are done.
        let mut bottoms: Vec<(usize, f64)> = Vec::new();
        let mut boxes: Vec<(usize, Rect, Option<Color>)> = Vec::new();
        for row in 0..table.rows {
            let row_top = tops[row];
            for (at, cell) in table.cells.iter().enumerate() {
                if cell.row != row {
                    continue;
                }
                let left = lefts[cell.column];
                let right = lefts[cell.column + cell.column_span];
                let before = table.cells[..at].iter().map(|cell| cell.lines.len());
                self.line = first_line + before.sum::<usize>();
                self.y = row_top + BORDER + PADDING;
                let numbers = Text {
                    blocks: cell.lines.iter().cloned().map(Block::Line).collect(),
                }
                .numbers();
                let room = right - left - 2.0 * (BORDER + PADDING);
                let around = self.behind;
                if let Some(color) = cell.background {
                    self.behind = color.over(around);
                }
                for (line, number) in cell.lines.iter().zip(numbers) {
                    self.line(line, number, left + BORDER + PADDING, Some(room), true);
                    self.line += 1;
                }
                self.behind = around;
                self.y += std::mem::take(&mut self.below);
                let below = cell.padding_below().unwrap_or(PADDING);
                bottoms.push((cell.row + cell.row_span, self.y + below + BORDER));
                let rect = Rect::new(left, row_top, right, row_top);
                boxes.push((at, rect, cell.background));
            }
            let bottom = bottoms
                .iter()
                .filter(|(end, _)| *end == row + 1)
                .map(|(_, bottom)| *bottom)
                .fold(row_top + 2.0 * (BORDER + PADDING), f64::max);
            tops.push(bottom);
        }
        for (at, mut rect, color) in boxes {
            let cell = &table.cells[at];
            rect.bottom = tops[cell.row + cell.row_span];
            if let Some(color) = color {
                self.laid.boxes.insert(0, (rect, color));
            }
            self.laid.cells.push(CellBox {
                block,
                cell: at,
                rect,
            });
            if table.has_lines() {
                self.laid.borders.extend(frame(rect));
            }
        }
        let (right, bottom) = (lefts[table.columns] + BORDER, tops[table.rows] + BORDER);
        let whole = Rect::new(0.0, top, right, bottom);
        if table.has_lines() {
            self.laid.borders.extend(frame(whole));
        }
        self.laid.border_color = table.border_color().or(Some(self.behind.ink()));
        self.laid.width = self.laid.width.max(right);
        self.y = bottom;
    }

    /// How wide a cell has to be so that none of its lines breaks.
    fn unbroken_width(&mut self, cell: &Cell) -> f64 {
        let laid = std::mem::take(&mut self.laid);
        let (y, below) = (self.y, std::mem::take(&mut self.below));
        for line in &cell.lines {
            self.line(line, 1, 0.0, None, true);
        }
        (self.y, self.below) = (y, below);
        std::mem::replace(&mut self.laid, laid).width.ceil() + 2.0 * PADDING
    }

    /// In a note without a width of its own no line of a table breaks. In
    /// one that has it, columns keep the width they were given, and the
    /// others share what is left.
    fn column_widths(&mut self, table: &Table) -> Vec<f64> {
        let mut set = vec![None; table.columns];
        let mut wanted = vec![NARROWEST_COLUMN; table.columns];
        for cell in table.cells.iter().filter(|cell| cell.column_span == 1) {
            let width = self.unbroken_width(cell);
            wanted[cell.column] = wanted[cell.column].max(width);
            if set[cell.column].is_none() {
                set[cell.column] = cell.width.map(|width| width.max(NARROWEST_COLUMN));
            }
        }
        let Some(wrap) = self.options.wrap else {
            let mut widths: Vec<f64> = (wanted.iter().zip(&set))
                .map(|(wanted, set)| wanted.max(set.unwrap_or(0.0)))
                .collect();
            for cell in table.cells.iter().filter(|cell| cell.column_span > 1) {
                let last = cell.column + cell.column_span - 1;
                let inner = 2.0 * BORDER * (cell.column_span - 1) as f64;
                let there = widths[cell.column..=last].iter().sum::<f64>() + inner;
                widths[last] += (self.unbroken_width(cell) - there).max(0.0);
            }
            return widths;
        };
        let borders = 2.0 * BORDER * (table.columns + 1) as f64;
        let mut left = wrap - borders - set.iter().flatten().sum::<f64>();
        let mut open: Vec<usize> = (0..table.columns).filter(|at| set[*at].is_none()).collect();
        // Those that want less than an equal share get it, and leave more to
        // the others.
        open.sort_by(|a, b| wanted[*a].total_cmp(&wanted[*b]));
        let count = open.len();
        for (done, at) in open.into_iter().enumerate() {
            let share = left / (count - done) as f64;
            let width = wanted[at].min(share).max(NARROWEST_COLUMN);
            left -= width;
            set[at] = Some(width);
        }
        set.into_iter().flatten().collect()
    }
}

impl Laid {
    /// Moves rows that are not aligned to the left, now that the width of
    /// everything is known.
    fn align(&mut self, wrap: Option<f64>) {
        let whole = (0.0, wrap.unwrap_or(self.width));
        for row in &mut self.rows {
            let (left, right) = row.between.unwrap_or(whole);
            let words_right = row
                .pieces
                .last()
                .map_or(row.edges[0], |last| last.at.x + last.width);
            let room = (right - left) - (words_right - row.edges[0]);
            let shift = match row.align {
                Align::Left | Align::Justify => continue,
                Align::Center => room / 2.0,
                Align::Right => room,
            };
            row.shift(left + shift - row.edges[0]);
        }
    }

    /// The place between letters closest to a point.
    pub fn place_at(&self, point: Point) -> Place {
        // The row at this height, or the closest one. In a table several are
        // side by side.
        let distance = |row: &Row| {
            let down = (row.top - point.y)
                .max(point.y - row.top - row.height)
                .max(0.0);
            let (left, right) = row.between.unwrap_or((f64::MIN, f64::MAX));
            let across = (left - point.x).max(point.x - right).max(0.0);
            (down, across)
        };
        let row = self.rows.iter().min_by(|a, b| {
            let ((a_down, a_across), (b_down, b_across)) = (distance(a), distance(b));
            a_down
                .total_cmp(&b_down)
                .then(a_across.total_cmp(&b_across))
        });
        let Some(row) = row else {
            return Place::default();
        };
        let last = row.last_place(self.ends_line(row));
        let at = (0..=last)
            .min_by(|a, b| {
                let distance = |at: &usize| (row.edges[*at] - point.x).abs();
                distance(a).total_cmp(&distance(b))
            })
            .unwrap_or(0);
        Place::new(row.line, row.start + at)
    }

    /// Whether no other row of the same line comes after this one.
    fn ends_line(&self, row: &Row) -> bool {
        let next = row.start + row.edges.len() - 1;
        !self
            .rows
            .iter()
            .any(|other| other.line == row.line && other.start == next && other.start > row.start)
    }

    /// The row a place is on, by its number.
    pub fn row_of(&self, place: Place) -> Option<usize> {
        // A place between two rows is at the start of the second.
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.line == place.line && row.start <= place.at)
            .max_by_key(|(_, row)| row.start)
            .map(|(at, _)| at)
    }

    /// The start and end of the row a place is on.
    pub fn row_ends(&self, place: Place) -> (Place, Place) {
        let Some(row) = self.row_of(place).map(|at| &self.rows[at]) else {
            return (place, place);
        };
        let end = row.start + row.last_place(self.ends_line(row));
        (Place::new(row.line, row.start), Place::new(row.line, end))
    }

    /// The place on the next row up or down, `across` from the left.
    /// `None` past the first or last.
    pub fn above_or_below(&self, place: Place, across: f64, down: bool) -> Option<Place> {
        let row = &self.rows[self.row_of(place)?];
        // The closest row whose words are above or below: in a table those
        // of the same column come first.
        let far = |other: &&Row| {
            let distance = if down {
                other.top - row.top
            } else {
                row.top - other.top
            };
            let (left, right) = other.between.unwrap_or((f64::MIN, f64::MAX));
            let aside = (left - across).max(across - right).max(0.0);
            (distance, aside)
        };
        let next = self
            .rows
            .iter()
            .filter(|other| far(other).0 > row.height.min(other.height) * 0.3)
            .min_by(|a, b| {
                let ((a_far, a_aside), (b_far, b_aside)) = (far(a), far(b));
                (a_aside > 0.0)
                    .cmp(&(b_aside > 0.0))
                    .then(a_far.total_cmp(&b_far))
                    .then(a_aside.total_cmp(&b_aside))
            })?;
        Some(self.place_at(Point::new(across, next.top + next.height / 2.0)))
    }

    /// Where the cursor stands at a place: a line without width.
    pub fn caret(&self, place: Place) -> Rect {
        let Some(row) = self.row_of(place).map(|at| &self.rows[at]) else {
            return Rect::new(0.0, 0.0, 0.0, 16.0);
        };
        let x = row.edges[(place.at - row.start).min(row.edges.len() - 1)];
        Rect::new(x, row.top, x, row.top + row.height)
    }

    /// The boxes behind the letters between two places, the first first.
    pub fn between(&self, from: Place, to: Place) -> Vec<Rect> {
        let mut boxes = Vec::new();
        for row in &self.rows {
            let start = Place::new(row.line, row.start);
            let end = Place::new(row.line, row.start + row.edges.len() - 1);
            if end < from || start > to {
                continue;
            }
            let edge = |place: Place| {
                if place.line < row.line {
                    0
                } else if place.line > row.line {
                    row.edges.len() - 1
                } else {
                    place.at.saturating_sub(row.start).min(row.edges.len() - 1)
                }
            };
            let (left, mut right) = (row.edges[edge(from)], row.edges[edge(to)]);
            // A chosen line break shows as a little room after the words.
            if to.line > row.line && self.ends_line(row) {
                right += row.height * 0.25;
            }
            if right > left {
                boxes.push(Rect::new(left, row.top, right, row.top + row.height));
            }
        }
        boxes
    }

    /// Lines right under the letters between two places of a line, one for
    /// each row they are on, and how large the letters are.
    pub fn under(&self, line: usize, from: usize, to: usize) -> Vec<([Point; 2], f64)> {
        let mut lines = Vec::new();
        for row in self.rows.iter().filter(|row| row.line == line) {
            let edge = |at: usize| row.edges[at.saturating_sub(row.start).min(row.edges.len() - 1)];
            let (left, right) = (edge(from), edge(to));
            if right <= left {
                continue;
            }
            let pieces = row
                .pieces
                .iter()
                .filter(|piece| piece.at.x < right && piece.at.x + piece.width > left);
            let lowest = pieces
                .map(|piece| (piece.at.y + (ASCENT + 0.1) * piece.font.em, piece.font.em))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((y, em)) = lowest {
                lines.push(([Point::new(left, y), Point::new(right, y)], em));
            }
        }
        lines
    }

    /// The link at a point.
    pub fn link_at(&self, point: Point) -> Option<&str> {
        self.rows
            .iter()
            .filter(|row| (row.top..row.top + row.height).contains(&point.y))
            .flat_map(|row| &row.pieces)
            .find(|piece| (piece.at.x..piece.at.x + piece.width).contains(&point.x))
            .and_then(|piece| piece.link.as_deref())
    }

    /// Moves everything.
    pub fn shift(&mut self, by: Point) {
        let moved = |rect: &mut Rect| {
            *rect = Rect::new(
                rect.left + by.x,
                rect.top + by.y,
                rect.right + by.x,
                rect.bottom + by.y,
            );
        };
        for row in &mut self.rows {
            row.top += by.y;
            for piece in &mut row.pieces {
                piece.at.y += by.y;
            }
            row.highlights.iter_mut().for_each(|(rect, _)| {
                rect.top += by.y;
                rect.bottom += by.y;
            });
            if let Some((left, right)) = &mut row.between {
                *left += by.x;
                *right += by.x;
            }
            row.shift(by.x);
        }
        self.boxes.iter_mut().for_each(|(rect, _)| moved(rect));
        self.borders.iter_mut().for_each(moved);
        for marker in &mut self.markers {
            marker.at = Point::new(marker.at.x + by.x, marker.at.y + by.y);
        }
        self.tasks.iter_mut().for_each(|task| moved(&mut task.rect));
        self.cells.iter_mut().for_each(|cell| moved(&mut cell.rect));
        if let Some(finished) = &mut self.finished {
            moved(&mut finished.rect);
        }
    }
}

impl Row {
    /// Moves the row sideways.
    fn shift(&mut self, by: f64) {
        self.edges.iter_mut().for_each(|edge| *edge += by);
        self.pieces.iter_mut().for_each(|piece| piece.at.x += by);
        self.highlights.iter_mut().for_each(|(rect, _)| {
            rect.left += by;
            rect.right += by;
        });
    }

    /// The last place the cursor can stand on this row, counting from its
    /// start. The place after the space or line break that ends a row is the
    /// start of the next.
    fn last_place(&self, ends_line: bool) -> usize {
        let last = self.edges.len() - 1;
        if ends_line {
            last
        } else {
            last.saturating_sub(1)
        }
    }

    pub fn end(&self) -> usize {
        self.start + self.edges.len() - 1
    }
}

struct Letter<'a> {
    c: char,
    width: f64,
    font: Font,
    look: &'a Look,
    link: Option<usize>,
}

/// The lines around a rectangle, inside it.
fn frame(rect: Rect) -> [Rect; 4] {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = rect;
    [
        Rect::new(left, top, right, top + BORDER),
        Rect::new(left, bottom - BORDER, right, bottom),
        Rect::new(left, top, left + BORDER, bottom),
        Rect::new(right - BORDER, top, right, bottom),
    ]
}

/// Where the row that starts at `start` ends.
fn row_end(letters: &[Letter<'_>], start: usize, room: Option<f64>) -> usize {
    let own_break = letters[start..]
        .iter()
        .position(|letter| letter.c == LINE_BREAK)
        .map_or(letters.len(), |at| start + at + 1);
    let Some(room) = room else {
        return own_break;
    };
    let mut width = 0.0;
    let mut last_break = None;
    for at in start..own_break {
        let letter = &letters[at];
        // Qt counts in 64ths of a unit, and drops what is left. A note as
        // wide as its words would break without this.
        width += (letter.width * 64.0 + 1e-3).floor() / 64.0;
        // A space may hang over the edge.
        if width > room + 1e-6 * room && letter.c != ' ' && letter.c != LINE_BREAK {
            return last_break.unwrap_or(at.max(start + 1));
        }
        let next = letters.get(at + 1).map(|next| next.c);
        if can_break_after(letter.c, next) {
            last_break = Some(at + 1);
        }
    }
    own_break
}

fn can_break_after(c: char, next: Option<char>) -> bool {
    let Some(next) = next else {
        return false;
    };
    // Signs that belong to the word after them, as letters do.
    let starts_word = |c: char| c.is_alphabetic() || "(=&#_@<>*~^".contains(c);
    match c {
        ' ' | '\t' => next != ' ',
        '-' | '\u{2010}' | '\u{2013}' | '/' => starts_word(next),
        '!' | '?' | '|' | '}' | '\u{2014}' | '\u{2026}' => {
            starts_word(next) || next.is_ascii_digit()
        }
        '\u{200b}' => true,
        // Chinese and Japanese break between any two letters.
        _ => is_ideograph(c) || is_ideograph(next),
    }
}

fn is_ideograph(c: char) -> bool {
    matches!(u32::from(c), 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7af)
}

fn first_look(line: &Line) -> &Look {
    line.runs.first().map_or(&line.end, |run: &Run| &run.look)
}

/// A marker looks like the first letter of its line, but stands beside its
/// highlight: there, the letter's colour may not be readable.
fn marker_color(look: &Look, ink: Color) -> Color {
    match (look.color, look.highlight()) {
        (Some(color), None) => color,
        _ => ink,
    }
}

/// A web address inside words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Counting characters.
    pub start: usize,
    pub end: usize,
    pub address: String,
}

/// Finds the web addresses in a text.
pub fn find_links(text: &str) -> Vec<Link> {
    if !text.contains("://") && !text.contains("www.") {
        return Vec::new();
    }
    let letters: Vec<char> = text.chars().collect();
    let starts_with = |at: usize, start: &str| {
        let mut wanted = start.chars();
        let mut here = letters[at..].iter();
        wanted.all(|c| {
            here.next()
                .is_some_and(|other| other.eq_ignore_ascii_case(&c))
        })
    };
    let mut links = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let is_start = at == 0 || !letters[at - 1].is_alphanumeric();
        let found = ["https://", "http://", "www."]
            .into_iter()
            .find(|start| is_start && starts_with(at, start));
        let Some(found) = found else {
            at += 1;
            continue;
        };
        let mut end = at;
        while end < letters.len()
            && !letters[end].is_whitespace()
            && !matches!(letters[end], '<' | '>' | '"' | LINE_BREAK)
        {
            end += 1;
        }
        // The full stop after an address ends the sentence.
        while end > at && matches!(letters[end - 1], '.' | ',' | ';' | ':' | '!' | '?' | '\'') {
            end -= 1;
        }
        if letters[end - 1] == ')' && !letters[at..end].contains(&'(') {
            end -= 1;
        }
        if end - at > found.len() {
            let words: String = letters[at..end].iter().collect();
            links.push(Link {
                start: at,
                end,
                address: if found == "www." {
                    format!("https://{words}")
                } else {
                    words
                },
            });
        }
        at = end.max(at + 1);
    }
    links
}
