use board_core::edit::Editor;
use board_core::geom::{Point, Rect};
use board_core::hit::{self, Hit, Part};
use board_core::ops;
use board_core::scene::{Look, Scene, line_end, points_of};

use crate::{EvenLetters, sample};

fn scene(editor: &Editor) -> Scene {
    Scene::new(editor.board(), editor.page_id(), &mut EvenLetters)
}

fn middle(scene: &Scene, id: i64) -> Point {
    let node = scene.node(id).unwrap();
    node.to_board
        .apply(node.look.body().unwrap_or(node.bounds).center())
}

#[test]
fn the_topmost_element_is_found_and_the_inside_of_a_group_is_board() {
    let editor = Editor::new(sample());
    let seen = scene(&editor);
    let at = |p| hit::hit(editor.board(), &seen, p, 1.0);
    for id in [2, 3, 4, 5, 9, 10, 14, 16] {
        let found = at(middle(&seen, id)).unwrap();
        assert_eq!(
            found,
            Hit {
                id,
                part: Part::Body
            }
        );
    }
    let group = seen.node(1).unwrap();
    let title = group.look.band().unwrap().shape.rect.center();
    let found = at(group.to_board.apply(title));
    assert_eq!(
        found,
        Some(Hit {
            id: 1,
            part: Part::Band
        })
    );
    let corner = group.look.body().unwrap();
    let inside = Point::new(corner.right - 2.0, corner.bottom - 2.0);
    assert_eq!(at(group.to_board.apply(inside)), None);
}

#[test]
fn a_locked_group_is_one_piece() {
    let mut editor = Editor::new(sample());
    editor.change("Lock", |edit| {
        edit.update(1, |item| item.set("locked", Some(true.into())));
    });
    let seen = scene(&editor);
    let at = |p| hit::hit(editor.board(), &seen, p, 1.0).map(|hit| hit.id);
    assert_eq!(at(middle(&seen, 16)), Some(1));
    assert_eq!(at(middle(&seen, 14)), Some(1));
}

#[test]
fn a_rectangle_chooses_what_it_touches() {
    let editor = Editor::new(sample());
    let seen = scene(&editor);
    let touched = |area: Rect| hit::touched(editor.board(), &seen, &area, 1.0);
    let on_picture = middle(&seen, 16);
    let small = Rect::new(
        on_picture.x,
        on_picture.y,
        on_picture.x + 5.0,
        on_picture.y + 5.0,
    );
    assert_eq!(touched(small), [16], "not the groups around it");
    let around = seen.bounds_of(1).unwrap().grown(10.0);
    let chosen = touched(around);
    assert!(chosen.contains(&1) && !chosen.contains(&13) && !chosen.contains(&16));
}

#[test]
fn line_ends_hold_on_to_notes_and_pictures_but_not_to_the_inside_of_groups() {
    let editor = Editor::new(sample());
    let seen = scene(&editor);
    let note = seen.bounds_of(5).unwrap();
    let beside = |by: f64| Point::new(note.right + by, note.center().y);
    let fastens = |at, pixel| hit::fastens_to(&seen, at, pixel, None);
    assert_eq!(fastens(note.center(), 1.0), Some(5));
    assert_eq!(fastens(beside(20.0), 1.0), Some(5));
    assert_eq!(fastens(beside(30.0), 1.0), None);
    assert_eq!(
        fastens(beside(30.0), 2.0),
        Some(5),
        "seen from further away"
    );
    let group = seen.node(1).unwrap();
    let body = group.look.body().unwrap();
    let near = Point::new(body.right + 5.0, body.bottom - 60.0);
    let inside = Point::new(body.right - 30.0, body.bottom - 14.0);
    assert_eq!(fastens(group.to_board.apply(near), 1.0), Some(1));
    assert_eq!(fastens(group.to_board.apply(inside), 1.0), None);
}

#[test]
fn a_drawn_line_follows_what_it_holds_on_to() {
    let mut editor = Editor::new(sample());
    editor.change("Bend", |edit| {
        edit.update(7, |item| {
            let bent = [(0.0, 0.0), (200.0, -80.0), (400.0, 150.0)];
            ops::set_points(item, &bent.map(|(x, y)| Point::new(x, y)));
        });
    });
    let before = points_of(editor.board().item(7).unwrap()).unwrap();
    let seen = scene(&editor);
    let Look::Stroke { points, .. } = &*seen.node(7).unwrap().look else {
        panic!("a line")
    };
    assert_eq!(points.len(), 3);
    assert_eq!(line_end(editor.board().item(7).unwrap(), "end"), Some(5));
    editor.change("Move", |edit| {
        ops::move_by(edit, &[5], Point::new(100.0, 40.0));
        ops::carry_lines(edit, &seen);
    });
    let after = points_of(editor.board().item(7).unwrap()).unwrap();
    assert_eq!(after[0], before[0]);
    assert_eq!(after[2], Point::new(500.0, 190.0));
    assert_eq!(after[1], Point::new(250.0, -60.0));
}
