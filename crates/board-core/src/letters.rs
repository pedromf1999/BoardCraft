//! One size for all the letters of a board, for those who want it: notes and
//! captions, with titles twice as large, however large the elements are and however close the
//! board was seen when they were made.
//!
//! A note keeps the scale it had before, so that it comes back when the
//! board is given free sizes again.

use crate::board::{Board, Item};
use crate::text::USUAL_POINTS;

/// The smallest and largest size, in points on a board seen at 100 %.
pub const SIZES: (f64, f64) = (0.1, 1e6);

/// How much larger titles are.
pub const TITLES: f64 = 2.0;

/// Where a note keeps its own scale.
const OWN: &str = "own_scale";

/// The scale of a note whose letters have this size.
pub fn scale_for(points: f64) -> f64 {
    points / USUAL_POINTS
}

/// A stored size, if it can be one.
pub fn valid(points: f64) -> Option<f64> {
    (points >= SIZES.0 && points <= SIZES.1).then_some(points)
}

/// The notes that do not have the scale that the board wants, and what it
/// is: only on this page, if there is one.
pub(crate) fn due(board: &Board, page: Option<i64>) -> Vec<(i64, f64)> {
    let wanted = board.text_size.map(scale_for);
    let notes = board.items.values().filter(|item| {
        item.kind == "text" && !item.is_pinned() && page.is_none_or(|page| page == item.page)
    });
    let scale = |item: &Item| {
        let Some(wanted) = wanted else {
            return item.number(OWN).filter(|own| *own > 0.0);
        };
        let now = board.to_board(item.id).scale();
        let factor = wanted / now;
        let is_due = factor.is_finite() && factor > 0.0 && (factor - 1.0).abs() > 1e-9;
        is_due.then_some(item.scale * factor)
    };
    notes
        .filter_map(|item| Some((item.id, scale(item)?)))
        .collect()
}

/// Gives a note the scale that `due` says. One that was just made has none
/// of its own to go back to.
pub(crate) fn settle(item: &mut Item, scale: f64, is_locked: bool, is_new: bool) {
    if !is_locked {
        item.set(OWN, None);
    } else if !is_new && !item.data.contains_key(OWN) {
        item.set(OWN, Some(item.scale.into()));
    }
    item.scale = scale;
}

/// The element went into another group, or out of one, where the same size
/// is another scale.
pub(crate) fn follow(item: &mut Item, before: f64) {
    if let Some(own) = item.number(OWN).filter(|_| before > 0.0) {
        item.set(OWN, Some((own * item.scale / before).into()));
    }
}

impl Board {
    /// Gives all letters one size, in points on a board seen at 100 %, or
    /// every element its own again.
    pub fn set_text_size(&mut self, points: Option<f64>) {
        self.text_size = points.and_then(valid);
        self.settle_letters(None);
    }

    pub(crate) fn settle_letters(&mut self, page: Option<i64>) {
        for (id, scale) in due(self, page) {
            if let Some(item) = self.items.get_mut(&id) {
                let item = std::sync::Arc::make_mut(item);
                settle(item, scale, self.text_size.is_some(), false);
            }
        }
    }

    /// The size of the usual letters of a note, in points on a board seen at
    /// 100 %.
    pub fn size_of_note(&self, id: i64) -> f64 {
        self.to_board(id).scale() * USUAL_POINTS
    }
}
