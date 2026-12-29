//! Lines that hold on to elements: at which point, and the way they take
//! from one to the other.

use serde_json::{Map, Value, json};

use crate::board::Item;
use crate::geom::{Point, Rect, Transform};
use crate::scene::{ARROW_HALF, Look, Node, Rounded, Scene, points_of, smooth};

/// What the end of a line holds on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub item: i64,
    /// Which point of its contour: the corners, clockwise from the top
    /// left, and then the middles of the sides, clockwise from the top.
    /// Without one the line leads to the middle, and stops at the edge
    /// wherever it comes from.
    pub point: Option<usize>,
}

/// The points as they are written in a file, under `corner`: the sides came
/// later.
const POINTS: [&str; MIDDLE] = [
    "top_left",
    "top_right",
    "bottom_right",
    "bottom_left",
    "top",
    "right",
    "bottom",
    "left",
];
/// Where the middle is among the points of an element.
pub const MIDDLE: usize = 8;
pub const NAMES: [&str; 2] = ["start", "end"];

impl End {
    pub fn middle_of(item: i64) -> Self {
        Self { item, point: None }
    }

    fn read(value: &Value) -> Option<Self> {
        let point = value.get("corner").and_then(Value::as_str);
        Some(Self {
            item: value.get("item")?.as_i64()?,
            point: point.and_then(|name| POINTS.iter().position(|known| *known == name)),
        })
    }
}

/// What an end of a line, `start` or `end`, holds on to.
pub fn end_of(item: &Item, name: &str) -> Option<End> {
    End::read(item.data.get("ends")?.get(name)?)
}

pub fn set_ends(item: &mut Item, start: Option<End>, end: Option<End>) {
    change_ends(item, |name, old| {
        let new = if name == NAMES[0] { start } else { end }?;
        if let Some(old) = old
            && End::read(old) == Some(new)
        {
            return Some(old.clone());
        }
        let mut written = json!({ "item": new.item });
        if let Some(point) = new.point {
            written["corner"] = POINTS[point % MIDDLE].into();
        }
        Some(written)
    });
}

/// Makes the ends hold on to other elements, or to nothing.
pub fn change_held(item: &mut Item, other: impl Fn(i64) -> Option<i64>) {
    change_ends(item, |_, old| {
        let mut end = old?.clone();
        end["item"] = other(End::read(&end)?.item)?.into();
        Some(end)
    });
}

/// What a newer version wrote beside the two ends stays.
fn change_ends(item: &mut Item, change: impl Fn(&str, Option<&Value>) -> Option<Value>) {
    let ends = item.data.get("ends").and_then(Value::as_object);
    let mut ends: Map<String, Value> = ends.cloned().unwrap_or_default();
    for name in NAMES {
        match change(name, ends.get(name)) {
            Some(end) => ends.insert(name.to_owned(), end),
            None => ends.remove(name),
        };
    }
    item.set("ends", (!ends.is_empty()).then(|| ends.into()));
}

/// The box around an element with its title or caption, and the points of
/// its corners. Where a corner is round, the point is on the curve.
#[derive(Clone, Debug)]
pub struct Contour {
    pub rect: Rect,
    pub corners: [Point; 4],
}

/// In the element's own coordinates. `None` for what lines do not hold on
/// to.
pub fn contour(node: &Node) -> Option<Contour> {
    let square = |rect: Rect| (rect, [0.0; 4]);
    let round = |shape: &Rounded| (shape.rect, shape.radii);
    let mut boxes = Vec::new();
    match &*node.look {
        Look::Note { shape, title, .. } | Look::Group { shape, title, .. } => {
            boxes.push(round(shape));
            boxes.extend(title.iter().map(|title| round(&title.shape)));
        }
        Look::Picture(picture) => {
            boxes.push(square(picture.place));
            boxes.extend(picture.card.iter().map(|card| round(&card.shape)));
            boxes.extend(picture.caption.iter().map(|caption| {
                let turn = &node.caption_turn;
                let [a, b, c, d] = caption.shape.radii;
                // A turned caption has its round corners at the top.
                let radii = if turn.d < 0.0 {
                    [d, c, b, a]
                } else {
                    [a, b, c, d]
                };
                (turn.bounds_of(&caption.shape.rect), radii)
            }));
        }
        _ => return None,
    }
    let rect = boxes.iter().map(|(rect, _)| *rect).reduce(Rect::union)?;
    let near = 1e-6 * (rect.width() + rect.height());
    let mut corners = rect.corners();
    for (at, corner) in corners.iter_mut().enumerate() {
        let radius = boxes.iter().find_map(|(rect, radii)| {
            let own = rect.corners()[at];
            let is_same = (own.x - corner.x).abs() <= near && (own.y - corner.y).abs() <= near;
            is_same.then_some(radii[at])
        });
        let by = radius.unwrap_or(0.0) * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
        corner.x += if at == 0 || at == 3 { by } else { -by };
        corner.y += if at < 2 { by } else { -by };
    }
    Some(Contour { rect, corners })
}

/// The nine points of an element, on the board: its corners, the middles of
/// its sides, and its middle at last.
pub fn points_on(node: &Node) -> Option<[Point; MIDDLE + 1]> {
    let Contour { rect, corners } = contour(node)?;
    let [a, b, c, d] = corners;
    let center = rect.center();
    let points = [
        a,
        b,
        c,
        d,
        Point::new(center.x, rect.top),
        Point::new(rect.right, center.y),
        Point::new(center.x, rect.bottom),
        Point::new(rect.left, center.y),
        center,
    ];
    Some(points.map(|point| node.to_board.apply(point)))
}

/// What an end holds on to, on the board.
struct Held {
    to_board: Transform,
    rect: Rect,
    /// Where it leads: one of the points on the contour, or the middle.
    aim: Point,
    is_fixed: bool,
}

impl Held {
    fn find(scene: &Scene, end: Option<End>) -> Option<Self> {
        let end = end?;
        let node = scene.node(end.item)?;
        let points = points_on(node)?;
        Some(Self {
            to_board: node.to_board,
            rect: contour(node)?.rect,
            aim: points[end.point.map_or(MIDDLE, |point| point % MIDDLE)],
            is_fixed: end.point.is_some(),
        })
    }

    /// Where a drawn line that ends at `own` has to end. Inside the contour
    /// it is cut later.
    fn reached_from(&self, own: Point) -> Point {
        if self.is_fixed {
            return self.aim;
        }
        let Some(inside) = self.to_board.inverse().map(|inside| inside.apply(own)) else {
            return own;
        };
        if self.rect.holds(inside) {
            return own;
        }
        self.to_board.apply(Point::new(
            inside.x.clamp(self.rect.left, self.rect.right),
            inside.y.clamp(self.rect.top, self.rect.bottom),
        ))
    }
}

/// The way of a line on the board. A straight one goes from what it holds on
/// to, to the other. One with more points was drawn around things and keeps
/// its way, outside the contours at its ends.
pub fn way(scene: &Scene, points: &[Point], ends: [Option<End>; 2], is_curve: bool) -> Vec<Point> {
    let held = ends.map(|end| Held::find(scene, end));
    if let &[first, last] = points {
        let own = [first, last];
        let aims = [0, 1].map(|i| held[i].as_ref().map_or(own[i], |held| held.aim));
        let stops = [0, 1].map(|i| match &held[i] {
            Some(held) if !held.is_fixed => leave(held, aims[1 - i]),
            _ => aims[i],
        });
        return stops.to_vec();
    }
    let mut points = reaching(points, &held);
    if is_curve {
        points = smooth(&points);
    }
    for held in &held {
        if let Some(held) = held.as_ref().filter(|held| !held.is_fixed) {
            cut(held, &mut points);
        }
        points.reverse();
    }
    points
}

/// Bends a drawn line so that its ends reach what they hold on to: the
/// point, or the closest place of the contour.
fn reaching(points: &[Point], held: &[Option<Held>; 2]) -> Vec<Point> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let by = |held: &Option<Held>, own: Point| {
        let to = held.as_ref().map_or(own, |held| held.reached_from(own));
        Point::new(to.x - own.x, to.y - own.y)
    };
    bent(points, by(&held[0], first), by(&held[1], last))
}

/// Moves the ends of a line, and what is between them by what is between.
pub(crate) fn bent(points: &[Point], start: Point, end: Point) -> Vec<Point> {
    let last = points.len().saturating_sub(1).max(1) as f64;
    let moved = |(at, point): (usize, &Point)| {
        let by = start.towards(end, at as f64 / last);
        Point::new(point.x + by.x, point.y + by.y)
    };
    points.iter().enumerate().map(moved).collect()
}

/// The points of a drawn line as they are seen, in its own coordinates and
/// not yet smooth. For when it lets go.
pub(crate) fn seen_points(scene: &Scene, item: &Item) -> Option<Vec<Point>> {
    let points = points_of(item)?;
    let to_board = scene.node(item.id)?.to_board;
    let inside = to_board.inverse()?;
    let points: Vec<Point> = points.iter().map(|point| to_board.apply(*point)).collect();
    let ends = NAMES.map(|name| end_of(item, name));
    let seen = if points.len() == 2 {
        way(scene, &points, ends, false)
    } else {
        reaching(&points, &ends.map(|end| Held::find(scene, end)))
    };
    Some(seen.iter().map(|point| inside.apply(*point)).collect())
}

/// How a line that holds on to something looks, and the box around it.
pub(crate) fn fastened(scene: &Scene, node: &Node, item: &Item) -> Option<(Look, Rect)> {
    let Look::Stroke {
        width,
        color,
        has_arrow,
        ..
    } = &*node.look
    else {
        return None;
    };
    let ends = NAMES.map(|name| end_of(item, name));
    if ends == [None, None] {
        return None;
    }
    let inside = node.to_board.inverse()?;
    let points = points_of(item)?;
    let points: Vec<Point> = points.iter().map(|p| node.to_board.apply(*p)).collect();
    let is_curve = item.text("kind").contains("spline");
    let points = way(scene, &points, ends, is_curve);
    let points: Vec<Point> = points.iter().map(|p| inside.apply(*p)).collect();
    let head = if *has_arrow { ARROW_HALF } else { 0.5 };
    let bounds = Rect::around(points.iter().copied())?.grown(width * head);
    let look = Look::Stroke {
        points,
        width: *width,
        color: *color,
        has_arrow: *has_arrow,
    };
    Some((look, bounds))
}

/// Where a line from the middle of a contour to `outside` crosses its edge.
fn leave(held: &Held, outside: Point) -> Point {
    let Some(from_board) = held.to_board.inverse() else {
        return held.aim;
    };
    let (center, target) = (from_board.apply(held.aim), from_board.apply(outside));
    let reach = |half: f64, away: f64| {
        if away == 0.0 {
            f64::INFINITY
        } else {
            half / away.abs()
        }
    };
    let t = reach(held.rect.width() / 2.0, target.x - center.x)
        .min(reach(held.rect.height() / 2.0, target.y - center.y));
    if t < 1.0 {
        held.aim.towards(outside, t)
    } else {
        held.aim
    }
}

/// Takes away the beginning of a line that is inside a contour.
fn cut(held: &Held, points: &mut Vec<Point>) {
    let Some(inside) = held.to_board.inverse() else {
        return;
    };
    let is_in = |point: &Point| held.rect.holds(inside.apply(*point));
    let Some(out) = points.iter().position(|p| !is_in(p)).filter(|out| *out > 0) else {
        return;
    };
    // Where it crosses the edge, closely enough.
    let (mut low, mut high) = (points[out - 1], points[out]);
    for _ in 0..40 {
        let middle = low.towards(high, 0.5);
        if is_in(&middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    points.drain(..out);
    if points[0] != high {
        points.insert(0, high);
    }
}
