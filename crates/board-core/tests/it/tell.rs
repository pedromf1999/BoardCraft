use std::sync::Arc;

use board_core::board::{Color, LegendEntry};
use board_core::tell::{days, element, overview, read, read_group, search, timeline};
use serde_json::json;

use crate::sample;

#[test]
fn a_board_is_told_by_page_and_group() {
    let text = read(&sample());
    let at = |words: &str| {
        text.find(words)
            .unwrap_or_else(|| panic!("{words}\n{text}"))
    };
    assert!(at("# Page 1") < at("Outer group"));
    assert!(at("Outer group") < at("Inner group"));
    assert!(at("Inner group") < at("inside the inner group"));
    assert!(at("inside the inner group") < at("# Page 2"));
    assert!(at("# Page 2") < at("on the second page"));
    assert!(
        text.contains("[ ] sketch") || text.contains("[ ] 1. sketch"),
        "{text}"
    );
    assert!(text.contains("[x] model"), "{text}");
    assert!(text.contains("r1c1 | r1c2 | r1c3"), "{text}");
}

#[test]
fn a_search_wants_all_words_before_it_takes_some() {
    let board = sample();
    let ids = |words: &str| {
        let (found, has_all) = search(&board, words);
        (
            found.iter().map(|told| told.id).collect::<Vec<_>>(),
            has_all,
        )
    };
    assert_eq!(ids("PHOTÓ jpeg"), (vec![2], true));
    assert_eq!(ids("render banana"), (vec![11], false));
    assert_eq!(ids("banana"), (vec![], false));
    // The group's name completes the note's words.
    assert_eq!(ids("outer inside").0, [15]);
    assert_eq!(
        search(&board, "inside").0[0].place(),
        "Page 1 › Outer group › Inner group"
    );
}

#[test]
fn a_day_takes_in_all_of_its_hours() {
    let board = sample();
    let count = |from: &str, to: &str| timeline(&board, from, to).0.len();
    let all = count("", "");
    assert!(all > 0);
    assert_eq!(count("2026-12-04", "2026-12-04"), all);
    assert_eq!(count("2026-12-05", ""), 0);
    assert_eq!(count("", "2026-12-03"), 0);
}

#[test]
fn everything_with_a_date_is_in_the_timeline_made_and_edited() {
    let mut board = sample();
    let mut set = |id: i64, created: &str, modified: &str| {
        let item = Arc::make_mut(board.items.get_mut(&id).unwrap());
        item.set("caption", None);
        item.set("created", Some(created.into()));
        item.set("modified", Some(modified.into()));
    };
    // A picture without words, edited on another day.
    set(3, "2026-12-10T08:00:00", "2026-12-12T09:30:00");
    let (events, _) = timeline(&board, "2026-12-10", "");
    let told: Vec<_> = events
        .iter()
        .map(|event| (event.when.as_str(), event.is_new, event.told.id))
        .collect();
    assert_eq!(
        told,
        [
            ("2026-12-12T09:30:00", false, 3),
            ("2026-12-10T08:00:00", true, 3)
        ]
    );
    assert_eq!(timeline(&board, "2026-12-11", "2026-12-12").0.len(), 1);
    let text = days(&events);
    assert!(
        text.starts_with("## 2026-12-12\n09:30 edited [picture 3] (no words)"),
        "{text}"
    );
    let text = days(&timeline(&board, "", "2026-12-05").0);
    assert!(
        text.contains("made [group 1] Outer group") && text.contains("  has 1 "),
        "{text}"
    );
}

#[test]
fn the_map_has_every_group_and_counts_everything_once() {
    let mut board = sample();
    let color = Color([1, 2, 3, 255]);
    Arc::make_mut(board.items.get_mut(&1).unwrap()).set("header_color", Some(json!([1, 2, 3])));
    board.pages[0].legend.push(LegendEntry {
        color,
        text: "Urgent".to_owned(),
    });
    let text = overview(&board);
    let line = |words: &str| {
        let mut lines = text.lines().filter(|line| line.contains(words));
        lines.next().unwrap_or_else(|| panic!("{words}\n{text}"))
    };
    assert!(line("Outer group").contains("(legend: Urgent)"));
    assert!(line("Inner group").starts_with("  [group 13]"));
    assert!(line("Its colours mean").contains("Urgent"));
    assert!(text.contains("2026-12: "), "{text}");
    // The stamps are told with what they are on.
    let counted: usize = text
        .lines()
        .filter_map(|line| line.strip_prefix("In all: "))
        .flat_map(|line| line.split(", "))
        .map(|part| part.split(' ').next().unwrap().parse::<usize>().unwrap())
        .sum();
    let stamps = board
        .items
        .values()
        .filter(|item| item.kind == "stamp")
        .count();
    assert_eq!(counted, board.items.len() - stamps);
}

#[test]
fn no_picture_is_left_out_of_what_is_read() {
    let mut board = sample();
    let pictures: Vec<i64> = board
        .items
        .values()
        .filter(|item| item.kind == "pixmap")
        .map(|item| item.id)
        .collect();
    for id in &pictures {
        let item = Arc::make_mut(board.items.get_mut(id).unwrap());
        item.set("caption", None);
        item.set("link_title", None);
    }
    let text = read(&board);
    for id in pictures {
        let is_there = text.lines().any(|line| {
            let numbers = line
                .trim()
                .trim_start_matches("[picture")
                .trim_start_matches('s');
            line.contains("[picture")
                && numbers
                    .split(|c: char| !c.is_ascii_digit())
                    .any(|n| n == id.to_string())
        });
        assert!(is_there, "{id}\n{text}");
    }
}

#[test]
fn a_group_is_read_without_the_rest() {
    let board = sample();
    let text = read_group(&board, 13).unwrap();
    assert!(text.contains("inside the inner group"), "{text}");
    assert!(!text.contains("beside it"), "{text}");
    assert!(read_group(&board, 15).is_none() && read_group(&board, 999).is_none());
    assert!(
        element(&board, 15)
            .unwrap()
            .contains("In Page 1 › Outer group › Inner group")
    );
}
