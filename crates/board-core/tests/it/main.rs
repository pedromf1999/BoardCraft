//! Tests of `board-core`, on the sample board and on small made-up ones.

mod ai_apps;
mod blk;
mod calc;
mod changes;
mod connect;
mod edit;
mod find;
mod geom;
mod hit;
mod letters;
mod mail;
mod ops;
mod picture;
mod pins;
mod scene;
mod spelling;
mod svg;
mod tell;
mod text;
mod typing;

use std::path::PathBuf;

use std::sync::Arc;

use board_core::board::{Board, Item, Page};
use board_core::layout::{Font, Measure};

fn sample_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../amostra/sample.blk")
}

fn sample() -> Board {
    board_core::blk::open(&sample_path()).expect("the sample board opens")
}

fn board_of(items: Vec<Item>) -> Board {
    let items = items.into_iter().map(|item| (item.id, Arc::new(item)));
    Board::new(items.collect(), vec![Page::new(1, "Page 1")], 0)
}

/// Letters that are all half as wide as they are tall.
struct EvenLetters;

impl Measure for EvenLetters {
    fn ends(&mut self, text: &str, font: Font) -> Vec<f64> {
        (1..=text.chars().count())
            .map(|count| count as f64 * font.em / 2.0)
            .collect()
    }
}
