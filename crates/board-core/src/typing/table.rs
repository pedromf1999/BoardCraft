//! Tables inside a note.

use super::{Kind, Typing};
use crate::board::Color;
use crate::layout::{NARROWEST_COLUMN, Place};
use crate::text::{Block, Cell, Line, Table, Text};

/// The width of a new column.
const COLUMN: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableChange {
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    DeleteRow,
    DeleteColumn,
    DeleteTable,
    /// Makes one cell of those selected.
    Join,
    /// Takes a joined cell apart.
    Split,
    /// Makes the first row a head, or a usual row again.
    Head,
    MoveRowUp,
    MoveRowDown,
    MoveColumnLeft,
    MoveColumnRight,
    /// Gives all columns the same width.
    EvenColumns,
    /// Colours every second row, or takes that back.
    Stripes(Color),
}

/// Cells that are chosen together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cells {
    Row,
    Column,
    All,
}

const HEAD_COLOR: Color = Color([70, 70, 70, 255]);

impl Table {
    pub fn new(rows: usize, columns: usize) -> Self {
        let attributes = [
            ("border", "1"),
            (
                "style",
                " border-color:#ffffff; border-style:solid; margin-top:0px; margin-bottom:0px; \
                 margin-left:0px; margin-right:0px;",
            ),
            ("cellspacing", "0"),
            ("cellpadding", "4"),
        ];
        let mut table = Self {
            columns,
            rows,
            head_rows: 0,
            cells: Vec::new(),
            attributes: attributes
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .to_vec(),
        };
        table.complete();
        table.keep_widths(&vec![COLUMN; columns]);
        table
    }

    /// The table of tab separated words, as spreadsheets copy them.
    pub fn from_tabs(words: &str) -> Option<Self> {
        let words = words.trim_end_matches(['\n', '\r']);
        if !words.contains('\t') {
            return None;
        }
        let rows: Vec<Vec<&str>> = words.lines().map(|row| row.split('\t').collect()).collect();
        let columns = rows.iter().map(Vec::len).max()?;
        let mut table = Self::new(rows.len(), columns);
        for cell in &mut table.cells {
            let words = rows[cell.row].get(cell.column).copied().unwrap_or("");
            cell.lines = vec![Line::plain(words.trim(), Default::default())];
        }
        Some(table)
    }

    fn widths(&self) -> Vec<f64> {
        (0..self.columns)
            .map(|column| {
                self.cells
                    .iter()
                    .filter(|cell| cell.column == column && cell.column_span == 1)
                    .find_map(|cell| cell.width)
                    .unwrap_or(COLUMN)
            })
            .collect()
    }

    /// Only the cells of the first row say how wide their columns are.
    fn keep_widths(&mut self, widths: &[f64]) {
        for cell in &mut self.cells {
            cell.width = (cell.row == 0 && cell.column_span == 1)
                .then(|| widths.get(cell.column).copied().unwrap_or(COLUMN));
        }
    }

    pub fn set_width(&mut self, column: usize, width: f64) {
        let mut widths = self.widths();
        if let Some(old) = widths.get_mut(column) {
            *old = width.max(NARROWEST_COLUMN);
        }
        self.keep_widths(&widths);
    }

    fn insert_row(&mut self, at: usize) {
        let widths = self.widths();
        for cell in &mut self.cells {
            if cell.row >= at {
                cell.row += 1;
            } else if cell.row + cell.row_span > at {
                cell.row_span += 1;
            }
        }
        self.rows += 1;
        if at < self.head_rows {
            self.head_rows += 1;
        }
        self.complete();
        self.keep_widths(&widths);
    }

    fn insert_column(&mut self, at: usize) {
        let mut widths = self.widths();
        widths.insert(
            at,
            widths.get(at.saturating_sub(1)).copied().unwrap_or(COLUMN),
        );
        for cell in &mut self.cells {
            if cell.column >= at {
                cell.column += 1;
            } else if cell.column + cell.column_span > at {
                cell.column_span += 1;
            }
        }
        self.columns += 1;
        self.complete();
        self.keep_widths(&widths);
    }

    fn delete_row(&mut self, at: usize) {
        let widths = self.widths();
        for cell in &mut self.cells {
            if cell.row > at {
                cell.row -= 1;
            } else if cell.row + cell.row_span > at {
                cell.row_span -= 1;
            }
        }
        self.cells.retain(|cell| cell.row_span > 0);
        self.rows -= 1;
        self.head_rows = self.head_rows.min(self.rows);
        self.complete();
        self.keep_widths(&widths);
    }

    fn delete_column(&mut self, at: usize) {
        let mut widths = self.widths();
        widths.remove(at);
        for cell in &mut self.cells {
            if cell.column > at {
                cell.column -= 1;
            } else if cell.column + cell.column_span > at {
                cell.column_span -= 1;
            }
        }
        self.cells.retain(|cell| cell.column_span > 0);
        self.columns -= 1;
        self.complete();
        self.keep_widths(&widths);
    }

    /// The place of the row or column this one would change places with.
    /// `None` at the edge, for the head, or where joined cells are in the
    /// way.
    fn neighbour(&self, at: usize, is_row: bool, back: bool) -> Option<usize> {
        let count = if is_row { self.rows } else { self.columns };
        let other = if back { at.checked_sub(1)? } else { at + 1 };
        let crosses_head = is_row && (at < self.head_rows) != (other < self.head_rows);
        let is_free = |cell: &Cell| {
            let (start, span) = if is_row {
                (cell.row, cell.row_span)
            } else {
                (cell.column, cell.column_span)
            };
            let covers = |place| (start..start + span).contains(&place);
            span == 1 || !(covers(at) || covers(other))
        };
        (other < count && !crosses_head && self.cells.iter().all(is_free)).then_some(other)
    }

    fn swap(&mut self, one: usize, other: usize, is_row: bool) {
        let mut widths = self.widths();
        if !is_row {
            widths.swap(one, other);
        }
        for cell in &mut self.cells {
            let place = if is_row {
                &mut cell.row
            } else {
                &mut cell.column
            };
            if *place == one {
                *place = other;
            } else if *place == other {
                *place = one;
            }
        }
        self.complete();
        self.keep_widths(&widths);
    }

    fn is_striped(&self) -> bool {
        let mut body = self.cells.iter().filter(|cell| cell.row >= self.head_rows);
        self.rows > self.head_rows + 1
            && body.all(|cell| cell.background.is_some() == self.is_second(cell))
    }

    /// Whether the cell is in the second, fourth... row under the head.
    fn is_second(&self, cell: &Cell) -> bool {
        cell.row >= self.head_rows && (cell.row - self.head_rows) % 2 == 1
    }

    /// The cells in the smallest box around these. Cells joined before,
    /// half inside it, make it larger.
    fn box_around(&self, cells: &[usize]) -> Vec<usize> {
        let (top, left, bottom, right) = edges_around(self, cells);
        let is_inside =
            |cell: &Cell| (top..bottom).contains(&cell.row) && (left..right).contains(&cell.column);
        let all = self.cells.iter().enumerate();
        all.filter(|(_, cell)| is_inside(cell))
            .map(|(at, _)| at)
            .collect()
    }

    /// The cell that covers a place.
    fn cell_at(&self, row: usize, column: usize) -> Option<usize> {
        self.cells.iter().position(|cell| {
            (cell.row..cell.row + cell.row_span).contains(&row)
                && (cell.column..cell.column + cell.column_span).contains(&column)
        })
    }
}

impl Typing {
    /// Puts a new table under the line of the cursor, which goes into its
    /// first cell.
    pub fn insert_table(&mut self, mut table: Table) {
        let spot = self.spots()[self.cursor.line];
        if spot.cell.is_some() {
            return;
        }
        self.step(Kind::Other);
        self.erase_selection();
        let look = self.look();
        for cell in &mut table.cells {
            for line in &mut cell.lines {
                line.end = look.clone();
                line.runs.iter_mut().for_each(|run| run.look = look.clone());
            }
        }
        let is_empty = self.line(self.cursor.line).is_some_and(Line::is_empty);
        let spot = self.spots()[self.cursor.line];
        let at = if is_empty { spot.block } else { spot.block + 1 };
        self.text.blocks.insert(at, Block::Table(table));
        if !matches!(self.text.blocks.last(), Some(Block::Line(_))) {
            let last = Line {
                end: look,
                ..Line::default()
            };
            self.text.blocks.push(Block::Line(last));
        }
        let line = self.cursor.line + usize::from(!is_empty);
        self.cursor = Place::new(line, 0);
        self.anchor = self.cursor;
    }

    /// The table and cell the cursor is in.
    pub fn cell(&self) -> Option<(usize, usize)> {
        let spot = *self.spots().get(self.cursor.line)?;
        spot.holder()
    }

    /// The cells between the ends of the selection, as in a spreadsheet,
    /// when it goes from one cell to another of the same table.
    pub fn box_of_cells(&self) -> Option<(usize, Vec<usize>)> {
        let spots = self.spots();
        let (block, one) = spots.get(self.cursor.line)?.holder()?;
        let (other_block, other) = spots.get(self.anchor.line)?.holder()?;
        let Block::Table(table) = &self.text.blocks[block] else {
            return None;
        };
        (block == other_block && one != other).then(|| (block, table.box_around(&[one, other])))
    }

    /// Selects the rows or columns that the selection is in, or the table.
    pub fn select_cells(&mut self, what: Cells) {
        let Some((block, cells)) = self.chosen_cells() else {
            return;
        };
        let Block::Table(table) = &self.text.blocks[block] else {
            return;
        };
        let (top, left, bottom, right) = edges_around(table, &cells);
        let is_in = |cell: &Cell| match what {
            Cells::Row => (top..bottom).contains(&cell.row),
            Cells::Column => (left..right).contains(&cell.column),
            Cells::All => true,
        };
        let mut inside = (0..table.cells.len()).filter(|at| is_in(&table.cells[*at]));
        let Some(first) = inside.next() else {
            return;
        };
        // The box between the ends is all of it only from corner to corner.
        let last = inside
            .max_by_key(|at| {
                let cell = &table.cells[*at];
                (cell.row + cell.row_span) + (cell.column + cell.column_span)
            })
            .unwrap_or(first);
        let spots = self.spots();
        let of = |cell| move |spot: &super::Spot| spot.holder() == Some((block, cell));
        let start = spots.iter().position(of(first)).unwrap_or(0);
        let end = spots.iter().rposition(of(last)).unwrap_or(start);
        self.select(Place::new(start, 0), Place::new(end, usize::MAX));
    }

    /// Empties the selected cells. `false` when no cells are.
    pub(super) fn erase_cells(&mut self) -> bool {
        let Some((block, cells)) = self.box_of_cells() else {
            return false;
        };
        let first = cells.first().copied();
        for cell in cells {
            if let Some(cell) = self.cell_mut(block, cell) {
                let mut line = cell.lines.swap_remove(0);
                line.end = line.look_before(1).clone();
                line.runs.clear();
                line.set_list(None);
                cell.lines = vec![line];
            }
        }
        let spots = self.spots();
        let line = spots
            .iter()
            .position(|spot| spot.holder() == first.map(|cell| (block, cell)));
        self.cursor = Place::new(line.unwrap_or(0), 0);
        self.anchor = self.cursor;
        true
    }

    /// The selected cells as a table of their own.
    pub(super) fn selected_cells(&self) -> Option<Text> {
        let (block, cells) = self.box_of_cells()?;
        let Block::Table(table) = &self.text.blocks[block] else {
            return None;
        };
        let (top, left, bottom, right) = edges_around(table, &cells);
        let widths = table.widths();
        let mut part = Table {
            columns: right - left,
            rows: bottom - top,
            head_rows: table.head_rows.saturating_sub(top).min(bottom - top),
            cells: cells.iter().map(|at| table.cells[*at].clone()).collect(),
            attributes: table.attributes.clone(),
        };
        for cell in &mut part.cells {
            cell.row -= top;
            cell.column -= left;
        }
        part.keep_widths(&widths[left..right]);
        Some(Text {
            blocks: vec![Block::Table(part)],
        })
    }

    /// The table the cursor is in.
    pub fn table(&self) -> Option<&Table> {
        match self.text.blocks.get(self.cell()?.0)? {
            Block::Table(table) => Some(table),
            Block::Line(_) => None,
        }
    }

    /// The colour of the selected cells, if they have the same.
    pub fn cell_color(&self) -> Option<Color> {
        let (_, cells) = self.chosen_cells()?;
        let table = self.table()?;
        let mut colors = cells.iter().map(|cell| table.cells[*cell].background);
        let first = colors.next()?;
        colors.all(|color| color == first).then_some(first)?
    }

    /// The colour of the lines of the table. `None` hides them.
    pub fn color_lines(&mut self, color: Option<Color>) {
        let Some((block, _)) = self.cell() else {
            return;
        };
        self.step(Kind::LineColor);
        if let Block::Table(table) = &mut self.text.blocks[block] {
            table.set_lines(color);
        }
    }

    /// The cells the selection touches, in the table of the cursor.
    fn chosen_cells(&self) -> Option<(usize, Vec<usize>)> {
        if let Some(cells) = self.box_of_cells() {
            return Some(cells);
        }
        let (block, _) = self.cell()?;
        let (from, to) = self.selection();
        let mut cells: Vec<usize> = self.spots()[from.line..=to.line]
            .iter()
            .filter(|spot| spot.block == block)
            .filter_map(|spot| Some(spot.cell?.0))
            .collect();
        cells.dedup();
        Some((block, cells))
    }

    pub fn can_change_table(&self, change: TableChange) -> bool {
        let Some((block, cells)) = self.chosen_cells() else {
            return false;
        };
        let Block::Table(table) = &self.text.blocks[block] else {
            return false;
        };
        match change {
            TableChange::Join => cells.len() > 1,
            TableChange::Split => cells.first().is_some_and(|cell| {
                let cell = &table.cells[*cell];
                cell.row_span > 1 || cell.column_span > 1
            }),
            TableChange::MoveRowUp
            | TableChange::MoveRowDown
            | TableChange::MoveColumnLeft
            | TableChange::MoveColumnRight => moved(table, &cells, change).is_some(),
            TableChange::EvenColumns => table.columns > 1,
            TableChange::Stripes(_) => table.rows > table.head_rows + 1,
            _ => true,
        }
    }

    pub fn change_table(&mut self, change: TableChange) {
        if !self.can_change_table(change) {
            return;
        }
        let Some((block, cells)) = self.chosen_cells() else {
            return;
        };
        self.step(Kind::Other);
        let first_line = self
            .spots()
            .iter()
            .position(|spot| spot.block == block)
            .unwrap_or(0);
        let look = self.look();
        let Block::Table(table) = &mut self.text.blocks[block] else {
            return;
        };
        let Some(first) = cells.first().map(|cell| table.cells[*cell].clone()) else {
            return;
        };
        let last = cells
            .last()
            .map_or(first.clone(), |cell| table.cells[*cell].clone());
        // Where the cursor goes: a place in the table.
        let mut goal = (first.row, first.column);
        let mut is_gone = false;
        match change {
            TableChange::RowAbove => table.insert_row(first.row),
            TableChange::RowBelow => {
                let at = last.row + last.row_span;
                table.insert_row(at);
                goal.0 = at;
            }
            TableChange::ColumnLeft => table.insert_column(first.column),
            TableChange::ColumnRight => {
                let at = last.column + last.column_span;
                table.insert_column(at);
                goal.1 = at;
            }
            TableChange::DeleteRow => {
                for row in (first.row..=last.row).rev() {
                    if table.rows > 1 {
                        table.delete_row(row);
                    } else {
                        is_gone = true;
                    }
                }
            }
            TableChange::DeleteColumn => {
                let (left, right) = (first.column.min(last.column), first.column.max(last.column));
                for column in (left..=right).rev() {
                    if table.columns > 1 {
                        table.delete_column(column);
                    } else {
                        is_gone = true;
                    }
                }
            }
            TableChange::DeleteTable => is_gone = true,
            TableChange::Join => goal = join(table, &cells),
            TableChange::Split => {
                let widths = table.widths();
                let cell = &mut table.cells[cells[0]];
                cell.row_span = 1;
                cell.column_span = 1;
                table.complete();
                table.keep_widths(&widths);
            }
            TableChange::MoveRowUp
            | TableChange::MoveRowDown
            | TableChange::MoveColumnLeft
            | TableChange::MoveColumnRight => {
                if let Some((from, to, is_row)) = moved(table, &cells, change) {
                    table.swap(from, to, is_row);
                    if is_row {
                        goal.0 = to;
                    } else {
                        goal.1 = to;
                    }
                }
            }
            TableChange::EvenColumns => {
                let widths = table.widths();
                let even = widths.iter().sum::<f64>() / widths.len() as f64;
                table.keep_widths(&vec![even.max(NARROWEST_COLUMN); widths.len()]);
            }
            TableChange::Stripes(color) => {
                let on = !table.is_striped();
                let places: Vec<bool> = table.cells.iter().map(|c| table.is_second(c)).collect();
                let head = table.head_rows;
                for (cell, is_second) in table.cells.iter_mut().zip(places) {
                    if cell.row >= head {
                        cell.background = (on && is_second).then_some(color);
                    }
                }
            }
            TableChange::Head => {
                let on = table.head_rows == 0;
                table.head_rows = usize::from(on);
                for cell in table.cells.iter_mut().filter(|cell| cell.row == 0) {
                    cell.background = on.then_some(HEAD_COLOR);
                    for line in &mut cell.lines {
                        line.runs.iter_mut().for_each(|run| run.look.set_bold(on));
                        line.end.set_bold(on);
                    }
                }
            }
        }
        if is_gone {
            self.text.blocks.remove(block);
            if self.text.blocks.is_empty() {
                self.text.blocks.push(Block::Line(Line::default()));
            }
            self.cursor = self.valid(Place::new(first_line, 0));
        } else {
            for line in table.cells.iter_mut().flat_map(|cell| &mut cell.lines) {
                // New cells write as those around them.
                if line.is_empty() && line.end == Default::default() {
                    line.end = look.clone();
                }
            }
            let goal = (goal.0.min(table.rows - 1), goal.1.min(table.columns - 1));
            let cell = table.cell_at(goal.0, goal.1).unwrap_or(0);
            let before: usize = table.cells[..cell]
                .iter()
                .map(|cell| cell.lines.len())
                .sum();
            self.cursor = Place::new(first_line + before, 0);
        }
        self.anchor = self.cursor;
    }

    /// Tab and Shift+Tab in a table: to the next cell or the one before.
    /// After the last comes a new row. `false` outside tables.
    pub fn next_cell(&mut self, back: bool) -> bool {
        let Some((block, cell)) = self.cell() else {
            return false;
        };
        let Block::Table(table) = &self.text.blocks[block] else {
            return false;
        };
        let count = table.cells.len();
        if !back && cell + 1 == count {
            self.change_table(TableChange::RowBelow);
            // From the last column the new row starts at its first.
            let spots = self.spots();
            let row = self
                .cell()
                .and_then(|(_, cell)| match &self.text.blocks[block] {
                    Block::Table(table) => {
                        let row = table.cells[cell].row;
                        table.cells.iter().position(|cell| cell.row == row)
                    }
                    Block::Line(_) => None,
                });
            let line = spots
                .iter()
                .position(|spot| spot.holder() == row.map(|cell| (block, cell)));
            self.put_cursor(Place::new(line.unwrap_or(self.cursor.line), 0), false);
            return true;
        }
        let next = if back {
            cell.saturating_sub(1)
        } else {
            cell + 1
        };
        let line = self
            .spots()
            .iter()
            .position(|spot| spot.holder() == Some((block, next)));
        if let Some(line) = line {
            self.put_cursor(Place::new(line, 0), false);
            // Everything in the cell is selected, as in a spreadsheet.
            let lines = match &self.text.blocks[block] {
                Block::Table(table) => table.cells[next].lines.len(),
                Block::Line(_) => 1,
            };
            self.put_cursor(Place::new(line + lines - 1, usize::MAX), true);
        }
        true
    }

    /// Changes how wide a column is, while its edge is dragged: `start` says
    /// whether this is a new step.
    pub fn set_column_width(&mut self, block: usize, column: usize, width: f64, start: bool) {
        if start {
            self.step(Kind::Other);
        }
        if let Some(Block::Table(table)) = self.text.blocks.get_mut(block) {
            table.set_width(column, width);
        }
    }

    pub fn color_cells(&mut self, color: Option<Color>) {
        let Some((block, cells)) = self.chosen_cells() else {
            return;
        };
        self.step(Kind::CellColor);
        if let Block::Table(table) = &mut self.text.blocks[block] {
            for cell in cells {
                table.cells[cell].background = color;
            }
        }
    }

    /// Cells copied from a table go into the cells from the cursor's on, as
    /// in a spreadsheet. `false` when these are not cells, or the cursor is
    /// not in a table.
    pub(super) fn paste_cells(&mut self, text: &Text) -> bool {
        let Some((block, cells)) = self.chosen_cells() else {
            return false;
        };
        let cell = cells[0];
        // An empty line around a table is only how it was copied.
        let is_nothing = |block: &&Block| !matches!(block, Block::Line(line) if line.is_empty());
        let blocks: Vec<&Block> = text.blocks.iter().filter(is_nothing).collect();
        let [Block::Table(pasted)] = &blocks[..] else {
            return false;
        };
        if pasted.cells.len() < 2 {
            return false;
        }
        self.step(Kind::Other);
        let Block::Table(table) = &mut self.text.blocks[block] else {
            return false;
        };
        let (row, column) = (table.cells[cell].row, table.cells[cell].column);
        while table.rows < row + pasted.rows {
            table.insert_row(table.rows);
        }
        while table.columns < column + pasted.columns {
            table.insert_column(table.columns);
        }
        for from in &pasted.cells {
            if let Some(at) = table.cell_at(row + from.row, column + from.column) {
                table.cells[at].lines.clone_from(&from.lines);
                table.cells[at].background = from.background;
            }
        }
        self.anchor = self.cursor;
        self.cursor = self.valid(self.cursor);
        self.anchor = self.cursor;
        true
    }
}

/// The first row and column of the smallest box around these cells, and the
/// ones after its last. Cells joined before, half inside, make it larger.
fn edges_around(table: &Table, cells: &[usize]) -> (usize, usize, usize, usize) {
    let mut edges: Option<(usize, usize, usize, usize)> = None;
    let mut waiting: Vec<&Cell> = cells.iter().map(|cell| &table.cells[*cell]).collect();
    loop {
        for cell in waiting {
            let own = (
                cell.row,
                cell.column,
                cell.row + cell.row_span,
                cell.column + cell.column_span,
            );
            edges = Some(edges.map_or(own, |all| {
                (
                    all.0.min(own.0),
                    all.1.min(own.1),
                    all.2.max(own.2),
                    all.3.max(own.3),
                )
            }));
        }
        let (top, left, bottom, right) = edges.unwrap_or((0, 0, 1, 1));
        let sticks_out = |cell: &&Cell| {
            let (end_row, end_column) = (cell.row + cell.row_span, cell.column + cell.column_span);
            let touches =
                cell.row < bottom && end_row > top && cell.column < right && end_column > left;
            touches
                && (cell.row < top || cell.column < left || end_row > bottom || end_column > right)
        };
        waiting = table.cells.iter().filter(sticks_out).collect();
        if waiting.is_empty() {
            return (top, left, bottom, right);
        }
    }
}

/// What such a change swaps: from where, to where, and whether it is rows.
/// Only one row or column moves at a time.
fn moved(table: &Table, cells: &[usize], change: TableChange) -> Option<(usize, usize, bool)> {
    let (is_row, back) = match change {
        TableChange::MoveRowUp => (true, true),
        TableChange::MoveRowDown => (true, false),
        TableChange::MoveColumnLeft => (false, true),
        TableChange::MoveColumnRight => (false, false),
        _ => return None,
    };
    let (top, left, bottom, right) = edges_around(table, cells);
    let (at, count) = if is_row {
        (top, bottom - top)
    } else {
        (left, right - left)
    };
    let to = table.neighbour(at, is_row, back).filter(|_| count == 1)?;
    Some((at, to, is_row))
}

/// Makes one cell of all in the box around these. Returns its place.
fn join(table: &mut Table, cells: &[usize]) -> (usize, usize) {
    let widths = table.widths();
    let (top, left, bottom, right) = edges_around(table, cells);
    let is_inside =
        |cell: &Cell| (top..bottom).contains(&cell.row) && (left..right).contains(&cell.column);
    let mut lines: Vec<Line> = table
        .cells
        .iter()
        .filter(|cell| is_inside(cell))
        .flat_map(|cell| cell.lines.iter().filter(|line| !line.is_empty()).cloned())
        .collect();
    if lines.is_empty() {
        lines.push(Line::default());
    }
    let first = table.cell_at(top, left);
    let mut joined = first.map_or(Cell::empty(top, left), |at| table.cells[at].clone());
    joined.lines = lines;
    joined.row_span = bottom - top;
    joined.column_span = right - left;
    table.cells.retain(|cell| !is_inside(cell));
    table.cells.push(joined);
    table.complete();
    table.keep_widths(&widths);
    (top, left)
}
