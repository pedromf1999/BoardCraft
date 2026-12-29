//! What is at a place on the board.

use crate::board::Board;
use crate::geom::{Point, Rect, Transform};
use crate::lines::{self, End};
use crate::ops::unlocked;
use crate::scene::{Look, Node, STAMP_SIZE, Scene};

/// The strip at the top of a group without a title by which it is grabbed,
/// in pixels on the screen.
const GROUP_EDGE: f64 = 16.0;
/// How far from a line it can still be grabbed, in pixels.
const LINE_REACH: f64 = 6.0;
/// How close the end of a line has to come to a note or picture to hold on
/// to it, in pixels.
const FASTEN_REACH: f64 = 24.0;
/// The same for a group. Its inside is empty board, so only its border
/// counts.
const GROUP_FASTEN_REACH: f64 = 12.0;
/// How close it has to come to a corner to hold on to that corner.
const POINT_REACH: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    /// The title of a note or group, or the caption of a picture.
    Band,
    /// The top edge of a group without a title.
    Edge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: i64,
    pub part: Part,
}

/// The topmost element at a place. `pixel` is the size of a screen pixel on
/// the board.
pub fn hit(board: &Board, scene: &Scene, at: Point, pixel: f64) -> Option<Hit> {
    scene.nodes.iter().rev().find_map(|node| {
        let part = part_at(node, at, pixel)?;
        let id = unlocked(board, node.id);
        let part = if id == node.id { part } else { Part::Body };
        Some(Hit { id, part })
    })
}

/// The element at a place, even in a locked group. For links and stamps.
pub fn innermost(scene: &Scene, at: Point, pixel: f64) -> Option<i64> {
    let mut nodes = scene.nodes.iter().rev();
    nodes
        .find(|node| {
            !matches!(*node.look, Look::Stamp { .. }) && part_at(node, at, pixel).is_some()
        })
        .map(|node| node.id)
}

fn part_at(node: &Node, at: Point, pixel: f64) -> Option<Part> {
    let inside = node.to_board.inverse()?;
    let at = inside.apply(at);
    if !at.is_finite() {
        return None;
    }
    let pixel = pixel / node.to_board.scale();
    let is_in = |rect: &Rect| rect.holds(at);
    match &*node.look {
        Look::Picture(picture) => {
            let on_card = picture
                .card
                .as_ref()
                .is_some_and(|card| is_in(&card.shape.rect));
            if is_in(&picture.place) || on_card {
                return Some(Part::Body);
            }
            let caption = picture.caption.as_ref()?;
            is_in(&node.caption_turn.bounds_of(&caption.shape.rect)).then_some(Part::Band)
        }
        Look::Note { shape, title, .. } => {
            if title.as_ref().is_some_and(|title| is_in(&title.shape.rect)) {
                Some(Part::Band)
            } else {
                is_in(&shape.rect).then_some(Part::Body)
            }
        }
        Look::Group {
            shape,
            title,
            is_locked,
        } => {
            if let Some(title) = title {
                if is_in(&title.shape.rect) {
                    return Some(Part::Band);
                }
            } else {
                let edge = Rect {
                    top: shape.rect.top - pixel * 2.0,
                    bottom: shape.rect.top + pixel * GROUP_EDGE,
                    ..shape.rect
                };
                if is_in(&edge) {
                    return Some(Part::Edge);
                }
            }
            (*is_locked && is_in(&shape.rect)).then_some(Part::Body)
        }
        Look::Stroke {
            points,
            width,
            fill,
            ..
        } => {
            if fill.is_some() && is_inside(points, at) {
                return Some(Part::Body);
            }
            let reach = (width / 2.0).max(0.0) + LINE_REACH * pixel;
            if !is_in(&node.bounds.grown(reach)) {
                return None;
            }
            let near = points
                .windows(2)
                .any(|pair| distance_to_line(at, pair[0], pair[1]) <= reach);
            near.then_some(Part::Body)
        }
        Look::Stamp { words, .. } => {
            let is_near = at.x.hypot(at.y) <= STAMP_SIZE / 2.0;
            let on_words = words.is_some() && is_in(&node.bounds);
            (is_near || on_words).then_some(Part::Body)
        }
        Look::Unknown { shape, .. } => is_in(shape).then_some(Part::Body),
    }
}

/// Whether a point is inside a closed shape without hollows.
fn is_inside(shape: &[Point], at: Point) -> bool {
    let side = |pair: &[Point]| {
        let (a, b) = (pair[0], pair[1]);
        (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x)
    };
    let mut sides = shape.windows(2).map(side);
    sides.clone().all(|side| side >= 0.0) || sides.all(|side| side <= 0.0)
}

/// How far a point is from the line between two others.
pub fn distance_to_line(at: Point, from: Point, to: Point) -> f64 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = x * x + y * y;
    let t = if length > 0.0 {
        (((at.x - from.x) * x + (at.y - from.y) * y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let on_line = from.towards(to, t);
    (at.x - on_line.x).hypot(at.y - on_line.y)
}

/// How far a point is outside a box, in the units of `at`'s side of the
/// transform.
fn distance_to_box(node: &Node, body: &Rect, at: Point) -> Option<f64> {
    let inside = node.to_board.inverse()?.apply(at);
    let x = (body.left - inside.x).max(inside.x - body.right).max(0.0);
    let y = (body.top - inside.y).max(inside.y - body.bottom).max(0.0);
    Some(x.hypot(y) * node.to_board.scale())
}

/// The innermost group around a place, by its box. `skip` and what they
/// hold are not looked at.
pub fn group_at(board: &Board, scene: &Scene, at: Point, skip: &[i64]) -> Option<i64> {
    scene
        .nodes
        .iter()
        .rev()
        .filter(|node| {
            !skip.contains(&node.id) && !board.holders(node.id).iter().any(|id| skip.contains(id))
        })
        .find(|node| {
            let Look::Group { shape, title, .. } = &*node.look else {
                return false;
            };
            let inside = node.to_board.inverse().map(|inside| inside.apply(at));
            let on_title = |at| title.as_ref().is_some_and(|t| t.shape.rect.holds(at));
            inside.is_some_and(|at| shape.rect.holds(at) || on_title(at))
        })
        .map(|node| unlocked(board, node.id))
}

/// What a rectangle on the board touches, as it would be chosen: a group
/// goes with its title or edge, or when it is all inside, and then stands
/// for what it holds.
pub fn touched(board: &Board, scene: &Scene, area: &Rect, pixel: f64) -> Vec<i64> {
    let mut ids = Vec::new();
    for node in &scene.nodes {
        let bounds = node.board_bounds();
        if !bounds.is_finite() || bounds.intersect(*area).is_none() {
            continue;
        }
        let is_touched = match &*node.look {
            Look::Group { shape, title, .. } => {
                let handle = match title {
                    Some(title) => title.shape.rect,
                    None => Rect {
                        bottom: shape.rect.top + pixel * GROUP_EDGE / node.to_board.scale(),
                        ..shape.rect
                    },
                };
                box_touches(&node.to_board, &handle, area)
            }
            Look::Stroke { points, fill, .. } => {
                let inside = node.to_board.inverse().filter(|_| fill.is_some());
                let holds = inside.is_some_and(|by| is_inside(points, by.apply(area.center())));
                holds
                    || points.windows(2).any(|pair| {
                        let (a, b) = (node.to_board.apply(pair[0]), node.to_board.apply(pair[1]));
                        line_touches(a, b, area)
                    })
            }
            _ => box_touches(&node.to_board, &node.bounds, area),
        };
        if is_touched {
            let id = unlocked(board, node.id);
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    crate::ops::outermost(board, &ids)
}

/// Whether a box, however it is turned, shares anything with an upright
/// one.
fn box_touches(to_board: &Transform, rect: &Rect, area: &Rect) -> bool {
    let corners = rect.corners().map(|corner| to_board.apply(corner));
    let Some(inside) = to_board.inverse() else {
        return false;
    };
    // They are apart when a side of one has the whole other on its outside.
    let bounds = to_board.bounds_of(rect);
    let back = inside.bounds_of(area);
    corners.iter().all(|corner| corner.is_finite())
        && bounds.intersect(*area).is_some()
        && back.intersect(*rect).is_some()
}

fn line_touches(from: Point, to: Point, area: &Rect) -> bool {
    let (mut start, mut end) = (0.0_f64, 1.0_f64);
    for (a, b) in [
        (from.x - area.left, to.x - area.left),
        (area.right - from.x, area.right - to.x),
        (from.y - area.top, to.y - area.top),
        (area.bottom - from.y, area.bottom - to.y),
    ] {
        if a < 0.0 && b < 0.0 {
            return false;
        }
        if a < 0.0 {
            start = start.max(a / (a - b));
        } else if b < 0.0 {
            end = end.min(a / (a - b));
        }
    }
    start <= end
}

/// What the end of a line would hold on to at a place: a point of a
/// contour close by, or else the middle.
pub fn fastens_to(scene: &Scene, at: Point, pixel: f64, line: Option<i64>) -> Option<End> {
    let mut nearest: Option<(f64, End)> = None;
    for node in scene.nodes.iter().rev() {
        let is_group = match &*node.look {
            Look::Note { .. } | Look::Picture(_) => false,
            Look::Group { .. } => true,
            _ => continue,
        };
        if Some(node.id) == line {
            continue;
        }
        let (Some(contour), Some(body)) = (lines::contour(node), node.look.body()) else {
            continue;
        };
        let Some(distance) = distance_to_box(node, &contour.rect, at) else {
            continue;
        };
        let point = point_at(node, at, pixel);
        let end = End {
            item: node.id,
            point,
        };
        if is_group {
            let inner = body.grown(-GROUP_FASTEN_REACH * pixel / node.to_board.scale());
            let is_inside = inner.left < inner.right
                && inner.top < inner.bottom
                && distance_to_box(node, &inner, at) == Some(0.0);
            let is_near = !is_inside && distance <= GROUP_FASTEN_REACH * pixel;
            if nearest.is_none() && (is_near || point.is_some()) {
                nearest = Some((FASTEN_REACH * pixel, end));
            }
        } else if distance == 0.0 {
            return Some(end);
        } else if distance <= FASTEN_REACH * pixel
            && nearest.is_none_or(|(least, _)| distance <= least)
        {
            nearest = Some((distance, end));
        }
    }
    nearest.map(|(_, end)| end)
}

/// The corner or the middle of a side that a place is close to, if the
/// middle of the element is not closer.
fn point_at(node: &Node, at: Point, pixel: f64) -> Option<usize> {
    let points = lines::points_on(node)?;
    let far = points.map(|point| (point.x - at.x).hypot(point.y - at.y));
    let (point, distance) = (0..lines::MIDDLE)
        .map(|point| (point, far[point]))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (distance <= POINT_REACH * pixel && distance < far[lines::MIDDLE]).then_some(point)
}

/// What both ends of a new line would hold on to.
pub fn ends_at(scene: &Scene, first: Point, last: Point, pixel: f64) -> [Option<End>; 2] {
    let ends = [first, last].map(|at| fastens_to(scene, at, pixel, None));
    if let [Some(start), Some(end)] = ends
        && is_across(start, end)
    {
        return [None, None];
    }
    ends
}

/// From one side of an element to the other: the line is on it, and does
/// not lead to it. Only two of its points can be joined.
pub fn is_across(start: End, end: End) -> bool {
    let joins_points = start.point.is_some() && end.point.is_some();
    start.item == end.item && !(joins_points && start != end)
}

/// The address of the link at a place.
pub fn link_at(scene: &Scene, board: &Board, at: Point, pixel: f64) -> Option<String> {
    let node = scene.node(innermost(scene, at, pixel)?)?;
    link_in(node, board, at)
}

/// The same, in this element.
pub fn link_in(node: &Node, board: &Board, at: Point) -> Option<String> {
    let inside = node.to_board.inverse()?.apply(at);
    match &*node.look {
        Look::Note { body, .. } => body.link_at(inside).map(str::to_owned),
        Look::Picture(picture) => {
            if picture.card.is_some() {
                let caption = board.item(node.id)?.text("caption").trim();
                return (!caption.is_empty()).then(|| caption.to_owned());
            }
            let turned = node.caption_turn.inverse()?.apply(inside);
            let words = &picture.caption.as_ref()?.words;
            words.link_at(turned).map(str::to_owned)
        }
        _ => None,
    }
}
