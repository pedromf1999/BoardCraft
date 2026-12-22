use board_core::find::{Part, Place, Query, Stamped, find, folded};
use board_core::scene::Scene;

use crate::{EvenLetters, sample};

fn query(words: &str) -> Query {
    Query {
        words: words.to_owned(),
        ..Query::default()
    }
}

#[test]
fn capitals_and_accents_do_not_matter() {
    assert_eq!(folded("Botão ÚNICO"), folded("botao unico"));
    let board = sample();
    let page = board.pages[0].id;
    let ids = |words: &str| {
        let found = find(&board, page, &query(words));
        found.iter().map(|found| found.id).collect::<Vec<_>>()
    };
    assert_eq!(ids("RENDER"), [11]);
    assert_eq!(ids("photógraph"), [2]);
    assert_eq!(ids("  "), Vec::<i64>::new());
    assert_eq!(ids("on the second page"), Vec::<i64>::new());
}

#[test]
fn what_is_pinned_can_be_left_out() {
    let board = sample();
    let page = board.pages[0].id;
    let count = |place| {
        let query = Query {
            place,
            ..query("pinned")
        };
        find(&board, page, &query).len()
    };
    assert_eq!(count(Place::Everywhere), 1);
    assert_eq!(count(Place::Pinned), 1);
    assert_eq!(count(Place::NotPinned), 0);
}

#[test]
fn found_words_have_a_place_inside_their_element() {
    let board = sample();
    let page = board.pages[0].id;
    let scene = Scene::new(&board, page, &mut EvenLetters);
    for words in ["render", "numbered two", "Formatted", "stored as"] {
        let found = find(&board, page, &query(words));
        assert_eq!(found.len(), 1, "{words}");
        assert_ne!(found[0].part, Part::Whole, "{words}");
        let place = found[0].place(&scene).unwrap();
        let around = place.bounds.grown(1.0);
        assert_eq!(around.union(place.words), around, "{words}");
        assert!(place.words.width() <= place.bounds.width(), "{words}");
    }
}

#[test]
fn a_filter_alone_finds_what_it_fits() {
    let board = sample();
    let mails = Query {
        stamped: Stamped::Mail,
        ..Query::default()
    };
    assert!(find(&board, board.pages[0].id, &mails).is_empty());
}
