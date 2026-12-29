//! Copies of elements, between places, pages and boards.

use std::collections::HashMap;
use std::sync::Arc;

use crate::board::{Board, Item};
use crate::edit::Edit;
use crate::geom::{Point, Rect, Transform};
use crate::lines;
use crate::ops::{above_all, outermost, sort_by_height};
use crate::scene::Scene;

/// Elements taken from a board, as they were seen there.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    /// Everything, holders before what they hold.
    items: Vec<Item>,
    /// The elements that were chosen, and their places on the board: a group
    /// may have changed their size and turned them.
    roots: Vec<(i64, Transform)>,
    /// The box around them on the board.
    bounds: Option<Rect>,
}

impl Clip {
    pub fn copy(board: &Board, scene: &Scene, ids: &[i64]) -> Self {
        let mut roots = outermost(board, ids);
        sort_by_height(board, &mut roots);
        let items = board
            .with_contents(&roots)
            .into_iter()
            .filter_map(|id| board.item(id).cloned())
            .collect();
        // What is pinned is not on the board, but its copy will be.
        let pinned = scene.pinned.iter().filter(|node| roots.contains(&node.id));
        let bounds = pinned
            .map(|node| board.to_board(node.id).bounds_of(&node.bounds))
            .chain(scene.bounds_of_all(&roots))
            .reduce(Rect::union);
        Self {
            items,
            bounds,
            roots: roots
                .into_iter()
                .map(|id| (id, board.to_board(id)))
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    /// Adds the copies with their middle at `at`, or where the originals
    /// were, into `holder` or on the board. Returns the outermost ones.
    pub fn paste(&self, edit: &mut Edit<'_>, at: Option<Point>, holder: Option<i64>) -> Vec<i64> {
        let shift = match (at, self.bounds) {
            (Some(at), Some(bounds)) => {
                let middle = bounds.center();
                Point::new(at.x - middle.x, at.y - middle.y)
            }
            _ => Point::default(),
        };
        let inside = holder
            .map_or(Transform::IDENTITY, |holder| edit.board().to_board(holder))
            .inverse()
            .unwrap_or(Transform::IDENTITY);
        let mut z = above_all(edit.board(), edit.page_id(), holder);
        let mut copies: HashMap<i64, i64> = HashMap::new();
        let mut added = Vec::new();
        for item in &self.items {
            let mut copy = item.clone();
            copy.set("pin", None);
            // The picture gets a name with its own number.
            copy.picture_name = original_name(&item.picture_name, item.id);
            if let Some((_, to_board)) = self.roots.iter().find(|(id, _)| *id == item.id) {
                let mut to_board = *to_board;
                to_board.x0 += shift.x;
                to_board.y0 += shift.y;
                let to_parent = to_board.then(&inside);
                if to_parent != copy.to_parent() {
                    copy.set_to_parent(&to_parent);
                }
                copy.set_parent(holder);
                copy.z = z;
                z += 1.0;
            } else {
                let parent = item.parent().and_then(|id| copies.get(&id)).copied();
                copy.set_parent(parent);
            }
            let is_root = self.roots.iter().any(|(id, _)| *id == item.id);
            let id = edit.add(copy);
            copies.insert(item.id, id);
            if is_root {
                added.push(id);
            }
        }
        // Lines hold on to the copies of what they held, and not to the
        // originals.
        for (original, copy) in &copies {
            let Some(item) = self.items.iter().find(|item| item.id == *original) else {
                continue;
            };
            if item.data.contains_key("ends") {
                edit.update(*copy, |item| {
                    lines::change_held(item, |held| copies.get(&held).copied());
                });
            }
        }
        added
    }
}

/// Puts a page beside another one, with a copy of everything on it. Returns
/// where it is.
pub fn copy_page(board: &mut Board, at: usize) -> Option<usize> {
    let mut page = board.pages.get(at)?.clone();
    let from = page.id;
    page.id = board.new_page_id();
    page.name = (2..)
        .map(|count| format!("{} ({count})", page.name))
        .find(|name| board.pages.iter().all(|other| other.name != *name))?;
    let originals: Vec<Arc<Item>> = board
        .items
        .values()
        .filter(|item| item.page == from)
        .cloned()
        .collect();
    let copies: HashMap<i64, i64> = originals
        .iter()
        .map(|item| (item.id, board.new_id()))
        .collect();
    let copy_of = |id: i64| copies.get(&id).copied();
    for original in originals {
        let mut item = Item::clone(&original);
        item.id = copies[&original.id];
        item.page = page.id;
        item.picture_name = original_name(&original.picture_name, original.id);
        item.set_parent(original.parent().and_then(copy_of));
        if item.data.contains_key("ends") {
            lines::change_held(&mut item, copy_of);
        }
        if let Some(mut pin) = item.data.get("pin").cloned() {
            if let Some(after) = pin["after"].as_i64() {
                pin["after"] = copy_of(after).into();
            }
            item.set("pin", Some(pin));
        }
        board.items.insert(item.id, Arc::new(item));
    }
    board.pages.insert(at + 1, page);
    Some(at + 1)
}

/// `0012-house.png` was `house.png` before element 12 had it.
fn original_name(name: &str, id: i64) -> String {
    let start = format!("{id:04}-");
    name.strip_prefix(&start).unwrap_or("").to_owned()
}
