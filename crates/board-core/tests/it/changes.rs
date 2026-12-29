use board_core::board::{Board, Color, Item};
use std::sync::Arc;

use board_core::changes::{Pictures, make};
use board_core::geom::Point;
use board_core::links::{self, Touch};
use board_core::ops;
use board_core::picture;
use board_core::scene::{Scene, text_of};
use serde_json::{Value, json};

use crate::{EvenLetters, board_of, sample};

fn note(id: i64, x: f64, y: f64, title: &str, text: &str) -> Item {
    let mut item = ops::new_note(Color([52, 52, 52, 255]));
    (item.id, item.page, item.position) = (id, 1, Point::new(x, y));
    item.set("title", Some(title.into()));
    item.set("text", Some(text.into()));
    item.set("html", None);
    item
}

/// Two notes close to each other.
fn two() -> Board {
    let notes = [
        note(1, 0.0, 0.0, "Radio", "the radio"),
        note(2, 150.0, 0.0, "Battery", "cells"),
    ];
    board_of(notes.into())
}

const WIDE: &str = "https://www.site.com/files/wide.png";

/// What the changes of these tests can name.
fn pictures() -> Pictures {
    let file = |width: u32, height: u32| -> Arc<[u8]> {
        let colors = vec![90; (width * height * 4) as usize];
        picture::as_png(&colors, [width, height]).unwrap().into()
    };
    let named = [
        (WIDE, file(400, 100)),
        ("refs/tall.png", file(50, 200)),
        ("words.txt", Arc::from(&b"words"[..])),
    ];
    named.map(|(name, file)| (name.to_owned(), file)).into()
}

fn made(board: Board, changes: Value) -> Board {
    let result = make(
        board,
        changes.as_array().unwrap(),
        &pictures(),
        &mut EvenLetters,
    );
    result.unwrap_or_else(|problem| panic!("{problem}")).0
}

fn refused(board: Board, change: Value) -> String {
    make(board, &[change], &pictures(), &mut EvenLetters).unwrap_err()
}

fn words(board: &Board, id: i64) -> String {
    text_of(board.item(id).unwrap()).to_readable()
}

fn titled(board: &Board, title: &str) -> i64 {
    let mut items = board.items.values();
    items.find(|item| item.text("title") == title).unwrap().id
}

/// No two of what is on the board itself, or in one group, share a place.
fn nothing_is_on_something(board: &Board) {
    let scene = Scene::new(board, 1, &mut EvenLetters);
    let shown: Vec<&Item> = board
        .items
        .values()
        .map(AsRef::as_ref)
        .filter(|item| !["draw", "stamp"].contains(&item.kind.as_str()))
        .collect();
    for (at, one) in shown.iter().enumerate() {
        for other in &shown[at + 1..] {
            if board.holder(one.id) != board.holder(other.id) {
                continue;
            }
            let (Some(a), Some(b)) = (scene.bounds_of(one.id), scene.bounds_of(other.id)) else {
                continue;
            };
            assert!(a.intersect(b).is_none(), "{} is on {}", one.id, other.id);
        }
    }
}

#[test]
fn new_notes_go_where_there_is_room() {
    let board = made(
        two(),
        json!([
            { "do": "add_note", "title": "Case", "text": "white", "near": 1 },
            { "do": "add_note", "title": "Under", "near": 1, "side": "below" },
            { "do": "add_note", "title": "Under too", "near": 1, "side": "below" },
            { "do": "add_note", "title": "Over", "near": 1, "side": "above" },
            { "do": "add_note", "title": "Before", "near": 1, "side": "left" },
            { "do": "add_note", "title": "Loose" },
            { "do": "add_note", "title": "Loose too" },
        ]),
    );
    assert_eq!(board.items.len(), 9);
    nothing_is_on_something(&board);
    let at = |title: &str| board.item(titled(&board, title)).unwrap().position;
    // Past the one that is there already.
    assert!(at("Case").x > 150.0);
    assert!(at("Under too").y > at("Under").y && at("Under").y > 0.0);
    assert!(at("Over").y < 0.0 && at("Before").x < 0.0);
    assert!(at("Loose").y > at("Under too").y && at("Loose too").x > at("Loose").x);
}

#[test]
fn a_new_note_is_as_large_as_those_beside_it_and_in_their_group() {
    let mut group = ops::new_item("group");
    (group.id, group.page, group.scale) = (3, 1, 500.0);
    let mut inside = note(4, 10.0, 10.0, "Inside", "words");
    inside.set_parent(Some(3));
    let board = made(
        board_of(vec![note(1, -1e6, 0.0, "Radio", ""), group, inside]),
        json!([
            { "do": "add_note", "title": "Beside", "near": 4 },
            { "do": "add_note", "title": "In it", "group": 3 },
        ]),
    );
    for title in ["Beside", "In it"] {
        let id = titled(&board, title);
        assert_eq!(board.holder(id), Some(3));
        assert!((board.to_board(id).scale() - 500.0).abs() < 1e-6);
    }
    nothing_is_on_something(&board);
}

#[test]
fn a_text_becomes_lists_tasks_and_bold_words() {
    let long = "word ".repeat(40);
    let text = format!(
        "Plan **now** 2 ** 3\n**Now** on\n- one\n  - two\n1. first\n[ ] do\n- [x] did\n{long}"
    );
    let board = made(
        two(),
        json!([{ "do": "add_note", "title": "New", "text": text }]),
    );
    let id = titled(&board, "New");
    let told = words(&board, id);
    assert!(
        told.starts_with(
            "Plan **now** 2 ** 3\nNow on\n- one\n  - two\n1. first\n[ ] do\n[x] did\nword"
        ),
        "{told}"
    );
    // No row is much longer than the others.
    assert!(
        told.lines().all(|line| line.chars().count() <= 60),
        "{told}"
    );
    assert_eq!(
        told.split_whitespace()
            .filter(|word| *word == "word")
            .count(),
        40
    );
    let text = text_of(board.item(id).unwrap());
    let bold = |line: usize| text.lines().nth(line).unwrap().runs[0].look.is_bold();
    assert!(!bold(0) && bold(1) && !bold(2));
}

#[test]
fn words_and_tasks_change_and_the_rest_stays() {
    let sample = sample();
    let before = words(&sample, 11);
    assert!(before.contains("[ ] render"), "{before}");
    let board = made(
        sample,
        json!([
            { "do": "set_task", "id": 11, "task": "RENDER", "done": true },
            { "do": "append_text", "id": 11, "text": "[ ] print it" },
        ]),
    );
    let after = words(&board, 11);
    assert!(after.contains("[x] render"), "{after}");
    let at = |words: &str| after.find(words).unwrap();
    assert!(at("[ ] print it") < at("[x]"), "{after}");
    let board = made(
        board,
        json!([{ "do": "set_task", "id": "11", "task": "render", "done": false }]),
    );
    assert!(words(&board, 11).contains("[ ] render"));

    // Only the words that were meant, in the look that they had.
    let html = "<p>The <b>steel case</b> is grey</p><p>steel</p>";
    let mut styled = note(1, 0.0, 0.0, "", "");
    styled.set("html", Some(html.into()));
    let replace =
        |find: &str| json!({ "do": "replace_text", "id": 1, "find": find, "with": "paper" });
    let board = made(board_of(vec![styled]), json!([replace("steel case")]));
    assert_eq!(words(&board, 1), "The paper is grey\nsteel");
    let text = text_of(board.item(1).unwrap());
    let bold = text
        .lines()
        .flat_map(|line| &line.runs)
        .find(|run| run.look.is_bold());
    assert_eq!(bold.unwrap().text, "paper");
    assert!(refused(board.clone(), replace("e")).contains("times"));
    assert!(refused(board, replace("gold")).contains("does not have"));
}

#[test]
fn arrows_and_groups_are_made_of_what_was_just_made() {
    let board = made(
        two(),
        json!([
            { "do": "add_note", "title": "Case", "as": "case", "near": 2 },
            { "do": "add_arrow", "from": 1, "to": "case" },
            { "do": "add_group", "items": [2, "case"], "title": "Parts", "as": "parts" },
            { "do": "add_arrow", "from": 1, "to": "parts", "line": true },
            { "do": "set_title", "id": "parts", "title": "All parts" },
        ]),
    );
    let (case, parts) = (titled(&board, "Case"), titled(&board, "All parts"));
    assert_eq!(board.holder(case), Some(parts));
    let links = links::all(&board, &mut EvenLetters);
    let told: Vec<_> = links.iter().map(|l| (l.start, l.end, l.is_arrow)).collect();
    let held = Touch::Held;
    assert_eq!(
        told,
        [(held(1), held(case), true), (held(1), held(parts), false)]
    );
}

#[test]
fn moving_keeps_clear_of_everything_else() {
    let mut notes: Vec<Item> = (1..=5)
        .map(|id| note(id, 160.0 * id as f64, 0.0, &format!("Note {id}"), "words"))
        .collect();
    notes.push(note(6, 0.0, 900.0, "Far", "away"));
    let mut group = ops::new_item("group");
    (group.id, group.page) = (7, 1);
    notes[1].set_parent(Some(7));
    notes.push(group);
    let board = board_of(notes);
    let count = board.items.len();
    let board = made(
        board,
        json!([
            { "do": "move", "ids": [6], "near": 1 },
            { "do": "arrange", "ids": [3, 4, 5], "how": "column" },
            { "do": "put_in_group", "ids": [6], "group": 7 },
            { "do": "put_in_group", "ids": [2], "group": null },
        ]),
    );
    assert_eq!(board.items.len(), count);
    assert_eq!((board.holder(6), board.holder(2)), (Some(7), None));
    nothing_is_on_something(&board);
}

#[test]
fn what_cannot_be_done_is_said() {
    let mut locked = ops::new_item("group");
    (locked.id, locked.page) = (3, 1);
    locked.set("locked", Some(true.into()));
    let mut inside = note(4, 900.0, 0.0, "Inside", "words");
    inside.set_parent(Some(3));
    let board = board_of(vec![note(1, 0.0, 0.0, "Radio", "[ ] a"), locked, inside]);
    for (change, said) in [
        (
            json!({ "do": "delete", "id": 1 }),
            "has to be one of add_note",
        ),
        (json!({ "do": "set_title", "id": 1 }), "needs \"title\""),
        (
            json!({ "do": "set_title", "id": 1, "title": " " }),
            "has to have words",
        ),
        (
            json!({ "do": "set_title", "id": 9, "title": "a" }),
            "no element 9",
        ),
        (
            json!({ "do": "add_note", "titel": "a" }),
            "does not take \"titel\"",
        ),
        (json!({ "do": "add_note" }), "needs a title or a text"),
        (
            json!({ "do": "add_note", "title": "a", "side": "up" }),
            "side is \"up\"",
        ),
        (
            json!({ "do": "add_note", "title": "a", "group": 3 }),
            "is locked",
        ),
        (
            json!({ "do": "add_note", "title": "a", "page": "No" }),
            "no page",
        ),
        (
            json!({ "do": "move", "ids": [4], "near": 1 }),
            "in a locked group",
        ),
        (
            json!({ "do": "move", "ids": [1], "near": 1 }),
            "beside itself",
        ),
        (
            json!({ "do": "put_in_group", "ids": [3], "group": 3 }),
            "locked",
        ),
        (
            json!({ "do": "add_arrow", "from": 3, "to": 4 }),
            "not into it",
        ),
        (
            json!({ "do": "set_task", "id": 1, "task": "b", "done": true }),
            "no task",
        ),
        (json!("words"), "not an object"),
    ] {
        let problem = refused(board.clone(), change.clone());
        assert!(problem.contains(said), "{change}: {problem}");
        assert!(problem.starts_with("change 1: "));
    }
}

#[test]
fn a_group_that_grows_over_its_neighbour_is_told() {
    let mut group = ops::new_item("group");
    (group.id, group.page) = (3, 1);
    let mut inside = note(4, 0.0, 0.0, "Inside", "words");
    inside.set_parent(Some(3));
    let board = board_of(vec![group, inside, note(1, 0.0, 120.0, "Radio", "")]);
    let add = |group: Value| json!([{ "do": "add_note", "title": "New", "group": group }]);
    let told = |change: Value| {
        let changes = change.as_array().unwrap().clone();
        make(board.clone(), &changes, &pictures(), &mut EvenLetters)
            .unwrap()
            .1
            .join("\n")
    };
    assert!(told(add(json!(3))).contains("[note 1] Radio and [group 3] are partly"));
    assert!(!told(add(Value::Null)).contains("partly"));
}

#[test]
fn added_words_look_like_those_that_are_there() {
    let mut styled = note(1, 0.0, 0.0, "", "");
    let html = r#"<p style="line-height:150%; margin-top:3px"><span style="font-size:14pt">one</span></p>"#;
    styled.set("html", Some(html.into()));
    let add = json!([{ "do": "append_text", "id": 1, "text": "two" }]);
    let text = text_of(made(board_of(vec![styled]), add).item(1).unwrap());
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(!lines[0].other.is_empty() && lines[0].other == lines[1].other);
    assert!(lines[0].margins != [0.0; 4] && lines[0].margins == lines[1].margins);
    assert_eq!(lines[0].runs[0].look.size, lines[1].runs[0].look.size);
}

fn captioned(board: &Board, caption: &str) -> i64 {
    let mut items = board.items.values();
    let found = items.find(|item| item.text("caption") == caption);
    found.unwrap_or_else(|| panic!("no {caption}")).id
}

#[test]
fn pictures_come_with_where_they_are_from_and_on_nothing_else() {
    let page = "https://art.org/swords?a=1";
    let board = made(
        two(),
        json!([
            { "do": "add_group", "items": [1, 2], "title": "Heroes", "as": "heroes" },
            { "do": "add_picture", "picture": WIDE, "title": "A sword", "source": page, "group": "heroes" },
            { "do": "add_picture", "picture": "refs/tall.png", "group": "heroes" },
            { "do": "add_picture", "picture": WIDE, "as": "loose" },
            { "do": "add_picture", "picture": WIDE, "title": "Under", "near": "loose", "side": "below" },
        ]),
    );
    nothing_is_on_something(&board);
    let sword = board.item(captioned(&board, "A sword · art.org")).unwrap();
    let html = sword.text("caption_html");
    assert!(html.contains(page), "{html}");
    let mut items = board.items.values();
    let tall = items
        .find(|item| item.kind == "pixmap" && item.text("caption").is_empty())
        .unwrap();
    assert_eq!(tall.text("filename"), "refs/tall.png");
    let heroes = titled(&board, "Heroes");
    assert_eq!(board.holder(sword.id), Some(heroes));
    assert_eq!(board.holder(tall.id), Some(heroes));
    // Side by side, each as long as the other, and the file as it came.
    assert!(tall.position.x > sword.position.x + 240.0 && tall.position.y == sword.position.y);
    assert!((sword.scale * 400.0 - tall.scale * 200.0).abs() < 1e-9);
    assert_eq!(
        sword.picture.as_deref(),
        pictures().get(WIDE).map(AsRef::as_ref)
    );
    let loose = board.item(captioned(&board, "site.com")).unwrap();
    let under = board.item(captioned(&board, "Under · site.com")).unwrap();
    assert!(loose.position.x == under.position.x && loose.position.y < under.position.y);

    let add = |name: &str| json!({ "do": "add_picture", "picture": name });
    assert!(refused(two(), add("https://site.com/other.png")).contains("no picture"));
    assert!(refused(two(), add("words.txt")).contains("cannot be read"));
    let bad = json!({ "do": "add_picture", "picture": WIDE, "source": "javascript:x" });
    assert!(refused(two(), bad).contains("source"));
}

/// Where a line shows, from one end to the other.
fn way(scene: &Scene, line: i64) -> [Point; 2] {
    let node = scene.node(line).unwrap();
    let board_core::scene::Look::Stroke { points, .. } = &*node.look else {
        panic!("{line} is no line");
    };
    [points[0], points[points.len() - 1]].map(|point| node.to_board.apply(point))
}

#[test]
fn a_mind_map_stands_around_its_idea_and_no_line_crosses_anything() {
    let mut changes = vec![json!({ "do": "add_note", "title": "Idea", "as": "idea" })];
    for theme in 0..7 {
        let name = format!("theme {theme}");
        let text = "words and more words\n".repeat(theme % 3 * 4 + 1);
        changes.extend([
            json!({ "do": "add_note", "title": name, "text": text, "as": format!("note {theme}") }),
            json!({ "do": "add_group", "items": [format!("note {theme}")], "title": name, "as": name }),
            json!({ "do": "add_picture", "picture": WIDE, "group": name }),
            // The last one to what is in the group, and the other way round.
            if theme == 6 {
                json!({ "do": "add_arrow", "from": "note 6", "to": "idea" })
            } else {
                json!({ "do": "add_arrow", "from": "idea", "to": name })
            },
        ]);
    }
    for leaf in 0..5 {
        let theme = format!("theme {}", leaf % 2);
        changes.extend([
            json!({ "do": "add_note", "title": format!("leaf {leaf}"), "text": "one", "as": format!("leaf {leaf}") }),
            json!({ "do": "add_arrow", "from": theme, "to": format!("leaf {leaf}") }),
        ]);
    }
    // Round in a circle, which does not go on forever.
    changes.push(json!({ "do": "add_arrow", "from": "leaf 0", "to": "leaf 1", "line": true }));
    let circle = changes.len();
    changes.push(json!({ "do": "mind_map", "center": "idea" }));
    let result = make(two(), &changes, &pictures(), &mut EvenLetters);
    let (board, done) = result.unwrap();
    assert_eq!(done.len(), changes.len(), "{done:?}");
    nothing_is_on_something(&board);

    let scene = Scene::new(&board, 1, &mut EvenLetters);
    let rect = |title: &str| scene.bounds_of(titled(&board, title)).unwrap();
    let idea = rect("Idea");
    let is_right = |theme: usize| rect(&format!("theme {theme}")).left > idea.right;
    let is_left = |theme: usize| rect(&format!("theme {theme}")).right < idea.left;
    assert!((0..7).all(|theme| is_right(theme) || is_left(theme)));
    assert!(is_right(0) && is_left(6));
    assert!(rect("leaf 0").left > rect("theme 0").right, "further out");

    let line_of = |at: usize| -> i64 {
        let number = done[at].split(' ').nth(1);
        number.and_then(|number| number.parse().ok()).unwrap()
    };
    let (inner, closing) = (line_of(7 * 4), line_of(circle - 1));
    let mut seen = 0;
    for line in board.items.values() {
        // The one to a note in a group has to go on past the edge of it.
        if line.kind != "draw" || [inner, closing].contains(&line.id) {
            continue;
        }
        let [from, to] = way(&scene, line.id);
        for item in board.items.values() {
            if item.kind == "draw" || board.holder(item.id).is_some() {
                continue;
            }
            let box_ = scene.bounds_of(item.id).unwrap().grown(-1.0);
            let is_in = (1..100).any(|step| {
                let part = f64::from(step) / 100.0;
                let on = Point::new(
                    from.x + (to.x - from.x) * part,
                    from.y + (to.y - from.y) * part,
                );
                box_.holds(on)
            });
            assert!(!is_in, "line {} crosses {}", line.id, item.id);
            seen += 1;
        }
    }
    assert!(seen > 100);
    assert!(refused(two(), json!({ "do": "mind_map", "center": 1 })).contains("no arrow"));
}

#[test]
fn a_page_is_as_large_as_what_shows_and_not_as_where_an_arrow_was() {
    let far = json!([
        { "do": "add_note", "title": "Far", "near": 2, "as": "far" },
        { "do": "add_arrow", "from": 1, "to": "far" },
    ]);
    let mut board = made(two(), far);
    let id = titled(&board, "Far");
    let mut moved = board.item(id).unwrap().clone();
    moved.position = Point::new(0.0, 200.0);
    board.items.insert(id, Arc::new(moved));
    let scene = Scene::new(&board, 1, &mut EvenLetters);
    let shown = scene.bounds_of_all(&[1, 2, id]).unwrap();
    assert!(scene.bounds.unwrap().right <= shown.right + 1.0);
}

#[test]
fn a_mind_map_in_a_group_keeps_the_group_as_small_as_it_is() {
    let mut changes = vec![
        json!({ "do": "add_note", "title": "Idea", "as": "idea" }),
        json!({ "do": "add_group", "items": ["idea"], "title": "All", "as": "all" }),
    ];
    for leaf in 0..6 {
        let name = format!("leaf {leaf}");
        changes.push(json!({ "do": "add_note", "title": name, "group": "all", "as": name }));
        changes.push(json!({ "do": "add_arrow", "from": "idea", "to": name }));
    }
    let lines: Vec<Value> = (0..6)
        .map(|leaf| 5 + leaf * 2 + 1)
        .map(Value::from)
        .collect();
    changes.push(json!({ "do": "put_in_group", "ids": lines, "group": "all" }));
    changes.push(json!({ "do": "mind_map", "center": "idea" }));
    let board = made(two(), changes.into());
    let scene = Scene::new(&board, 1, &mut EvenLetters);
    let all = titled(&board, "All");
    let inside: Vec<i64> = board
        .items
        .values()
        .filter(|item| item.kind == "text" && board.holder(item.id) == Some(all))
        .map(|item| item.id)
        .collect();
    let (group, notes) = (
        scene.bounds_of(all).unwrap(),
        scene.bounds_of_all(&inside).unwrap(),
    );
    assert_eq!(inside.len(), 7);
    assert!(group.width() < notes.width() + 100.0 && group.height() < notes.height() + 200.0);
}
