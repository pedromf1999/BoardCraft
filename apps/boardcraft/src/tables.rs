//! What can be done with the table that is being written: its buttons, its
//! menu, and how large a new one is.

use board_core::board::Color;
use board_core::geom::Point;
use board_core::layout::{Laid, Place};
use board_core::typing::{Cells, TableChange, Typing};
use eframe::egui::{self, Color32, Popup, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use crate::app::App;
use crate::canvas::holds;
use crate::commands::Command;
use crate::icons::Icon;
use crate::language::tl;
use crate::theme::{ACCENT, FAINT};
use crate::widgets::{Picked, color_button, color_menu, divider, icon_button};

/// The largest table the menu of sizes offers.
const MOST: (usize, usize) = (8, 8);

/// What was chosen in the menu.
pub enum Chosen {
    Change(TableChange),
    Cells(Cells),
    CellColor(Option<Color>),
    LineColor(Option<Color>),
}

fn color_of(picked: Picked) -> Option<Color> {
    match picked {
        Picked::Color(color) => Some(color),
        Picked::None => None,
    }
}

impl App {
    /// Beside the buttons for words, while the cursor is in a table.
    pub fn table_buttons(&mut self, ui: &mut Ui) {
        let Some(writing) = &self.writing else {
            return;
        };
        if writing.typing.cell().is_none() {
            return;
        }
        let ctx = ui.ctx().clone();
        divider(ui);
        let button = icon_button(ui, Icon::Table, false, tl("Table"));
        let mut chosen = None;
        Popup::menu(&button).show(|ui| chosen = self.written_table_menu(ui));
        for (icon, change, name) in [
            (Icon::AddRow, TableChange::RowBelow, tl("Row Below")),
            (
                Icon::AddColumn,
                TableChange::ColumnRight,
                tl("Column to the Right"),
            ),
        ] {
            if icon_button(ui, icon, false, name).clicked() {
                chosen = Some(Chosen::Change(change));
            }
        }
        if let Some(chosen) = chosen {
            self.change_the_table(&ctx, chosen);
        }
    }

    /// Whether the cursor is in a table.
    pub fn is_in_cell(&self) -> bool {
        let writing = self.writing.as_ref();
        writing.is_some_and(|writing| writing.typing.cell().is_some())
    }

    /// The colour of the cell with the cursor, or of those selected.
    pub fn cell_color(&mut self, ui: &mut Ui) {
        let writing = self.writing.as_ref();
        let now = writing.and_then(|writing| writing.typing.cell_color());
        let recent = self.offered_colors();
        let without = Some(tl("No Colour"));
        let picked = color_button(ui, None, now, &recent, tl("Cell colour"), without);
        if let Some(picked) = picked {
            let ctx = ui.ctx().clone();
            self.change_the_table(&ctx, Chosen::CellColor(color_of(picked)));
        }
    }

    /// In the menu of a note that is only chosen: what goes for the cell
    /// under the mouse.
    pub fn cell_menu(&self, ui: &mut Ui) -> Option<Chosen> {
        let (id, typing) = self.cell_under_menu()?;
        let mut chosen = self.cell_color_menu(&typing, ui);
        ui.menu_button(tl("Table"), |ui| {
            if let Some(change) = self.table_menu(id, &typing, ui) {
                chosen = Some(change);
            }
        });
        ui.separator();
        chosen
    }

    fn cell_under_menu(&self) -> Option<(i64, Typing)> {
        let (id, place) = self.panels.cell_at?;
        let is_chosen = self.doc.editor.selection() == [id];
        let mut typing = self.words_of(id).filter(|_| is_chosen)?;
        typing.put_cursor(place, false);
        typing.table()?;
        Some((id, typing))
    }

    /// Changes the table under the menu. A colour that is still being
    /// chosen stays one step.
    pub fn change_cell(&mut self, ctx: &egui::Context, chosen: Chosen) {
        let Some((id, mut typing)) = self.cell_under_menu() else {
            return;
        };
        let step = match chosen {
            Chosen::CellColor(_) | Chosen::LineColor(_) => "Colour",
            _ => "Write",
        };
        if let Chosen::CellColor(Some(color)) | Chosen::LineColor(Some(color)) = chosen {
            self.note_color_used(ctx, color);
        }
        apply(&mut typing, chosen);
        self.show_words(id, step, &typing);
        if !ctx.input(|input| input.pointer.any_down()) {
            self.doc.editor.finish();
        }
    }

    fn cell_color_menu(&self, typing: &Typing, ui: &mut Ui) -> Option<Chosen> {
        let recent = self.offered_colors();
        let mut chosen = None;
        ui.menu_button(tl("Cell colour"), |ui| {
            let now = typing.cell_color();
            if let Some(picked) = color_menu(ui, now, &recent, Some(tl("No Colour"))) {
                chosen = Some(Chosen::CellColor(color_of(picked)));
            }
        });
        chosen
    }

    /// The menu of the right button in a cell.
    pub fn table_context_menu(&mut self, response: &egui::Response) {
        if !self.panels.table_menu {
            return;
        }
        let mut chosen = None;
        let shown = Popup::context_menu(response).show(|ui| {
            ui.set_min_width(200.0);
            chosen = self.written_table_menu(ui);
        });
        if let Some(chosen) = chosen {
            self.change_the_table(&response.ctx, chosen);
        } else if shown.is_none() && !response.secondary_clicked() {
            self.panels.table_menu = false;
        }
    }

    /// Whether a place is in a cell. The cursor goes there, unless the cell
    /// is among those that are selected.
    pub fn choose_cell_at(&mut self, body: &Laid, at: Point) -> bool {
        let Some(cell) = body.cells.iter().find(|cell| holds(&cell.rect, at)) else {
            return false;
        };
        let Some(writing) = &mut self.writing else {
            return false;
        };
        let chosen = writing.typing.box_of_cells();
        let is_chosen =
            chosen.is_some_and(|(block, cells)| cell.block == block && cells.contains(&cell.cell));
        if !is_chosen && writing.typing.cell() != Some((cell.block, cell.cell)) {
            let place: Place = body.place_at(at);
            writing.typing.put_cursor(place, false);
        }
        true
    }

    fn written_table_menu(&self, ui: &mut Ui) -> Option<Chosen> {
        let writing = self.writing.as_ref()?;
        let mut chosen = None;
        for (cells, name) in [
            (Cells::Row, tl("Select Row")),
            (Cells::Column, tl("Select Column")),
            (Cells::All, tl("Select Table")),
        ] {
            if ui.button(name).clicked() {
                chosen = Some(Chosen::Cells(cells));
                ui.close();
            }
        }
        ui.separator();
        let color = self.cell_color_menu(&writing.typing, ui);
        let change = self.table_menu(writing.id, &writing.typing, ui);
        chosen.or(color).or(change)
    }

    fn table_menu(&self, id: i64, typing: &Typing, ui: &mut Ui) -> Option<Chosen> {
        let table = typing.table()?;
        let mut chosen = None;
        let changes =
            |ui: &mut Ui, chosen: &mut Option<Chosen>, list: &[(TableChange, &'static str)]| {
                for (change, name) in list {
                    let can = typing.can_change_table(*change);
                    if ui.add_enabled(can, egui::Button::new(*name)).clicked() {
                        *chosen = Some(Chosen::Change(*change));
                        ui.close();
                    }
                }
            };
        let recent = self.offered_colors();
        ui.menu_button(tl("Border colour"), |ui| {
            let now = table.border_color();
            if let Some(picked) = color_menu(ui, now, &recent, Some(tl("No Borders"))) {
                chosen = Some(Chosen::LineColor(color_of(picked)));
            }
        });
        changes(
            ui,
            &mut chosen,
            &[
                (TableChange::Head, tl("Heading Row")),
                (
                    TableChange::Stripes(self.stripe_color(id)),
                    tl("Striped Rows"),
                ),
            ],
        );
        ui.separator();
        ui.menu_button(tl("Insert"), |ui| {
            changes(
                ui,
                &mut chosen,
                &[
                    (TableChange::RowAbove, tl("Row Above")),
                    (TableChange::RowBelow, tl("Row Below")),
                    (TableChange::ColumnLeft, tl("Column to the Left")),
                    (TableChange::ColumnRight, tl("Column to the Right")),
                ],
            );
        });
        ui.menu_button(tl("Move"), |ui| {
            changes(
                ui,
                &mut chosen,
                &[
                    (TableChange::MoveRowUp, tl("Move Row Up")),
                    (TableChange::MoveRowDown, tl("Move Row Down")),
                    (TableChange::MoveColumnLeft, tl("Move Column Left")),
                    (TableChange::MoveColumnRight, tl("Move Column Right")),
                ],
            );
        });
        changes(
            ui,
            &mut chosen,
            &[
                (TableChange::EvenColumns, tl("Columns of the Same Width")),
                (TableChange::Join, tl("Join Cells")),
                (TableChange::Split, tl("Split Cell")),
            ],
        );
        ui.separator();
        changes(
            ui,
            &mut chosen,
            &[
                (TableChange::DeleteRow, tl("Delete Row")),
                (TableChange::DeleteColumn, tl("Delete Column")),
                (TableChange::DeleteTable, tl("Delete Table")),
            ],
        );
        chosen
    }

    fn change_the_table(&mut self, ctx: &egui::Context, chosen: Chosen) {
        if let Chosen::CellColor(Some(color)) | Chosen::LineColor(Some(color)) = chosen {
            self.note_color_used(ctx, color);
        }
        self.with_writing(ctx, |typing| apply(typing, chosen));
    }

    /// A little lighter or darker than the note.
    fn stripe_color(&self, id: i64) -> Color {
        let item = self.doc.editor.board().item(id);
        let color = item.and_then(|item| item.color("box_color"));
        let behind = color.unwrap_or(Color::BLACK).over(board_core::scene::BOARD);
        let Color([r, g, b, _]) = behind.ink();
        Color([r, g, b, 38]).over(behind)
    }

    /// The button for a new table, which asks how large.
    pub fn new_table_button(&mut self, ui: &mut Ui) {
        let button = icon_button(ui, Icon::Table, false, &self.hint(Command::InsertTable));
        let mut size = None;
        Popup::menu(&button).show(|ui| size = table_sizes(ui));
        if let Some((rows, columns)) = size {
            let ctx = ui.ctx().clone();
            self.finish_naming();
            self.insert_table(&ctx, rows, columns);
        }
    }
}

fn apply(typing: &mut Typing, chosen: Chosen) {
    match chosen {
        Chosen::Change(change) => typing.change_table(change),
        Chosen::Cells(cells) => typing.select_cells(cells),
        Chosen::CellColor(color) => typing.color_cells(color),
        Chosen::LineColor(color) => typing.color_lines(color),
    }
}

/// Squares to choose how many rows and columns there are.
fn table_sizes(ui: &mut Ui) -> Option<(usize, usize)> {
    let step = 22.0;
    let size = vec2(MOST.1 as f32 * step, MOST.0 as f32 * step);
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let at = response.hover_pos().map(|at| (at - area.min) / step);
    let under = at.map(|at| {
        let row = (at.y as usize).min(MOST.0 - 1) + 1;
        (row, (at.x as usize).min(MOST.1 - 1) + 1)
    });
    let (rows, columns) = under.unwrap_or((0, 0));
    for row in 0..MOST.0 {
        for column in 0..MOST.1 {
            let corner = area.min + vec2(column as f32, row as f32) * step;
            let square = egui::Rect::from_min_size(corner, Vec2::splat(step)).shrink(2.0);
            let is_in = row < rows && column < columns;
            let fill = if is_in {
                ACCENT.gamma_multiply(0.6)
            } else {
                Color32::from_white_alpha(12)
            };
            let line = Stroke::new(
                1.0,
                if is_in {
                    ACCENT
                } else {
                    Color32::from_gray(90)
                },
            );
            ui.painter()
                .rect(square, 3.0, fill, line, StrokeKind::Inside);
        }
    }
    let words = under.map_or(tl("Table").to_owned(), |(rows, columns)| {
        format!("{columns} × {rows}")
    });
    ui.label(RichText::new(words).color(FAINT));
    if response.clicked() {
        ui.close();
        return under;
    }
    None
}
