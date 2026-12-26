//! Notes and pictures pinned to the window, in the Pins panel.
//!
//! Each is at the left of the panel or right beside another one, and goes
//! up until it touches what is above it. So the panel stays tidy whatever
//! is opened, folded or made wider.

use serde_json::{Value, json};

use crate::board::{Board, Item};
use crate::edit::Edit;
use crate::geom::{Point, Rect, Transform};
use crate::ops::above_all;
use crate::text::Text;

/// The space between two pins, in points on the screen.
pub const GAP: f64 = 8.0;
/// How high a pinned element is among the others: above them all.
const PINNED_Z: f64 = 1_099_511_627_776.0;
/// How wide a pinned picture is at first, and may become.
const PICTURE_WIDTH: f64 = 240.0;
const WIDTHS: (f64, f64) = (80.0, 1200.0);

/// How wide a pinned note may become, in the size of its letters: about 45
/// of them in a line.
const WIDEST_NOTE: f64 = 30.0;

/// What the panel has for its notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// The size their letters are shown at.
    pub points: f64,
    /// How wide the panel can be inside, in points on the screen.
    pub width: f64,
}

impl Room {
    /// The widest a note with this text can be, in its own units. Longer
    /// lines go on in the next row.
    pub fn widest(&self, text: &Text) -> f64 {
        let widest = (WIDEST_NOTE * self.points).min(self.width);
        widest * usual_points(text) / self.points
    }
}

/// Where a pin goes: how many are before it, and beside which it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub order: i64,
    pub after: Option<i64>,
}

fn value<'a>(item: &'a Item, key: &str) -> Option<&'a Value> {
    item.data.get("pin")?.get(key)
}

pub fn spot(item: &Item) -> Spot {
    Spot {
        order: value(item, "order").and_then(Value::as_i64).unwrap_or(0),
        after: value(item, "after").and_then(Value::as_i64),
    }
}

/// Folded into a label.
pub fn is_folded(item: &Item) -> bool {
    value(item, "minimized").and_then(Value::as_bool) == Some(true)
}

/// The pinned elements of a page, in their order.
pub fn pinned(board: &Board, page: i64) -> Vec<i64> {
    let items = board.items.values();
    let mut pins: Vec<&Item> = items
        .map(AsRef::as_ref)
        .filter(|item| item.page == page && item.is_pinned())
        .collect();
    pins.sort_by_key(|item| (spot(item).order, item.id));
    pins.into_iter().map(|item| item.id).collect()
}

/// Places boxes of these sizes, each beside another one or at the left.
/// One that would end past `room` goes to the left, under the others.
pub fn arrange(pins: &[(i64, Option<i64>, (f64, f64))], room: f64) -> Vec<Rect> {
    let mut places: Vec<Rect> = Vec::with_capacity(pins.len());
    for (_, after, (width, height)) in pins {
        let beside = after.and_then(|after| {
            let at = pins.iter().position(|(id, ..)| *id == after)?;
            places.get(at)
        });
        let left = beside
            .map(|beside| beside.right + GAP)
            .filter(|left| left + width <= room)
            .unwrap_or(0.0);
        let under = |place: &&Rect| place.left < left + width && place.right > left;
        let top = places
            .iter()
            .filter(under)
            .map(|place| place.bottom + GAP)
            .fold(0.0, f64::max);
        places.push(Rect::from_size(left, top, *width, *height));
    }
    places
}

/// The order that puts one of the pins closest to where it was dropped.
pub fn dropped(
    pins: &[(i64, Option<i64>, (f64, f64))],
    id: i64,
    at: Point,
    room: f64,
) -> Vec<(i64, Option<i64>)> {
    let Some(from) = pins.iter().position(|(other, ..)| *other == id) else {
        return Vec::new();
    };
    let moved = pins[from];
    let mut rest = pins.to_vec();
    rest.remove(from);
    // What was beside it goes where it was.
    for pin in &mut rest {
        if pin.1 == Some(id) {
            pin.1 = moved.1;
        }
    }
    let mut best: Option<(f64, Vec<_>)> = None;
    for order in 0..=rest.len() {
        let beside = rest[..order].iter().map(|pin| Some(pin.0));
        for after in std::iter::once(None).chain(beside) {
            let mut tried = rest.clone();
            tried.insert(order, (id, after, moved.2));
            let place = arrange(&tried, room)[order];
            let distance = (place.left - at.x).hypot(place.top - at.y);
            if best.as_ref().is_none_or(|(least, _)| distance < *least) {
                best = Some((distance, tried));
            }
        }
    }
    let (_, best) = best.unwrap_or_default();
    best.into_iter().map(|(id, after, _)| (id, after)).collect()
}

/// Stores the order of the pins.
pub fn set_order(edit: &mut Edit<'_>, order: &[(i64, Option<i64>)]) {
    for (at, (id, after)) in order.iter().enumerate() {
        set(edit, *id, "order", at.into());
        set(edit, *id, "after", after.map_or(Value::Null, Value::from));
    }
}

pub fn set(edit: &mut Edit<'_>, id: i64, key: &str, value: Value) {
    let has = |item: &Item| item.data.get("pin").and_then(|pin| pin.get(key)) == Some(&value);
    if edit.item(id).is_none_or(has) {
        return;
    }
    edit.update(id, |item| {
        if let Some(Value::Object(pin)) = item.data.get_mut("pin") {
            pin.insert(key.to_owned(), value);
        }
    });
}

/// Takes elements off the board and into the panel.
pub fn pin(edit: &mut Edit<'_>, ids: &[i64]) {
    let mut order = pinned(edit.board(), edit.page_id()).len();
    for id in ids {
        let can = edit.item(*id).is_some_and(|item| {
            matches!(item.kind.as_str(), "text" | "pixmap") && !item.is_pinned()
        });
        if !can {
            continue;
        }
        let to_board = edit.board().to_board(*id);
        edit.update(*id, |item| {
            item.set_to_parent(&to_board);
            item.set_parent(None);
            item.z = PINNED_Z;
            let pin = json!({
                "order": order,
                "after": null,
                "board_scale": item.scale,
                "minimized": false,
                "corner": [0, 0],
                "offset": [0.0, 0.0],
            });
            item.set("pin", Some(pin));
        });
        order += 1;
    }
}

/// Puts a pinned element back on the board, with its visible top left at
/// `at`: as large as `scale` says, or as it was there before.
pub fn unpin(edit: &mut Edit<'_>, id: i64, bounds: &Rect, at: Point, scale: Option<f64>) {
    let z = above_all(edit.board(), edit.page_id(), None);
    let others = pinned(edit.board(), edit.page_id());
    let was_after = edit.item(id).and_then(|item| spot(item).after);
    edit.update(id, |item| {
        let before = value(item, "board_scale").and_then(Value::as_f64);
        if let Some(scale) = scale.or(before).filter(|scale| *scale > 0.0) {
            item.scale = scale;
        }
        item.position = Point::default();
        let place = item.to_parent().bounds_of(bounds);
        item.position = Point::new(at.x - place.left, at.y - place.top);
        item.z = z;
        item.set("pin", None);
    });
    for other in others {
        if edit
            .item(other)
            .is_some_and(|item| spot(item).after == Some(id))
        {
            set(
                edit,
                other,
                "after",
                was_after.map_or(Value::Null, Value::from),
            );
        }
    }
}

/// How large a pin is drawn. All notes show their words at `points`, and
/// pictures have a width of their own.
pub fn scale(item: &Item, text: Option<&Text>, bounds: &Rect, points: f64) -> f64 {
    if let Some(text) = text {
        return points / usual_points(text);
    }
    let plain = Transform::of_element(
        Point::default(),
        1.0,
        item.rotation,
        item.flip,
        item.stretch(),
    );
    let width = value(item, "width").and_then(Value::as_f64);
    width.unwrap_or(PICTURE_WIDTH).clamp(WIDTHS.0, WIDTHS.1) / plain.bounds_of(bounds).width()
}

pub fn widen(edit: &mut Edit<'_>, id: i64, factor: f64) {
    let width = edit
        .item(id)
        .and_then(|item| value(item, "width")?.as_f64());
    let width = width.unwrap_or(PICTURE_WIDTH) * factor;
    set(edit, id, "width", width.clamp(WIDTHS.0, WIDTHS.1).into());
}

/// The size most of the letters have.
fn usual_points(text: &Text) -> f64 {
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for run in text.lines().flat_map(|line| &line.runs) {
        let (points, count) = (run.look.points(), run.text.chars().count());
        match sizes.iter_mut().find(|(size, _)| *size == points) {
            Some((_, sum)) => *sum += count,
            None => sizes.push((points, count)),
        }
    }
    let most = sizes.into_iter().max_by_key(|(_, count)| *count);
    most.map_or(crate::text::USUAL_POINTS, |(points, _)| points)
        .max(0.1)
}
