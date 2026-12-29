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

/// How far the handles of a curve are from its ends by themselves, as a part
/// of the way between the ends.
const PULL: f64 = 0.42;
/// How many straight steps a curve is drawn with, and is written with for
/// versions that do not know its handles.
const STEPS: usize = 48;
const WRITTEN_STEPS: usize = 8;

/// How far the two handles of a curve are from its ends, in the coordinates
/// of the drawing. `None` for one that is placed by itself.
pub type Pulls = [Option<Point>; 2];

/// Of a drawing that is a curve with handles. Curves of older versions go
/// through many points instead.
pub fn pulls_of(item: &Item) -> Option<Pulls> {
    let pulls = item.data.get("bezier")?.as_object()?;
    Some(NAMES.map(|name| {
        let pull = pulls.get(name)?;
        Some(Point::new(pull.get(0)?.as_f64()?, pull.get(1)?.as_f64()?))
    }))
}

pub fn set_pulls(item: &mut Item, pulls: Pulls) {
    let old = item.data.get("bezier").and_then(Value::as_object);
    let mut written = old.cloned().unwrap_or_default();
    for (name, pull) in NAMES.into_iter().zip(pulls) {
        match pull {
            Some(pull) => written.insert(name.to_owned(), json!([pull.x, pull.y])),
            None => written.remove(name),
        };
    }
    item.set("bezier", Some(written.into()));
}

/// A curve: its start, the handle there, the handle at its end, its end.
pub type Curve = [Point; 4];

fn on_curve(curve: &Curve, steps: usize) -> Vec<Point> {
    let [a, b, c, d] = *curve;
    let at = |step: usize| {
        let t = step as f64 / steps as f64;
        let (ab, bc, cd) = (a.towards(b, t), b.towards(c, t), c.towards(d, t));
        ab.towards(bc, t).towards(bc.towards(cd, t), t)
    };
    (0..=steps).map(at).collect()
}

/// The points of a curve, as it is drawn.
pub fn drawn_curve(curve: &Curve) -> Vec<Point> {
    on_curve(curve, STEPS)
}

/// The points of a curve, as they are written in a file.
pub fn written_curve(curve: &Curve) -> Vec<Point> {
    on_curve(curve, WRITTEN_STEPS)
}

/// The curve between two places. `out` is the way straight out of what an
/// end holds on to: the line leaves and arrives in that direction.
fn curve_between(ends: [Point; 2], out: [Option<Point>; 2], pulls: Pulls) -> Curve {
    let way = |i: usize| Point::new(ends[1 - i].x - ends[i].x, ends[1 - i].y - ends[i].y);
    let far = way(0).x.hypot(way(0).y);
    let handle = |i: usize| {
        let by = pulls[i].unwrap_or_else(|| {
            let out = out[i].unwrap_or_else(|| free_way(way(i), out[1 - i]));
            Point::new(out.x * PULL * far, out.y * PULL * far)
        });
        Point::new(ends[i].x + by.x, ends[i].y + by.y)
    };
    [ends[0], handle(0), handle(1), ends[1]]
}

/// Which way the handle of an end goes that holds on to nothing. `way` leads
/// to the other end, and `out` is the way that one goes.
fn free_way(way: Point, out: Option<Point>) -> Point {
    let Some(out) = out else {
        return if way.x.abs() >= way.y.abs() {
            Point::new(1.0_f64.copysign(way.x), 0.0)
        } else {
            Point::new(0.0, 1.0_f64.copysign(way.y))
        };
    };
    let across = Point::new(-out.y, out.x);
    let in_front = -(way.x * out.x + way.y * out.y);
    let beside = way.x * across.x + way.y * across.y;
    if in_front > 0.5 * beside.abs() {
        // It comes on in the same direction.
        return Point::new(-out.x, -out.y);
    }
    // Beside the other end or behind it: it comes from the side.
    let side = 1.0_f64.copysign(beside);
    Point::new(across.x * side, across.y * side)
}

/// The curve of a drawing on the board, with what its ends hold on to.
/// `to_board` leads there from the coordinates of its handles.
pub fn curve(
    scene: &Scene,
    own: [Point; 2],
    ends: [Option<End>; 2],
    pulls: Pulls,
    to_board: &Transform,
) -> Curve {
    let held = ends.map(|end| Held::find(scene, end));
    let aims = [0, 1].map(|i| held[i].as_ref().map_or(own[i], |held| held.aim));
    let places = [0, 1].map(|i| match &held[i] {
        Some(held) => {
            let (place, out) = held.side_towards(aims[1 - i]);
            (place, Some(out))
        }
        None => (own[i], None),
    });
    let pulls = pulls.map(|pull| pull.map(|pull| turned(to_board, pull)));
    curve_between(places.map(|p| p.0), places.map(|p| p.1), pulls)
}

/// The curve of an element of the scene, on the board.
pub fn curve_of(scene: &Scene, item: &Item) -> Option<Curve> {
    let to_board = scene.node(item.id)?.to_board;
    let pulls = pulls_of(item)?;
    let points = points_of(item)?;
    let own = [*points.first()?, *points.last()?];
    let ends = NAMES.map(|name| end_of(item, name));
    if ends == [None, None] {
        return Some(curve_between(own, [None; 2], pulls).map(|p| to_board.apply(p)));
    }
    let own = own.map(|p| to_board.apply(p));
    Some(curve(scene, own, ends, pulls, &to_board))
}

/// How a curve looks that holds on to nothing, in its own coordinates.
pub(crate) fn free_curve(item: &Item, points: &[Point]) -> Option<Vec<Point>> {
    let own = [*points.first()?, *points.last()?];
    Some(drawn_curve(&curve_between(own, [None; 2], pulls_of(item)?)))
}

/// Writes the curve that is seen into the drawing: where its ends are and,
/// with `keep`, its handles, which then do not move by themselves any more.
pub fn write_curve(item: &mut Item, seen: &Curve, to_board: &Transform, keep: bool) {
    let Some(inside) = to_board.inverse() else {
        return;
    };
    let own = seen.map(|p| inside.apply(p));
    crate::ops::set_points(item, &written_curve(&own));
    if keep {
        let by = |a: Point, b: Point| Some(Point::new(b.x - a.x, b.y - a.y));
        set_pulls(item, [by(own[0], own[1]), by(own[3], own[2])]);
    }
}

/// A direction and a length, without the place.
fn turned(by: &Transform, way: Point) -> Point {
    let (to, from) = (by.apply(way), by.apply(Point::default()));
    Point::new(to.x - from.x, to.y - from.y)
}

/// What an end holds on to, on the board.
struct Held {
    to_board: Transform,
    rect: Rect,
    /// Where it leads: one of the points on the contour, or the middle.
    aim: Point,
    /// Which point, unless it is the middle.
    point: Option<usize>,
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
            point: end.point.map(|point| point % MIDDLE),
            is_fixed: end.point.is_some(),
        })
    }

    /// Where a curve to `other` leaves the contour, and the way straight out
    /// of that side.
    fn side_towards(&self, other: Point) -> (Point, Point) {
        const UP: Point = Point::new(0.0, -1.0);
        const RIGHT: Point = Point::new(1.0, 0.0);
        const DOWN: Point = Point::new(0.0, 1.0);
        const LEFT: Point = Point::new(-1.0, 0.0);
        let out = |way: Point| {
            let way = turned(&self.to_board, way);
            let long = way.x.hypot(way.y).max(f64::MIN_POSITIVE);
            Point::new(way.x / long, way.y / long)
        };
        let place = if self.is_fixed {
            self.aim
        } else {
            leave(self, other)
        };
        let sides = match self.point {
            Some(0) => [UP, LEFT],
            Some(1) => [UP, RIGHT],
            Some(2) => [DOWN, RIGHT],
            Some(3) => [DOWN, LEFT],
            Some(4) => [UP, UP],
            Some(5) => [RIGHT, RIGHT],
            Some(6) => [DOWN, DOWN],
            Some(_) => [LEFT, LEFT],
            None => {
                let center = self.rect.center();
                let inside = self.to_board.inverse().map(|inside| inside.apply(place));
                let at = inside.unwrap_or(center);
                let x = (at.x - center.x) / self.rect.width().max(f64::MIN_POSITIVE);
                let y = (at.y - center.y) / self.rect.height().max(f64::MIN_POSITIVE);
                let side = match (x.abs() >= y.abs(), x < 0.0, y < 0.0) {
                    (true, true, _) => LEFT,
                    (true, false, _) => RIGHT,
                    (false, _, true) => UP,
                    (false, _, false) => DOWN,
                };
                [side, side]
            }
        };
        // A corner belongs to two sides: the one that looks at the other end.
        let [a, b] = sides.map(out);
        let faces = |out: Point| out.x * (other.x - place.x) + out.y * (other.y - place.y);
        (place, if faces(b) > faces(a) { b } else { a })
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
    let points = if let Some(curve) = curve_of(scene, item) {
        drawn_curve(&curve)
    } else {
        let points: Vec<Point> = points.iter().map(|p| node.to_board.apply(*p)).collect();
        let is_curve = item.text("kind").contains("spline");
        way(scene, &points, ends, is_curve)
    };
    let points: Vec<Point> = points.iter().map(|p| inside.apply(*p)).collect();
    let head = if *has_arrow { ARROW_HALF } else { 0.5 };
    let bounds = Rect::around(points.iter().copied())?.grown(width * head);
    let look = Look::Stroke {
        points,
        width: *width,
        color: *color,
        fill: None,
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
