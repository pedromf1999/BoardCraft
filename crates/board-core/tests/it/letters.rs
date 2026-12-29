use board_core::board::{Board, Item};
use board_core::edit::Editor;
use board_core::geom::Point;
use board_core::ops;
use board_core::scene::{Look, Scene};
use serde_json::json;

use crate::{EvenLetters, board_of, sample};

/// How high the letters of notes and captions are on the board, and half of
/// how high those of titles are.
fn heights(board: &Board) -> Vec<(i64, f64)> {
    let mut all = Vec::new();
    for page in &board.pages {
        let scene = Scene::new(board, page.id, &mut EvenLetters);
        for node in &scene.nodes {
            let scale = node.to_board.scale();
            if let Look::Note { body, .. } = &*node.look {
                let runs = body.rows.iter().flat_map(|row| &row.pieces);
                all.extend(runs.map(|run| (node.id, run.font.em * scale)));
            }
            if let Some(band) = node.look.band() {
                let is_caption = matches!(&*node.look, Look::Picture(_));
                let part = if is_caption { 1.0 } else { 0.5 };
                let runs = band.words.rows.iter().flat_map(|row| &row.pieces);
                all.extend(runs.map(|run| (node.id, run.font.em * scale * part)));
            }
        }
    }
    all
}

fn all_are(board: &Board, points: f64) {
    let heights = heights(board);
    assert!(!heights.is_empty());
    for (id, height) in heights {
        let wanted = points * 96.0 / 72.0;
        assert!((height / wanted - 1.0).abs() < 1e-6, "{id}: {height}");
    }
}

/// A group twice as large, with a note of large letters and a title in it,
/// and a picture with a caption that is far larger.
fn mixed() -> Board {
    let item = |id: i64, kind: &str, scale: f64, data: serde_json::Value| Item {
        id,
        page: 1,
        scale,
        data: data.as_object().unwrap().clone().into_iter().collect(),
        ..Item::new(kind)
    };
    let html = "<p>one <span style=\"font-size:30pt\">large</span></p>";
    board_of(vec![
        item(1, "group", 2.0, json!({ "title": "A group" })),
        item(
            2,
            "text",
            3.0,
            json!({ "text": "one large", "html": html, "title": "A title",
                    "title_size": 20.0, "parent_group": 1 }),
        ),
        item(3, "text", 0.25, json!({ "text": "small" })),
    ])
}

#[test]
fn all_letters_get_one_size_and_their_own_back() {
    for before in [sample(), mixed()] {
        let mut board = before.clone();
        board.set_text_size(Some(24.0));
        all_are(&board, 24.0);
        board.set_text_size(Some(7.0));
        all_are(&board, 7.0);
        board.set_text_size(None);
        assert_eq!(board.items, before.items);
    }
}

#[test]
fn no_change_makes_letters_larger() {
    let mut editor = Editor::new(mixed());
    editor.change_pages(|board| board.set_text_size(Some(12.0)));
    editor.change("Resize", |edit| {
        ops::scale_around(edit, &[1, 3], Point::default(), 5.0);
    });
    all_are(editor.board(), 12.0);
    let scene = Scene::new(editor.board(), 1, &mut EvenLetters);
    editor.change("Ungroup", |edit| ops::ungroup(edit, &scene, &[1]));
    all_are(editor.board(), 12.0);
    let new = editor.change("New Note", |edit| {
        let mut note = ops::new_note(board_core::board::Color::BLACK);
        note.scale = 40.0;
        note.set("text", Some("new".into()));
        edit.add(note)
    });
    all_are(editor.board(), 12.0);
    editor.undo();
    editor.undo();
    all_are(editor.board(), 12.0);
    editor.redo();
    editor.redo();
    all_are(editor.board(), 12.0);

    // A note made with the size keeps it, and the others get their own.
    editor.change_pages(|board| board.set_text_size(None));
    let size = |id| editor.board().size_of_note(id);
    assert!((size(new) - 12.0).abs() < 1e-9);
    assert!((size(3) - 0.25 * 9.0).abs() < 1e-9);
}

#[test]
fn steps_from_before_the_size_do_not_bring_it_back() {
    let mut editor = Editor::new(mixed());
    editor.change_pages(|board| board.set_text_size(Some(12.0)));
    editor.change("Move", |edit| {
        ops::move_by(edit, &[3], Point::new(10.0, 0.0));
    });
    editor.change_pages(|board| board.set_text_size(None));
    editor.undo();
    assert_eq!(editor.board().items, mixed().items);
}
