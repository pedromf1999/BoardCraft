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

    /// The cells the selection touches, in the table of the cursor.
    fn chosen_cells(&self) -> Option<(usize, Vec<usize>)> {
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
        self.step(Kind::Other);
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
        let Some((block, cell)) = self.cell() else {
            return false;
        };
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

/// Makes one cell of all in the box around these. Returns its place.
fn join(table: &mut Table, cells: &[usize]) -> (usize, usize) {
    let widths = table.widths();
    let chosen: Vec<&Cell> = cells.iter().map(|cell| &table.cells[*cell]).collect();
    let mut top = chosen.iter().map(|cell| cell.row).min().unwrap_or(0);
    let mut left = chosen.iter().map(|cell| cell.column).min().unwrap_or(0);
    let mut bottom = chosen
        .iter()
        .map(|cell| cell.row + cell.row_span)
        .max()
        .unwrap_or(1);
    let mut right = chosen
        .iter()
        .map(|cell| cell.column + cell.column_span)
        .max()
        .unwrap_or(1);
    // Cells joined before, half inside the box, make it larger.
    loop {
        let before = (top, left, bottom, right);
        for cell in &table.cells {
            let (end_row, end_column) = (cell.row + cell.row_span, cell.column + cell.column_span);
            if cell.row < bottom && end_row > top && cell.column < right && end_column > left {
                top = top.min(cell.row);
                left = left.min(cell.column);
                bottom = bottom.max(end_row);
                right = right.max(end_column);
            }
        }
        if before == (top, left, bottom, right) {
            break;
        }
    }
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
