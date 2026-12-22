//! The words of a note, with their looks, lists and tables.
//!
//! In the file they are a small part of HTML 4, the way Qt writes it
//! (`docs/FILE-FORMAT.md` §4.2.1). `html` reads and writes that.

mod html;

use crate::board::Color;

/// Stands for a line break inside a paragraph.
pub const LINE_BREAK: char = '\u{2028}';
/// The size of letters that do not say theirs.
pub const USUAL_POINTS: f64 = 9.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Line(Line),
    Table(Table),
}

/// A paragraph, a list entry or a task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub runs: Vec<Run>,
    pub list: Option<ListEntry>,
    /// How many lists it is inside, one in the other. An entry is usually
    /// inside as many as its level. A line that is not an entry can stand
    /// between entries of a list, which goes on after it.
    pub nest: u32,
    /// Space above, below, left and right, in units.
    pub margins: [f64; 4],
    /// Whole steps to the right.
    pub indent: u32,
    pub align: Align,
    /// Has the room of an empty line under it.
    pub is_spaced: bool,
    pub background: Option<Color>,
    /// The look of what is written on it when it has no words, and of a list
    /// entry's marker.
    pub end: Look,
    /// Anything else its style said.
    pub other: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListEntry {
    pub kind: ListKind,
    /// How far to the right: 1 is the outermost.
    pub level: u32,
    /// Begins a list of its own right after another, so numbers start again.
    pub starts_anew: bool,
}

impl ListEntry {
    pub fn new(kind: ListKind, level: u32) -> Self {
        Self {
            kind,
            level,
            starts_anew: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Dash,
    Number,
    Task { is_done: bool },
}

/// Words that look the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub look: Look,
}

/// How letters look. `None` is the usual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub family: Option<String>,
    pub size: Option<Size>,
    pub weight: Option<u32>,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Color>,
    /// Highlighted.
    pub background: Option<Color>,
    pub link: Option<String>,
}

/// Boards have both units, and each size keeps its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Points(f64),
    Pixels(f64),
}

impl Size {
    pub fn points(self) -> f64 {
        match self {
            Self::Points(points) => points,
            Self::Pixels(pixels) => pixels * 0.75,
        }
    }
}

impl Look {
    pub fn points(&self) -> f64 {
        self.size.map_or(USUAL_POINTS, Size::points)
    }

    /// The size of the letters in units: a note is measured at 96 dpi. Qt
    /// only has letters of whole units, so 10 points are 13 and not 13.3.
    pub fn em(&self) -> f64 {
        (self.points() * 96.0 / 72.0).round().max(1.0)
    }

    /// The colour behind the letters, if it can be seen.
    pub fn highlight(&self) -> Option<Color> {
        self.background.filter(|color| color.0[3] > 0)
    }

    pub fn is_bold(&self) -> bool {
        self.weight.is_some_and(|weight| weight >= 600)
    }

    pub fn set_bold(&mut self, bold: bool) {
        self.weight = bold.then_some(700);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub columns: usize,
    pub rows: usize,
    /// How many of the first rows are its head.
    pub head_rows: usize,
    /// In reading order. Together they cover every place once.
    pub cells: Vec<Cell>,
    /// Everything its tag says, as it was.
    pub attributes: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
    /// How many rows and columns it covers.
    pub row_span: usize,
    pub column_span: usize,
    /// Of its column. Only cells of the first row say it.
    pub width: Option<f64>,
    pub background: Option<Color>,
    pub lines: Vec<Line>,
    /// What else its style said.
    pub style: Option<String>,
}

impl Cell {
    /// The room under its words, if it has its own.
    pub fn padding_below(&self) -> Option<f64> {
        let (_, rest) = self.style.as_ref()?.split_once("padding-bottom:")?;
        let number = rest.split([';', 'p']).next()?.trim().parse::<f64>().ok()?;
        (number.is_finite() && number >= 0.0).then_some(number)
    }
}

impl Table {
    /// The colour that was chosen for its lines. Black and white are only
    /// what tables start with: they follow what is behind them.
    pub fn border_color(&self) -> Option<Color> {
        Color::from_hex(self.style("border-color")?)
            .filter(|color| ![Color::BLACK, Color::WHITE].contains(color))
    }

    pub fn has_lines(&self) -> bool {
        self.style("border-style") != Some("none")
    }

    fn style(&self, name: &str) -> Option<&str> {
        let (_, style) = self.attributes.iter().find(|(key, _)| key == "style")?;
        let of = |part: &'_ str| part.split_once(':').map(|(key, _)| key.trim() == name);
        let part = style.split(';').find(|part| of(part) == Some(true))?;
        Some(part.split_once(':')?.1.trim())
    }

    /// Colours its lines. `None` hides them.
    pub fn set_lines(&mut self, color: Option<Color>) {
        let kind = if color.is_some() { "solid" } else { "none" };
        self.set_style("border-style", kind);
        if let Some(color) = color {
            self.set_style("border-color", &color.to_hex());
        }
        let width = if color.is_some() { "1" } else { "0" };
        self.set_attribute("border", width.to_owned());
    }

    fn set_style(&mut self, name: &str, value: &str) {
        let style = self.attributes.iter().find(|(key, _)| key == "style");
        let style = style.map_or("", |(_, style)| style.as_str());
        let others = style.split(';').map(str::trim).filter(|part| {
            let key = part.split(':').next().unwrap_or("");
            !part.is_empty() && key.trim() != name
        });
        let mut parts: Vec<String> = others.map(str::to_owned).collect();
        parts.insert(0, format!("{name}:{value}"));
        self.set_attribute("style", format!(" {};", parts.join("; ")));
    }

    fn set_attribute(&mut self, name: &str, value: String) {
        match self.attributes.iter_mut().find(|(key, _)| key == name) {
            Some((_, old)) => *old = value,
            None => self.attributes.push((name.to_owned(), value)),
        }
    }
}

impl Line {
    pub fn plain(text: &str, look: Look) -> Self {
        let mut line = Self {
            end: look.clone(),
            ..Self::default()
        };
        if !text.is_empty() {
            line.runs.push(Run {
                text: text.to_owned(),
                look,
            });
        }
        line
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|run| run.text.is_empty())
    }

    /// Its words, with line breaks as `LINE_BREAK`.
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    /// How many characters it has.
    pub fn len(&self) -> usize {
        self.runs.iter().map(|run| run.text.chars().count()).sum()
    }

    pub fn is_task(&self) -> bool {
        self.task_state().is_some()
    }

    pub fn is_done_task(&self) -> bool {
        self.task_state() == Some(true)
    }

    /// Makes it an entry of a list, or a plain paragraph.
    pub fn set_list(&mut self, list: Option<ListEntry>) {
        self.list = list;
        self.nest = list.map_or(0, |list| list.level);
    }

    fn task_state(&self) -> Option<bool> {
        match self.list?.kind {
            ListKind::Task { is_done } => Some(is_done),
            _ => None,
        }
    }

    /// The look of the letter before a place in the line, which is what a
    /// letter written there takes. At the start, that of the first letter.
    pub fn look_before(&self, at: usize) -> &Look {
        let mut start = 0;
        for run in &self.runs {
            let end = start + run.text.chars().count();
            if at <= end && end > start && (at > start || start == 0) {
                return &run.look;
            }
            start = end;
        }
        &self.end
    }

    /// Joins neighbours that look the same, and drops empty ones.
    pub fn tidy(&mut self) {
        let mut runs: Vec<Run> = Vec::with_capacity(self.runs.len());
        for run in self.runs.drain(..) {
            if run.text.is_empty() {
                continue;
            }
            match runs.last_mut() {
                Some(last) if last.look == run.look => last.text.push_str(&run.text),
                _ => runs.push(run),
            }
        }
        self.runs = runs;
    }

    /// Cuts the line in two. Both keep its style.
    pub fn split(&mut self, at: usize) -> Self {
        let mut rest = Self {
            runs: Vec::new(),
            ..self.clone()
        };
        let mut start = 0;
        let mut kept = Vec::new();
        for run in self.runs.drain(..) {
            let length = run.text.chars().count();
            if start + length <= at {
                kept.push(run);
            } else if start >= at {
                rest.runs.push(run);
            } else {
                let byte = byte_of(&run.text, at - start);
                let (left, right) = run.text.split_at(byte);
                kept.push(Run {
                    text: left.to_owned(),
                    look: run.look.clone(),
                });
                rest.runs.push(Run {
                    text: right.to_owned(),
                    look: run.look,
                });
            }
            start += length;
        }
        self.runs = kept;
        rest
    }

    /// Changes the look of the characters from `from` to `to`.
    pub fn restyle(&mut self, from: usize, to: usize, change: &mut dyn FnMut(&mut Look)) {
        if from >= to {
            return;
        }
        let mut middle = self.split(from);
        let after = middle.split(to - from);
        for run in &mut middle.runs {
            change(&mut run.look);
        }
        self.runs.extend(middle.runs);
        self.runs.extend(after.runs);
        self.tidy();
    }
}

/// Where a character starts, in bytes.
pub fn byte_of(text: &str, at: usize) -> usize {
    text.char_indices()
        .nth(at)
        .map_or(text.len(), |(byte, _)| byte)
}

impl Text {
    /// Unformatted words, one paragraph for each line.
    pub fn plain(text: &str, look: &Look) -> Self {
        Self {
            blocks: text
                .split('\n')
                .map(|line| Block::Line(Line::plain(line.trim_end_matches('\r'), look.clone())))
                .collect(),
        }
    }

    /// Reads the HTML of a note. It never fails: what makes no sense is
    /// taken as words or left out.
    pub fn from_html(html: &str) -> Self {
        html::read(html)
    }

    pub fn to_html(&self) -> String {
        html::write(self)
    }

    /// Every line, those in tables included, in reading order.
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.blocks.iter().flat_map(|block| {
            match block {
                Block::Line(line) => std::slice::from_ref(line).iter().chain(&[]),
                Block::Table(_) => [].iter().chain(&[]),
            }
            .chain(
                match block {
                    Block::Line(_) => &[],
                    Block::Table(table) => &table.cells[..],
                }
                .iter()
                .flat_map(|cell| &cell.lines),
            )
        })
    }

    /// The same, to change them.
    pub fn lines_mut(&mut self) -> Vec<&mut Line> {
        let mut lines = Vec::new();
        for block in &mut self.blocks {
            match block {
                Block::Line(line) => lines.push(line),
                Block::Table(table) => {
                    lines.extend(table.cells.iter_mut().flat_map(|cell| &mut cell.lines));
                }
            }
        }
        lines
    }

    /// Just the words, one line for each paragraph.
    pub fn to_plain(&self) -> String {
        let mut all = String::new();
        // Qt, which older versions use, has an empty line before a table
        // that comes first, and after one that comes last.
        if let Some(Block::Table(_)) = self.blocks.first() {
            all.push('\n');
        }
        for (at, line) in self.lines().enumerate() {
            if at > 0 {
                all.push('\n');
            }
            all.push_str(&line.text().replace(LINE_BREAK, "\n"));
        }
        if let Some(Block::Table(_)) = self.blocks.last() {
            all.push('\n');
        }
        all
    }

    /// The words as they are seen, for other programs: with the boxes of
    /// tasks and the numbers of lists.
    pub fn to_readable(&self) -> String {
        let mut all: Vec<String> = Vec::new();
        for (block, numbers) in self.blocks.iter().zip(self.numbers()) {
            match block {
                Block::Line(line) => {
                    let words = line.text().replace(LINE_BREAK, "\n");
                    let step = line.list.map_or(0, |list| list.level.max(1) - 1) as usize;
                    let marker = match line.list.map(|list| list.kind) {
                        None => String::new(),
                        Some(ListKind::Dash) => "- ".to_owned(),
                        Some(ListKind::Number) => format!("{numbers}. "),
                        Some(ListKind::Task { is_done: false }) => "[ ] ".to_owned(),
                        Some(ListKind::Task { is_done: true }) => "[x] ".to_owned(),
                    };
                    all.push(format!("{}{marker}{words}", "  ".repeat(step)));
                }
                Block::Table(table) => {
                    for row in 0..table.rows {
                        let cells: Vec<String> = table
                            .cells
                            .iter()
                            .filter(|cell| cell.row == row)
                            .map(|cell| {
                                let lines: Vec<String> =
                                    cell.lines.iter().map(Line::text).collect();
                                lines.join(" ").replace(LINE_BREAK, " ")
                            })
                            .collect();
                        all.push(cells.join("\t"));
                    }
                }
            }
        }
        all.join("\n")
    }

    /// The number of each block among its list, from 1. Finished tasks are
    /// not counted, and get 0, as does everything outside lists.
    pub fn numbers(&self) -> Vec<usize> {
        let mut counts: Vec<(ListKind, usize)> = Vec::new();
        self.blocks
            .iter()
            .map(|block| {
                let Block::Line(line) = block else {
                    counts.clear();
                    return 0;
                };
                let Some(list) = line.list else {
                    counts.truncate(line.nest as usize);
                    return 0;
                };
                let depth = line.nest.max(1) as usize;
                if matches!(list.kind, ListKind::Task { is_done: true }) {
                    return 0;
                }
                counts.truncate(if list.starts_anew { depth - 1 } else { depth });
                while counts.len() < depth {
                    counts.push((list.kind, 0));
                }
                let (kind, count) = &mut counts[depth - 1];
                if *kind != list.kind {
                    (*kind, *count) = (list.kind, 0);
                }
                *count += 1;
                *count
            })
            .collect()
    }

    pub fn has_tasks(&self) -> bool {
        self.lines().any(Line::is_task)
    }
}
