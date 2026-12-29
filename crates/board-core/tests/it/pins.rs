use board_core::board::Item;
use board_core::clip::Clip;
use board_core::edit::Editor;
use board_core::geom::{Point, Rect, Transform};
use board_core::pins::{Room, arrange, dropped, pin, pinned, scale, set_order, unpin};
use board_core::scene::{Look, Looks, Scene};
use serde_json::json;

use crate::{EvenLetters, sample};

type Pin = (i64, Option<i64>, (f64, f64));

#[test]
fn pins_go_under_each_other_or_beside_one() {
    let pins: [Pin; 3] = [
        (1, None, (100.0, 40.0)),
        (2, Some(1), (50.0, 30.0)),
        (3, None, (80.0, 20.0)),
    ];
    let places = arrange(&pins, 1000.0);
    assert_eq!(places[1].top, places[0].top);
    assert!(places[1].left > places[0].right);
    assert!(places[2].top > places[0].bottom);
    assert_eq!(places[2].left, places[0].left);
}

/// The buttons are at the right, so nothing may end outside the window.
#[test]
fn a_pin_with_no_room_beside_another_goes_under_it() {
    let pins: [Pin; 2] = [(1, None, (100.0, 40.0)), (2, Some(1), (50.0, 30.0))];
    let places = arrange(&pins, 120.0);
    assert_eq!(places[1].left, 0.0);
    assert!(places[1].top > places[0].bottom);
}

#[test]
fn a_long_line_does_not_make_a_pinned_note_wider_than_its_limit() {
    let text = "Words of a task that goes on and on ".repeat(8);
    let mut board = sample();
    let note = |id, width: Option<f64>, title: &str| {
        let data = json!({"text": text, "title": title, "text_width": width,
            "pin": {"order": id, "after": null, "minimized": false}});
        Item {
            id,
            page: board.pages[0].id,
            data: data.as_object().unwrap().clone(),
            ..Item::new("text")
        }
    };
    let notes = [
        note(901, None, ""),
        note(902, None, &text),
        note(903, Some(4000.0), ""),
        note(904, Some(100.0), ""),
    ];
    let page = board.pages[0].id;
    for note in notes {
        board.items.insert(note.id, note.into());
    }
    let mut looks = Looks::default();
    let mut widths = |width: Option<f64>| {
        let points = 14.0;
        looks.pins = width.map(|width| Room { points, width });
        let scene = Scene::build(&board, page, &mut EvenLetters, &mut looks);
        [901, 902, 903, 904].map(|id| {
            let node = scene.pinned.iter().find(|node| node.id == id).unwrap();
            let Look::Note { text, .. } = &*node.look else {
                panic!("a note")
            };
            let item = board.item(id).unwrap();
            node.bounds.width() * scale(item, Some(text), &node.bounds, points)
        })
    };
    let free = widths(None);
    let limited = widths(Some(5000.0));
    assert!(free[..3].iter().all(|width| *width > 1000.0));
    for width in &limited[..3] {
        assert!((width - 420.0).abs() < 1e-6, "{width}");
    }
    // One that was made narrower stays as it was.
    assert_eq!(limited[3], free[3]);
    let in_small_window = widths(Some(300.0));
    assert!((in_small_window[0] - 300.0).abs() < 1e-6);
}

#[test]
fn a_dropped_pin_goes_where_it_was_dropped() {
    let pins: [Pin; 3] = [
        (1, None, (100.0, 40.0)),
        (2, None, (100.0, 40.0)),
        (3, None, (100.0, 40.0)),
    ];
    let places = arrange(&pins, 1000.0);
    let order = |at: Point| -> Vec<i64> {
        dropped(&pins, 3, at, 1000.0)
            .iter()
            .map(|(id, _)| *id)
            .collect()
    };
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

#[test]
fn the_copy_of_a_pin_goes_where_it_is_pasted() {
    let mut editor = Editor::new(sample());
    let id = pinned(editor.board(), editor.page_id())[0];
    let scene_of = |editor: &Editor| Scene::new(editor.board(), editor.page_id(), &mut EvenLetters);
    let clip = Clip::copy(editor.board(), &scene_of(&editor), &[id]);
    let at = Point::new(5000.0, -3000.0);
    let new = editor.change("Paste", |edit| clip.paste(edit, Some(at), None));
    let middle = scene_of(&editor).bounds_of(new[0]).unwrap().center();
    assert!((middle.x - at.x).abs() < 1.0 && (middle.y - at.y).abs() < 1.0);
}

#[test]
fn stamps_go_with_what_is_pinned() {
    let mut editor = Editor::new(sample());
    let mut stamp = Item::new("stamp");
    stamp.set("kind", Some("check".into()));
    stamp.position = Point::new(3.0, 4.0);
    stamp.set_parent(Some(5));
    let stamp = editor.change("Stamp", |edit| edit.add(stamp));
    let scene_of = |editor: &Editor| Scene::new(editor.board(), editor.page_id(), &mut EvenLetters);
    let before = scene_of(&editor);
    assert!(before.node(stamp).is_some() && before.pin_stamps.is_empty());

    editor.change("Pin", |edit| pin(edit, &[5]));
    let pinned = scene_of(&editor);
    assert!(pinned.node(stamp).is_none());
    let on_pin: Vec<_> = pinned
        .pin_stamps
        .iter()
        .map(|node| (node.id, node.parent))
        .collect();
    assert_eq!(on_pin, [(stamp, Some(5))]);
    let pin = Transform::of_element(Point::new(100.0, 50.0), 2.0, 30.0, 1.0, (1.0, 1.0));
    let place = pinned.pin_stamps[0].on_pin(&pin);
    assert_eq!((place.b, place.c), (0.0, 0.0), "a stamp is never turned");
    assert_eq!(
        place.apply(Point::default()),
        pin.apply(Point::new(3.0, 4.0))
    );
}
