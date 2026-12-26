use std::path::{Path, PathBuf};

use board_core::blk::{self, FileState, OpenError, SaveOptions};
use board_core::board::{Board, Color, LegendEntry, Page};
use board_core::edit::Editor;
use rusqlite::Connection;
use serde_json::Value;

use crate::{sample, sample_path};

/// A new file in the system's temporary folder, deleted at the end.
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let name = format!("boardcraft-test-{}-{name}", std::process::id());
        let file = Self(std::env::temp_dir().join(name));
        let _ = std::fs::remove_file(&file.0);
        file
    }

    fn sample_copy(name: &str) -> Self {
        let file = Self::new(name);
        std::fs::copy(sample_path(), &file.0).unwrap();
        file
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `amostra/sample-rows.json` lists every row of the sample.
#[test]
fn every_row_of_the_sample_is_read_as_it_is() {
    let rows = include_str!("../../../../amostra/sample-rows.json");
    let expected: Value = serde_json::from_str(rows).unwrap();
    let expected = expected["rows"].as_array().unwrap();
    let board = sample();
    assert_eq!(board.items.len(), expected.len());
    for row in expected {
        let item = board.item(row["id"].as_i64().unwrap()).unwrap();
        assert_eq!(Some(item.kind.as_str()), row["type"].as_str());
        let numbers = [
            ("x", item.position.x),
            ("y", item.position.y),
            ("z", item.z),
            ("scale", item.scale),
            ("rotation", item.rotation),
            ("flip", item.flip),
        ];
        for (column, value) in numbers {
            assert_eq!(Some(value), row[column].as_f64(), "{column} of {}", item.id);
        }
        assert_eq!(Value::Object(item.data.clone()), row["data"]);
        let size = item.picture.as_ref().map(|file| file.len() as u64);
        assert_eq!(size, row["sqlar"]["sz"].as_u64());
    }
}

#[test]
fn pages_and_what_is_on_them() {
    let board = sample();
    let names: Vec<&str> = board.pages.iter().map(|page| page.name.as_str()).collect();
    assert_eq!(names, ["Page 1", "Page 2"]);
    let on_second: Vec<i64> = board
        .items
        .values()
        .filter(|item| item.page == board.pages[1].id)
        .map(|item| item.id)
        .collect();
    assert_eq!(on_second, [17]);
}

/// Known types were once read by name, and the next save deleted the rest.
#[test]
fn elements_of_unknown_types_and_odd_rows_are_kept() {
    let file = TempFile::sample_copy("unknown.blk");
    Connection::open(&file.0)
        .unwrap()
        .execute_batch(
            r#"INSERT INTO items (id, type, data) VALUES (900, 'hologram', '{"depth": 3}');
               INSERT INTO items (id, type, data) VALUES (901, 'text', 'not json');
               INSERT INTO items (id, type, x, scale) VALUES (902, 'pixmap', NULL, NULL);
               INSERT INTO blackboard_item_sheets VALUES (900, 77);"#,
        )
        .unwrap();
    let board = blk::open(&file.0).unwrap();
    let find = |id| board.item(id).unwrap();
    assert_eq!(find(900).number("depth"), Some(3.0));
    assert_eq!(find(900).page, board.pages[0].id, "its page does not exist");
    assert!(find(901).data.is_empty());
    assert_eq!((find(902).position.x, find(902).scale), (0.0, 1.0));
}

#[test]
fn files_that_are_not_boards_are_refused() {
    let words = TempFile::new("words.blk");
    std::fs::write(&words.0, "just some words, long enough to be looked at").unwrap();
    assert!(matches!(blk::open(&words.0), Err(OpenError::NotABoard)));

    let other = TempFile::new("other.blk");
    Connection::open(&other.0)
        .unwrap()
        .execute_batch("CREATE TABLE recipes (name TEXT)")
        .unwrap();
    assert!(matches!(blk::open(&other.0), Err(OpenError::NotABoard)));

    let missing = TempFile::new("missing.blk");
    assert!(matches!(blk::open(&missing.0), Err(OpenError::File(_))));
    assert!(!missing.0.exists(), "opening must never create a file");
}

/// Every row of every table, as text, except what each save changes.
fn dump(path: &Path) -> Vec<String> {
    let file = Connection::open(path).unwrap();
    let list = |sql: &str| -> Vec<String> {
        let mut query = file.prepare(sql).unwrap();
        let rows = query.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let tables = list("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name");
    let mut all = Vec::new();
    for table in tables {
        let columns = list(&format!("SELECT name FROM pragma_table_info('{table}')"));
        let quoted: Vec<String> = columns
            .iter()
            .map(|name| format!("quote({name})"))
            .collect();
        let together = quoted.join(" || ',' || ");
        let rows = list(&format!("SELECT {together} FROM {table} ORDER BY 1"));
        all.extend(
            rows.into_iter()
                .map(|row| format!("{table}: {row}"))
                .filter(|row| !row.contains("'save_mark'") && !row.contains("'saved_by_app'")),
        );
    }
    all
}

fn save_over(path: &Path, board: &Board) -> FileState {
    let options = SaveOptions {
        source: Some(path.to_owned()),
        ..SaveOptions::default()
    };
    blk::save(path, board, &options).unwrap()
}

/// What this version does not know must come out of a save as it went in.
const UNKNOWN_THINGS: &str = r#"
    INSERT INTO items (id, type, data) VALUES (900, 'hologram', '{"depth": 3}');
    UPDATE items SET data = json_set(data, '$.from_the_future', json('{"a": [1, 2.5]}'))
        WHERE id = 5;
    INSERT INTO blackboard_meta VALUES ('future_setting', 'kept');
    CREATE TABLE future_table (words TEXT);
    INSERT INTO future_table VALUES ('kept too');
"#;

#[test]
fn saving_without_changes_changes_nothing() {
    let file = TempFile::sample_copy("same.blk");
    let sql = Connection::open(&file.0).unwrap();
    sql.execute_batch(UNKNOWN_THINGS).unwrap();
    drop(sql);
    let before = dump(&file.0);
    save_over(&file.0, &blk::open(&file.0).unwrap());
    let after = dump(&file.0);
    for row in &before {
        assert!(after.contains(row), "lost or changed: {row:.200}");
    }
    assert_eq!(before.len(), after.len());
}

#[test]
fn saving_writes_only_what_changed() {
    let file = TempFile::sample_copy("change.blk");
    let before = dump(&file.0);
    let mut editor = Editor::new(blk::open(&file.0).unwrap());
    editor.change("Move", |edit| {
        edit.update(5, |item| item.position.x = 1234.5);
        edit.remove(3);
        edit.update(17, |item| item.set("title", Some("new title".into())));
    });
    save_over(&file.0, editor.board());
    let after = dump(&file.0);
    let gone = before.iter().filter(|row| !after.contains(row)).count();
    // Two elements changed; one went with its picture.
    assert_eq!(gone, 4);
    let again = blk::open(&file.0).unwrap();
    assert_eq!(again.items, editor.board().items);
}

#[test]
fn saving_elsewhere_takes_the_unknown_along() {
    let source = TempFile::sample_copy("from.blk");
    let sql = Connection::open(&source.0).unwrap();
    sql.execute_batch(UNKNOWN_THINGS).unwrap();
    drop(sql);
    let untouched = std::fs::read(&source.0).unwrap();
    let target = TempFile::new("to.blk");
    let options = SaveOptions {
        source: Some(source.0.clone()),
        ..SaveOptions::default()
    };
    blk::save(&target.0, &blk::open(&source.0).unwrap(), &options).unwrap();
    assert!(dump(&source.0) == dump(&target.0));
    assert!(std::fs::read(&source.0).unwrap() == untouched);
}

/// The file it came from may be gone, or never have been: then the board in
/// memory has to be enough.
#[test]
fn the_small_picture_is_read_on_its_own() {
    let file = TempFile::new("thumbnail.bcraft");
    assert_eq!(blk::thumbnail(&file.0), None);
    let board = Board::default();
    let mut options = SaveOptions::default();
    blk::save(&file.0, &board, &options).unwrap();
    assert_eq!(blk::thumbnail(&file.0), None);
    options.thumbnail = Some("UE5H".to_owned());
    options.source = Some(file.0.clone());
    blk::save(&file.0, &board, &options).unwrap();
    assert_eq!(blk::thumbnail(&file.0).as_deref(), Some(&b"PNG"[..]));
    // Files that are not boards have none.
    assert_eq!(blk::thumbnail(Path::new("Cargo.toml")), None);
}

#[test]
fn a_board_can_be_saved_without_its_file() {
    let board = sample();
    let file = TempFile::new("alone.blk");
    blk::save(&file.0, &board, &SaveOptions::default()).unwrap();
    let again = blk::open(&file.0).unwrap();
    assert_eq!(again.items, board.items);
    assert_eq!(again.pages, board.pages);
}

#[test]
fn an_element_brought_back_after_a_save_keeps_its_id_and_picture() {
    let file = TempFile::sample_copy("undo.blk");
    let original = blk::open(&file.0).unwrap();
    let mut editor = Editor::new(original.clone());
    editor.change("Delete", |edit| edit.remove(2));
    save_over(&file.0, editor.board());
    editor.undo();
    save_over(&file.0, editor.board());
    assert_eq!(blk::open(&file.0).unwrap().items, original.items);
}

#[test]
fn replacing_a_file_leaves_nothing_of_the_other_version() {
    let file = TempFile::sample_copy("replace.blk");
    let mine = blk::open(&file.0).unwrap();
    let sql = Connection::open(&file.0).unwrap();
    // The other computer deleted a picture and put another under its id.
    sql.execute_batch(
        "UPDATE sqlar SET data = x'00', sz = 1 WHERE item_id = 2;
         INSERT INTO items (id, type, data) VALUES (50, 'text', '{}');",
    )
    .unwrap();
    drop(sql);
    let options = SaveOptions {
        source: Some(file.0.clone()),
        replace: true,
        ..SaveOptions::default()
    };
    blk::save(&file.0, &mine, &options).unwrap();
    assert_eq!(blk::open(&file.0).unwrap().items, mine.items);
}

#[test]
fn pages_and_legends_come_back() {
    let file = TempFile::sample_copy("pages.blk");
    let mut editor = Editor::new(blk::open(&file.0).unwrap());
    editor.change_pages(|board| {
        let mut page = Page::new(board.new_page_id(), "Ideas");
        page.color = Some(Color([1, 2, 3, 255]));
        page.legend = vec![LegendEntry {
            color: Color::WHITE,
            text: "done".to_owned(),
        }];
        page.extra.insert("future".to_owned(), 7.into());
        board.pages.insert(0, page);
        board.pages[1].legend = vec![LegendEntry {
            color: Color::BLACK,
            text: "to do".to_owned(),
        }];
        board.stamp_words = vec!["OK".to_owned()];
    });
    save_over(&file.0, editor.board());
    let again = blk::open(&file.0).unwrap();
    assert_eq!(again.pages, editor.board().pages);
    assert_eq!(again.current_page, editor.board().current_page);
    assert_eq!(again.stamp_words, ["OK"]);
    assert_eq!(again.items, editor.board().items);
}

#[test]
fn a_save_by_another_program_is_noticed() {
    let file = TempFile::sample_copy("noticed.blk");
    let mine = save_over(&file.0, &blk::open(&file.0).unwrap());
    let touched = Connection::open(&file.0).unwrap();
    touched
        .execute_batch("INSERT INTO blackboard_meta VALUES ('x', 'y')")
        .unwrap();
    drop(touched);
    let now = FileState::read(&file.0).unwrap();
    assert!(mine.is_same_save(&now), "only touched, not saved");
    save_over(&file.0, &blk::open(&file.0).unwrap());
    let now = FileState::read(&file.0).unwrap();
    assert!(!mine.is_same_save(&now));
}

#[test]
fn a_board_gets_the_ending_it_needs() {
    let named = |name: &str| blk::named_as_board(Path::new(name));
    assert_eq!(named("a/tampa v1.2"), Path::new("a/tampa v1.2.bcraft"));
    assert_eq!(named("a/Tampa.BLK"), Path::new("a/Tampa.BLK"));
    let converted = |name: &str| blk::converted_name(Path::new(name));
    assert_eq!(converted("v1.2.blk"), Path::new("v1.2.bcraft"));
    assert_eq!(converted("v1.2.bcraft"), Path::new("v1.2.blk"));
}

/// Going on in another file must not lose what this version cannot read.
#[test]
fn saving_as_the_other_kind_keeps_everything() {
    let old = TempFile::sample_copy("as.blk");
    let new = TempFile::new("as.bcraft");
    Connection::open(&old.0)
        .unwrap()
        .execute_batch(
            "INSERT INTO items (id, type, x, y, data) VALUES (900, 'hologram', 1, 2, '{\"a\":1}');
             INSERT INTO blackboard_meta VALUES ('from the future', 'kept');",
        )
        .unwrap();
    let board = blk::open(&old.0).unwrap();
    let options = SaveOptions {
        source: Some(old.0.clone()),
        ..SaveOptions::default()
    };
    blk::save(&new.0, &board, &options).unwrap();
    let ask = |question: &str| -> i64 {
        let file = Connection::open(&new.0).unwrap();
        file.query_row(question, [], |row| row.get(0)).unwrap()
    };
    assert_eq!(ask("SELECT count(*) FROM items WHERE type = 'hologram'"), 1);
    let meta = "SELECT count(*) FROM blackboard_meta WHERE key = 'from the future'";
    assert_eq!(ask(meta), 1);
    // What makes Blackboard take it for its own.
    assert_eq!(ask("PRAGMA application_id"), 2_060_242_126);
    assert_eq!(ask("PRAGMA user_version"), 2);
}
