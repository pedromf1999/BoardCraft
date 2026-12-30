//! What is drawn over the board: what is chosen, handles, the grid, and
//! what the mouse is about to do. All of it has the same size on the screen
//! at any zoom.

use board_core::board::Color;
use board_core::geom::{Point, Rect, Transform};
use board_core::hit;
use board_core::lines::{self, End};
use board_core::ops::Handle;
use board_core::scene::{Look, Node, Scene};
use eframe::egui::epaint::PathStroke;
use eframe::egui::{
    Color32, CornerRadius, Mesh, Painter, Pos2, Rect as Area, Response, Shape, Stroke, StrokeKind,
    Vec2, pos2, vec2,
};

use super::{Drag, Tool};
use crate::app::App;
use crate::icons::{self, Icon};
use crate::sight::Sight;
use crate::theme;

const HANDLE: f32 = 4.5;
/// Lines of the grid are between these many points apart.
const GRID_FROM: f64 = 50.0;

pub fn color32(color: Color) -> Color32 {
    let [r, g, b, a] = color.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The distance between the lines of the grid that are seen at a zoom: a
/// quarter or four times as much, and so on, as the board comes closer or
/// goes away.
pub fn grid_step(size: f64, zoom: f64) -> f64 {
    size * 4_f64.powf((-(size * zoom / 100.0).log2() / 2.0).round())
}

impl App {
    pub(super) fn paint_grid(&self, painter: &Painter, sight: &Sight) {
        let area = sight.area;
        painter.rect_filled(area, 0.0, color32(self.settings.canvas));
        if !self.settings.grid {
            return;
        }
        let zoom = sight.camera.zoom;
        let step = grid_step(self.settings.grid_size, zoom);
        let on_screen = step * zoom;
        // The next finer lines come in slowly, before they become the ones
        // that count.
        let finer = ((on_screen / GRID_FROM).log2() / 2.0).clamp(0.0, 1.0) as f32;
        let color = color32(self.settings.grid_color);
        let visible = sight.visible();
        let lines = |step: f64, color: Color32| {
            if color.a() < 3 {
                return;
            }
            let places = |from: f64, to: f64| {
                let first = (from / step).ceil();
                let count = ((to - from) / step).ceil().clamp(0.0, 2000.0) as i32;
                (0..=count).map(move |at| (first + f64::from(at)) * step)
            };
            if self.settings.grid_dots {
                let mut mesh = Mesh::default();
                for x in places(visible.left, visible.right) {
                    for y in places(visible.top, visible.bottom) {
                        let at = sight.screen(Point::new(x, y));
                        let dot = Area::from_center_size(at, vec2(2.0, 2.0));
                        mesh.add_colored_rect(dot, color.gamma_multiply(1.6));
                    }
                }
                painter.add(Shape::mesh(mesh));
            } else {
                let stroke = Stroke::new(1.0, color);
                for x in places(visible.left, visible.right) {
                    let x = sight.screen(Point::new(x, 0.0)).x;
                    painter.vline(x.round() + 0.5, area.y_range(), stroke);
                }
                for y in places(visible.top, visible.bottom) {
                    let y = sight.screen(Point::new(0.0, y)).y;
                    painter.hline(area.x_range(), y.round() + 0.5, stroke);
                }
            }
        };
        lines(step / 4.0, color.gamma_multiply(finer * 0.5));
        lines(step, color);
    }

    pub(super) fn paint_overlay(
        &mut self,
        painter: &Painter,
        scene: &Scene,
        sight: &Sight,
        response: &Response,
    ) {
        self.paint_pdf_pages(painter, scene, sight);
        self.paint_found(painter, scene, sight, false);
        if self.cropping.is_some() {
            self.paint_crop(painter, sight);
            return;
        }
        if let Some(target) = &self.drop_target {
            let node = target.holder.and_then(|id| scene.node(id));
            if let Some(node) = node {
                let body = node.look.body().unwrap_or(node.bounds);
                let around = outline(&node.to_board, &body, sight);
                painter.add(Shape::convex_polygon(
                    around,
                    theme::accent().gamma_multiply(0.12),
                    PathStroke::new(3.0, theme::accent()),
                ));
            }
        }
        self.paint_selection(painter, scene, sight);
        for [from, to] in &self.snap_lines {
            painter.line_segment(
                [sight.screen(*from), sight.screen(*to)],
                Stroke::new(1.0, Color32::from_rgb(255, 120, 190)),
            );
        }
        if let Some(area) = &self.choosing {
            let area = sight.rect(area);
            painter.rect_filled(area, 0.0, theme::accent().gamma_multiply(0.12));
            painter.rect_stroke(
                area,
                0.0,
                Stroke::new(1.0, theme::accent()),
                StrokeKind::Inside,
            );
        }
        if let Some(Drag::Draw { drawing, points }) = &self.drag {
            let points = Self::drawn(*drawing, points);
            let ends = Self::new_ends(*drawing, scene, &points, sight);
            let points = if drawing.is_curve() && points.len() > 1 {
                lines::drawn_curve(&Self::new_curve(scene, &points, ends))
            } else if ends == [None, None] {
                points
            } else {
                lines::way(scene, &points, ends, false)
            };
            let has_arrow = drawing.has_arrow() && points.len() > 1;
            let fill = self.settings.fill_color.filter(|_| drawing.is_shape());
            let line = (
                self.settings.line_width * self.touch.thickness(&self.settings) * sight.pixel(),
                self.settings.line_color,
            );
            let to_screen = sight.camera.to_screen(&Transform::IDENTITY);
            self.doc
                .painter
                .paint_line(painter, &points, line, fill, has_arrow, &to_screen);
        }
        for end in self.ends_to_show(scene, sight, response) {
            paint_points_of(painter, scene, end, sight);
        }
        if let Some(middle) = self.turns_around
            && let Some(at) = painter.ctx().input(|input| input.pointer.latest_pos())
        {
            crate::widgets::turn_pointer(painter, at, middle);
        }
        if let Some(at) = response.hover_pos()
            && let Tool::Stamp { kind, words } = &self.tool
        {
            let place = super::draw::stamp_place(sight.board(at), sight.pixel());
            let words = (!words.is_empty()).then(|| {
                let mut measure = board_render::FontMeasure(painter.ctx());
                board_core::scene::stamp_words(words, &mut measure)
            });
            let to_screen = sight.camera.to_screen(&place);
            self.doc
                .painter
                .paint_stamp(painter, kind, words.as_ref(), &to_screen);
        }
    }

    /// What the ends of the line being drawn or moved hold on to, or what
    /// one would that starts at the mouse.
    fn ends_to_show(&self, scene: &Scene, sight: &Sight, response: &Response) -> Vec<End> {
        let ends = match &self.drag {
            Some(Drag::Draw { drawing, points }) => {
                Self::new_ends(*drawing, scene, &Self::drawn(*drawing, points), sight)
            }
            Some(Drag::LineEnd { id, name, .. }) => {
                let item = self.doc.editor.board().item(*id);
                [item.and_then(|item| lines::end_of(item, name)), None]
            }
            None if matches!(&self.tool, Tool::Draw(drawing) if drawing.has_ends()) => {
                let at = response.hover_pos().map(|at| sight.board(at));
                let end = at.and_then(|at| hit::fastens_to(scene, at, sight.pixel(), None));
                [end, None]
            }
            _ => [None, None],
        };
        ends.into_iter().flatten().collect()
    }

    /// Around the words a click would write in, and what it would do beside
    /// the mouse: write there, make a note, or nothing.
    pub(super) fn paint_text_tool(
        &self,
        painter: &Painter,
        scene: &Scene,
        mouse: Option<Pos2>,
        sight: &Sight,
    ) {
        let Some(mouse) = mouse.filter(|_| self.tool == Tool::Text) else {
            return;
        };
        let under = self.text_under(scene, sight.board(mouse), sight);
        if let Some((id, is_name)) = under
            && let Some(node) = self.node_now(scene, id)
        {
            let band = node.look.band().filter(|_| is_name);
            let rect = band.map(|band| band.shape.rect).or(node.look.body());
            if let Some(rect) = rect {
                let around = outline(&node.to_board, &rect, sight);
                let line = PathStroke::new(1.5, theme::accent());
                painter.add(Shape::closed_line(around, line));
            }
        }
        let place = Area::from_min_size(mouse + vec2(7.0, 5.0), Vec2::splat(20.0));
        painter.rect_filled(place, 5.0, theme::panel().gamma_multiply(0.9));
        let (icon, color) = if under.is_some() {
            (Icon::EditText, theme::accent())
        } else if self.is_free_for_note(scene, sight.board(mouse), sight) {
            (Icon::Note, theme::ink())
        } else {
            (Icon::EditText, theme::faint())
        };
        icons::draw(icon, painter, place.shrink(2.0), color);
    }

    /// Six dots before the circle of a task, to drag it by, and the line
    /// where it would go. Those of the pins go over the panel, the others
    /// under it.
    pub(super) fn paint_task_grip(
        &self,
        painter: &Painter,
        scene: &Scene,
        mouse: Option<Pos2>,
        sight: &Sight,
        of_pins: bool,
    ) {
        if let Some(Drag::Task {
            id,
            before: Some(before),
            ..
        }) = &self.drag
            && self.is_in_panel(*id) == of_pins
            && let Some(node) = self.node_now(scene, *id)
        {
            paint_task_place(painter, &node, *before, sight);
        }
        if let Some((node, line)) = self.task_with_grip(scene, mouse) {
            if self.is_in_panel(node.id) == of_pins {
                self.paint_dots(painter, &node, Some(line), mouse, sight);
            }
        } else if self.touch.is_finger()
            && self.drag.is_none()
            && let &[id] = self.doc.editor.selection()
            && self.is_in_panel(id) == of_pins
            && let Some(node) = self.node_now(scene, id)
        {
            // A finger is never over anything: all of them show.
            self.paint_dots(painter, &node, None, None, sight);
        }
    }

    fn paint_dots(
        &self,
        painter: &Painter,
        node: &board_core::scene::Node,
        line: Option<usize>,
        mouse: Option<Pos2>,
        sight: &Sight,
    ) {
        let Look::Note { body, .. } = &*node.look else {
            return;
        };
        let open = body.tasks.iter().filter(|task| !task.is_done);
        for task in open.filter(|task| line.is_none_or(|line| task.line == line)) {
            let grip = task.grip();
            let gap = 0.24 * grip.height();
            let size = (gap * node.to_board.scale() * sight.camera.zoom) as f32;
            if size < 1.0 {
                // Too far away to be caught.
                continue;
            }
            let is_held = matches!(self.drag, Some(Drag::Task { .. }));
            let is_on_it = mouse.is_some_and(|mouse| {
                let inside = node.to_board.inverse();
                inside.is_some_and(|inside| super::holds(&grip, inside.apply(sight.board(mouse))))
            });
            let color = match color32(task.color) {
                _ if is_held => theme::accent(),
                color if is_on_it => color,
                color => color.gamma_multiply(0.55),
            };
            let middle = grip.center();
            for x in [-0.5, 0.5] {
                for y in [-1.0, 0.0, 1.0] {
                    let at = Point::new(middle.x + x * gap, middle.y + y * gap);
                    let at = sight.screen(node.to_board.apply(at));
                    painter.circle_filled(at, (0.3 * size).max(0.8), color);
                }
            }
        }
    }

    fn paint_selection(&self, painter: &Painter, scene: &Scene, sight: &Sight) {
        let stroke = Stroke::new(1.5, theme::accent());
        let is_moving = matches!(self.drag, Some(Drag::Move { .. } | Drag::Draw { .. }));
        let chosen = self.doc.editor.selection();
        for id in chosen {
            let Some(node) = scene.node(*id) else {
                continue;
            };
            if let Look::Stroke { points, width, .. } = &*node.look
                && points.len() == 2
            {
                // A line shows only its ends.
                let _ = width;
                continue;
            }
            let around = outline(&node.to_board, &whole(node), sight);
            if chosen.len() > 1 {
                painter.add(Shape::closed_line(
                    around,
                    Stroke::new(1.0, theme::accent().gamma_multiply(0.8)),
                ));
            }
        }
        let Some(frame) = self.frame(scene) else {
            return;
        };
        if let Some(ends) = &frame.ends {
            for (end, pull) in ends.iter().zip(frame.pulls.iter().flatten()) {
                let (end, pull) = (sight.screen(*end), sight.screen(*pull));
                painter.line_segment([end, pull], Stroke::new(1.0, theme::accent()));
                painter.circle(pull, 5.0, theme::accent(), Stroke::new(1.5, Color32::WHITE));
            }
            for end in ends {
                handle(painter, sight.screen(*end), true);
            }
            return;
        }
        let around = outline(&frame.to_board, &frame.body, sight);
        painter.add(Shape::closed_line(around.clone(), stroke));
        let is_written = self.writing.is_some() || self.naming.is_some();
        if is_moving || is_written || frame.is_tiny(sight) {
            return;
        }
        for side in Handle::SIDES {
            let can = if side.x != 0 {
                frame.sides[0]
            } else {
                frame.sides[1]
            };
            let long = {
                let (a, b) = if side.x != 0 {
                    (Handle { x: side.x, y: -1 }, Handle { x: side.x, y: 1 })
                } else {
                    (Handle { x: -1, y: side.y }, Handle { x: 1, y: side.y })
                };
                frame.on_screen(b, sight) - frame.on_screen(a, sight)
            };
            if can && long.length() > 40.0 {
                let middle = frame.on_screen(side, sight);
                let along = long.normalized() * 8.0;
                let line = [middle - along, middle + along];
                painter.line_segment(line, Stroke::new(6.0, theme::accent()));
                painter.line_segment(
                    line.map(|p| p + (middle - p) * 0.12),
                    Stroke::new(3.5, Color32::WHITE),
                );
            }
        }
        for corner in around.into_iter().filter(|_| frame.corners) {
            handle(painter, corner, false);
        }
    }

    fn paint_crop(&self, painter: &Painter, sight: &Sight) {
        let Some(cropping) = &self.cropping else {
            return;
        };
        let to_board = self.doc.editor.board().to_board(cropping.id);
        let (whole, crop) = (cropping.whole, cropping.crop);
        let shade = Color32::from_black_alpha(160);
        for part in [
            Rect {
                bottom: crop.top,
                ..whole
            },
            Rect {
                top: crop.bottom,
                ..whole
            },
            Rect {
                top: crop.top,
                bottom: crop.bottom,
                right: crop.left,
                ..whole
            },
            Rect {
                top: crop.top,
                bottom: crop.bottom,
                left: crop.right,
                ..whole
            },
        ] {
            if part.width() > 0.0 && part.height() > 0.0 {
                let shape = outline(&to_board, &part, sight);
                painter.add(Shape::convex_polygon(shape, shade, Stroke::NONE));
            }
        }
        let around = outline(&to_board, &crop, sight);
        painter.add(Shape::closed_line(around, Stroke::new(1.5, Color32::WHITE)));
        let third = Stroke::new(1.0, Color32::from_white_alpha(60));
        for part in [1.0 / 3.0, 2.0 / 3.0] {
            let x = crop.left + crop.width() * part;
            let y = crop.top + crop.height() * part;
            for (a, b) in [
                (Point::new(x, crop.top), Point::new(x, crop.bottom)),
                (Point::new(crop.left, y), Point::new(crop.right, y)),
            ] {
                let line = [a, b].map(|p| sight.screen(to_board.apply(p)));
                painter.line_segment(line, third);
            }
        }
        for grip in Handle::CORNERS.into_iter().chain(Handle::SIDES) {
            handle(painter, sight.screen(to_board.apply(grip.on(&crop))), false);
        }
    }

    /// "3 / 7" on every PDF with several pages, always upright and of the
    /// same size.
    fn paint_pdf_pages(&self, painter: &Painter, scene: &Scene, sight: &Sight) {
        for node in &scene.nodes {
            let Look::Picture(picture) = &*node.look else {
                continue;
            };
            if picture.pages < 2 || picture.card.is_some() {
                continue;
            }
            let area = sight.rect(&node.to_board.bounds_of(&picture.place));
            if area.width() < 70.0 || area.height() < 50.0 || !area.intersects(sight.area) {
                continue;
            }
            let words = format!("{} / {}", picture.page + 1, picture.pages);
            let font = eframe::egui::FontId::proportional(11.0);
            let galley = painter.layout_no_wrap(words, font, Color32::WHITE);
            let label = Area::from_min_size(
                area.max - galley.size() - vec2(18.0, 12.0),
                galley.size() + vec2(12.0, 6.0),
            );
            painter.rect_filled(label, 4.0, Color32::from_black_alpha(190));
            painter.galley(label.min + vec2(6.0, 3.0), galley, Color32::WHITE);
        }
    }
}

fn paint_task_place(painter: &Painter, node: &Node, before: usize, sight: &Sight) {
    let Look::Note { body, shape, .. } = &*node.look else {
        return;
    };
    let row = body.rows.iter().find(|row| row.line == before);
    let y = row.map_or_else(
        || {
            let last = body.rows.iter().rfind(|row| row.line < before);
            last.map_or(0.0, |row| row.top + row.height)
        },
        |row| row.top,
    );
    let ends = [shape.rect.left, shape.rect.right]
        .map(|x| sight.screen(node.to_board.apply(Point::new(x, y))));
    painter.line_segment(ends, Stroke::new(2.5, theme::accent()));
}

/// The contour of an element and the nine points a line can hold on to. The
/// one it would take is filled.
fn paint_points_of(painter: &Painter, scene: &Scene, end: End, sight: &Sight) {
    let Some(node) = scene.node(end.item) else {
        return;
    };
    let (Some(contour), Some(points)) = (lines::contour(node), lines::points_on(node)) else {
        return;
    };
    painter.add(Shape::closed_line(
        outline(&node.to_board, &contour.rect, sight),
        Stroke::new(1.5, theme::accent()),
    ));
    let points = points.map(|point| sight.screen(point));
    // On something small they would cover each other.
    let side = points[0]
        .distance(points[1])
        .min(points[1].distance(points[2]));
    let radius = (side / 7.0).clamp(1.5, 4.5);
    for (at, point) in points.into_iter().enumerate() {
        if at == end.point.unwrap_or(lines::MIDDLE) {
            painter.circle(
                point,
                radius + 2.0,
                theme::accent(),
                Stroke::new(2.0, Color32::WHITE),
            );
        } else {
            painter.circle(
                point,
                radius,
                Color32::WHITE,
                Stroke::new(1.5, theme::accent()),
            );
        }
    }
}

/// The box of an element with its title or caption.
fn whole(node: &Node) -> Rect {
    match &*node.look {
        Look::Stroke { .. } | Look::Stamp { .. } => node.bounds,
        look => {
            let body = look.body().unwrap_or(node.bounds);
            if let Look::Picture(picture) = look
                && let Some(card) = &picture.card
            {
                return body.union(card.shape.rect);
            }
            body
        }
    }
}

fn outline(to_board: &Transform, rect: &Rect, sight: &Sight) -> Vec<Pos2> {
    rect.corners()
        .map(|corner| sight.screen(to_board.apply(corner)))
        .to_vec()
}

fn handle(painter: &Painter, at: Pos2, is_round: bool) {
    let radius = if is_round {
        CornerRadius::same(HANDLE as u8 + 1)
    } else {
        CornerRadius::same(2)
    };
    let square = Area::from_center_size(at, vec2(HANDLE, HANDLE) * 2.0);
    painter.rect(
        square,
        radius,
        Color32::WHITE,
        Stroke::new(1.5, theme::accent()),
        StrokeKind::Inside,
    );
}

/// A place just above an area of the window, or below it without room, for
/// a bar of this size.
pub fn beside(around: Area, window: Area, size: eframe::egui::Vec2) -> Pos2 {
    let gap = 12.0;
    let y = if around.top() - gap - size.y >= window.top() + 4.0 {
        around.top() - gap - size.y
    } else if around.bottom() + gap + size.y <= window.bottom() - 4.0 {
        around.bottom() + gap
    } else {
        window.top() + 8.0
    };
    let left = window.left() + 8.0;
    let x = (around.center().x - size.x / 2.0)
        .min(window.right() - size.x - 8.0)
        .max(left);
    pos2(x, y)
}
