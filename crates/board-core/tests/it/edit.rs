use board_core::board::Item;
use board_core::edit::Editor;

use crate::sample;

#[test]
fn undo_returns_exactly_and_redo_goes_again() {
    let original = sample();
    let mut editor = Editor::new(original.clone());
    editor.select(vec![5]);
    let mut after = Vec::new();
    for step in 0..5 {
        editor.change("Change", |edit| {
            edit.update(5, |item| {
                item.position.x += 0.1;
                item.scale *= 1.1;
                item.rotation += 33.3;
            });
            if step == 2 {
                edit.remove(2);
            }
            let id = edit.add(Item::new("text"));
            edit.select(vec![id]);
        });
        after.push((editor.board().items.clone(), editor.selection().to_vec()));
    }
    while editor.undo().is_some() {}
    assert_eq!(editor.board().items, original.items);
    assert_eq!(editor.selection(), [5]);
    for (items, selection) in after {
        assert!(editor.redo().is_some());
        assert_eq!(editor.board().items, items);
        assert_eq!(editor.selection(), selection);
    }
    assert!(editor.redo().is_none());
}

#[test]
fn a_drag_is_one_step_and_starts_from_the_beginning_each_time() {
    let mut editor = Editor::new(sample());
    let start = editor.board().item(5).unwrap().position.x;
    for by in [1.0, 7.0, 3.0] {
        editor.live("Move", |edit| edit.update(5, |item| item.position.x += by));
    }
    editor.finish();
    assert_eq!(editor.board().item(5).unwrap().position.x, start + 3.0);
    assert_eq!(editor.undo(), Some("Move"));
    assert_eq!(editor.board().item(5).unwrap().position.x, start);
    assert_eq!(editor.undo(), None);
}

#[test]
fn what_changes_nothing_is_not_a_step() {
    let mut editor = Editor::new(sample());
    editor.change("Nothing", |edit| edit.update(5, |_| {}));
    assert_eq!(editor.undo(), None);
    assert!(!editor.has_unsaved_changes());
}

#[test]
fn each_page_has_its_own_undo() {
    let mut editor = Editor::new(sample());
    editor.change("First", |edit| edit.remove(5));
    editor.show_page(1);
    assert_eq!(editor.undo(), None);
    editor.change("Second", |edit| edit.remove(17));
    editor.show_page(0);
    assert_eq!(editor.undo(), Some("First"));
    assert!(editor.board().item(17).is_none());
}

#[test]
fn undoing_back_to_the_saved_board_leaves_nothing_to_save() {
    let mut editor = Editor::new(sample());
    let mv = |editor: &mut Editor| {
        editor.change("Move", |edit| edit.update(5, |item| item.position.x += 1.0));
    };
    mv(&mut editor);
    editor.mark_saved();
    assert!(!editor.has_unsaved_changes());
    mv(&mut editor);
    assert!(editor.has_unsaved_changes());
    editor.undo();
    assert!(!editor.has_unsaved_changes());
    editor.undo();
    assert!(editor.has_unsaved_changes());
}

#[test]
fn a_forgotten_step_does_not_come_back() {
    let mut editor = Editor::new(sample());
    let before = editor.board().items.clone();
    editor.change("Delete", |edit| edit.remove(3));
    editor.forget_last();
    assert_eq!(editor.board().items, before);
    assert_eq!(editor.redo(), None);
}

/// The sample with an element of each page moved.
fn with_moved(editor: &Editor, ids: &[i64]) -> board_core::board::Board {
    let mut made = Editor::new(editor.board().clone());
    for id in ids {
        let page = made.board().item(*id).unwrap().page;
        let pages = &made.board().pages;
        let at = pages.iter().position(|other| other.id == page).unwrap();
        made.show_page(at);
        made.change("Move", |edit| {
            edit.update(*id, |item| item.position.x += 9.0)
        });
    }
    made.board().clone()
}

#[test]
fn what_was_taken_over_goes_back_on_every_page_at_once() {
    let mut editor = Editor::new(sample());
    let before = editor.board().items.clone();
    let pages: Vec<i64> = editor.board().pages.iter().map(|page| page.id).collect();
    editor.select(vec![5]);

    editor.take_over("AI", with_moved(&editor, &[17]));
    let after_one = editor.board().items.clone();
    editor.take_over("AI", with_moved(&editor, &[5, 17]));
    assert_eq!(editor.pages_with_unsaved("AI"), pages[..2]);
    assert_eq!(editor.pages_of_last("AI"), pages[..2]);

    // The last one on both pages, from the first of them.
    assert_eq!(editor.undo_last("AI"), Ok(()));
    assert_eq!(editor.board().items, after_one);
    assert_eq!((editor.page(), editor.selection()), (0, &[5][..]));
    // Then the one before it, on the page that is not in view.
    assert_eq!(editor.pages_of_last("AI"), [pages[1]]);
    assert_eq!(editor.undo_last("AI"), Ok(()));
    assert_eq!(editor.board().items, before);
    assert!(editor.pages_with_unsaved("AI").is_empty());
    assert!(!editor.has_unsaved_changes());
}

#[test]
fn what_was_taken_over_stays_while_something_was_done_after_it() {
    let mut editor = Editor::new(sample());
    let second = editor.board().pages[1].id;
    editor.take_over("AI", with_moved(&editor, &[5, 17]));
    editor.show_page(1);
    editor.change("Delete", |edit| edit.remove(17));
    let before = editor.board().items.clone();
    assert_eq!(editor.undo_last("AI"), Err(vec![second]));
    assert_eq!(editor.board().items, before);
    editor.undo();
    assert_eq!(editor.undo_last("AI"), Ok(()));
    assert!(!editor.has_unsaved_changes());

    // What is in the file is not offered any more.
    editor.take_over("AI", with_moved(&editor, &[5]));
    editor.mark_saved();
    assert!(editor.pages_of_last("AI").is_empty());
}
