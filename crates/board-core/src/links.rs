//! What the lines and arrows of a board connect.

use std::collections::HashMap;

use crate::board::{Board, Item};
use crate::geom::Point;
use crate::layout::Measure;
use crate::lines::{self, NAMES};
use crate::ops::is_group;
use crate::scene::{Look, Node, Scene, points_of};

/// What is at one end of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Touch {
    /// It holds on to this element.
    Held(i64),
    /// It holds on to nothing, and this is what it comes near to.
    Near(i64),
    #[default]
    Nothing,
}

impl Touch {
    pub fn item(self) -> Option<i64> {
        match self {
            Self::Held(id) | Self::Near(id) => Some(id),
            Self::Nothing => None,
        }
    }
}

/// A line with something at one of its ends at least.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub line: i64,
    pub page: i64,
    pub start: Touch,
    pub end: Touch,
    /// It points at its end.
    pub is_arrow: bool,
}

impl Link {
    pub fn touches(&self, id: i64) -> bool {
        self.start.item() == Some(id) || self.end.item() == Some(id)
    }

    /// Whether any of it was found only by looking what is near.
    pub fn is_guess(&self) -> bool {
        [self.start, self.end]
            .iter()
            .any(|touch| matches!(touch, Touch::Near(_)))
    }
}

/// How far from an element a loose end may be, for each unit of its line.
const REACH: f64 = 0.2;

fn is_arrow(item: &Item) -> bool {
    item.flag("arrow") || item.text("kind").contains("arrow")
}

fn held(board: &Board, item: &Item) -> [Touch; 2] {
    NAMES.map(|name| {
        lines::end_of(item, name)
            .map(|end| end.item)
            .filter(|id| board.item(*id).is_some())
            .map_or(Touch::Nothing, Touch::Held)
    })
}

/// The lines that hold on to something, and what loose ones come near to.
pub fn all(board: &Board, measure: &mut dyn Measure) -> Vec<Link> {
    let mut scenes: HashMap<i64, Scene> = HashMap::new();
    let mut around = |item: &Item, held: [Touch; 2]| {
        // By hand one also draws what is no line between two things.
        if item.text("kind") == "sketch" && !is_arrow(item) {
            return [Touch::Nothing; 2];
        }
        let scene = scenes
            .entry(item.page)
            .or_insert_with(|| Scene::new(board, item.page, measure));
        near(board, scene, item, held)
    };
    let drawings = board.items.values().filter(|item| item.kind == "draw");
    drawings
        .filter_map(|item| {
            let mut ends = held(board, item);
            if ends.contains(&Touch::Nothing) {
                let found = around(item, ends);
                for (end, near) in ends.iter_mut().zip(found) {
                    if *end == Touch::Nothing {
                        *end = near;
                    }
                }
            }
            let [start, end] = ends;
            (start.item().is_some() || end.item().is_some()).then(|| Link {
                line: item.id,
                page: item.page,
                start,
                end,
                is_arrow: is_arrow(item),
            })
        })
        .collect()
}

/// What each end of a line comes near to. A line that does not lead from
/// one thing to another says nothing: it may be an underline.
fn near(board: &Board, scene: &Scene, item: &Item, held: [Touch; 2]) -> [Touch; 2] {
    let nothing = [Touch::Nothing; 2];
    let Some(points) = points_of(item).filter(|points| points.len() > 1) else {
        return nothing;
    };
    let to_board = board.to_board(item.id);
    let [from, to] = [points[0], points[points.len() - 1]].map(|point| to_board.apply(point));
    let reach = (to.x - from.x).hypot(to.y - from.y) * REACH;
    let find = |at: Point, other: Point| {
        let found = scene.nodes.iter().enumerate().filter_map(|(height, node)| {
            let (far, is_group) = distance(board, node, at)?;
            // An arrow that stays inside a group does not lead to it.
            let is_around = is_group && distance(board, node, other)?.0 == 0.0;
            (far <= reach && !is_around).then_some((is_group, far, height, node.id))
        });
        // The closest, what is in a group before the group, the upper first.
        let closest =
            found.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(b.2.cmp(&a.2)));
        closest.map_or(Touch::Nothing, |(.., id)| Touch::Near(id))
    };
    let near = [find(from, to), find(to, from)];
    let one = |at: usize| held[at].item().or(near[at].item());
    if one(0).is_none() || one(0) == one(1) || one(1).is_none() {
        return nothing;
    }
    near
}

/// How far a point is from what lines hold on to, and whether that is a
/// group.
fn distance(board: &Board, node: &Node, at: Point) -> Option<(f64, bool)> {
    if matches!(&*node.look, Look::Stroke { .. }) {
        return None;
    }
    let rect = lines::contour(node)?.rect;
    let inside = node.to_board.inverse()?.apply(at);
    let nearest = Point::new(
        inside.x.clamp(rect.left, rect.right),
        inside.y.clamp(rect.top, rect.bottom),
    );
    let far = (nearest.x - inside.x).hypot(nearest.y - inside.y) * node.to_board.scale();
    Some((far, is_group(board, node.id)))
}
