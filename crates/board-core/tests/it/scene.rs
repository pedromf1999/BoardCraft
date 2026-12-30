use board_core::board::{Color, Item};
use board_core::geom::{Point, Rect};
use board_core::scene::{Look, Looks, Node, Scene, behind};
use serde_json::{Value, json};

use crate::{EvenLetters, board_of, sample};

fn item(id: i64, kind: &str, x: f64, y: f64, data: Value) -> Item {
    let Value::Object(data) = data else {
        panic!("data is an object")
    };
    Item {
        id,
        position: Point::new(x, y),
        data,
        page: 1,
        ..Item::new(kind)
    }
}

fn scene_of(items: Vec<Item>) -> Scene {
    Scene::new(&board_of(items), 1, &mut EvenLetters)
}

fn node(scene: &Scene, id: i64) -> &Node {
    scene.nodes.iter().find(|node| node.id == id).unwrap()
}

fn on_board(node: &Node) -> Rect {
    node.to_board.bounds_of(&node.bounds)
}

fn contains(outer: Rect, inner: Rect) -> bool {
    outer.union(inner) == outer
}

#[test]
fn a_page_shows_its_own_elements_and_no_pinned_ones() {
    let board = sample();
    let ids = |page: usize| {
        let scene = Scene::new(&board, board.pages[page].id, &mut EvenLetters);
        let mut ids: Vec<i64> = scene.nodes.iter().map(|node| node.id).collect();
        ids.sort_unstable();
        ids
    };
    let first: Vec<i64> = (1..=16).filter(|id| *id != 12).collect();
    assert_eq!(ids(0), first);
    assert_eq!(ids(1), [17]);
}

#[test]
fn a_group_goes_around_what_it_holds_and_under_it() {
    let board = sample();
    let scene = Scene::new(&board, board.pages[0].id, &mut EvenLetters);
    for (outer, inner) in [(1, 13), (1, 14), (13, 15), (13, 16)] {
        let (outer, inner) = (node(&scene, outer), node(&scene, inner));
        assert!(contains(on_board(outer), on_board(inner)));
        let place = |id| scene.nodes.iter().position(|node| node.id == id);
        assert!(place(outer.id) < place(inner.id));
    }
}

#[test]
fn a_fastened_line_stops_at_the_edges_of_what_it_joins() {
    let board = sample();
    let scene = Scene::new(&board, board.pages[0].id, &mut EvenLetters);
    let line = node(&scene, 7);
    let Look::Stroke { points, .. } = &*line.look else {
        panic!("a line")
    };
    let [start, end] = [points[0], points[1]].map(|p| line.to_board.apply(p));
    // From the right side of the photograph to the left side of the note.
    assert!((start.x - 800.0).abs() < 1e-6 && (0.0..500.0).contains(&start.y));
    assert!((end.x - 1200.0).abs() < 1e-6);
}

/// The owner's board had stamps thrown to 10^296 by an old mistake. They
/// must not make "see everything" show nothing.
#[test]
fn elements_thrown_absurdly_far_do_not_stretch_the_board() {
    let mut lost = item(3, "stamp", 1e296, -1e295, json!({"parent_group": 2}));
    lost.scale = 1e20;
    let scene = scene_of(vec![
        item(1, "group", 0.0, 0.0, json!({"title": "Parts"})),
        item(
            2,
            "text",
            50.0,
            50.0,
            json!({"text": "gear", "parent_group": 1}),
        ),
        lost,
        item(4, "text", f64::INFINITY, 0.0, json!({"text": "nowhere"})),
        item(5, "stamp", 9e9, 9e9, json!({})),
    ]);
    let bounds = scene.bounds.unwrap();
    assert!(bounds.width() < 1000.0 && bounds.height() < 1000.0);
    assert!(matches!(*node(&scene, 5).look, Look::Stamp { .. }));
}

#[test]
fn elements_that_hold_each_other_in_a_circle_still_show() {
    let scene = scene_of(vec![
        item(1, "text", 0.0, 0.0, json!({"text": "a", "parent_group": 2})),
        item(2, "text", 0.0, 0.0, json!({"text": "b", "parent_group": 1})),
        item(
            3,
            "text",
            0.0,
            0.0,
            json!({"text": "c", "parent_group": 404}),
        ),
    ]);
    assert_eq!(scene.nodes.len(), 3);
}

#[test]
fn a_note_with_a_set_width_wraps_and_grows_down() {
    let text = "a line that is much too long for the width it was given";
    let scene = scene_of(vec![
        item(1, "text", 0.0, 0.0, json!({"text": text})),
        item(
            2,
            "text",
            0.0,
            0.0,
            json!({"text": text, "text_width": 100.0}),
        ),
    ]);
    let (free, set) = (node(&scene, 1).bounds, node(&scene, 2).bounds);
    assert!((set.width() - 100.0).abs() < 1e-9);
    assert!(set.height() > free.height() && set.width() < free.width());
}

/// Only a type nobody knows gets the box that says so.
#[test]
fn an_unknown_type_shows_a_box() {
    let scene = scene_of(vec![item(1, "hologram", 0.0, 0.0, json!({}))]);
    assert!(matches!(*node(&scene, 1).look, Look::Unknown { .. }));
}

#[test]
fn looks_are_made_again_only_for_what_changed() {
    use board_core::edit::Editor;
    use board_core::scene::Looks;
    use std::sync::Arc;

    let mut editor = Editor::new(sample());
    let mut looks = Looks::default();
    let page = editor.page_id();
    let before = Scene::build(editor.board(), page, &mut EvenLetters, &mut looks);
    editor.change("Move", |edit| {
        edit.update(5, |item| item.position.x += 10.0);
        edit.update(2, |item| item.set("grayscale", Some(true.into())));
    });
    let after = Scene::build(editor.board(), page, &mut EvenLetters, &mut looks);
    let same = |id| Arc::ptr_eq(&node(&before, id).look, &node(&after, id).look);
    assert!(same(5), "a moved note keeps its look");
    assert!(!same(2), "a picture turned grey does not");
}

#[test]
fn a_title_being_written_has_a_band_before_its_first_letter() {
    use board_core::edit::Editor;
    use board_core::scene::Looks;

    let mut editor = Editor::new(board_of(vec![
        item(1, "group", 0.0, 0.0, json!({})),
        item(
            2,
            "text",
            0.0,
            0.0,
            json!({"text": "inside", "parent_group": 1}),
        ),
        item(3, "text", 900.0, 0.0, json!({"text": "a note"})),
    ]));
    let mut looks = Looks::default();
    let mut bands = |editor: &Editor, open: Option<i64>| {
        looks.open_band = open;
        let scene = Scene::build(editor.board(), 1, &mut EvenLetters, &mut looks);
        [1, 3].map(|id| node(&scene, id).look.band().map(|band| band.words.height))
    };
    assert_eq!(bands(&editor, None), [None, None]);
    // Room for a line, where the cursor stands, and only in that element.
    assert!(matches!(bands(&editor, Some(1)), [Some(height), None] if height > 0.0));
    assert!(matches!(bands(&editor, Some(3)), [None, Some(height)] if height > 0.0));
    // Written or given up, it is as any other.
    assert_eq!(bands(&editor, None), [None, None]);
    editor.change("Title", |edit| {
        edit.update(1, |item| item.set("title", Some("Lamp".into())));
    });
    assert!(matches!(bands(&editor, None), [Some(_), None]));
}

#[test]
fn a_place_in_a_long_title_is_the_same_letter_in_its_rows() {
    let title = "words enough to need more than one row in this band";
    let scene = scene_of(vec![item(
        1,
        "text",
        0.0,
        0.0,
        json!({"text": "body", "title": title, "text_width": 200.0}),
    )]);
    let look = &node(&scene, 1).look;
    let band = look.band().unwrap();
    assert!(band.words.rows.len() > 1);
    for at in 0..=title.chars().count() {
        let place = board_core::layout::Place::new(0, at);
        let caret = band.words.caret(place);
        assert!(contains(band.shape.rect, caret), "letter {at} is outside");
        let middle = Point::new(caret.left, caret.center().y);
        assert_eq!(band.words.place_at(middle), place);
    }
}

#[test]
fn a_title_and_a_caption_show_the_looks_of_their_letters() {
    use board_core::names;
    use board_core::text::Align;

    let mut note = item(
        1,
        "text",
        0.0,
        0.0,
        json!({"text": "words", "title": "Tampa nova"}),
    );
    let pieces = |note: &Item| {
        let scene = scene_of(vec![note.clone()]);
        let band = scene.nodes[0].look.band().unwrap().clone();
        let row = &band.words.rows[0];
        let looks: Vec<_> = row
            .pieces
            .iter()
            .map(|p| (p.text.clone(), p.font))
            .collect();
        (looks, row.highlights.len(), row.edges[0], band)
    };
    let (before, _, _, usual) = pieces(&note);
    assert!(before.iter().all(|(_, font)| font.bold));

    let mut text = names::name_of(&note);
    text.lines_mut()[0].restyle(6, 10, &mut |look| {
        look.set_bold(false);
        look.italic = true;
        look.background = Some(board_core::board::Color([200, 200, 0, 255]));
    });
    names::set_name(&mut note, &text);
    let (after, highlights, _, styled) = pieces(&note);
    let nova = after.iter().find(|(text, _)| text == "nova").unwrap().1;
    assert!(nova.italic && !nova.bold && highlights == 1);
    // The looks change nothing about the size.
    assert_eq!(nova.em, before[0].1.em);
    assert_eq!(styled.shape.rect.height(), usual.shape.rect.height());

    note.set("text_width", Some(400.into()));
    let left_of = |note: &mut Item, side: &str| {
        note.set("title_align", Some(side.into()));
        pieces(note).2
    };
    let left = left_of(&mut note, "left");
    let center = left_of(&mut note, "center");
    let right = left_of(&mut note, "right");
    assert!(left < center && center < right);
    assert_eq!(names::side_of(&note), Align::Right);
}

#[test]
fn titles_and_captions_are_readable_on_any_colour() {
    use board_core::names;

    let ink = |item: &Item| {
        let scene = scene_of(vec![item.clone()]);
        scene.nodes[0].look.band().unwrap().words.rows[0].pieces[0].color
    };
    let mut note = item(
        1,
        "text",
        0.0,
        0.0,
        json!({"text": "words", "title": "Tampa"}),
    );
    for (behind, expected) in [
        ([255, 255, 255, 255], Color::BLACK),
        ([242, 98, 31, 255], Color::BLACK),
        ([85, 179, 59, 255], Color::BLACK),
        ([0, 170, 0, 255], Color::BLACK),
        ([196, 12, 46, 255], Color::WHITE),
        ([25, 91, 166, 255], Color::WHITE),
        ([0, 0, 0, 255], Color::WHITE),
        // Almost clear: it is the dark board that is seen.
        ([255, 255, 255, 30], Color::WHITE),
    ] {
        note.set("header_color", Some(json!(behind)));
        assert_eq!(ink(&note), expected, "{behind:?}");
    }

    // Letters are on their highlight, unless they have their own colour.
    note.set("header_color", Some(json!([0, 0, 0, 255])));
    let mut text = names::name_of(&note);
    text.lines_mut()[0].runs[0].look.background = Some(Color([255, 230, 60, 255]));
    names::set_name(&mut note, &text);
    assert_eq!(ink(&note), Color::BLACK);
    let red = Color([200, 0, 0, 255]);
    text.lines_mut()[0].runs[0].look.color = Some(red);
    names::set_name(&mut note, &text);
    assert_eq!(ink(&note), red);
}

#[test]
fn a_highlight_decides_the_colour_of_black_and_white_letters() {
    let ink = |box_color: Value, style: &str| {
        let html = format!(r#"<p><span style="{style}">words</span></p>"#);
        let note = json!({"text": "words", "html": html, "box_color": box_color});
        let scene = scene_of(vec![item(1, "text", 0.0, 0.0, note)]);
        let Look::Note { body, .. } = &*scene.nodes[0].look else {
            panic!("not a note");
        };
        body.rows[0].pieces[0].color
    };
    let dark = json!([0, 0, 0, 255]);
    let light = json!([255, 255, 255, 255]);
    let white = "color:#ffffff; background-color:";
    let black = "color:#000000; background-color:";
    // Written down as white, because the note is black.
    assert_eq!(ink(dark.clone(), &format!("{white}#ffffff;")), Color::BLACK);
    assert_eq!(ink(dark.clone(), &format!("{white}#ffe63c;")), Color::BLACK);
    assert_eq!(
        ink(light.clone(), &format!("{black}#000000;")),
        Color::WHITE
    );
    // The same without a colour of their own.
    assert_eq!(ink(dark.clone(), "background-color:#ffffff;"), Color::BLACK);
    assert_eq!(ink(light, "background-color:#000000;"), Color::WHITE);
    // What reads well stays as it was chosen, and so does a real colour.
    assert_eq!(ink(dark.clone(), &format!("{white}#195ba6;")), Color::WHITE);
    let red = "color:#c80000; background-color:#c81010;";
    assert_eq!(ink(dark.clone(), red), Color([200, 0, 0, 255]));
    // Without a highlight, nothing changes.
    assert_eq!(ink(dark, "color:#202020;"), Color([32, 32, 32, 255]));
}

#[test]
fn letters_of_a_clear_note_go_with_what_is_behind_it() {
    let white = r#"<p><span style="color:#ffffff;">words</span></p>"#;
    let clear = |id, parent: Value| {
        let data = json!({
            "text": "words", "html": white, "box_color": [0, 0, 0, 0], "parent_group": parent,
        });
        item(id, "text", 0.0, 0.0, data)
    };
    let group = |id, color: Value| item(id, "group", 0.0, 0.0, json!({"box_color": color}));
    let board = board_of(vec![
        clear(1, Value::Null),
        group(2, json!([30, 30, 30, 255])),
        clear(3, json!(2)),
        group(4, json!([250, 250, 250, 255])),
        clear(5, json!(4)),
    ]);
    let mut looks = Looks::default();
    for (canvas, expected) in [
        (
            Color([38, 38, 38, 255]),
            [Color::WHITE, Color::WHITE, Color::BLACK],
        ),
        (
            Color([235, 236, 238, 255]),
            [Color::BLACK, Color::WHITE, Color::BLACK],
        ),
        (
            Color([38, 38, 38, 255]),
            [Color::WHITE, Color::WHITE, Color::BLACK],
        ),
    ] {
        looks.board = Some(canvas);
        let scene = Scene::build(&board, 1, &mut EvenLetters, &mut looks);
        for (id, expected) in [1, 3, 5].into_iter().zip(expected) {
            let Look::Note { body, .. } = &*node(&scene, id).look else {
                panic!("a note")
            };
            assert_eq!(body.rows[0].pieces[0].color, expected, "{id} on {canvas:?}");
            assert_eq!(behind(&board, id, canvas).ink(), expected);
        }
    }
}

#[test]
fn an_arrow_that_came_from_the_front_keeps_its_line() {
    use board_core::geom::Point;
    // It goes past its tip, turns around and points back.
    let mut points: Vec<Point> = (0..=20)
        .map(|at| Point::new(f64::from(at) * 10.0, 100.0))
        .collect();
    points.extend((0..=15).map(|at| Point::new(200.0 - f64::from(at) * 10.0, 0.0)));
    let (line, head) = board_core::scene::arrow(&points, 4.0).unwrap();
    assert_eq!(head[0], Point::new(50.0, 0.0));
    // All of it, up to the head.
    assert_eq!(line[..34], points[..34]);
    assert!(line[line.len() - 1].x > 60.0);
}
