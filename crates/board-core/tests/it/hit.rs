use board_core::board::Color;
use board_core::edit::Editor;
use board_core::geom::{Point, Rect};
use board_core::hit::{self, Hit, Part};
use board_core::lines::{self, End, end_of};
use board_core::ops;
use board_core::scene::{Look, Scene, points_of};

use serde_json::json;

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
    let fastens = |at, pixel| hit::fastens_to(&seen, at, pixel, None).map(|end| end.item);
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
    let end = end_of(editor.board().item(7).unwrap(), "end");
    assert_eq!(end, Some(End::middle_of(5)));
    editor.change("Move", |edit| {
        ops::move_by(edit, &[5], Point::new(100.0, 40.0));
        ops::carry_lines(edit, &seen);
    });
    let after = points_of(editor.board().item(7).unwrap()).unwrap();
    assert_eq!(after[0], before[0]);
    assert_eq!(after[2], Point::new(500.0, 190.0));
    assert_eq!(after[1], Point::new(250.0, -60.0));
}

/// Where the ends of a line are seen on the board.
fn ends_of(editor: &Editor, id: i64) -> [Point; 2] {
    let seen = scene(editor);
    let node = seen.node(id).unwrap();
    let Look::Stroke { points, .. } = &*node.look else {
        panic!("a line")
    };
    [points[0], points[points.len() - 1]].map(|p| node.to_board.apply(p))
}

fn is_close(a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) < 1e-6
}

#[test]
fn a_line_holds_on_to_the_point_it_comes_close_to() {
    let mut editor = Editor::new(sample());
    let seen = scene(&editor);
    let points = lines::points_on(seen.node(5).unwrap()).unwrap();
    for (at, point) in points[..lines::MIDDLE].iter().enumerate() {
        let near = Point::new(point.x + 9.0, point.y - 9.0);
        let held = End {
            item: 5,
            point: Some(at),
        };
        assert_eq!(hit::fastens_to(&seen, near, 1.0, None), Some(held));
        // It is the same one after it was in a file.
        let mut line = editor.board().item(7).unwrap().clone();
        lines::set_ends(&mut line, Some(held), None);
        assert_eq!(end_of(&line, "start"), Some(held));
    }
    assert_eq!(
        hit::fastens_to(&seen, points[lines::MIDDLE], 1.0, None),
        Some(End::middle_of(5))
    );
    // The sides come after the corners, from the top.
    let half = |a: usize, b: usize| points[a].towards(points[b], 0.5);
    let sides = [(0, 1), (1, 2), (3, 2), (0, 3)];
    for (at, (a, b)) in sides.into_iter().enumerate() {
        let (side, between) = (points[4 + at], half(a, b));
        // Round corners are a little inside.
        assert!((side.x - between.x).hypot(side.y - between.y) < 6.0, "{at}");
    }

    // It stays at that point when the note moves, turns and grows.
    for at in [3, 5] {
        let seen = scene(&editor);
        let before = lines::points_on(seen.node(5).unwrap()).unwrap()[at];
        let held = End {
            item: 5,
            point: Some(at),
        };
        editor.change("Hold", |edit| {
            edit.update(7, |item| {
                lines::set_ends(item, Some(End::middle_of(3)), Some(held));
            });
        });
        assert!(is_close(ends_of(&editor, 7)[1], before));
        editor.change("Turn", |edit| {
            ops::move_by(edit, &[5], Point::new(-300.0, 700.0));
            ops::scale_around(edit, &[5], Point::default(), 1.7);
        });
        let seen = scene(&editor);
        let now = lines::points_on(seen.node(5).unwrap()).unwrap()[at];
        assert!(!is_close(now, before));
        assert!(is_close(ends_of(&editor, 7)[1], now));
    }
    let seen = scene(&editor);

    // Without the note, it stays where it was seen.
    let before = ends_of(&editor, 7);
    editor.change("Delete", |edit| ops::delete(edit, &seen, &[5]));
    let after = ends_of(&editor, 7);
    assert!(is_close(after[0], before[0]) && is_close(after[1], before[1]));
    assert_eq!(end_of(editor.board().item(7).unwrap(), "end"), None);
}

#[test]
fn lines_stop_at_titles_and_captions() {
    for curve in [false, true] {
        let mut editor = Editor::new(sample());
        editor.change("Above and below", |edit| {
            // The note is under the photograph, which has a caption.
            edit.update(5, |item| {
                item.position = Point::new(0.0, 2000.0);
                item.set("title", None);
            });
            edit.update(7, |item| {
                if curve {
                    item.set("kind", Some("spline".into()));
                    item.position = Point::default();
                    item.scale = 1.0;
                    let way = [(400.0, 250.0), (300.0, 1000.0), (60.0, 2050.0)];
                    ops::set_points(item, &way.map(|(x, y)| Point::new(x, y)));
                }
            });
        });
        let seen = scene(&editor);
        let held = end_of(editor.board().item(7).unwrap(), "start")
            .unwrap()
            .item;
        let photograph = seen.node(held).unwrap();
        let caption = photograph.look.band().unwrap().shape.rect;
        let bottom = photograph.to_board.bounds_of(&caption).bottom;
        let [start, end] = ends_of(&editor, 7);
        assert!(
            (start.y - bottom).abs() < 1e-6,
            "{curve}: {start:?} {bottom}"
        );

        // A title that comes later pushes the line up.
        editor.change("Title", |edit| {
            edit.update(5, |item| item.set("title", Some("Parts".into())));
        });
        let seen = scene(&editor);
        let note = seen.node(5).unwrap();
        let title = note.look.band().unwrap().shape.rect;
        let top = note.to_board.bounds_of(&title).top;
        let now = ends_of(&editor, 7)[1];
        assert!(top < end.y - 1.0);
        assert!((now.y - top).abs() < 1e-6, "{curve}: {now:?} {top}");
    }
}

#[test]
fn what_a_newer_version_wrote_at_the_ends_of_a_line_stays() {
    let mut editor = Editor::new(sample());
    let ends = json!({
        "start": {"item": 3, "corner": "top_right", "gap": 4},
        "end": {"item": 5, "corner": "somewhere new"},
        "bend": 0.5,
    });
    editor.change("Newer", |edit| {
        edit.update(7, |item| item.set("ends", Some(ends.clone())));
    });
    let item = editor.board().item(7).unwrap();
    let [start, end] = lines::NAMES.map(|name| end_of(item, name));
    assert_eq!(
        start,
        Some(End {
            item: 3,
            point: Some(1)
        })
    );
    assert_eq!(end, Some(End::middle_of(5)));
    editor.change("Same", |edit| {
        edit.update(7, |item| lines::set_ends(item, start, end));
    });
    assert_eq!(editor.board().item(7).unwrap().data["ends"], ends);
}

/// A curve between two elements, or free where there is none.
fn curve_from(ends: [Option<End>; 2]) -> Editor {
    let mut editor = Editor::new(sample());
    editor.change("Curve", |edit| {
        edit.update(7, |item| {
            item.set("kind", Some("spline".into()));
            lines::set_pulls(item, [None; 2]);
            lines::set_ends(item, ends[0], ends[1]);
        });
    });
    editor
}

fn curve(editor: &Editor) -> lines::Curve {
    lines::curve_of(&scene(editor), editor.board().item(7).unwrap()).unwrap()
}

/// How much two directions are one, from -1 to 1.
fn agree(a: Point, b: Point) -> f64 {
    (a.x * b.x + a.y * b.y) / (a.x.hypot(a.y) * b.x.hypot(b.y))
}

fn way(from: Point, to: Point) -> Point {
    Point::new(to.x - from.x, to.y - from.y)
}

#[test]
fn a_curve_leaves_and_arrives_straight_out_of_the_sides() {
    let held = |item, at| {
        Some(End {
            item,
            point: Some(at),
        })
    };
    for (from, to) in [(5, 7), (4, 4), (6, 5), (7, 6)] {
        let editor = curve_from([held(3, from), held(5, to)]);
        let [start, first, second, end] = curve(&editor);
        let seen = scene(&editor);
        for (item, at, place, handle) in [(3, from, start, first), (5, to, end, second)] {
            let points = lines::points_on(seen.node(item).unwrap()).unwrap();
            assert!(is_close(place, points[at]));
            let out = way(points[lines::MIDDLE], points[at]);
            assert!(agree(out, way(place, handle)) > 0.999, "{from} {to}");
        }
        assert!(is_close(ends_of(&editor, 7)[0], start));
        assert!(is_close(ends_of(&editor, 7)[1], end));
    }
    // From the middle it takes the side that looks at the other one.
    let editor = curve_from([Some(End::middle_of(3)), Some(End::middle_of(5))]);
    let [start, first, second, end] = curve(&editor);
    assert!(agree(way(start, first), way(start, end)) > 0.0);
    assert!(agree(way(end, second), way(end, start)) > 0.0);
    // One free end comes on in the direction it was sent.
    let editor = curve_from([held(3, 5), None]);
    let [start, first, second, end] = curve(&editor);
    let (out, on) = (way(start, first), way(second, end));
    assert!(agree(out, on).abs() > 0.999 || agree(out, on).abs() < 0.001);
}

#[test]
fn a_bent_curve_keeps_its_handles_and_its_look() {
    let mut editor = curve_from([Some(End::middle_of(3)), Some(End::middle_of(5))]);
    let pull = Point::new(30.0, -140.0);
    editor.change("Bend", |edit| {
        edit.update(7, |item| lines::set_pulls(item, [Some(pull), None]));
    });
    assert_eq!(
        lines::pulls_of(editor.board().item(7).unwrap()),
        Some([Some(pull), None])
    );
    let before = curve(&editor);
    editor.change("Move", |edit| {
        ops::move_by(edit, &[5], Point::new(40.0, 900.0));
    });
    let after = curve(&editor);
    let [was, is] = [before, after].map(|c| way(c[0], c[1]));
    assert!(is_close(was, is), "{was:?} {is:?}");
    assert!(!is_close(before[3], after[3]));

    // Without what it held on to, it is seen as it was.
    let seen = scene(&editor);
    editor.change("Delete", |edit| ops::delete(edit, &seen, &[5]));
    for (was, is) in after.into_iter().zip(curve(&editor)) {
        assert!(is_close(was, is), "{was:?} {is:?}");
    }
}

#[test]
fn a_version_without_handles_sees_nearly_the_same_curve() {
    let editor = curve_from([None, None]);
    let mut editor = Editor::new(editor.board().clone());
    let (seen, to_board) = {
        let scene = scene(&editor);
        let item = editor.board().item(7).unwrap();
        let to_board = scene.node(7).unwrap().to_board;
        (lines::curve_of(&scene, item).unwrap(), to_board)
    };
    editor.change("Write", |edit| {
        edit.update(7, |item| {
            lines::write_curve(item, &seen, &to_board, false);
            item.set("bezier", None);
        });
    });
    let scene = scene(&editor);
    let Look::Stroke { points, .. } = &*scene.node(7).unwrap().look else {
        panic!("a line")
    };
    let size = way(seen[0], seen[3]).x.hypot(way(seen[0], seen[3]).y);
    for right in lines::drawn_curve(&seen) {
        let near = points
            .iter()
            .map(|p| way(to_board.apply(*p), right))
            .map(|by| by.x.hypot(by.y))
            .fold(f64::INFINITY, f64::min);
        assert!(near < 0.03 * size, "{near} of {size}");
    }
}

#[test]
fn a_filled_shape_is_caught_inside_and_an_empty_one_at_its_edge() {
    let mut editor = Editor::new(sample());
    let shape = [(0.0, 0.0), (200.0, 0.0), (100.0, 160.0), (0.0, 0.0)];
    let shape = shape.map(|(x, y)| Point::new(x, y));
    let mut id = 0;
    editor.change("Draw", |edit| {
        let mut item = ops::new_item("draw");
        item.position = Point::new(9000.0, 9000.0);
        item.set("kind", Some("line".into()));
        ops::set_points(&mut item, &shape);
        id = edit.add(item);
    });
    let (middle, outside) = (Point::new(9100.0, 9050.0), Point::new(9010.0, 9150.0));
    let within = Rect::new(9095.0, 9045.0, 9105.0, 9055.0);
    let found =
        |editor: &Editor, at| hit::hit(editor.board(), &scene(editor), at, 1.0).map(|hit| hit.id);
    assert_eq!(found(&editor, middle), None);
    assert_eq!(found(&editor, Point::new(9100.0, 9000.0)), Some(id));
    let touched = |editor: &Editor| hit::touched(editor.board(), &scene(editor), &within, 1.0);
    assert!(touched(&editor).is_empty());

    editor.change("Fill", |edit| {
        edit.update(id, |item| {
            item.set("fill", Some(json!([10, 20, 30, 255])));
        });
    });
    assert_eq!(found(&editor, middle), Some(id));
    assert_eq!(found(&editor, outside), None);
    assert_eq!(touched(&editor), [id]);
    let svg = board_core::svg::write(&scene(&editor), Color::BLACK);
    assert!(svg.contains("#0a141e") || svg.contains("rgb(10,20,30)"));
}

#[test]
fn only_closed_shapes_without_hollows_can_be_filled() {
    let is_shape = |points: &[(f64, f64)]| {
        let mut item = ops::new_item("draw");
        item.set("kind", Some("line".into()));
        let points: Vec<Point> = points.iter().map(|(x, y)| Point::new(*x, *y)).collect();
        ops::set_points(&mut item, &points);
        board_core::scene::is_shape(&item)
    };
    let square = [(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0), (0.0, 0.0)];
    assert!(is_shape(&square));
    assert!(is_shape(&square.map(|(x, y)| (-x, y))));
    assert!(!is_shape(&square[..4]));
    assert!(!is_shape(&[(0.0, 0.0), (9.0, 0.0), (0.0, 0.0), (0.0, 0.0)]));
    // A bow tie, and an arrow head with a notch.
    assert!(!is_shape(&[
        (0.0, 0.0),
        (9.0, 9.0),
        (9.0, 0.0),
        (0.0, 9.0),
        (0.0, 0.0)
    ]));
    assert!(!is_shape(&[
        (0.0, 0.0),
        (9.0, 5.0),
        (0.0, 9.0),
        (3.0, 5.0),
        (0.0, 0.0)
    ]));
}
