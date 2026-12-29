//! Drawing lines and shapes, stamps, cropping and picking colours.

use std::sync::Arc;

use board_core::board::Item;
use board_core::geom::{Point, Rect, Transform};
use board_core::hit;
use board_core::lines::{self, Curve, End};
use board_core::ops::{self, Handle};
use board_core::scene::{Look, Scene};
use eframe::egui::{self, CursorIcon};

use super::{Cropping, Drag, Mouse, holds};
use crate::app::App;
use crate::language::tl;
use crate::sight::Sight;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    Sketch,
    Line,
    Curve,
    Arrow,
    CurvedArrow,
    Circle,
    Square,
    Triangle,
    Pentagon,
    Hexagon,
}

impl Drawing {
    pub fn is_by_hand(self) -> bool {
        self == Self::Sketch
    }

    /// Closed, so it can be filled.
    pub fn is_shape(self) -> bool {
        !self.is_by_hand() && !self.has_ends()
    }

    /// Bends by itself, and has a handle at each end.
    pub fn is_curve(self) -> bool {
        matches!(self, Self::Curve | Self::CurvedArrow)
    }

    /// Its ends can hold on to elements.
    pub fn has_ends(self) -> bool {
        matches!(
            self,
            Self::Line | Self::Curve | Self::Arrow | Self::CurvedArrow
        )
    }

    pub fn has_arrow(self) -> bool {
        matches!(self, Self::Arrow | Self::CurvedArrow)
    }

    /// The corners of a shape in a box, closed.
    fn shape(self, area: &Rect) -> Vec<Point> {
        let (middle, half) = (area.center(), (area.width() / 2.0, area.height() / 2.0));
        let sides = match self {
            Self::Triangle => 3,
            Self::Pentagon => 5,
            Self::Hexagon => 6,
            Self::Circle => 72,
            _ => {
                let mut corners = area.corners().to_vec();
                corners.push(corners[0]);
                return corners;
            }
        };
        let around: Vec<Point> = (0..=sides)
            .map(|side| {
                let turn = std::f64::consts::TAU * f64::from(side) / f64::from(sides);
                Point::new(turn.sin(), -turn.cos())
            })
            .collect();
        // Stretched so that it fills the box: a pentagon is less high than
        // its circle.
        let Some(bounds) = Rect::around(around.iter().copied()) else {
            return Vec::new();
        };
        let fit = |v: f64, low: f64, high: f64| 2.0 * (v - low) / (high - low) - 1.0;
        around
            .iter()
            .map(|p| {
                Point::new(
                    middle.x + half.0 * fit(p.x, bounds.left, bounds.right),
                    middle.y + half.1 * fit(p.y, bounds.top, bounds.bottom),
                )
            })
            .collect()
    }
}

/// Points that a hand drew, without those that change nothing: no point left
/// out is further than `reach` from the line.
pub fn simplified(points: &[Point], reach: f64) -> Vec<Point> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut parts = vec![(0, points.len() - 1)];
    while let Some((from, to)) = parts.pop() {
        let furthest = (from + 1..to)
            .map(|at| {
                (
                    hit::distance_to_line(points[at], points[from], points[to]),
                    at,
                )
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((distance, at)) = furthest
            && distance > reach
        {
            keep[at] = true;
            parts.push((from, at));
            parts.push((at, to));
        }
    }
    let kept: Vec<Point> = points
        .iter()
        .zip(keep)
        .filter(|(_, keep)| *keep)
        .map(|(point, _)| *point)
        .collect();
    if kept.is_empty() {
        vec![first, last]
    } else {
        kept
    }
}

impl App {
    pub(super) fn keep_drawing(
        &mut self,
        drawing: Drawing,
        points: &mut Vec<Point>,
        mouse: &Mouse,
        sight: &Sight,
    ) {
        let at = mouse.on_board;
        if drawing.is_by_hand() {
            let far = points
                .last()
                .is_none_or(|last| (at.x - last.x).hypot(at.y - last.y) >= 1.5 * sight.pixel());
            if far {
                points.push(at);
            }
        } else {
            points.truncate(1);
            let from = points[0];
            points.push(straightened(drawing, from, at, mouse.modifiers.shift));
        }
    }

    /// The points of what is being drawn, for showing it.
    pub(super) fn drawn(drawing: Drawing, points: &[Point]) -> Vec<Point> {
        match (drawing, points) {
            (_, []) => Vec::new(),
            (Drawing::Sketch, points) => points.to_vec(),
            (line, points) if line.has_ends() => vec![points[0], points[points.len() - 1]],
            (shape, points) => Rect::around([points[0], points[points.len() - 1]])
                .map(|area| shape.shape(&area))
                .unwrap_or_default(),
        }
    }

    /// What the ends of a line being drawn would hold on to.
    pub(super) fn new_ends(
        drawing: Drawing,
        scene: &Scene,
        points: &[Point],
        sight: &Sight,
    ) -> [Option<End>; 2] {
        match points {
            [first, .., last] if drawing.has_ends() => {
                hit::ends_at(scene, *first, *last, sight.pixel())
            }
            _ => [None, None],
        }
    }

    /// The curve that is being drawn, from its first point to its last.
    pub(super) fn new_curve(scene: &Scene, points: &[Point], ends: [Option<End>; 2]) -> Curve {
        let own = [points[0], points[points.len() - 1]];
        lines::curve(scene, own, ends, [None; 2], &Transform::IDENTITY)
    }

    pub(super) fn finish_drawing(
        &mut self,
        ctx: &egui::Context,
        drawing: Drawing,
        points: Vec<Point>,
        sight: &Sight,
    ) {
        let pixel = sight.pixel();
        let size = Rect::around(points.iter().copied())
            .map_or(0.0, |area| area.width().max(area.height()) / pixel);
        if size < 4.0 {
            return;
        }
        let scene = self.doc.scene(ctx);
        let mut points = Self::drawn(drawing, &points);
        let ends = Self::new_ends(drawing, &scene, &points, sight);
        if drawing.is_by_hand() {
            points = simplified(&points, 0.35 * pixel);
        } else if drawing.is_curve() {
            points = lines::written_curve(&Self::new_curve(&scene, &points, ends));
        }
        if points.len() < 2 {
            return;
        }
        let origin = points[0];
        let own: Vec<Point> = points
            .iter()
            .map(|p| Point::new((p.x - origin.x) / pixel, (p.y - origin.y) / pixel))
            .collect();
        let kind = match drawing {
            Drawing::Sketch => "sketch",
            Drawing::Curve | Drawing::CurvedArrow => "spline",
            _ => "line",
        };
        let mut item = ops::new_item("draw");
        item.position = origin;
        item.scale = pixel;
        item.set("kind", Some(kind.into()));
        item.set("color", Some(self.settings.line_color.to_json()));
        if let Some(fill) = self.settings.fill_color.filter(|_| drawing.is_shape()) {
            item.set("fill", Some(fill.to_json()));
        }
        let width = self.settings.line_width * self.touch.thickness(&self.settings);
        item.set("width", Some(width.into()));
        ops::set_points(&mut item, &own);
        if drawing.has_arrow() {
            item.set("arrow", Some(true.into()));
        }
        if drawing.is_curve() {
            lines::set_pulls(&mut item, [None; 2]);
        }
        lines::set_ends(&mut item, ends[0], ends[1]);
        let holder = if drawing.has_ends() {
            None
        } else {
            self.drawn_on(&scene, &points)
        };
        self.add_new("Draw", item, holder);
    }

    /// The picture that all of a drawing is on, or the group around it.
    fn drawn_on(&self, scene: &Scene, points: &[Point]) -> Option<i64> {
        let board = self.doc.editor.board();
        let picture = scene.nodes.iter().rev().find(|node| {
            let (Look::Picture(picture), Some(inside)) = (&*node.look, node.to_board.inverse())
            else {
                return false;
            };
            points
                .iter()
                .all(|p| holds(&picture.place, inside.apply(*p)))
        });
        let middle = Rect::around(points.iter().copied())?.center();
        picture
            .map(|node| node.id)
            .or_else(|| hit::group_at(board, scene, middle, &[]))
    }

    /// Adds an element that is placed on the board, into `holder` if there
    /// is one, and chooses it.
    pub fn add_new(&mut self, name: &'static str, item: Item, holder: Option<i64>) -> i64 {
        self.doc.editor.change(name, |edit| {
            let mut item = item;
            item.z = ops::above_all(edit.board(), edit.page_id(), None);
            let id = edit.add(item);
            if holder.is_some() {
                ops::put_in(edit, &[id], holder);
            }
            edit.select(vec![id]);
            id
        })
    }

    /// Moves one end of a line, which holds on to what it comes near to.
    pub(super) fn drag_end(
        &mut self,
        id: i64,
        name: &'static str,
        scene: &Arc<Scene>,
        mouse: &Mouse,
        sight: &Sight,
    ) {
        let board = self.doc.editor.board();
        let other = if name == "start" { "end" } else { "start" };
        let held = hit::fastens_to(scene, mouse.on_board, sight.pixel(), Some(id));
        let kept = board.item(id).and_then(|item| lines::end_of(item, other));
        let held = held.filter(|held| kept.is_none_or(|kept| !hit::is_across(*held, kept)));
        let Some(node) = scene.node(id) else {
            return;
        };
        let (Look::Stroke { points: seen, .. }, Some(inside)) =
            (&*node.look, node.to_board.inverse())
        else {
            return;
        };
        let ends = if name == "start" {
            [held, kept]
        } else {
            [kept, held]
        };
        if let Some(seen) = board.item(id).and_then(|item| lines::curve_of(scene, item)) {
            let mut own = [seen[0], seen[3]];
            own[usize::from(name == "end")] = mouse.on_board;
            let to_board = node.to_board;
            self.doc.editor.live("Move Line End", |edit| {
                edit.update(id, |item| {
                    let pulls = lines::pulls_of(item).unwrap_or_default();
                    let curve = lines::curve(scene, own, ends, pulls, &to_board);
                    lines::write_curve(item, &curve, &to_board, false);
                    lines::set_ends(item, ends[0], ends[1]);
                });
            });
            return;
        }
        // The other end stays where it is seen.
        let mut points = vec![seen[0], seen[seen.len() - 1]];
        points[usize::from(name == "end")] = inside.apply(mouse.on_board);
        self.doc.editor.live("Move Line End", |edit| {
            edit.update(id, |item| {
                ops::set_points(item, &points);
                lines::set_ends(item, ends[0], ends[1]);
            });
        });
    }

    /// Bends a curve by the handle of its start, 0, or its end, 1. Brought
    /// back to the end itself, the handle is placed by itself again.
    pub(super) fn drag_pull(
        &mut self,
        id: i64,
        which: usize,
        scene: &Scene,
        mouse: &Mouse,
        sight: &Sight,
    ) {
        let board = self.doc.editor.board();
        let Some(item) = board.item(id) else {
            return;
        };
        let (Some(seen), Some(node)) = (lines::curve_of(scene, item), scene.node(id)) else {
            return;
        };
        let Some(inside) = node.to_board.inverse() else {
            return;
        };
        let (own, ends) = (
            [seen[0], seen[3]],
            lines::NAMES.map(|name| lines::end_of(item, name)),
        );
        let is_back = sight.screen(own[which]).distance(mouse.at) <= 10.0;
        let (from, to) = (inside.apply(own[which]), inside.apply(mouse.on_board));
        let pull = (!is_back).then(|| Point::new(to.x - from.x, to.y - from.y));
        let to_board = node.to_board;
        self.doc.editor.live("Bend Curve", |edit| {
            edit.update(id, |item| {
                let mut pulls = lines::pulls_of(item).unwrap_or_default();
                pulls[which] = pull;
                lines::set_pulls(item, pulls);
                let curve = lines::curve(scene, own, ends, pulls, &to_board);
                lines::write_curve(item, &curve, &to_board, false);
            });
        });
    }

    pub(super) fn put_stamp(
        &mut self,
        scene: &Scene,
        kind: &str,
        words: &str,
        at: Point,
        sight: &Sight,
    ) {
        let mouse = sight.screen(at);
        let holder = if self.is_over_pins(mouse) {
            self.open_pin_at(mouse)
        } else {
            self.stamped_at(scene, at, sight.pixel())
        };
        let node = holder.and_then(|holder| Some((holder, self.node_now(scene, holder)?)));
        let Some((holder, node)) = node else {
            self.say(tl(
                "Stamps go on an element: click a picture, a note or a group.",
            ));
            return;
        };
        // A pinned element is where the panel shows it.
        let around = node.to_board;
        let Some(inside) = around.inverse() else {
            return;
        };
        let mut item = ops::new_item("stamp");
        item.set("kind", Some(kind.into()));
        if !words.is_empty() {
            item.set("text", Some(words.into()));
        }
        item.position = inside.apply(at);
        item.scale = sight.pixel() / around.scale();
        item.set_parent(Some(holder));
        let id = self.doc.editor.change("Stamp", |edit| {
            item.z = ops::above_all(edit.board(), edit.page_id(), Some(holder));
            edit.add(item)
        });
        self.last_stamp = Some(id);
    }

    /// Shows the whole of a picture, to choose which part of it to keep.
    pub fn start_crop(&mut self, id: i64) {
        let Some(item) = self.doc.editor.board().item(id) else {
            return;
        };
        let Some(whole) = item.picture.as_ref().and_then(|file| {
            let page = item.number("page").unwrap_or(0.0).max(0.0) as u32;
            board_core::picture::size_of(file, page)
        }) else {
            return;
        };
        let whole = Rect::new(0.0, 0.0, whole[0].into(), whole[1].into());
        let crop = match item.numbers("crop").as_deref() {
            Some(&[x, y, width, height]) => Rect::from_size(x, y, width, height),
            _ => whole,
        };
        self.cropping = Some(Cropping { id, crop, whole });
        self.doc.editor.select(vec![id]);
        self.show_crop();
    }

    fn show_crop(&mut self) {
        let Some(Cropping { id, whole, .. }) = &self.cropping else {
            return;
        };
        let (id, whole) = (*id, *whole);
        self.doc.editor.live("Crop", |edit| {
            edit.update(id, |item| {
                set_crop(item, &whole);
                item.set("link_card", None);
            });
        });
    }

    /// Keeps the chosen part, or everything as it was.
    pub fn finish_crop(&mut self, keep: bool) {
        let Some(Cropping { id, crop, .. }) = self.cropping.take() else {
            return;
        };
        self.doc.editor.cancel();
        if keep {
            self.doc.editor.change("Crop", |edit| {
                edit.update(id, |item| set_crop(item, &crop));
            });
        }
    }

    fn crop_place(&self, at: Point) -> Option<Point> {
        let id = self.cropping.as_ref()?.id;
        let to_board = self.doc.editor.board().to_board(id);
        Some(to_board.inverse()?.apply(at))
    }

    fn crop_handle(&self, mouse: &Mouse, sight: &Sight) -> Option<Handle> {
        let cropping = self.cropping.as_ref()?;
        let to_board = self.doc.editor.board().to_board(cropping.id);
        Handle::CORNERS
            .into_iter()
            .chain(Handle::SIDES)
            .find(|handle| {
                let at = sight.screen(to_board.apply(handle.on(&cropping.crop)));
                at.distance(mouse.at) <= 12.0
            })
    }

    pub(super) fn crop_cursor(&self, mouse: &Mouse, sight: &Sight) -> CursorIcon {
        match self.crop_handle(mouse, sight) {
            Some(Handle { x: 0, .. }) => CursorIcon::ResizeVertical,
            Some(Handle { y: 0, .. }) => CursorIcon::ResizeHorizontal,
            Some(Handle { x, y }) if x == y => CursorIcon::ResizeNwSe,
            Some(_) => CursorIcon::ResizeNeSw,
            None => CursorIcon::Grab,
        }
    }

    /// A press while cropping. Outside the picture it keeps the part.
    pub(super) fn press_crop(&mut self, mouse: &Mouse, sight: &Sight) -> bool {
        let Some(cropping) = &self.cropping else {
            return false;
        };
        let (crop, whole) = (cropping.crop, cropping.whole);
        let handle = self.crop_handle(mouse, sight);
        let at = self.crop_place(mouse.on_board);
        if handle.is_none() && !at.is_some_and(|at| holds(&whole, at)) {
            self.finish_crop(true);
            return true;
        }
        self.drag = Some(Drag::Crop {
            handle,
            from: at.unwrap_or_default(),
            start: crop,
        });
        true
    }

    pub(super) fn drag_crop(
        &mut self,
        handle: Option<Handle>,
        from: Point,
        start: Rect,
        at: Point,
    ) {
        let Some(at) = self.crop_place(at) else {
            return;
        };
        let Some(cropping) = &mut self.cropping else {
            return;
        };
        let whole = cropping.whole;
        let least = 0.01 * whole.width().min(whole.height()).max(100.0);
        cropping.crop = match handle {
            Some(handle) => {
                let mut crop = start;
                match handle.x {
                    -1 => crop.left = at.x.clamp(whole.left, crop.right - least),
                    1 => crop.right = at.x.clamp(crop.left + least, whole.right),
                    _ => {}
                }
                match handle.y {
                    -1 => crop.top = at.y.clamp(whole.top, crop.bottom - least),
                    1 => crop.bottom = at.y.clamp(crop.top + least, whole.bottom),
                    _ => {}
                }
                crop
            }
            None => {
                let x = (start.left + at.x - from.x).clamp(whole.left, whole.right - start.width());
                let y = (start.top + at.y - from.y).clamp(whole.top, whole.bottom - start.height());
                Rect::from_size(x, y, start.width(), start.height())
            }
        };
    }
}

/// With Shift a line goes in steps of an eighth turn, and a shape is as wide
/// as it is high.
fn straightened(drawing: Drawing, from: Point, at: Point, shift: bool) -> Point {
    if !shift {
        return at;
    }
    let (x, y) = (at.x - from.x, at.y - from.y);
    if drawing.has_ends() {
        let step = std::f64::consts::FRAC_PI_4;
        let angle = (y.atan2(x) / step).round() * step;
        let length = x * angle.cos() + y * angle.sin();
        Point::new(from.x + length * angle.cos(), from.y + length * angle.sin())
    } else {
        let side = x.abs().max(y.abs());
        Point::new(from.x + side.copysign(x), from.y + side.copysign(y))
    }
}

fn set_crop(item: &mut Item, crop: &Rect) {
    let numbers = [crop.left, crop.top, crop.width(), crop.height()];
    item.set("crop", Some(serde_json::json!(numbers)));
}

/// How a word stamp or a stamp in the hand is drawn on the board's scale.
pub fn stamp_place(at: Point, pixel: f64) -> Transform {
    Transform::of_element(at, pixel, 0.0, 1.0, (1.0, 1.0))
}
