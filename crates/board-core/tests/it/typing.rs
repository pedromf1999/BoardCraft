use board_core::board::Color;
use board_core::layout::{Laid, Options, Place, lay_out};
use board_core::text::{Block, ListKind, Look, Table, Text};
use board_core::typing::{Cells, Move, TableChange, Typing, grow};

use crate::EvenLetters;

fn typing(words: &str) -> Typing {
    Typing::new(Text::plain(words, &Look::default()))
}

fn laid(typing: &Typing, wrap: Option<f64>) -> Laid {
    let options = Options {
        wrap,
        ..Options::default()
    };
    lay_out(typing.text(), &options, &mut EvenLetters)
}

fn place(line: usize, at: usize) -> Place {
    Place::new(line, at)
}

/// What a note says after being saved and opened again.
fn words(typing: &Typing) -> String {
    Text::from_html(&typing.text().to_html()).to_readable()
}

fn write(typing: &mut Typing, words: &str) {
    for letter in words.chars() {
        if letter == '\n' {
            typing.enter();
        } else {
            typing.write(&letter.to_string());
        }
    }
}

#[test]
fn letters_go_where_the_cursor_is() {
    let mut note = typing("");
    write(&mut note, "one\nthree");
    note.put_cursor(place(0, 3), false);
    write(&mut note, "\ntwo");
    assert_eq!(note.text().to_plain(), "one\ntwo\nthree");
    note.select(place(0, 1), place(2, 2));
    write(&mut note, "x");
    assert_eq!(note.text().to_plain(), "oxree");
}

#[test]
fn undo_goes_back_word_by_step_and_redo_returns() {
    let mut note = typing("");
    write(&mut note, "abc");
    note.enter();
    write(&mut note, "def");
    let end = note.text().clone();
    let mut steps = 0;
    while note.undo() {
        steps += 1;
    }
    assert_eq!(steps, 3, "letters in a row are one step");
    assert_eq!(note.text().to_plain(), "");
    while note.redo() {}
    assert_eq!(note.text(), &end);
}

#[test]
fn a_dash_starts_a_list_and_enter_ends_it() {
    let mut note = typing("");
    write(&mut note, "- one\ntwo\n\nplain");
    let lists: Vec<bool> = note
        .text()
        .lines()
        .map(|line| line.list.is_some())
        .collect();
    assert_eq!(lists, [true, true, false]);
    assert_eq!(note.text().to_plain(), "one\ntwo\nplain");

    let mut note = typing("");
    write(&mut note, "1. one\ntwo");
    assert!(note.is_list(ListKind::Number));
    note.indent(true);
    assert_eq!(note.text().lines().nth(1).unwrap().list.unwrap().level, 2);
    // Backspace at the start takes one step back at a time.
    note.put_cursor(place(1, 0), false);
    note.erase_before(false);
    assert_eq!(note.text().lines().nth(1).unwrap().list.unwrap().level, 1);
    note.erase_before(false);
    assert!(note.text().lines().nth(1).unwrap().list.is_none());
    note.erase_before(false);
    assert_eq!(note.text().to_plain(), "onetwo");
}

#[test]
fn finished_tasks_go_to_the_end_and_come_back() {
    let mut note = typing("a\nb\nc");
    note.select_all();
    note.toggle_list(ListKind::Task { is_done: false });
    note.toggle_task(1);
    assert_eq!(note.text().to_plain(), "a\nc\nb");
    let last = note.text().lines().last().unwrap();
    assert!(last.is_done_task() && last.runs[0].look.strike);
    note.toggle_task(2);
    assert_eq!(note.text().to_plain(), "a\nb\nc");
    assert!(note.text().lines().all(|line| !line.is_done_task()));
    assert!(note.text().lines().all(|line| !line.runs[0].look.strike));
}

#[test]
fn choosing_all_is_more_than_going_over_every_word() {
    let mut note = typing("word");
    note.select_word(place(0, 1));
    assert!(note.has_selection() && !note.has_chosen_all());
    note.select_all();
    assert!(note.has_chosen_all());
    note.write("x");
    assert!(!note.has_chosen_all());
    note.select_all();
    note.select_word(place(0, 0));
    assert!(!note.has_chosen_all());
}

#[test]
fn numbers_and_tasks_go_together() {
    let task = ListKind::Task { is_done: false };
    let kinds = |note: &Typing| -> Vec<Option<ListKind>> {
        let lines = note.text().lines();
        lines.map(|line| line.list.map(|list| list.kind)).collect()
    };
    let mut note = typing("a\nb\nc");
    note.select_all();
    note.toggle_list(task);
    assert!(!note.numbers_tasks() && !note.is_list(ListKind::Number));
    // The numbers come to the tasks, which stay tasks.
    note.toggle_list(ListKind::Number);
    assert_eq!(kinds(&note), [Some(task); 3]);
    assert!(note.numbers_tasks() && note.is_list(ListKind::Number) && note.is_list(task));
    assert!(note.undo() && !note.numbers_tasks());
    assert!(note.redo() && note.numbers_tasks());
    // Each button takes away only its own.
    note.toggle_list(task);
    assert_eq!(kinds(&note), [Some(ListKind::Number); 3]);
    note.toggle_list(task);
    assert_eq!(kinds(&note), [Some(task); 3]);
    assert!(note.numbers_tasks());
    note.toggle_list(ListKind::Number);
    assert_eq!(kinds(&note), [Some(task); 3]);
    assert!(!note.numbers_tasks());
    note.toggle_list(task);
    assert_eq!(kinds(&note), [None; 3]);

    // A numbered list and numbered tasks in one note.
    let mut note = typing("a\nb");
    note.toggle_list(task);
    note.select_all();
    note.toggle_list(ListKind::Number);
    assert_eq!(kinds(&note), [Some(task), Some(ListKind::Number)]);
    assert!(note.numbers_tasks());
}

#[test]
fn a_look_covers_exactly_the_selected_letters() {
    let mut note = typing("one two three");
    note.select(place(0, 4), place(0, 7));
    note.restyle(|look| look.set_bold(true));
    assert!(note.all_have(Look::is_bold));
    let line = note.text().lines().next().unwrap();
    let bold: Vec<&str> = line
        .runs
        .iter()
        .filter(|run| run.look.is_bold())
        .map(|run| run.text.as_str())
        .collect();
    assert_eq!(bold, ["two"]);
    // Letters written after it are bold as well, until that is changed.
    note.put_cursor(place(0, 7), false);
    note.write("x");
    note.restyle(|look| look.set_bold(false));
    note.write("y");
    let line = note.text().lines().next().unwrap();
    assert!(line.look_before(8).is_bold());
    assert!(!line.look_before(9).is_bold());
}

#[test]
fn the_cursor_goes_by_letters_words_and_rows() {
    let mut note = typing("one two, three\nfour");
    let here = laid(&note, None);
    for (to, expected) in [
        (Move::WordRight, place(0, 4)),
        (Move::WordRight, place(0, 9)),
        (Move::RowEnd, place(0, 14)),
        (Move::Right, place(1, 0)),
        (Move::Left, place(0, 14)),
        (Move::Down, place(1, 4)),
        (Move::Up, place(0, 14)),
        (Move::WordLeft, place(0, 9)),
        (Move::RowStart, place(0, 0)),
        (Move::End, place(1, 4)),
    ] {
        note.go(to, false, &here);
        assert_eq!(note.cursor(), expected, "{to:?}");
    }
    note.select_word(place(0, 5));
    assert_eq!(note.selection(), (place(0, 4), place(0, 7)));
}

#[test]
fn up_and_down_go_through_every_row_of_a_wrapped_line() {
    let mut note = typing("one two three four five six seven eight nine ten");
    let here = laid(&note, Some(80.0));
    let rows = here.rows.len();
    assert!(rows > 3);
    let mut seen = vec![here.row_of(note.cursor()).unwrap()];
    for _ in 1..rows {
        note.go(Move::Down, false, &here);
        seen.push(here.row_of(note.cursor()).unwrap());
    }
    assert_eq!(seen, (0..rows).collect::<Vec<_>>());
}

fn with_table() -> Typing {
    let mut note = typing("above");
    note.put_cursor(place(0, 5), false);
    note.insert_table(Table::from_tabs("a\tb\nc\td").unwrap());
    note
}

fn table(note: &Typing) -> &Table {
    note.text()
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Table(table) => Some(table),
            Block::Line(_) => None,
        })
        .unwrap()
}

fn cells(note: &Typing) -> Vec<String> {
    let of = |cell: &board_core::text::Cell| {
        let lines: Vec<String> = cell.lines.iter().map(|line| line.text()).collect();
        lines.join("/")
    };
    table(note).cells.iter().map(of).collect()
}

#[test]
fn rows_and_columns_are_added_and_removed() {
    let mut note = with_table();
    assert_eq!(cells(&note), ["a", "b", "c", "d"]);
    note.change_table(TableChange::RowBelow);
    assert_eq!(cells(&note), ["a", "b", "", "", "c", "d"]);
    note.write("x");
    note.change_table(TableChange::ColumnRight);
    assert_eq!(cells(&note), ["a", "", "b", "x", "", "", "c", "", "d"]);
    note.change_table(TableChange::DeleteColumn);
    note.change_table(TableChange::DeleteRow);
    assert_eq!(cells(&note), ["a", "b", "c", "d"]);
    assert_eq!(words(&note), note.text().to_readable());
    note.change_table(TableChange::DeleteTable);
    assert_eq!(note.text().to_plain().trim_end(), "above");
}

#[test]
fn cells_are_joined_and_taken_apart() {
    let mut note = with_table();
    note.select(place(1, 0), place(4, 1));
    assert!(note.can_change_table(TableChange::Join));
    note.change_table(TableChange::Join);
    assert_eq!(cells(&note), ["a/b/c/d"]);
    assert_eq!(words(&note), note.text().to_readable());
    note.change_table(TableChange::Split);
    assert_eq!(cells(&note), ["a/b/c/d", "", "", ""]);
}

const GREY: Color = Color([90, 90, 90, 255]);

#[test]
fn a_column_is_chosen_as_in_a_spreadsheet() {
    // From "b" to "d": the words of "c", which lie between, are not.
    let mut note = with_table();
    note.select(place(2, 0), place(4, 1));
    note.color_cells(Some(GREY));
    note.restyle(|look| look.set_bold(true));
    let looks = |note: &Typing| -> Vec<(bool, bool)> {
        let cells = table(note).cells.iter();
        cells
            .map(|cell| {
                let is_bold = cell.lines[0].runs[0].look.is_bold();
                (cell.background == Some(GREY), is_bold)
            })
            .collect()
    };
    let column = [(false, false), (true, true), (false, false), (true, true)];
    assert_eq!(looks(&note), column);
    assert!(note.all_have(Look::is_bold));
    assert_eq!(note.cell_color(), Some(GREY));

    // Copied, it is a table with one column.
    let copy = note.selected_text();
    let Block::Table(part) = &copy.blocks[0] else {
        panic!("{copy:?}");
    };
    assert_eq!((part.rows, part.columns), (2, 1));
    assert_eq!(copy.to_plain().trim(), "b\nd");

    note.erase_after(false);
    assert_eq!(cells(&note), ["a", "", "c", ""]);
    assert!(note.undo());
    assert_eq!(cells(&note), ["a", "b", "c", "d"]);

    note.put_cursor(place(1, 0), false);
    note.select_cells(Cells::Column);
    assert_eq!(note.box_of_cells().unwrap().1, [0, 2]);
    note.select_cells(Cells::All);
    assert_eq!(note.box_of_cells().unwrap().1, [0, 1, 2, 3]);
    note.put_cursor(place(3, 0), false);
    note.select_cells(Cells::Row);
    assert_eq!(note.box_of_cells().unwrap().1, [2, 3]);
}

#[test]
fn a_colour_goes_only_to_the_cell_with_the_cursor() {
    let mut note = with_table();
    let filled = |note: &Typing| -> Vec<Option<Color>> {
        let cells = table(note).cells.iter();
        cells.map(|cell| cell.background).collect()
    };
    note.put_cursor(place(3, 0), false);
    note.color_cells(Some(GREY));
    assert_eq!(filled(&note), [None, None, Some(GREY), None]);
    // Selected letters inside it make no difference.
    note.select(place(2, 0), place(2, 1));
    note.color_cells(Some(GREY));
    note.put_cursor(place(3, 1), false);
    note.color_cells(None);
    assert_eq!(filled(&note), [None, Some(GREY), None, None]);
}

#[test]
fn rows_and_columns_change_places() {
    let mut note = with_table();
    assert!(!note.can_change_table(TableChange::MoveRowUp));
    note.change_table(TableChange::MoveRowDown);
    assert_eq!(cells(&note), ["c", "d", "a", "b"]);
    note.change_table(TableChange::MoveColumnRight);
    assert_eq!(cells(&note), ["d", "c", "b", "a"]);
    // The cursor stays in the cell it was in.
    note.write("x");
    assert_eq!(cells(&note), ["d", "c", "b", "xa"]);
    // Nothing goes over a head, or through joined cells.
    note.change_table(TableChange::Head);
    assert!(!note.can_change_table(TableChange::MoveRowUp));
    note.change_table(TableChange::Head);
    note.select_cells(Cells::Row);
    note.change_table(TableChange::Join);
    assert!(!note.can_change_table(TableChange::MoveColumnLeft));
    assert!(note.can_change_table(TableChange::MoveRowUp));
}

#[test]
fn a_table_gets_stripes_and_lines_of_a_colour() {
    let mut note = with_table();
    let filled = |note: &Typing| -> Vec<bool> {
        let cells = table(note).cells.iter();
        cells.map(|cell| cell.background.is_some()).collect()
    };
    note.change_table(TableChange::Stripes(GREY));
    assert_eq!(filled(&note), [false, false, true, true]);
    note.change_table(TableChange::Stripes(GREY));
    assert_eq!(filled(&note), [false; 4]);

    // The white a table starts with follows what is behind it.
    let of = |note: &Typing| {
        let again = Text::from_html(&note.text().to_html());
        let table = table(&Typing::new(again)).clone();
        (table.has_lines(), table.border_color())
    };
    assert_eq!(of(&note), (true, None));
    note.color_lines(Some(Color([200, 0, 0, 255])));
    // Still choosing: one step.
    note.color_lines(Some(GREY));
    assert_eq!(of(&note), (true, Some(GREY)));
    note.undo();
    assert_eq!(of(&note), (true, None));
    note.color_lines(None);
    assert!(!of(&note).0);
}

#[test]
fn tab_goes_through_the_cells_and_adds_a_row() {
    let mut note = with_table();
    for expected in ["b", "c", "d"] {
        assert!(note.next_cell(false));
        assert_eq!(note.selected_text().to_plain(), expected);
    }
    note.next_cell(false);
    write(&mut note, "e");
    assert_eq!(cells(&note), ["a", "b", "c", "d", "e", ""]);
    note.next_cell(true);
    assert_eq!(note.selected_text().to_plain(), "d");
}

#[test]
fn erasing_across_cells_keeps_the_table() {
    let mut note = with_table();
    note.select(place(0, 2), place(3, 1));
    note.erase_before(false);
    assert_eq!(cells(&note), ["", "", "", "d"]);
    assert!(note.text().to_plain().starts_with("ab\n"));
    // All of it goes when the selection reaches past it.
    let mut note = with_table();
    note.select_all();
    note.erase_after(false);
    assert_eq!(note.text().blocks.len(), 1);
}

#[test]
fn copied_cells_go_into_the_cells_of_another_table() {
    let mut note = with_table();
    let pasted = Text {
        blocks: vec![Block::Table(Table::from_tabs("1\t2\n3\t4").unwrap())],
    };
    note.put_cursor(place(4, 0), false);
    note.paste(&pasted, false);
    assert_eq!(cells(&note), ["a", "b", "", "c", "1", "2", "", "3", "4"]);
    // Outside, they are a table of their own.
    let mut note = typing("x");
    note.put_cursor(place(0, 1), false);
    note.paste(&pasted, false);
    assert_eq!(cells(&note), ["1", "2", "3", "4"]);
    assert_eq!(note.text().blocks.len(), 3);
}

#[test]
fn pasted_words_take_the_size_of_where_they_go() {
    let mut note = typing("large");
    note.select_all();
    note.restyle(|look| grow(look, 10.0));
    let points = note.look().points();
    note.put_cursor(place(0, 5), false);
    let web = "<p style='font-size:14px; background:#fff'>small <b>words</b></p>\
               <p style='font-size:14px'>more</p><p></p>";
    note.paste(&Text::from_html(web), false);
    assert_eq!(note.text().to_plain(), "largesmall words\nmore");
    for run in note.text().lines().flat_map(|line| &line.runs) {
        assert!((run.look.points() - points).abs() < 0.02, "{run:?}");
        assert!(run.look.background.is_none());
    }
    assert!(note.text().lines().next().unwrap().runs[1].look.is_bold());
}

#[test]
fn what_is_copied_from_a_note_comes_back_the_same() {
    let mut note = typing("");
    write(&mut note, "first\n- one\ntwo\n\nlast");
    note.select_all();
    let copy = note.selected_text();
    assert_eq!(&copy, note.text());
    note.select(place(1, 0), place(2, 3));
    let part = note.selected_text();
    let mut other = typing("");
    other.paste(&part, true);
    assert_eq!(other.text().to_readable(), part.to_readable());
    assert!(other.text().lines().all(|line| line.list.is_some()));
}

/// Presses keys at random: nothing may fail, the cursor must stay inside,
/// and undo must lead back to the start.
#[test]
fn any_order_of_changes_can_be_undone() {
    let mut seed = 12345_u64;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695);
        usize::try_from(seed >> 33).unwrap() % below
    };
    for _ in 0..60 {
        let mut note = with_table();
        let before = Text::plain("above", &Look::default());
        for _ in 0..60 {
            let lines = note.text().lines().count();
            match next(23) {
                0..=3 => note.write("a"),
                20 => note.select_cells([Cells::Row, Cells::Column, Cells::All][next(3)]),
                21 => note.color_cells([None, Some(GREY)][next(2)]),
                22 => note.color_lines([None, Some(GREY)][next(2)]),
                4 => note.enter(),
                5 => note.write_line_break(),
                6 => note.erase_before(next(2) == 0),
                7 => note.erase_after(next(2) == 0),
                8 => note.toggle_list(ListKind::Dash),
                18 => note.toggle_list(ListKind::Number),
                9 => note.toggle_list(ListKind::Task { is_done: false }),
                10 => note.toggle_task(next(lines)),
                11 => note.indent(next(2) == 0),
                12 => note.restyle(|look| look.set_bold(true)),
                13 => note.change_table(
                    [
                        TableChange::RowAbove,
                        TableChange::ColumnLeft,
                        TableChange::DeleteRow,
                        TableChange::DeleteColumn,
                        TableChange::Join,
                        TableChange::Split,
                        TableChange::Head,
                        TableChange::MoveRowUp,
                        TableChange::MoveRowDown,
                        TableChange::MoveColumnLeft,
                        TableChange::MoveColumnRight,
                        TableChange::EvenColumns,
                        TableChange::Stripes(GREY),
                    ][next(13)],
                ),
                14 => note.move_line(next(lines), next(lines)),
                15 => {
                    note.next_cell(next(2) == 0);
                }
                16 => {
                    let copy = note.selected_text();
                    note.put_cursor(place(next(lines), next(4)), false);
                    note.paste(&copy, true);
                }
                _ => note.put_cursor(place(next(lines), next(4)), next(2) == 0),
            }
            let line = note.text().lines().nth(note.cursor().line);
            assert!(line.is_some_and(|line| note.cursor().at <= line.len()));
            assert!(matches!(note.text().blocks.last(), Some(Block::Line(_))));
            laid(&note, Some(100.0));
        }
        let end = note.text().clone();
        let html = end.to_html();
        assert_eq!(Text::from_html(&html).to_plain(), end.to_plain(), "{html}");
        while note.undo() {}
        assert_eq!(note.text(), Typing::new(before.clone()).text());
        while note.redo() {}
        assert_eq!(note.text(), &end);
    }
}

#[test]
fn a_title_stays_one_line_and_never_becomes_a_list() {
    let mut title = typing("");
    for letter in "- one".chars() {
        title.write_in_line(&letter.to_string());
    }
    title.write_in_line(" two\r\nthree\nfour");
    assert_eq!(words(&title), "- one two three four");
    assert_eq!(title.text().blocks.len(), 1);
    assert!(title.text().lines().all(|line| line.list.is_none()));
    // The letters are one step, and what came at once another.
    assert!(title.undo());
    assert_eq!(words(&title), "- one");
    assert!(title.undo());
    assert_eq!(words(&title), "");
    assert!(!title.undo());
}

/// The paragraphs with a colour behind them, and the words that are
/// highlighted.
fn highlights(html: &str) -> (usize, String) {
    let text = Text::from_html(html);
    let behind = text.lines().filter(|line| line.background.is_some());
    let runs = text.lines().flat_map(|line| &line.runs);
    let words = runs.filter(|run| run.look.highlight().is_some());
    (behind.count(), words.map(|run| &run.text[..]).collect())
}

#[test]
fn highlighted_entries_stay_highlighted_words_when_opened_again() {
    let mut note = typing("");
    note.toggle_list(ListKind::Task { is_done: false });
    write(&mut note, "one\ntwo");
    note.select(place(0, 0), place(0, 3));
    note.highlight(Some(Color([230, 155, 34, 255])));
    let html = note.text().to_html();
    assert_eq!(highlights(&html), (0, "one".to_owned()));
    let mut again = Typing::new(Text::from_html(&html));
    again.select_all();
    again.highlight(None);
    assert_eq!(highlights(&again.text().to_html()), (0, String::new()));
}

#[test]
fn a_colour_behind_the_whole_line_can_be_taken_away() {
    // As earlier versions, and Blackboard, left it.
    let html = "<ul><li class=\"unchecked\" style=\" margin-left:20px; \
                background-color:#e69b22;\"><span style=\" color:#ffffff;\">one two</span></li></ul>";
    let note = || Typing::new(Text::from_html(html));
    assert_eq!(highlights(&note().text().to_html()).0, 1);

    let mut all = note();
    all.select_all();
    all.highlight(None);
    assert_eq!(highlights(&all.text().to_html()), (0, String::new()));
    assert!(all.undo());
    assert_eq!(all.text(), note().text());

    // From some words only: the others keep it.
    let mut some = note();
    some.select(place(0, 0), place(0, 4));
    some.highlight(None);
    assert_eq!(highlights(&some.text().to_html()), (0, "two".to_owned()));

    // With only the cursor in it.
    let mut none = note();
    none.put_cursor(place(0, 2), false);
    none.highlight(None);
    assert_eq!(highlights(&none.text().to_html()), (0, String::new()));
}
