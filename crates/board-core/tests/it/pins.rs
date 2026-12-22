use board_core::edit::Editor;
use board_core::geom::{Point, Rect};
use board_core::pins::{arrange, dropped, pin, pinned, set_order, unpin};

use crate::sample;

type Pin = (i64, Option<i64>, (f64, f64));

#[test]
fn pins_go_under_each_other_or_beside_one() {
    let pins: [Pin; 3] = [
        (1, None, (100.0, 40.0)),
        (2, Some(1), (50.0, 30.0)),
        (3, None, (80.0, 20.0)),
    ];
    let places = arrange(&pins);
    assert_eq!(places[1].top, places[0].top);
    assert!(places[1].left > places[0].right);
    assert!(places[2].top > places[0].bottom);
    assert_eq!(places[2].left, places[0].left);
}

#[test]
fn a_dropped_pin_goes_where_it_was_dropped() {
    let pins: [Pin; 3] = [
        (1, None, (100.0, 40.0)),
        (2, None, (100.0, 40.0)),
        (3, None, (100.0, 40.0)),
    ];
    let places = arrange(&pins);
    let order =
        |at: Point| -> Vec<i64> { dropped(&pins, 3, at).iter().map(|(id, _)| *id).collect() };
    assert_eq!(order(Point::new(50.0, places[0].top + 1.0)), [3, 1, 2]);
    assert_eq!(order(Point::new(50.0, places[2].bottom + 500.0)), [1, 2, 3]);
}

#[test]
fn pinning_can_be_undone_exactly() {
    let mut editor = Editor::new(sample());
    let before = editor.board().clone();
    let page = editor.page_id();
    assert_eq!(pinned(editor.board(), page), [12]);
    editor.change("Pin", |edit| pin(edit, &[5, 2]));
    assert_eq!(pinned(editor.board(), page), [12, 5, 2]);
    editor.change("Order", |edit| {
        set_order(edit, &[(2, None), (12, None), (5, Some(12))])
    });
    assert_eq!(pinned(editor.board(), page), [2, 12, 5]);
    editor.change("Unpin", |edit| {
        let bounds = Rect::new(0.0, 0.0, 10.0, 10.0);
        unpin(edit, 12, &bounds, Point::new(500.0, 500.0), None);
    });
    assert_eq!(pinned(editor.board(), page), [2, 5]);
    assert!(!editor.board().item(12).unwrap().is_pinned());
    for _ in 0..3 {
        editor.undo();
    }
    assert_eq!(editor.board().items, before.items);
}
