use board_core::board::{Board, Color, Item};
use board_core::clip::Clip;
use board_core::edit::Editor;
use board_core::geom::{Point, Rect, Transform};
use board_core::ops::{self, Arrangement, Handle, Match};
use board_core::scene::{Look, Scene};

use crate::{EvenLetters, sample};

fn scene(editor: &Editor) -> Scene {
    Scene::new(editor.board(), editor.page_id(), &mut EvenLetters)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()))
}

fn same_place(a: &Transform, b: &Transform) -> bool {
    [
        (a.a, b.a),
        (a.b, b.b),
        (a.c, b.c),
        (a.d, b.d),
        (a.x0, b.x0),
        (a.y0, b.y0),
    ]
    .iter()
    .all(|(a, b)| close(*a, *b))
}

/// Turns, mirrors and moves the sample's inner group (13), which holds a
/// picture and a note (15 and 16), so that nothing is straight.
fn twisted() -> Editor {
    let mut editor = Editor::new(sample());
    editor.change("Twist", |edit| {
        edit.update(13, |item| {
            item.rotation = 33.0;
            item.flip = -1.0;
            item.scale = 0.37;
            item.position = Point::new(123.4, -56.7);
        });
        edit.update(15, |item| item.rotation = 71.0);
    });
    editor
}

fn places(board: &Board, ids: &[i64]) -> Vec<Transform> {
    ids.iter().map(|id| board.to_board(*id)).collect()
}

#[test]
fn ungrouping_leaves_everything_where_it_is_seen() {
    let mut editor = twisted();
    let before = places(editor.board(), &[15, 16]);
    let seen = scene(&editor);
    editor.change("Ungroup", |edit| ops::ungroup(edit, &seen, &[13]));
    assert!(editor.board().item(13).is_none());
    let mut selected = editor.selection().to_vec();
    selected.sort_unstable();
    assert_eq!(selected, [15, 16]);
    for (id, before) in [15, 16].into_iter().zip(&before) {
        assert_eq!(editor.board().holder(id), Some(1));
        assert!(same_place(&editor.board().to_board(id), before));
    }
}

#[test]
fn grouping_never_takes_anything_out_of_its_group() {
    let mut editor = twisted();
    // 15 is in 13, which is in 1 with 14; 5 is on the board.
    let ids = [5, 14, 15, 16];
    let before = places(editor.board(), &ids);
    let within = editor
        .change("Group", |edit| ops::group(edit, &[14, 15]))
        .unwrap();
    assert_eq!(editor.board().holder(within), Some(1));
    assert_eq!(editor.board().held_by(within), [13, 14]);
    let across = editor
        .change("Group", |edit| ops::group(edit, &[5, 15]))
        .unwrap();
    assert_eq!(editor.board().held_by(across), [1, 5]);
    for (now, before) in places(editor.board(), &ids).iter().zip(&before) {
        assert!(same_place(now, before));
    }
}

#[test]
fn putting_in_and_taking_out_of_a_turned_group() {
    let mut editor = twisted();
    let before = editor.board().to_board(5);
    editor.change("Put in", |edit| ops::put_in(edit, &[5], Some(13)));
    assert_eq!(editor.board().holder(5), Some(13));
    assert!(same_place(&editor.board().to_board(5), &before));
    editor.change("Take out", |edit| ops::put_in(edit, &[5], None));
    assert!(same_place(&editor.board().to_board(5), &before));
    // A group never goes into itself.
    editor.change("Wrong", |edit| ops::put_in(edit, &[1], Some(13)));
    assert_eq!(editor.board().holder(1), None);
}

#[test]
fn a_group_without_contents_goes_away() {
    let mut editor = Editor::new(sample());
    let seen = scene(&editor);
    editor.change("Delete", |edit| ops::delete(edit, &seen, &[15, 16]));
    assert!(editor.board().item(13).is_none());
    assert!(editor.board().item(1).is_some(), "14 is still in it");
    editor.undo();
    assert_eq!(editor.board().items, sample().items);
}

#[test]
fn a_line_stays_where_it_was_when_its_ends_are_deleted() {
    let mut editor = Editor::new(sample());
    let ends = |editor: &Editor| {
        let scene = scene(editor);
        let node = scene.node(7).unwrap();
        let Look::Stroke { points, .. } = &*node.look else {
            panic!("a line")
        };
        [points[0], points[1]].map(|p| node.to_board.apply(p))
    };
    let before = ends(&editor);
    let seen = scene(&editor);
    editor.change("Delete", |edit| ops::delete(edit, &seen, &[2, 5]));
    for (now, before) in ends(&editor).iter().zip(before) {
        assert!(close(now.x, before.x) && close(now.y, before.y));
    }
    assert!(!editor.board().item(7).unwrap().data.contains_key("ends"));
}

#[test]
fn moving_inside_a_turned_group_goes_where_the_mouse_goes() {
    let mut editor = twisted();
    let before = editor.board().to_board(15);
    editor.change("Move", |edit| {
        ops::move_by(edit, &[15], Point::new(100.0, -40.0));
    });
    let after = editor.board().to_board(15);
    assert!(close(after.x0, before.x0 + 100.0) && close(after.y0, before.y0 - 40.0));
}

#[test]
fn transforms_come_apart_into_the_same_place() {
    let mut editor = twisted();
    for (degrees, factor) in [(17.0, 1.7), (90.0, 0.1), (250.0, 3.0)] {
        let center = Point::new(500.0, 300.0);
        let around = Transform::of_element(Point::default(), factor, degrees, 1.0, (1.0, 1.0));
        let before = editor.board().to_board(15);
        editor.change("Turn", |edit| {
            ops::rotate_around(edit, &[15], center, degrees);
            ops::scale_around(edit, &[15], center, factor);
        });
        let moved = |t: Transform, x: f64, y: f64| Transform {
            x0: t.x0 + x,
            y0: t.y0 + y,
            ..t
        };
        let expected = moved(
            moved(before, -center.x, -center.y).then(&around),
            center.x,
            center.y,
        );
        assert!(same_place(&editor.board().to_board(15), &expected));
    }
}

#[test]
fn flipping_twice_is_back_where_it_was() {
    let mut editor = twisted();
    let before = places(editor.board(), &[3, 13]);
    for _ in 0..2 {
        let seen = scene(&editor);
        editor.change("Flip", |edit| ops::flip(edit, &seen, &[3, 13], true));
    }
    for (now, before) in places(editor.board(), &[3, 13]).iter().zip(&before) {
        assert!(same_place(now, before));
    }
}

#[test]
fn dragging_a_side_leaves_the_other_where_it_is() {
    for (id, handle) in [
        (2, Handle { x: -1, y: 0 }),
        (2, Handle { x: 0, y: 1 }),
        (5, Handle { x: -1, y: 0 }),
        (5, Handle { x: 1, y: 0 }),
    ] {
        let mut editor = Editor::new(sample());
        let edge = |editor: &Editor, handle: Handle| {
            let scene = scene(editor);
            let node = scene.node(id).unwrap();
            node.to_board.apply(handle.on(&node.look.body().unwrap()))
        };
        // A note gets longer, so of its side only x stays.
        let still = |p: Point| if handle.x == 0 { p.y } else { p.x };
        let (fixed, dragged) = (edge(&editor, handle.opposite()), edge(&editor, handle));
        let seen = scene(&editor);
        editor.change("Stretch", |edit| {
            ops::drag_side(edit, &seen, id, handle, 1.5);
        });
        assert!(close(still(edge(&editor, handle.opposite())), still(fixed)));
        let expected = still(fixed) + (still(dragged) - still(fixed)) * 1.5;
        assert!(close(still(edge(&editor, handle)), expected));
    }
}

#[test]
fn copies_look_the_same_and_hold_on_to_each_other() {
    let mut editor = twisted();
    let seen = scene(&editor);
    let clip = Clip::copy(editor.board(), &seen, &[15, 2, 5, 7]);
    let before = editor.board().to_board(15);
    let added = editor.change("Paste", |edit| clip.paste(edit, None, None));
    assert_eq!(added.len(), 4);
    let board = editor.board();
    let copy_of = |id: i64| {
        let original = board.item(id).unwrap();
        *added
            .iter()
            .find(|copy| {
                let copy = board.item(**copy).unwrap();
                ["crop", "html", "points"]
                    .iter()
                    .all(|key| copy.data.get(*key) == original.data.get(*key))
            })
            .unwrap()
    };
    let copy = copy_of(15);
    assert_eq!(board.holder(copy), None);
    assert!(same_place(&board.to_board(copy), &before));
    let ends = &board.item(copy_of(7)).unwrap().data["ends"];
    assert_eq!(ends["start"]["item"], copy_of(2));
    assert_eq!(ends["end"]["item"], copy_of(5));

    let at = Point::new(-5000.0, 700.0);
    let added = editor.change("Paste", |edit| clip.paste(edit, Some(at), Some(13)));
    let bounds = scene(&editor).bounds_of_all(&added).unwrap();
    assert!(close(bounds.center().x, at.x) && close(bounds.center().y, at.y));
}

#[test]
fn arranged_boxes_never_overlap() {
    let sizes: Vec<(f64, f64)> = (1..40)
        .map(|n| {
            let n = f64::from(n);
            ((n * 37.0) % 90.0 + 10.0, (n * 53.0) % 70.0 + 5.0)
        })
        .collect();
    for scale in [1.0, 1e9] {
        for how in [
            Arrangement::Optimal,
            Arrangement::Row,
            Arrangement::Column,
            Arrangement::Grid,
        ] {
            let sizes: Vec<_> = sizes.iter().map(|(w, h)| (w * scale, h * scale)).collect();
            let boxes: Vec<Rect> = ops::arranged(&sizes, how, 4.0 * scale)
                .iter()
                .zip(&sizes)
                .map(|(at, (w, h))| Rect::from_size(at.x, at.y, *w, *h).grown(1.9 * scale))
                .collect();
            for (at, a) in boxes.iter().enumerate() {
                for b in &boxes[at + 1..] {
                    assert!(a.intersect(*b).is_none(), "{how:?}: {a:?} {b:?}");
                }
            }
        }
    }
}

#[test]
fn equal_heights_are_equal() {
    let mut editor = Editor::new(sample());
    let seen = scene(&editor);
    editor.change("Match", |edit| {
        ops::make_equal(edit, &seen, &[2, 3, 6], Match::Height);
    });
    let seen = scene(&editor);
    let heights = [2, 3, 6].map(|id| seen.bounds_of(id).unwrap().height());
    assert!(close(heights[0], heights[1]) && close(heights[1], heights[2]));
}

#[test]
fn raising_and_lowering_keep_the_order_among_themselves() {
    let mut editor = Editor::new(sample());
    editor.change("Raise", |edit| ops::raise(edit, &[2, 5], true));
    let order = |editor: &Editor| -> Vec<i64> {
        scene(editor)
            .nodes
            .iter()
            .filter(|node| node.parent.is_none())
            .map(|node| node.id)
            .collect()
    };
    let raised = order(&editor);
    assert_eq!(raised[raised.len() - 2..], [2, 5]);
    editor.change("Lower", |edit| ops::raise(edit, &[2, 5], false));
    assert_eq!(order(&editor)[..2], [2, 5]);
}

#[test]
fn a_box_near_another_touches_it_and_lines_up() {
    let other = Rect::from_size(0.0, 0.0, 100.0, 100.0);
    let moving = Rect::from_size(106.0, 4.0, 50.0, 30.0);
    let (by, lines) = ops::snap_to_boxes(&moving, &[other], 10.0);
    assert_eq!(by, Point::new(-6.0, -4.0));
    assert_eq!(lines.len(), 2);
    let far = Rect::from_size(200.0, 4.0, 50.0, 30.0);
    assert_eq!(ops::snap_to_boxes(&far, &[other], 10.0).0, Point::default());
}

#[test]
fn a_note_stays_readable_when_its_box_changes() {
    use board_core::scene::text_of;

    // As Blackboard writes a note: its white looks as if it was chosen.
    let html = "<p><span style=\" color:#ffffff;\">white </span>\
                <span style=\" color:#c80000;\">red</span></p>";
    let mut note = Item::new("text");
    note.set("box_color", Some(Color::BLACK.to_json()));
    note.set("html", Some(html.into()));
    let colors = |note: &Item| -> Vec<Option<Color>> {
        let text = text_of(note);
        let runs = text.lines().flat_map(|line| &line.runs);
        runs.map(|run| run.look.color).collect()
    };
    let red = Some(Color([200, 0, 0, 255]));

    // As dark as before: nothing to do.
    ops::set_value(&mut note, "box_color", Color([25, 91, 166, 255]).to_json());
    assert_eq!(note.text("html"), html);
    ops::set_value(&mut note, "box_color", Color([242, 98, 31, 255]).to_json());
    assert_eq!(colors(&note), [None, red]);
    ops::set_value(&mut note, "box_color", Color::BLACK.to_json());
    assert_eq!(colors(&note), [None, red]);
}

#[test]
fn a_copy_of_a_page_has_everything_and_shares_nothing() {
    let mut board = sample();
    let before = board.clone();
    let (first, count) = (board.pages[0].id, board.pages.len());
    let at = board_core::clip::copy_page(&mut board, 0).unwrap();
    let again = board_core::clip::copy_page(&mut board, 0).unwrap();
    assert_eq!((at, again, board.pages.len()), (1, 1, count + 2));
    let names: Vec<&str> = board.pages.iter().map(|page| &page.name[..]).collect();
    assert_eq!(names[..3], ["Page 1", "Page 1 (3)", "Page 1 (2)"]);

    let copy = board.pages[1].id;
    let of = |page: i64| board.items.values().filter(move |item| item.page == page);
    assert_eq!(of(first).count(), of(copy).count());
    let on_copy = |id: i64| board.item(id).is_some_and(|item| item.page == copy);
    for (old, new) in of(first).zip(of(copy)) {
        assert_eq!(**old, *before.item(old.id).unwrap());
        assert_eq!(
            (&old.kind, old.position, old.z),
            (&new.kind, new.position, new.z)
        );
        assert_eq!(old.parent().is_some(), new.parent().is_some());
        assert!(new.parent().is_none_or(on_copy));
        for end in ["start", "end"] {
            let held = |item: &Item| item.data.get("ends")?.get(end)?["item"].as_i64();
            assert_eq!(held(old).is_some(), held(new).is_some());
            assert!(held(new).is_none_or(on_copy));
        }
        let after = |item: &Item| item.data.get("pin")?["after"].as_i64();
        assert!(after(new).is_none_or(on_copy));
    }
}
