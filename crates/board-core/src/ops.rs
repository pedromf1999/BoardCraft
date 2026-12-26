//! What can be done to elements: moving, turning, grouping, ordering,
//! arranging. The window and the command line both use these.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::blk::local_time;
use crate::board::{Board, Color, Item};
use crate::edit::Edit;
use crate::geom::{Point, Rect, Transform};
use crate::scene::{self, BOARD, Look, Scene};
use crate::text::{Look as Letters, Text};

/// These elements without those whose group is among them too: a group
/// speaks for its contents.
pub fn outermost(board: &Board, ids: &[i64]) -> Vec<i64> {
    let chosen: HashSet<i64> = ids.iter().copied().collect();
    let mut seen = HashSet::new();
    ids.iter()
        .copied()
        .filter(|id| board.items.contains_key(id) && seen.insert(*id))
        .filter(|id| !board.holders(*id).iter().any(|over| chosen.contains(over)))
        .collect()
}

/// The locked group that is moved instead of this element, the outermost
/// one, or the element itself.
pub fn unlocked(board: &Board, id: i64) -> i64 {
    let is_locked = |id: &i64| board.item(*id).is_some_and(|item| item.flag("locked"));
    board.holders(id).into_iter().rfind(is_locked).unwrap_or(id)
}

/// Whether an element belongs to a picture or note, and not to a group.
pub fn is_attached(board: &Board, id: i64) -> bool {
    let holder = board.holder(id).and_then(|holder| board.item(holder));
    let is_stamp = board.item(id).is_some_and(|item| item.kind == "stamp");
    is_stamp || holder.is_some_and(|holder| holder.kind != "group")
}

pub(crate) fn is_group(board: &Board, id: i64) -> bool {
    board.item(id).is_some_and(|item| item.kind == "group")
}

/// What a group holds, without its stamps.
pub fn contents(board: &Board, id: i64) -> Vec<i64> {
    let is_stamp = |id: &i64| board.item(*id).is_some_and(|item| item.kind == "stamp");
    let mut held = board.held_by(id);
    held.retain(|id| !is_stamp(id));
    held
}

/// The groups directly under one, or on the board, that have nothing left.
fn remove_empty_groups(edit: &mut Edit<'_>, candidates: Vec<i64>) {
    let mut waiting = candidates;
    while let Some(id) = waiting.pop() {
        if is_group(edit.board(), id) && contents(edit.board(), id).is_empty() {
            waiting.extend(edit.board().holder(id));
            for gone in edit.board().with_contents(&[id]) {
                edit.remove(gone);
            }
        }
    }
}

/// Deletes elements with everything they hold. Groups left empty go too,
/// and lines that were fastened to them stay where they were seen.
pub fn delete(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64]) {
    let holders: Vec<i64> = ids
        .iter()
        .filter_map(|id| edit.board().holder(*id))
        .collect();
    let gone = edit.board().with_contents(ids);
    for id in &gone {
        edit.remove(*id);
    }
    remove_empty_groups(edit, holders);
    let_go_of_missing(edit, scene);
}

/// Lines fastened to something that is no longer there stay as they are
/// seen now.
fn let_go_of_missing(edit: &mut Edit<'_>, scene: &Scene) {
    let loose: Vec<i64> = edit
        .board()
        .items
        .iter()
        .filter(|(_, item)| {
            let missing = |name: &str| {
                crate::scene::line_end(item, name)
                    .is_some_and(|id| !edit.board().items.contains_key(&id))
            };
            item.kind == "draw" && (missing("start") || missing("end"))
        })
        .map(|(id, _)| *id)
        .collect();
    for id in loose {
        let board = edit.board();
        let stays = |name: &str| {
            let end = crate::scene::line_end(board.item(id)?, name)?;
            board.items.contains_key(&end).then_some(end)
        };
        let (start, end) = (stays("start"), stays("end"));
        let seen = scene.node(id).and_then(|node| match &*node.look {
            Look::Stroke { points, .. } if points.len() == 2 => Some(points.clone()),
            _ => None,
        });
        edit.update(id, |item| {
            if let Some(points) = seen {
                set_points(item, &points);
            }
            set_ends(item, start, end);
        });
    }
}

pub fn set_points(item: &mut Item, points: &[Point]) {
    let points: Vec<Value> = points.iter().map(|p| json!([p.x, p.y])).collect();
    item.set("points", Some(points.into()));
}

/// What the ends of a line are fastened to.
pub fn set_ends(item: &mut Item, start: Option<i64>, end: Option<i64>) {
    let mut ends = serde_json::Map::new();
    for (name, id) in [("start", start), ("end", end)] {
        if let Some(id) = id {
            ends.insert(name.to_owned(), json!({ "item": id }));
        }
    }
    item.set("ends", (!ends.is_empty()).then(|| ends.into()));
}

/// Moves elements on the board. Their other numbers do not change at all.
pub fn move_by(edit: &mut Edit<'_>, ids: &[i64], by: Point) {
    for id in outermost(edit.board(), ids) {
        let Some(inside) = edit.board().around(id).inverse() else {
            continue;
        };
        let by = Point::new(
            inside.a * by.x + inside.c * by.y,
            inside.b * by.x + inside.d * by.y,
        );
        edit.update(id, |item| {
            item.position = Point::new(item.position.x + by.x, item.position.y + by.y);
        });
    }
}

/// Applies a transform of the board to elements, as if they were drawn on
/// a sheet that is moved, turned or stretched.
pub fn transform(edit: &mut Edit<'_>, ids: &[i64], by: &Transform) {
    for id in outermost(edit.board(), ids) {
        let around = edit.board().around(id);
        let Some(inside) = around.inverse() else {
            continue;
        };
        let to_parent = edit.board().to_board(id).then(by).then(&inside);
        edit.update(id, |item| {
            if item.kind == "stamp" {
                // It always stands upright, so only its size changes.
                item.position = Point::new(to_parent.x0, to_parent.y0);
                item.scale *= by.scale();
            } else {
                item.set_to_parent(&to_parent);
            }
        });
    }
}

/// Grows or shrinks elements around a point.
pub fn scale_around(edit: &mut Edit<'_>, ids: &[i64], center: Point, factor: f64) {
    if !(factor.is_finite() && factor > 0.0) {
        return;
    }
    for id in outermost(edit.board(), ids) {
        let around = edit.board().around(id);
        let Some(inside) = around.inverse() else {
            continue;
        };
        let at = around.apply(edit.item(id).map_or(Point::default(), |i| i.position));
        let to = inside.apply(center.towards(at, factor));
        edit.update(id, |item| {
            item.position = to;
            item.scale *= factor;
        });
    }
}

pub fn rotate_around(edit: &mut Edit<'_>, ids: &[i64], center: Point, degrees: f64) {
    let there = Transform::of_element(Point::default(), 1.0, degrees, 1.0, (1.0, 1.0));
    let to = there.apply(center);
    let by = Transform {
        x0: center.x - to.x,
        y0: center.y - to.y,
        ..there
    };
    transform(edit, ids, &by);
}

/// Mirrors each element in its place.
pub fn flip(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64], left_right: bool) {
    for id in outermost(edit.board(), ids) {
        let Some(center) = middle_of(scene, id) else {
            continue;
        };
        let by = if left_right {
            Transform {
                a: -1.0,
                x0: 2.0 * center.x,
                ..Transform::IDENTITY
            }
        } else {
            Transform {
                d: -1.0,
                y0: 2.0 * center.y,
                ..Transform::IDENTITY
            }
        };
        if edit.item(id).is_some_and(|item| item.kind != "stamp") {
            transform(edit, &[id], &by);
        }
    }
}

/// The middle of an element without its caption or title, on the board.
fn middle_of(scene: &Scene, id: i64) -> Option<Point> {
    let node = scene.node(id)?;
    let body = node.look.body().unwrap_or(node.bounds);
    Some(node.to_board.apply(body.center()))
}

/// Takes away scale, rotation, flip and stretch. The middle stays.
pub fn reset(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64]) {
    for id in outermost(edit.board(), ids) {
        let (Some(node), Some(inside)) = (scene.node(id), edit.board().around(id).inverse()) else {
            continue;
        };
        let body = node.look.body().unwrap_or(node.bounds).center();
        let middle = inside.apply(node.to_board.apply(body));
        edit.update(id, |item| {
            item.scale = 1.0;
            item.rotation = 0.0;
            item.flip = 1.0;
            item.set("stretch", None);
            item.position = Point::new(middle.x - body.x, middle.y - body.y);
        });
    }
}

/// Opposite corner or side of a box that stays while the other is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// -1 is left or top, 1 is right or bottom, 0 is the middle of a side.
    pub x: i8,
    pub y: i8,
}

impl Handle {
    pub const CORNERS: [Self; 4] = [
        Self { x: -1, y: -1 },
        Self { x: 1, y: -1 },
        Self { x: 1, y: 1 },
        Self { x: -1, y: 1 },
    ];
    pub const SIDES: [Self; 4] = [
        Self { x: 0, y: -1 },
        Self { x: 1, y: 0 },
        Self { x: 0, y: 1 },
        Self { x: -1, y: 0 },
    ];

    pub fn is_corner(self) -> bool {
        self.x != 0 && self.y != 0
    }

    pub fn opposite(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }

    pub fn on(self, rect: &Rect) -> Point {
        let along = |side: i8, low: f64, high: f64| match side {
            -1 => low,
            0 => f64::midpoint(low, high),
            _ => high,
        };
        Point::new(
            along(self.x, rect.left, rect.right),
            along(self.y, rect.top, rect.bottom),
        )
    }
}

/// Which sides of an element can be dragged: a note's change its width, a
/// picture's stretch it.
pub fn has_sides(board: &Board, id: i64) -> [bool; 2] {
    let Some(item) = board.item(id) else {
        return [false; 2];
    };
    let is_straight = {
        let turn = item.rotation.rem_euclid(90.0);
        turn.min(90.0 - turn) < 1e-6
    };
    match item.kind.as_str() {
        "text" => [true, false],
        // The file stretches after turning, so a tilted picture would lean
        // over instead.
        "pixmap" => [is_straight; 2],
        _ => [false; 2],
    }
}

/// The narrowest note.
const NARROWEST_NOTE: f64 = 24.0;

/// Drags a side of an element so that it is as wide or high as `factor`
/// times what it was. The other side stays.
pub fn drag_side(edit: &mut Edit<'_>, scene: &Scene, id: i64, handle: Handle, factor: f64) {
    let Some(node) = scene.node(id) else {
        return;
    };
    let factor = factor.max(1e-3);
    let body = node.look.body().unwrap_or(node.bounds);
    let kind = edit.item(id).map(|item| item.kind.clone());
    if kind.as_deref() == Some("text") {
        let width = (body.width() * factor).max(NARROWEST_NOTE);
        let shift = if handle.x < 0 {
            body.width() - width
        } else {
            0.0
        };
        edit.update(id, |item| {
            let origin = item.to_parent().apply(Point::new(shift, 0.0));
            item.position = origin;
            item.set("text_width", Some(width.into()));
        });
        return;
    }
    let still = handle.opposite().on(&body);
    let along = |side: i8| if side == 0 { 1.0 } else { factor };
    let stretch = Transform {
        a: along(handle.x),
        d: along(handle.y),
        x0: still.x * (1.0 - along(handle.x)),
        y0: still.y * (1.0 - along(handle.y)),
        ..Transform::IDENTITY
    };
    edit.update(id, |item| {
        let to_parent = stretch.then(&item.to_parent());
        item.set_to_parent(&to_parent);
    });
}

/// Puts elements above or below everything beside them.
pub fn raise(edit: &mut Edit<'_>, ids: &[i64], to_top: bool) {
    let mut by_holder: HashMap<Option<i64>, Vec<i64>> = HashMap::new();
    for id in outermost(edit.board(), ids) {
        by_holder
            .entry(edit.board().holder(id))
            .or_default()
            .push(id);
    }
    for (holder, mut ids) in by_holder {
        sort_by_height(edit.board(), &mut ids);
        let others = heights_beside(edit.board(), edit.page_id(), holder, &ids);
        let Some((lowest, highest)) = others else {
            continue;
        };
        let count = ids.len();
        for (at, id) in ids.into_iter().enumerate() {
            let z = if to_top {
                highest + 1.0 + at as f64
            } else {
                lowest - (count - at) as f64
            };
            edit.update(id, |item| item.z = z);
        }
    }
}

pub fn sort_by_height(board: &Board, ids: &mut [i64]) {
    ids.sort_by(|a, b| match (board.item(*a), board.item(*b)) {
        (Some(a), Some(b)) => crate::scene::drawing_order(a, b),
        _ => std::cmp::Ordering::Equal,
    });
}

/// The lowest and highest place among what one element holds, or the board,
/// without `ids`.
fn heights_beside(
    board: &Board,
    page: i64,
    holder: Option<i64>,
    ids: &[i64],
) -> Option<(f64, f64)> {
    board
        .items
        .iter()
        .filter(|(id, item)| item.page == page && !ids.contains(id) && !item.is_pinned())
        .filter(|(_, item)| holder.is_some() || item.parent().is_none())
        .filter(|(id, item)| {
            (holder.is_none() && item.parent().is_none()) || board.holder(**id) == holder
        })
        .map(|(_, item)| (item.z, item.z))
        .reduce(|(low, high), (z, _)| (low.min(z), high.max(z)))
}

/// The place above everything that one element holds, or the board.
pub fn above_all(board: &Board, page: i64, holder: Option<i64>) -> f64 {
    heights_beside(board, page, holder, &[]).map_or(0.0, |(_, highest)| highest + 1.0)
}

/// Puts elements into a group, or on the board, where they are seen.
pub fn put_in(edit: &mut Edit<'_>, ids: &[i64], holder: Option<i64>) {
    let mut ids = outermost(edit.board(), ids);
    // Nothing goes into itself or into what it holds.
    if let Some(holder) = holder {
        let over = edit.board().holders(holder);
        ids.retain(|id| *id != holder && !over.contains(id));
    }
    ids.retain(|id| edit.board().holder(*id) != holder);
    let Some(inside) = holder
        .map_or(Transform::IDENTITY, |holder| edit.board().to_board(holder))
        .inverse()
    else {
        return;
    };
    sort_by_height(edit.board(), &mut ids);
    let mut left = Vec::new();
    for id in ids {
        left.extend(edit.board().holder(id));
        let to_board = edit.board().to_board(id);
        let around = edit.board().around(id);
        let z = above_all(edit.board(), edit.page_id(), holder);
        edit.update(id, |item| {
            // A stamp has no rotation of its own to take along.
            if item.kind == "stamp" {
                item.scale *= around.scale() * inside.scale();
                let at = inside.apply(Point::new(to_board.x0, to_board.y0));
                item.position = at;
            } else {
                item.set_to_parent(&to_board.then(&inside));
            }
            item.set_parent(holder);
            item.z = z;
        });
    }
    remove_empty_groups(edit, left);
}

/// What a new group of these elements would hold. Nothing is taken out of a
/// group it is in: elements of different groups bring all of theirs along,
/// up to where they meet.
pub fn gathered(board: &Board, ids: &[i64]) -> (Vec<i64>, Option<i64>) {
    let groups_over = |id: i64| -> Vec<i64> {
        let mut over = board.holders(id);
        over.retain(|id| is_group(board, *id));
        over
    };
    let ids = outermost(board, ids);
    let Some((first, rest)) = ids.split_first() else {
        return (Vec::new(), None);
    };
    let meeting = groups_over(*first)
        .into_iter()
        .find(|group| rest.iter().all(|id| groups_over(*id).contains(group)));
    let mut gathered: Vec<i64> = Vec::new();
    for id in ids {
        let mut top = id;
        while board.holder(top) != meeting {
            let Some(over) = board.holder(top) else {
                break;
            };
            top = over;
        }
        if !gathered.contains(&top) {
            gathered.push(top);
        }
    }
    (gathered, meeting)
}

pub const GROUP_COLOR: Color = Color([30, 30, 30, 255]);

/// Makes a group of elements and returns it. They stay where they are.
pub fn group(edit: &mut Edit<'_>, ids: &[i64]) -> Option<i64> {
    let (ids, holder) = gathered(edit.board(), ids);
    let heights = ids.iter().filter_map(|id| Some(edit.item(*id)?.z));
    let z = heights.reduce(f64::max)?;
    let now = local_time();
    let mut group = Item::new("group");
    group.z = z;
    group.set("box_color", Some(GROUP_COLOR.to_json()));
    group.set("locked", Some(false.into()));
    group.set("created", Some(now.clone().into()));
    group.set("modified", Some(now.into()));
    group.set("title", Some("".into()));
    group.set("title_align", Some("center".into()));
    group.set("header_color", Some(Value::Null));
    group.set_parent(holder);
    let group = edit.add(group);
    for id in ids {
        edit.update(id, |item| item.set_parent(Some(group)));
    }
    edit.select(vec![group]);
    Some(group)
}

/// Takes groups apart. What they held stays where it is seen.
pub fn ungroup(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64]) {
    let groups: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| is_group(edit.board(), *id))
        .collect();
    let mut freed = Vec::new();
    for group in groups {
        let Some(item) = edit.item(group) else {
            continue;
        };
        let (to_parent, z) = (item.to_parent(), item.z);
        let holder = edit.board().holder(group);
        let mut inside = contents(edit.board(), group);
        sort_by_height(edit.board(), &mut inside);
        // They take the group's place in the order: above what was under
        // it, and under what was above it.
        let next = edit
            .board()
            .items
            .iter()
            .filter(|(id, item)| {
                item.page == edit.page_id() && item.z > z && edit.board().holder(**id) == holder
            })
            .map(|(_, item)| item.z)
            .fold(f64::INFINITY, f64::min);
        let room = if next.is_finite() { next - z } else { 1.0 };
        let count = inside.len() as f64;
        for (at, id) in inside.iter().enumerate() {
            edit.update(*id, |item| {
                if to_parent != Transform::IDENTITY {
                    let whole = item.to_parent().then(&to_parent);
                    item.set_to_parent(&whole);
                }
                item.set_parent(holder);
                item.z = z + room * at as f64 / count;
            });
        }
        for id in edit.board().with_contents(&[group]) {
            edit.remove(id);
        }
        freed.extend(inside);
    }
    let_go_of_missing(edit, scene);
    if !freed.is_empty() {
        edit.select(freed);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Height,
    Width,
    Size,
}

/// Scales elements so that they are all as high or wide as they are on
/// average, or take up the same area.
pub fn make_equal(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64], what: Match) {
    let measured: Vec<(i64, Rect, f64)> = outermost(edit.board(), ids)
        .into_iter()
        .filter_map(|id| {
            let bounds = scene.bounds_of(id)?;
            let size = match what {
                Match::Height => bounds.height(),
                Match::Width => bounds.width(),
                Match::Size => (bounds.width() * bounds.height()).sqrt(),
            };
            (size > 0.0).then_some((id, bounds, size))
        })
        .collect();
    if measured.len() < 2 {
        return;
    }
    let average = measured.iter().map(|(_, _, size)| size).sum::<f64>() / measured.len() as f64;
    for (id, bounds, size) in measured {
        scale_around(edit, &[id], bounds.center(), average / size);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    /// Close together, in a shape close to a square.
    Optimal,
    Row,
    Column,
    /// In rows and columns.
    Grid,
}

/// Puts elements side by side, `gap` apart, around where they were.
pub fn arrange(edit: &mut Edit<'_>, scene: &Scene, ids: &[i64], how: Arrangement, gap: f64) {
    let ids = outermost(edit.board(), ids);
    let mut boxes: Vec<(i64, Rect)> = ids
        .into_iter()
        .filter_map(|id| Some((id, scene.bounds_of(id)?)))
        .collect();
    let Some(before) = boxes.iter().map(|(_, rect)| *rect).reduce(Rect::union) else {
        return;
    };
    // In reading order, except in a row or column, which keeps its own.
    let rows = |rect: &Rect| {
        let height = before.height().max(f64::MIN_POSITIVE);
        ((rect.center().y - before.top) / height * (boxes.len() as f64).sqrt()).floor()
    };
    let order: HashMap<i64, f64> = boxes.iter().map(|(id, rect)| (*id, rows(rect))).collect();
    boxes.sort_by(|(a, ra), (b, rb)| {
        let (ca, cb) = (ra.center(), rb.center());
        match how {
            Arrangement::Row => ca.x.total_cmp(&cb.x),
            Arrangement::Column => ca.y.total_cmp(&cb.y),
            Arrangement::Grid => order[a].total_cmp(&order[b]).then(ca.x.total_cmp(&cb.x)),
            Arrangement::Optimal => rb.height().total_cmp(&ra.height()),
        }
    });
    let sizes: Vec<(f64, f64)> = boxes
        .iter()
        .map(|(_, rect)| (rect.width(), rect.height()))
        .collect();
    let places = arranged(&sizes, how, gap);
    let after = places
        .iter()
        .zip(&sizes)
        .map(|(place, size)| Rect::from_size(place.x, place.y, size.0, size.1))
        .reduce(Rect::union)
        .unwrap_or(before);
    let shift = Point::new(
        before.center().x - after.center().x,
        before.center().y - after.center().y,
    );
    for ((id, rect), place) in boxes.iter().zip(places) {
        let by = Point::new(place.x + shift.x - rect.left, place.y + shift.y - rect.top);
        move_by(edit, &[*id], by);
    }
}

/// The top left of each box, for boxes of these sizes.
pub fn arranged(sizes: &[(f64, f64)], how: Arrangement, gap: f64) -> Vec<Point> {
    let columns = match how {
        Arrangement::Row => sizes.len(),
        Arrangement::Column => 1,
        Arrangement::Grid => (sizes.len() as f64).sqrt().ceil() as usize,
        Arrangement::Optimal => return packed(sizes, gap),
    }
    .max(1);
    let mut widths = vec![0.0_f64; columns];
    let mut heights = vec![0.0_f64; sizes.len().div_ceil(columns)];
    for (at, (width, height)) in sizes.iter().enumerate() {
        widths[at % columns] = widths[at % columns].max(*width);
        heights[at / columns] = heights[at / columns].max(*height);
    }
    let start = |sizes: &[f64], at: usize| sizes[..at].iter().sum::<f64>() + gap * at as f64;
    (0..sizes.len())
        .map(|at| Point::new(start(&widths, at % columns), start(&heights, at / columns)))
        .collect()
}

/// Packs boxes, the highest first, for several widths of the whole, and
/// keeps the most square result.
fn packed(sizes: &[(f64, f64)], gap: f64) -> Vec<Point> {
    let sizes: Vec<(f64, f64)> = sizes.iter().map(|(w, h)| (w + gap, h + gap)).collect();
    let area: f64 = sizes.iter().map(|(w, h)| w * h).sum();
    let widest = sizes.iter().map(|(w, _)| *w).fold(0.0, f64::max);
    let mut best: Option<(f64, Vec<Point>)> = None;
    for step in 0..24 {
        let width = widest.max(area.sqrt() * (0.8 + 0.05 * f64::from(step)));
        let (places, height, used) = pack_into(&sizes, width);
        let side = height.max(used);
        if best.as_ref().is_none_or(|(other, _)| side < *other) {
            best = Some((side, places));
        }
    }
    best.map(|(_, places)| places).unwrap_or_default()
}

/// Puts each box as high as it goes under the ones already there. Returns
/// also the height and width that came out.
fn pack_into(sizes: &[(f64, f64)], width: f64) -> (Vec<Point>, f64, f64) {
    // The lower edge of what is there: from this x on, this far down.
    let mut edge: Vec<(f64, f64)> = vec![(0.0, 0.0)];
    let mut places = Vec::with_capacity(sizes.len());
    let (mut lowest, mut used) = (0.0_f64, 0.0_f64);
    let slack = width * 1e-9;
    for (w, h) in sizes {
        let down = |x: f64| {
            edge.iter()
                .enumerate()
                .filter(|(at, (start, _))| {
                    let end = edge.get(at + 1).map_or(f64::INFINITY, |next| next.0);
                    *start < x + w - slack && end > x + slack
                })
                .map(|(_, (_, y))| *y)
                .fold(0.0, f64::max)
        };
        let (x, y) = edge
            .iter()
            .map(|(x, _)| *x)
            .filter(|x| x + w <= width + slack)
            .map(|x| (x, down(x)))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)))
            .unwrap_or((0.0, lowest));
        places.push(Point::new(x, y));
        let (right, bottom) = (x + w, y + h);
        lowest = lowest.max(bottom);
        used = used.max(right);
        let after = edge
            .iter()
            .rev()
            .find(|(start, _)| *start <= right + slack)
            .map_or(0.0, |(_, y)| *y);
        edge.retain(|(start, _)| *start < x - slack || *start > right + slack);
        edge.push((x, bottom));
        edge.push((right, after));
        edge.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    (places, lowest, used)
}

/// A box that is being moved, against the boxes it can line up with.
/// Returns how much further to move it, and the lines that now match.
pub fn snap_to_boxes(moving: &Rect, others: &[Rect], reach: f64) -> (Point, Vec<[Point; 2]>) {
    // Sides that touch come first; then sides beside each other line up.
    let mut best_x: Option<(f64, Rect)> = None;
    let mut best_y: Option<(f64, Rect)> = None;
    let keep = |best: &mut Option<(f64, Rect)>, by: f64, other: &Rect| {
        if by.abs() <= reach && best.is_none_or(|(least, _)| by.abs() < least.abs()) {
            *best = Some((by, *other));
        }
    };
    for other in others {
        let near_rows = moving.top < other.bottom + reach && moving.bottom > other.top - reach;
        let near_columns = moving.left < other.right + reach && moving.right > other.left - reach;
        if near_rows {
            keep(&mut best_x, other.right - moving.left, other);
            keep(&mut best_x, other.left - moving.right, other);
        }
        if near_columns {
            keep(&mut best_y, other.bottom - moving.top, other);
            keep(&mut best_y, other.top - moving.bottom, other);
        }
    }
    if let (Some((_, other)), None) = (best_x, best_y) {
        keep(&mut best_y, other.top - moving.top, &other);
        keep(&mut best_y, other.bottom - moving.bottom, &other);
    } else if let (None, Some((_, other))) = (best_x, best_y) {
        keep(&mut best_x, other.left - moving.left, &other);
        keep(&mut best_x, other.right - moving.right, &other);
    }
    let by = Point::new(
        best_x.map_or(0.0, |(by, _)| by),
        best_y.map_or(0.0, |(by, _)| by),
    );
    let moved = Rect::new(
        moving.left + by.x,
        moving.top + by.y,
        moving.right + by.x,
        moving.bottom + by.y,
    );
    let mut lines = Vec::new();
    if let Some((_, other)) = best_x {
        let both = moved.union(other);
        let x = [other.left, other.right]
            .into_iter()
            .min_by(|a, b| {
                let distance = |x: f64| (x - moved.left).abs().min((x - moved.right).abs());
                distance(*a).total_cmp(&distance(*b))
            })
            .unwrap_or(other.left);
        lines.push([Point::new(x, both.top), Point::new(x, both.bottom)]);
    }
    if let Some((_, other)) = best_y {
        let both = moved.union(other);
        let y = [other.top, other.bottom]
            .into_iter()
            .min_by(|a, b| {
                let distance = |y: f64| (y - moved.top).abs().min((y - moved.bottom).abs());
                distance(*a).total_cmp(&distance(*b))
            })
            .unwrap_or(other.top);
        lines.push([Point::new(both.left, y), Point::new(both.right, y)]);
    }
    (by, lines)
}

/// Marks an element whose words changed.
/// The letters of a note that have to change when its box gets another
/// colour: those in the black or white that went with the old one. Blackboard
/// writes that colour as if it was chosen. `None` when both have the same.
pub fn ink_to_free(item: &Item, color: Color) -> Option<Color> {
    let old = item.color("box_color").unwrap_or(Color::BLACK);
    let ink = |color: Color| color.over(BOARD).ink();
    (item.kind == "text" && ink(old) != ink(color)).then(|| ink(old))
}

/// Gives the letters of this colour the one that suits what is behind them.
pub fn free_ink(look: &mut Letters, ink: Color) {
    if look.color == Some(ink) {
        look.color = None;
    }
}

pub fn free_ink_in(text: &mut Text, ink: Color) {
    for line in text.lines_mut() {
        for run in &mut line.runs {
            free_ink(&mut run.look, ink);
        }
        free_ink(&mut line.end, ink);
    }
}

/// Sets something of an element. The words of a note stay readable when its
/// box gets another colour.
pub fn set_value(item: &mut Item, key: &str, value: Value) {
    let color = Color::from_json(&value).filter(|_| key == "box_color");
    if let Some(ink) = color.and_then(|color| ink_to_free(item, color)) {
        let old = scene::text_of(item);
        let mut text = old.clone();
        free_ink_in(&mut text, ink);
        if text != old {
            item.set("html", Some(text.to_html().into()));
        }
    }
    item.set(key, Some(value));
}

pub fn note_edited(item: &mut Item) {
    item.set("modified", Some(local_time().into()));
}

/// A new element with its dates.
pub fn new_item(kind: &str) -> Item {
    let mut item = Item::new(kind);
    let now = local_time();
    item.set("created", Some(now.clone().into()));
    item.set("modified", Some(now.into()));
    item
}

/// A new note, empty, with this colour.
pub fn new_note(color: Color) -> Item {
    let mut item = new_item("text");
    item.set("text", Some("".into()));
    item.set("html", Some("".into()));
    item.set("box_color", Some(color.to_json()));
    item.set("title", Some("".into()));
    item.set("title_align", Some("center".into()));
    item.set("header_color", Some(Value::Null));
    item
}

/// A new picture from the bytes of a file. `None` when it is not one.
pub fn new_picture(bytes: std::sync::Arc<[u8]>, name: Option<&str>) -> Option<Item> {
    let [width, height] = crate::picture::size_of(&bytes, 0)?;
    let mut item = new_item("pixmap");
    item.set("filename", Some(name.map_or(Value::Null, Value::from)));
    item.set("opacity", Some(json!(1.0)));
    item.set("grayscale", Some(false.into()));
    item.set("outline_width", Some(0.into()));
    item.set("outline_color", Some(Color([85, 179, 59, 255]).to_json()));
    item.set("caption", Some("".into()));
    item.set("caption_color", Some(crate::scene::USUAL_BAND.to_json()));
    let crop = json!([0.0, 0.0, f64::from(width), f64::from(height)]);
    item.set("crop", Some(crop));
    item.picture_name = name
        .map(|name| {
            let after = name.rfind(['/', '\\']).map_or(0, |at| at + 1);
            name[after..].to_owned()
        })
        .unwrap_or_default();
    item.picture = Some(bytes);
    Some(item)
}

/// Lets lines with a drawn path follow what they are fastened to. `scene`
/// is the board before the change. Straight lines need nothing: they are
/// always drawn from one element to the other.
pub fn carry_lines(edit: &mut Edit<'_>, scene: &Scene) {
    let mut changes: Vec<(i64, Vec<Point>)> = Vec::new();
    for (id, item) in &edit.board().items {
        if item.kind != "draw" || !item.data.contains_key("ends") {
            continue;
        }
        let Some(points) = crate::scene::points_of(item) else {
            continue;
        };
        let Some(before) = scene.node(*id).map(|node| node.to_board) else {
            continue;
        };
        let now = edit.board().to_board(*id);
        let Some(back) = now.inverse().filter(|_| points.len() > 2) else {
            continue;
        };
        // How far each end has to go on the board.
        let moved = |name: &str, end: Point| {
            let held = crate::scene::line_end(item, name).and_then(|held| {
                let node = scene.node(held)?;
                let middle = node.look.body()?.center();
                let was = node.to_board.apply(middle);
                let is = edit.board().to_board(held).apply(middle);
                Some(Point::new(is.x - was.x, is.y - was.y))
            });
            held.unwrap_or_else(|| {
                let (was, is) = (before.apply(end), now.apply(end));
                Point::new(is.x - was.x, is.y - was.y)
            })
        };
        let (start, end) = (
            moved("start", points[0]),
            moved("end", points[points.len() - 1]),
        );
        if start == Point::default() && end == Point::default() && before == now {
            continue;
        }
        let last = (points.len() - 1) as f64;
        let points = points
            .iter()
            .enumerate()
            .map(|(at, point)| {
                let was = before.apply(*point);
                let by = start.towards(end, at as f64 / last);
                back.apply(Point::new(was.x + by.x, was.y + by.y))
            })
            .collect();
        changes.push((*id, points));
    }
    for (id, points) in changes {
        edit.update(id, |item| set_points(item, &points));
    }
}

/// Where something goes among the layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Above,
    Below,
    /// Into a group, above what it holds.
    Inside,
}

/// Puts elements right above or below another one, in the same group.
pub fn put_beside(edit: &mut Edit<'_>, ids: &[i64], other: i64, how: Beside) {
    let board = edit.board();
    let mut ids = outermost(board, ids);
    let over = board.holders(other);
    ids.retain(|id| *id != other && !over.contains(id) && !is_attached(board, *id));
    if ids.is_empty() || (how == Beside::Inside && !is_group(board, other)) {
        return;
    }
    let holder = if how == Beside::Inside {
        Some(other)
    } else {
        board.holder(other)
    };
    if holder.is_some_and(|holder| !is_group(board, holder)) {
        return;
    }
    sort_by_height(board, &mut ids);
    put_in(edit, &ids, holder);
    if how == Beside::Inside {
        raise(edit, &ids, true);
        return;
    }
    let page = edit.page_id();
    let board = edit.board();
    let mut order: Vec<i64> = board
        .items
        .iter()
        .filter(|(id, item)| item.page == page && !item.is_pinned() && !ids.contains(id))
        .map(|(id, _)| *id)
        .filter(|id| board.holder(*id) == holder)
        .collect();
    sort_by_height(board, &mut order);
    let Some(at) = order.iter().position(|id| *id == other) else {
        return;
    };
    let at = if how == Beside::Above { at + 1 } else { at };
    let height = |at: usize| Some(board.item(*order.get(at)?)?.z);
    let below = at.checked_sub(1).and_then(height);
    let above = height(at);
    let count = ids.len() as f64;
    let (from, step) = match (below, above) {
        (Some(below), Some(above)) => (below, (above - below) / (count + 1.0)),
        (Some(below), None) => (below, 1.0),
        (None, Some(above)) => (above - count - 1.0, 1.0),
        (None, None) => (0.0, 1.0),
    };
    let has_room =
        step > 0.0 && from + step > from && from + step * count < from + step * (count + 1.0);
    if has_room {
        for (at, id) in ids.iter().enumerate() {
            edit.update(*id, |item| item.z = from + step * (at + 1) as f64);
        }
        return;
    }
    // Several have the same height: all get one of their own.
    order.splice(at..at, ids);
    let first = order
        .first()
        .and_then(|id| edit.item(*id))
        .map_or(0.0, |item| item.z);
    for (at, id) in order.into_iter().enumerate() {
        edit.update(id, |item| item.z = first + at as f64);
    }
}
