//! A mind map out of what arrows and lines connect: the idea in the middle,
//! its branches on both sides, and what follows from each further out.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::geom::{Point, Rect};
use crate::lines::{self, End, NAMES};
use crate::ops;
use crate::scene::{Look, points_of};

use super::{Asked, GAP, Maker};

/// The points in the middle of the right and of the left side.
const RIGHT: usize = 5;
const LEFT: usize = 7;

struct Branch {
    id: i64,
    size: [f64; 2],
    /// The line that leads here, and whether it ends here.
    line: Option<(i64, bool)>,
    children: Vec<usize>,
    /// How far from the middle.
    depth: usize,
    /// How high it is with all that follows from it.
    band: f64,
}

/// Goes from the idea outwards, so whatever a branch leads to comes after it.
struct Tree {
    branches: Vec<Branch>,
    gap: f64,
}

impl Tree {
    fn band(&self, children: &[usize]) -> f64 {
        let own: f64 = children.iter().map(|at| self.branches[*at].band).sum();
        own + self.gap * children.len().saturating_sub(1) as f64
    }

    /// Where on the right side the first ones go, so that both are about as
    /// high as each other.
    fn split(&self) -> usize {
        let children = &self.branches[0].children;
        let uneven = |count: usize| {
            let (right, left) = children.split_at(count);
            (self.band(right) - self.band(left)).abs()
        };
        (1..=children.len())
            .min_by(|one, other| uneven(*one).total_cmp(&uneven(*other)))
            .unwrap_or(0)
    }

    /// The new middles of the branches on one side, whose direction is 1 to
    /// the right and -1 to the left.
    ///
    /// Each column starts at one distance, and all that follows from a
    /// branch stays in its band: so no line crosses another element, unless
    /// it goes on to something inside a group.
    fn lay(&self, first: &[usize], idea: Rect, direction: f64, places: &mut Vec<(usize, Point)>) {
        let mut side: Vec<usize> = first.to_vec();
        let mut at = 0;
        while let Some(&branch) = side.get(at) {
            side.extend(&self.branches[branch].children);
            at += 1;
        }
        let deepest = side.iter().map(|at| self.branches[*at].depth).max();
        let mut widths = vec![0.0_f64; deepest.unwrap_or(0) + 1];
        for at in &side {
            let branch = &self.branches[*at];
            widths[branch.depth] = widths[branch.depth].max(branch.size[0]);
        }
        let height = self.band(first);
        // Lines that go far up or down need some way for it.
        let across = (height * 0.15).clamp(self.gap * 3.0, self.gap * 8.0);
        let middle = idea.center();
        let mut waiting = vec![(first.to_vec(), middle.y)];
        while let Some((children, middle_y)) = waiting.pop() {
            let mut top = middle_y - self.band(&children) / 2.0;
            for at in children {
                let branch = &self.branches[at];
                let before: f64 = widths[1..branch.depth].iter().map(|w| w + across).sum();
                let from_middle = idea.width() / 2.0 + across + before + branch.size[0] / 2.0;
                let y = top + branch.band / 2.0;
                places.push((at, Point::new(middle.x + direction * from_middle, y)));
                waiting.push((branch.children.clone(), y));
                top += branch.band + self.gap;
            }
        }
    }
}

impl Maker<'_> {
    pub(super) fn mind_map(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let idea = self.one(asked, "center")?;
        self.can_move(idea)?;
        let holder = self.board().holder(idea);
        let scale = self.scale_of_notes(Some(idea), holder);
        let mut tree = Tree {
            branches: self.branches(idea, holder)?,
            gap: GAP * scale,
        };
        for at in (0..tree.branches.len()).rev() {
            let own = tree.branches[at].size[1];
            tree.branches[at].band = own.max(tree.band(&tree.branches[at].children));
        }
        let scene = self.scene();
        let Some(middle) = scene.bounds_of(idea) else {
            return Err(format!("{} has no place on the board", self.called(idea)));
        };
        let (right, left) = tree.branches[0].children.split_at(tree.split());
        let mut places = Vec::new();
        tree.lay(right, middle, 1.0, &mut places);
        let on_right = places.len();
        tree.lay(left, middle, -1.0, &mut places);
        self.change_places(&scene, |edit| {
            for (at, place) in &places {
                let id = tree.branches[*at].id;
                if let Some(rect) = scene.bounds_of(id) {
                    let old = rect.center();
                    let by = Point::new(place.x - old.x, place.y - old.y);
                    ops::move_by(edit, &[id], by);
                }
            }
        });
        // Side to side the lines keep to the room between the columns.
        self.editor.change("Move", |edit| {
            for (number, (at, _)) in places.iter().enumerate() {
                let Some((line, ends_here)) = tree.branches[*at].line else {
                    continue;
                };
                let [from, to] = if number < on_right {
                    [RIGHT, LEFT]
                } else {
                    [LEFT, RIGHT]
                };
                edit.update(line, |item| {
                    let held = NAMES.map(|name| lines::end_of(item, name));
                    // One that was drawn by hand keeps its way.
                    if points_of(item).is_none_or(|points| points.len() != 2) {
                        return;
                    }
                    let points = if ends_here { [from, to] } else { [to, from] };
                    let [start, end] = [0, 1].map(|at| {
                        held[at].map(|end| End {
                            point: Some(points[at]),
                            ..end
                        })
                    });
                    lines::set_ends(item, start, end);
                });
            }
        });
        // Written down where they are now, as a group is as large as that.
        let scene = self.scene();
        self.editor.change("Move", |edit| {
            for (line, _) in tree.branches.iter().filter_map(|branch| branch.line) {
                let look = scene.node(line).map(|node| &*node.look);
                if let Some(Look::Stroke { points, .. }) = look
                    && let &[from, to] = &points[..]
                {
                    edit.update(line, |item| ops::set_points(item, &[from, to]));
                }
            }
        });
        let ids: Vec<i64> = tree.branches.iter().map(|branch| branch.id).collect();
        self.clear_of_others(&ids, holder, tree.gap);
        Ok(format!(
            "{} elements stand around {}",
            ids.len() - 1,
            self.called(idea)
        ))
    }

    /// What lines lead to from the idea, whichever way they point, the
    /// closest first.
    fn branches(&mut self, idea: i64, holder: Option<i64>) -> Result<Vec<Branch>, String> {
        let page = self.editor.page_id();
        let scene = self.scene();
        let board = self.board();
        // A line may hold on to something in a group: the group goes then.
        let whole = |id: i64| {
            let around = std::iter::once(id).chain(board.holders(id));
            let mut around = around.filter(|id| board.item(*id).is_some());
            around.find(|id| board.holder(*id) == holder)
        };
        let mut lines: HashMap<i64, Vec<(i64, i64, bool)>> = HashMap::new();
        for item in board.items.values() {
            if item.kind != "draw" || item.page != page {
                continue;
            }
            let ends = NAMES.map(|name| lines::end_of(item, name).and_then(|end| whole(end.item)));
            let [Some(start), Some(end)] = ends else {
                continue;
            };
            lines.entry(start).or_default().push((end, item.id, true));
            lines.entry(end).or_default().push((start, item.id, false));
        }
        let new = |id: i64, line: Option<(i64, bool)>, depth: usize| {
            let rect = scene.bounds_of(id);
            let rect = rect.ok_or_else(|| format!("{} has no place on the board", self.called(id)));
            rect.map(|rect| Branch {
                id,
                size: [rect.width(), rect.height()],
                line,
                children: Vec::new(),
                depth,
                band: 0.0,
            })
        };
        let mut branches = vec![new(idea, None, 0)?];
        let mut seen = HashSet::from([idea]);
        let mut waiting = VecDeque::from([0]);
        while let Some(at) = waiting.pop_front() {
            let (id, depth) = (branches[at].id, branches[at].depth);
            for (other, line, ends_there) in lines.get(&id).into_iter().flatten() {
                if !seen.insert(*other) {
                    continue;
                }
                self.can_move(*other)?;
                let next = branches.len();
                branches.push(new(*other, Some((*line, *ends_there)), depth + 1)?);
                branches[at].children.push(next);
                waiting.push_back(next);
            }
        }
        if branches.len() == 1 {
            return Err(format!(
                "no arrow holds on to {}: lead arrows from it to its branches first",
                self.called(idea)
            ));
        }
        Ok(branches)
    }
}
