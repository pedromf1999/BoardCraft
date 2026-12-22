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
