//! The board in the window: looking around, choosing, moving, drawing.

mod draw;
mod overlay;

use std::sync::Arc;

use board_core::geom::{Point, Rect, Transform};
use board_core::hit::{self, Hit, Part};
use board_core::layout::Place;
use board_core::lines;
use board_core::ops::{self, Handle};
use board_core::scene::{Look, Scene};
use board_core::text::Text;
use board_core::typing::Typing;
use eframe::egui::{
    self, CursorIcon, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, Response, Sense,
};

pub use draw::Drawing;
pub use overlay::{beside, color32, grid_step};

use crate::app::App;
use crate::document::Zooming;
use crate::pins::PinDrag;
use crate::sight::Sight;

/// How far one notch of the wheel moves the board, in screen points.
const NOTCH_DISTANCE: f32 = 80.0;
/// How quickly a zoom catches up with the wheel, per second.
const ZOOM_SPEED: f64 = 22.0;
/// Pixels of dragging that double the size, with Ctrl and the middle button.
const DRAG_TO_DOUBLE: f64 = 150.0;
/// How close to another element an edge snaps, in screen points.
const SNAP_REACH: f64 = 10.0;
/// How close to a handle the mouse has to be.
const HANDLE_REACH: f32 = 9.0;
/// Outside the corners, up to this far, the mouse turns.
const TURN_REACH: f32 = 28.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Tool {
    #[default]
    Select,
    Draw(Drawing),
    Stamp {
        kind: String,
        words: String,
    },
    /// The next click writes in the words that are there.
    Text,
}

impl Tool {
    pub fn is_busy(&self) -> bool {
        *self != Self::Select
    }
}

/// What the mouse is doing while its button is down.
pub enum Drag {
    /// Pressed, but not moved yet: what a click would do.
    Pressed,
    Move {
        ids: Vec<i64>,
        from: Point,
        /// The board as it was.
        scene: Arc<Scene>,
        /// Where a stamp was grabbed that belongs to something.
        is_stamp: bool,
    },
    Corner {
        ids: Vec<i64>,
        still: Point,
        corner: Point,
        scene: Arc<Scene>,
    },
    Side {
        id: i64,
        handle: Handle,
        still: Point,
        middle: Point,
        scene: Arc<Scene>,
    },
    Turn {
        ids: Vec<i64>,
        center: Point,
        from: Point,
        /// How a single element was turned.
        start: f64,
        scene: Arc<Scene>,
    },
    /// A rectangle that chooses what it touches.
    Choose {
        from: Point,
        before: Vec<i64>,
        taking_away: bool,
    },
    LineEnd {
        id: i64,
        name: &'static str,
        scene: Arc<Scene>,
    },
    /// The handle of a curve at its start, 0, or its end, 1.
    Pull {
        id: i64,
        which: usize,
        scene: Arc<Scene>,
    },
    Draw {
        drawing: Drawing,
        points: Vec<Point>,
    },
    Words {
        /// What a double or triple click chose first.
        from: (Place, Place),
        unit: Unit,
    },
    Column {
        id: i64,
        block: usize,
        column: usize,
        left: f64,
        base: Box<Typing>,
    },
    Task {
        id: i64,
        line: usize,
        base: Box<Typing>,
        before: Option<usize>,
    },
    Crop {
        handle: Option<Handle>,
        from: Point,
        start: Rect,
    },
    /// The Pins panel, or something in it.
    Pins(PinDrag),
    /// A finger that moves the board: where it was, and whether it moved
    /// far enough to mean it.
    Look { last: Pos2, moves: bool },
    /// The eraser of a pen, over drawings.
    Erase {
        ids: Vec<i64>,
        last: Point,
        scene: Arc<Scene>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Letter,
    Word,
    Line,
}

/// The part of a picture being chosen, while the whole of it shows.
pub struct Cropping {
    pub id: i64,
    pub crop: Rect,
    pub whole: Rect,
}

/// The box around what is chosen, with its handles.
pub struct Frame {
    pub ids: Vec<i64>,
    /// From the box to the board.
    pub to_board: Transform,
    pub body: Rect,
    /// Which sides can be dragged: left and right, top and bottom.
    pub sides: [bool; 2],
    /// A note has none while all letters of the board have one size.
    pub corners: bool,
    pub turns: bool,
    /// A line shows its ends instead.
    pub ends: Option<[Point; 2]>,
    /// The two handles of a curve.
    pub pulls: Option<[Point; 2]>,
}

/// Everything about the mouse in one frame.
pub(crate) struct Mouse {
    pub at: Pos2,
    pub on_board: Point,
    pub modifiers: Modifiers,
}

impl App {
    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        let response = ui.allocate_response(ui.available_size(), Sense::click_and_drag());
        let area = response.rect;
        self.canvas_area = area;
        self.canvas_id = Some(response.id);
        let ctx = ui.ctx().clone();
        let camera = self.doc.camera(&ctx, area);
        let sight = Sight { camera, area };

        self.sight = Some(sight);
        self.doc.pins_room = Some(self.pins_room());
        let scene = self.doc.scene(&ctx);
        self.lay_pins(&scene);
        if let Some(measurement) = &mut self.measurement {
            let scene = self.doc.scene(&ctx);
            let everything = crate::document::everything(&scene, area);
            let is_sharp = self.doc.painter.is_sharp();
            let mut camera = camera;
            measurement.frame(&ctx, &mut camera, everything, is_sharp);
            self.doc.look_at(camera);
        } else {
            let has_two = self.two_fingers(ui, &response);
            self.look_around(ui, &response);
            if !has_two {
                self.mouse(ui, &response, sight);
            }
        }

        let sight = Sight {
            camera: self.doc.camera(&ctx, area),
            area,
        };
        self.sight = Some(sight);
        let scene = self.doc.scene(&ctx);
        // What the mouse did may have changed the panel.
        self.lay_pins(&scene);
        let painter = ui.painter_at(area);
        self.paint_grid(&painter, &sight);
        self.doc.painter.set_reading(self.settings.reading);
        self.doc.painter.paint(&painter, &scene, &sight.camera);
        self.paint_overlay(&painter, &scene, &sight, &response);
        let hover = response.hover_pos();
        let mouse = ui.input(|input| input.pointer.latest_pos());
        let mouse = mouse.filter(|_| response.contains_pointer() || self.drag.is_some());
        self.paint_task_grip(&painter, &scene, hover, &sight, false);
        // What is chosen in the words being written: under the panel on the
        // board, and never outside the panel in a pinned note.
        let writes_in_pins = self.writes_in_pins();
        if !writes_in_pins {
            self.paint_writing(&ctx, &painter, &scene, &sight);
            self.paint_naming(&ctx, &painter, &scene, &sight);
        }
        self.paint_pins(&painter, &scene, mouse);
        if let Some(painter) = self.pins_painter(&painter) {
            self.paint_found(&painter, &scene, &sight, true);
            self.paint_task_grip(&painter, &scene, hover, &sight, true);
            if writes_in_pins {
                self.paint_writing(&ctx, &painter, &scene, &sight);
                self.paint_naming(&ctx, &painter, &scene, &sight);
            }
        }
        self.paint_text_tool(&painter, &scene, hover, &sight);
        self.context_menu(&response);
    }

    /// The wheel zooms, or moves the board with Shift; the middle button
    /// moves it, or zooms with Ctrl.
    pub fn look_around(&mut self, ui: &egui::Ui, response: &Response) {
        self.follow_puck(ui);
        let middle = response.rect.center();
        let from_middle = |p: Pos2| Point::new((p.x - middle.x).into(), (p.y - middle.y).into());
        let notch = (1.0 + 0.05 * self.settings.wheel_speed).ln();
        let pulls = if self.settings.wheel_pulls { -1.0 } else { 1.0 };
        let mut turned = ui.input(|input| wheel(&input.raw.events));
        if let Some(at) = ui.input(|input| input.pointer.latest_pos()) {
            turned.retain(|(notches, _)| !self.scroll_pins(at, *notches));
        }
        let has_fingers = self.touch.has_two();
        let view = self.doc.view();
        let Some(camera) = &mut view.camera else {
            return;
        };

        if response.dragged_by(PointerButton::Middle) {
            let by = response.drag_delta();
            let start = ui.input(|input| input.pointer.press_origin());
            if ui.input(|input| input.modifiers.ctrl) {
                let at = from_middle(start.unwrap_or(middle));
                camera.zoom_at(at, (-f64::from(by.y) / DRAG_TO_DOUBLE).exp2());
            } else {
                camera.drag(Point::new(by.x.into(), by.y.into()));
            }
            view.zooming = None;
        }

        if response.contains_pointer()
            && let Some(at) = ui.input(|input| input.pointer.latest_pos())
        {
            for (notches, modifiers) in turned {
                if modifiers.shift {
                    let by = f64::from(notches * NOTCH_DISTANCE);
                    camera.drag(if modifiers.ctrl {
                        Point::new(0.0, by)
                    } else {
                        Point::new(by, 0.0)
                    });
                } else {
                    let left = view.zooming.as_ref().map_or(0.0, |zooming| zooming.left);
                    view.zooming = Some(Zooming {
                        at: from_middle(at),
                        left: left + pulls * f64::from(notches) * notch,
                    });
                }
            }
            // Two fingers on a trackpad.
            let pinch = ui.input(|input| input.zoom_delta());
            if pinch != 1.0 && !has_fingers && !ui.input(|input| input.modifiers.ctrl) {
                camera.zoom_at(from_middle(at), pinch.into());
            }
        }

        if let Some(Zooming { at, left }) = &mut view.zooming {
            let time = f64::from(ui.input(|input| input.stable_dt.min(0.1)));
            let step = if left.abs() < 0.002 {
                *left
            } else {
                *left * (1.0 - (-time * ZOOM_SPEED).exp())
            };
            camera.zoom_at(*at, step.exp());
            *left -= step;
            if *left == 0.0 {
                view.zooming = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
    }

    fn mouse(&mut self, ui: &egui::Ui, response: &Response, sight: Sight) {
        let ctx = ui.ctx();
        let (modifiers, pressed, released, latest, origin) = ui.input(|input| {
            (
                input.modifiers,
                input.pointer.primary_pressed(),
                input.pointer.primary_released(),
                // A finger that goes up is not anywhere any more.
                input.pointer.latest_pos().or_else(|| {
                    let is_up = input.pointer.primary_released();
                    is_up.then(|| input.pointer.interact_pos()).flatten()
                }),
                input.pointer.press_origin(),
            )
        });
        self.turns_around = None;
        if self.touch.take_cancelled() {
            self.stop_dragging();
            return;
        }
        let Some(at) = latest else {
            return;
        };
        let mouse = Mouse {
            at,
            on_board: sight.board(at),
            modifiers,
        };
        if pressed && response.contains_pointer() {
            ctx.memory_mut(|memory| memory.request_focus(response.id));
            self.press(ctx, &mouse, &sight, response);
        }
        if response.secondary_clicked() && (!response.long_touched() || self.waits_for_menu()) {
            self.drag = None;
            self.press_right(ctx, &mouse, &sight);
        }
        if let Some(drag) = &self.drag {
            if matches!(drag, Drag::Pressed)
                && let Some(from) = origin
                && response.dragged_by(PointerButton::Primary)
                && response.drag_started()
            {
                let start = Mouse {
                    at: from,
                    on_board: sight.board(from),
                    modifiers,
                };
                self.start_drag(ctx, &start, &sight);
            }
            self.keep_dragging(ctx, &mouse, &sight);
            if released {
                self.release(ctx, &mouse, &sight);
            }
        }
        if let Some(Drag::Turn { center, .. }) = &self.drag {
            let middle = sight.screen(*center);
            self.show_turning(ctx, middle);
        }
        if response.contains_pointer() && self.drag.is_none() {
            self.show_cursor(ctx, &mouse, &sight);
        }
        if response.double_clicked() {
            self.double_click(ctx, &mouse, &sight);
        } else if response.clicked_by(PointerButton::Primary) {
            // And not with a key, which egui also calls a click.
            self.click(ctx, &mouse, &sight);
        }
    }

    /// The button went down: what is under the mouse gets chosen at once,
    /// so that it can be dragged with the same press.
    fn press(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight, response: &Response) {
        self.drag_is_live = false;
        self.pressed_in_pins = false;
        if self.naming.is_some() && self.tool == Tool::Select {
            let scene = self.doc.scene(ctx);
            if self.press_in_name(ctx, &scene, mouse, sight) {
                return;
            }
        }
        self.finish_naming();
        let scene = self.doc.scene(ctx);
        if self.starts_erasing() {
            self.finish_writing(ctx);
            let scene = self.doc.scene(ctx);
            let (last, mut ids) = (mouse.on_board, Vec::new());
            self.erase(&scene, &mut ids, last, last, sight);
            self.drag = Some(Drag::Erase { ids, last, scene });
            return;
        }
        if matches!(self.tool, Tool::Draw(_)) && self.finger_looks(&scene, mouse, sight) {
            self.look_with(mouse);
            return;
        }
        if self.tool != Tool::Select {
            if let Tool::Draw(drawing) = &self.tool {
                self.drag = Some(Drag::Draw {
                    drawing: *drawing,
                    points: vec![mouse.on_board],
                });
            }
            return;
        }
        if self.press_crop(mouse, sight) {
            return;
        }
        if self.press_in_writing(ctx, &scene, mouse, sight, response) {
            return;
        }
        self.finish_writing(ctx);
        let scene = self.doc.scene(ctx);
        if self.panels.moves_window {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            return;
        }
        if self.press_pins(&scene, mouse.at) {
            self.pressed_in_pins = true;
            return;
        }
        // The dots of a task are beside the handle of the note's side.
        if let Some(found) = self.task_grip_at(&scene, mouse, sight)
            && self.grab_in_note(&scene, found, mouse, sight)
        {
            return;
        }
        if self.grab_handle(&scene, mouse, sight) {
            return;
        }
        if self.finger_looks(&scene, mouse, sight) {
            self.look_with(mouse);
            return;
        }
        let found = self.hit_at(&scene, mouse.on_board, sight);
        if let Some(found) = found {
            if self.grab_in_note(&scene, found, mouse, sight) {
                return;
            }
            let chosen = self.doc.editor.selection();
            if mouse.modifiers.command {
                let rest = chosen.iter().copied().filter(|id| *id != found.id);
                let rest = rest.collect();
                self.doc.editor.select(rest);
            } else if !chosen.contains(&found.id) {
                let mut ids = Vec::new();
                if mouse.modifiers.shift {
                    ids.extend(chosen);
                    self.let_the_last_speak(&mut ids, found.id);
                }
                ids.push(found.id);
                self.doc.editor.select(ids);
            }
        }
        self.drag = Some(Drag::Pressed);
    }

    /// A group and what it holds are never chosen together. One after the
    /// other, the last one counts.
    pub fn let_the_last_speak(&self, ids: &mut Vec<i64>, last: i64) {
        let board = self.doc.editor.board();
        let over = board.holders(last);
        ids.retain(|id| !over.contains(id) && !board.holders(*id).contains(&last));
    }

    fn press_right(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        let written = self.writing.as_ref().map(|writing| writing.id);
        let scene = self.doc.scene(ctx);
        self.panels.name_menu = self.is_on_name(&scene, mouse, sight);
        if self.panels.name_menu {
            self.press_right_in_name(&scene, mouse.on_board);
            return;
        }
        let is_in_note = |hit: Hit| Some(hit.id) == written && hit.part == Part::Body;
        if self
            .hit_at(&scene, mouse.on_board, sight)
            .is_some_and(is_in_note)
        {
            self.press_right_in_writing(ctx, mouse.on_board);
            return;
        }
        if self.cropping.is_some() {
            return;
        }
        self.finish_naming();
        self.finish_writing(ctx);
        self.tool = Tool::Select;
        let scene = self.doc.scene(ctx);
        let found = self.hit_at(&scene, mouse.on_board, sight);
        match found {
            Some(found) if !self.doc.editor.selection().contains(&found.id) => {
                self.doc.editor.select(vec![found.id]);
            }
            None => self.doc.editor.select(Vec::new()),
            _ => {}
        }
        self.menu_at = Some(mouse.on_board);
        self.panels.cell_at = found.and_then(|found| {
            let node = self.node_now(&scene, found.id)?;
            let Look::Note { body, .. } = &*node.look else {
                return None;
            };
            let at = node.to_board.inverse()?.apply(mouse.on_board);
            let is_in_cell = body.cells.iter().any(|cell| holds(&cell.rect, at));
            is_in_cell.then(|| (found.id, body.place_at(at)))
        });
    }

    /// The box around the chosen elements.
    pub fn frame(&self, scene: &Scene) -> Option<Frame> {
        let ids = self.doc.editor.selection().to_vec();
        let board = self.doc.editor.board();
        if let &[id] = &ids[..] {
            let node = scene.node(id)?;
            let kind = board.item(id)?.kind.clone();
            let mut body = node.look.body().unwrap_or(node.bounds);
            if let Look::Picture(picture) = &*node.look
                && let Some(card) = &picture.card
            {
                body = body.union(card.shape.rect);
            }
            let curve = board.item(id).and_then(|item| lines::curve_of(scene, item));
            let ends = match &*node.look {
                _ if curve.is_some() => curve.map(|curve| [curve[0], curve[3]]),
                Look::Stroke { points, .. } if points.len() == 2 => {
                    Some([points[0], points[1]].map(|p| node.to_board.apply(p)))
                }
                _ => None,
            };
            return Some(Frame {
                ids,
                to_board: node.to_board,
                body,
                sides: ops::has_sides(board, id),
                corners: kind != "text" || board.text_size.is_none(),
                turns: kind != "stamp" && ends.is_none(),
                ends,
                pulls: curve.map(|curve| [curve[1], curve[2]]),
            });
        }
        let body = scene.bounds_of_all(&ids)?;
        Some(Frame {
            ids,
            to_board: Transform::IDENTITY,
            body,
            sides: [false; 2],
            corners: true,
            turns: true,
            ends: None,
            pulls: None,
        })
    }

    pub(crate) fn is_on_handle(&self, scene: &Scene, at: Pos2, sight: &Sight) -> bool {
        let grip = |frame: Frame| frame.grip(at, sight, self.touch.reach());
        self.frame(scene).and_then(grip).is_some()
    }

    fn look_with(&mut self, mouse: &Mouse) {
        self.drag = Some(Drag::Look {
            last: mouse.at,
            moves: false,
        });
    }

    /// Starts dragging a corner, a side or the end of a line, if the mouse
    /// is on one.
    fn grab_handle(&mut self, scene: &Arc<Scene>, mouse: &Mouse, sight: &Sight) -> bool {
        let Some(frame) = self.frame(scene) else {
            return false;
        };
        let Some(grip) = frame.grip(mouse.at, sight, self.touch.reach()) else {
            return false;
        };
        let on_board = |handle: Handle| frame.to_board.apply(handle.on(&frame.body));
        let scene = scene.clone();
        self.drag = Some(match grip {
            Grip::Corner(handle) => Drag::Corner {
                still: on_board(handle.opposite()),
                corner: on_board(handle),
                ids: frame.ids,
                scene,
            },
            Grip::Side(handle) => Drag::Side {
                id: frame.ids[0],
                handle,
                still: on_board(handle.opposite()),
                middle: on_board(handle),
                scene,
            },
            Grip::Turn => {
                let t = frame.to_board;
                let start = t.b.atan2(t.a).to_degrees();
                Drag::Turn {
                    center: frame.to_board.apply(frame.body.center()),
                    from: mouse.on_board,
                    start,
                    ids: frame.ids,
                    scene,
                }
            }
            Grip::End(name) => Drag::LineEnd {
                id: frame.ids[0],
                name,
                scene,
            },
            Grip::Pull(which) => Drag::Pull {
                id: frame.ids[0],
                which,
                scene,
            },
        });
        true
    }

    /// The mouse moved with the button down.
    fn start_drag(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        self.drag_is_live = false;
        let scene = self.doc.scene(ctx);
        let board = self.doc.editor.board();
        let found = self.hit_at(&scene, mouse.on_board, sight);
        if let Some(found) = found
            && let Some(drag) = self.grab_pin(found.id, mouse.at)
        {
            self.drag = Some(drag);
            return;
        }
        if scene
            .pin_stamps
            .iter()
            .any(|stamp| Some(stamp.id) == found.map(|found| found.id))
        {
            // It stays where it was put.
            self.drag = Some(Drag::Pressed);
            return;
        }
        let chosen = self.doc.editor.selection();
        self.drag = Some(match found {
            Some(found) if chosen.contains(&found.id) => {
                let is_stamp = board
                    .item(found.id)
                    .is_some_and(|item| item.kind == "stamp");
                Drag::Move {
                    ids: chosen.to_vec(),
                    from: mouse.on_board,
                    scene,
                    is_stamp: is_stamp && chosen.len() == 1,
                }
            }
            _ => Drag::Choose {
                from: mouse.on_board,
                before: if mouse.modifiers.shift || mouse.modifiers.command {
                    chosen.to_vec()
                } else {
                    Vec::new()
                },
                taking_away: mouse.modifiers.command,
            },
        });
    }

    fn keep_dragging(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        self.snap_lines.clear();
        self.drop_target = None;
        if std::mem::take(&mut self.drag_is_live) && !self.doc.editor.is_live() {
            // Something made it a step, such as saving. Going on would move
            // everything by the whole way once more.
            self.choosing = None;
            return;
        }
        let at = mouse.on_board;
        match &mut drag {
            Drag::Pressed => {}
            Drag::Move {
                ids,
                from,
                scene,
                is_stamp,
            } => {
                let by = self.snapped(ids, scene, *from, mouse, sight);
                let ids = ids.clone();
                self.doc.editor.live("Move", |edit| {
                    ops::move_by(edit, &ids, by);
                    ops::carry_lines(edit, scene);
                });
                self.drop_target = self.drop_place(&ids, scene, mouse, sight, *is_stamp);
            }
            Drag::Corner {
                ids,
                still,
                corner,
                scene,
            } => {
                let at = self.on_grid(at, sight);
                let (x, y) = (corner.x - still.x, corner.y - still.y);
                let factor = if self.settings.snap_to_grid && x != 0.0 && y != 0.0 {
                    // The side that asks for less reaches its line exactly.
                    let across = (at.x - still.x) / x;
                    let down = (at.y - still.y) / y;
                    if (across - 1.0).abs() > (down - 1.0).abs() {
                        across
                    } else {
                        down
                    }
                } else {
                    ((at.x - still.x) * x + (at.y - still.y) * y) / (x * x + y * y)
                };
                let factor = factor.max(1e-3);
                self.doc.editor.live("Resize", |edit| {
                    ops::scale_around(edit, ids, *still, factor);
                    ops::carry_lines(edit, scene);
                });
            }
            Drag::Side {
                id,
                handle,
                still,
                middle,
                scene,
            } => {
                let at = self.on_grid(at, sight);
                let (x, y) = (middle.x - still.x, middle.y - still.y);
                let factor = ((at.x - still.x) * x + (at.y - still.y) * y) / (x * x + y * y);
                self.doc.editor.live("Resize", |edit| {
                    ops::drag_side(edit, scene, *id, *handle, factor);
                    ops::carry_lines(edit, scene);
                });
            }
            Drag::Turn {
                ids,
                center,
                from,
                start,
                scene,
            } => {
                let angle = |p: Point| (p.y - center.y).atan2(p.x - center.x).to_degrees();
                let mut by = angle(at) - angle(*from);
                if mouse.modifiers.shift || mouse.modifiers.command {
                    let step = 15.0;
                    by = ((*start + by) / step).round() * step - *start;
                }
                self.doc.editor.live("Turn", |edit| {
                    ops::rotate_around(edit, ids, *center, by);
                    ops::carry_lines(edit, scene);
                });
            }
            Drag::Choose {
                from,
                before,
                taking_away,
            } => {
                let area = Rect::new(from.x, from.y, from.x, from.y)
                    .union(Rect::new(at.x, at.y, at.x, at.y));
                let scene = self.doc.scene(ctx);
                let board = self.doc.editor.board();
                let touched = hit::touched(board, &scene, &area, sight.pixel());
                let ids = if *taking_away {
                    let kept = before.iter().filter(|id| !touched.contains(id));
                    kept.copied().collect()
                } else {
                    let mut ids = before.clone();
                    ids.extend(touched.iter().filter(|id| !before.contains(id)));
                    ops::outermost(board, &ids)
                };
                self.doc.editor.select(ids);
                self.choosing = Some(area);
            }
            Drag::LineEnd { id, name, scene } => self.drag_end(*id, name, scene, mouse, sight),
            Drag::Pull { id, which, scene } => self.drag_pull(*id, *which, scene, mouse, sight),
            Drag::Draw { drawing, points } => {
                self.keep_drawing(*drawing, points, mouse, sight);
            }
            Drag::Words { from, unit } => self.choose_words(ctx, *from, *unit, mouse),
            Drag::Column {
                id,
                block,
                column,
                left,
                base,
            } => {
                if let Some(x) = self.in_element(ctx, *id, at).map(|p| p.x) {
                    let mut typing = base.clone();
                    typing.set_column_width(*block, *column, x - *left, true);
                    self.show_words(*id, "Column Width", &typing);
                }
            }
            Drag::Task {
                id, line, before, ..
            } => {
                *before = self.task_place(ctx, *id, *line, at);
            }
            Drag::Crop {
                handle,
                from,
                start,
            } => self.drag_crop(*handle, *from, *start, at),
            Drag::Pins(drag) => self.drag_pins(drag, mouse.at),
            Drag::Look { last, moves } => {
                let by = mouse.at - *last;
                *moves |= by.length() > 6.0;
                if *moves {
                    *last = mouse.at;
                    let view = self.doc.view();
                    view.zooming = None;
                    if let Some(camera) = &mut view.camera {
                        camera.drag(Point::new(by.x.into(), by.y.into()));
                    }
                }
            }
            Drag::Erase { ids, last, scene } => {
                self.erase(scene, ids, *last, at, sight);
                *last = at;
            }
        }
        if self.drag.is_none() {
            self.drag = Some(drag);
        }
        self.drag_is_live = self.doc.editor.is_live() && self.writing.is_none();
        ctx.request_repaint();
    }

    fn release(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        self.drag_is_live = false;
        self.snap_lines.clear();
        self.choosing = None;
        let target = self.drop_target.take();
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Move {
                ids,
                scene,
                from,
                is_stamp,
            } => {
                let drop = self.drop_place(&ids, &scene, mouse, sight, is_stamp);
                if let Some(drop) = drop.or(target) {
                    let by = self.snapped(&ids, &scene, from, mouse, sight);
                    self.snap_lines.clear();
                    self.doc.editor.live("Move", |edit| {
                        ops::move_by(edit, &ids, by);
                        ops::put_in(edit, &ids, drop.holder);
                        ops::carry_lines(edit, &scene);
                    });
                }
                self.doc.editor.finish();
            }
            Drag::Draw { drawing, points } => self.finish_drawing(ctx, drawing, points, sight),
            Drag::Column {
                id,
                block,
                column,
                left,
                base,
            } => {
                if let Some(x) = self.in_element(ctx, id, mouse.on_board).map(|p| p.x) {
                    if let Some(writing) = self.writing.as_mut().filter(|w| w.id == id) {
                        let width = x - left;
                        writing.typing.set_column_width(block, column, width, true);
                        self.show_writing();
                    } else {
                        let mut typing = base;
                        typing.set_column_width(block, column, x - left, true);
                        self.show_words(id, "Column Width", &typing);
                        self.doc.editor.finish();
                    }
                }
            }
            Drag::Task {
                id,
                line,
                mut base,
                before,
            } => {
                if let Some(before) = before {
                    if let Some(writing) = self.writing.as_mut().filter(|w| w.id == id) {
                        writing.typing.move_line(line, before);
                        self.show_writing();
                    } else {
                        base.move_line(line, before);
                        self.show_words(id, "Move Task", &base);
                        self.doc.editor.finish();
                    }
                } else if self.is_on_circle(ctx, id, line, mouse.on_board) {
                    // Without writing, the click does this.
                    self.with_writing(ctx, |typing| typing.toggle_task(line));
                }
            }
            Drag::Pins(drag) => {
                let scene = self.doc.scene(ctx);
                self.drop_pins(&scene, drag, mouse.at);
            }
            Drag::Pressed | Drag::Choose { .. } | Drag::Words { .. } | Drag::Crop { .. } => {}
            Drag::Look { .. } => {}
            Drag::Corner { .. }
            | Drag::Side { .. }
            | Drag::Turn { .. }
            | Drag::LineEnd { .. }
            | Drag::Pull { .. }
            | Drag::Erase { .. } => {
                self.doc.editor.finish();
            }
        }
    }

    /// Esc, or a change of mind: everything goes back to where it was.
    pub fn stop_dragging(&mut self) -> bool {
        self.drag_is_live = false;
        self.snap_lines.clear();
        self.choosing = None;
        self.drop_target = None;
        match self.drag.take() {
            None | Some(Drag::Pressed | Drag::Look { .. }) => false,
            Some(Drag::Words { .. } | Drag::Crop { .. } | Drag::Task { .. } | Drag::Pins(_)) => {
                true
            }
            Some(_) if self.writing.is_some() => {
                self.show_writing();
                true
            }
            Some(_) => {
                self.doc.editor.cancel();
                true
            }
        }
    }

    /// How far to move, with what it snaps to.
    fn snapped(
        &mut self,
        ids: &[i64],
        scene: &Scene,
        from: Point,
        mouse: &Mouse,
        sight: &Sight,
    ) -> Point {
        let mut by = Point::new(mouse.on_board.x - from.x, mouse.on_board.y - from.y);
        let Some(bounds) = scene.bounds_of_all(ids) else {
            return by;
        };
        let moved = |by: Point| {
            Rect::new(
                bounds.left + by.x,
                bounds.top + by.y,
                bounds.right + by.x,
                bounds.bottom + by.y,
            )
        };
        let mut snapped = [false; 2];
        if mouse.modifiers.shift {
            let board = self.doc.editor.board();
            let moving = board.with_contents(ids);
            let over: Vec<i64> = ids.iter().flat_map(|id| board.holders(*id)).collect();
            let visible = sight.visible();
            let others: Vec<Rect> = scene
                .nodes
                .iter()
                .filter(|node| !moving.contains(&node.id) && !over.contains(&node.id))
                .filter(|node| !matches!(*node.look, Look::Stroke { .. } | Look::Stamp { .. }))
                .map(|node| node.board_bounds())
                .filter(|other| other.intersect(visible).is_some())
                .collect();
            let reach = SNAP_REACH * sight.pixel();
            let (more, lines) = ops::snap_to_boxes(&moved(by), &others, reach);
            by = Point::new(by.x + more.x, by.y + more.y);
            for line in &lines {
                snapped[usize::from(line[0].x != line[1].x)] = true;
            }
            self.snap_lines = lines;
        }
        if self.settings.snap_to_grid {
            let step = grid_step(self.settings.grid_size, sight.camera.zoom);
            let now = moved(by);
            let to_line = |low: f64, high: f64| {
                let near = |v: f64| (v / step).round() * step - v;
                if near(low).abs() <= near(high).abs() {
                    near(low)
                } else {
                    near(high)
                }
            };
            if !snapped[0] {
                by.x += to_line(now.left, now.right);
            }
            if !snapped[1] {
                by.y += to_line(now.top, now.bottom);
            }
        }
        by
    }

    fn on_grid(&self, at: Point, sight: &Sight) -> Point {
        if !self.settings.snap_to_grid {
            return at;
        }
        let step = grid_step(self.settings.grid_size, sight.camera.zoom);
        Point::new((at.x / step).round() * step, (at.y / step).round() * step)
    }

    /// Where what is dragged would go when it is let go: into the group
    /// under the mouse, or with Alt out of the one it is in.
    fn drop_place(
        &self,
        ids: &[i64],
        scene: &Scene,
        mouse: &Mouse,
        sight: &Sight,
        is_stamp: bool,
    ) -> Option<Drop> {
        let board = self.doc.editor.board();
        if is_stamp {
            if self.is_over_pins(mouse.at) {
                return None;
            }
            let holder = board.holder(ids[0]);
            let under = self.stamped_at(scene, mouse.on_board, sight.pixel());
            return (under.is_some() && under != holder).then_some(Drop { holder: under });
        }
        let can_move = |id: &&i64| !ops::is_attached(board, **id);
        let first = ids.iter().find(can_move)?;
        let holder = board.holder(*first);
        let under = hit::group_at(board, scene, mouse.on_board, ids);
        if mouse.modifiers.alt {
            // Out of its group, into what is around the mouse without it.
            let mut skip = ids.to_vec();
            skip.extend(holder);
            let out = hit::group_at(board, scene, mouse.on_board, &skip);
            let out = out.or_else(|| {
                let around = holder.and_then(|holder| board.holder(holder))?;
                let is_there = scene.bounds_of(around)?;
                let at = mouse.on_board;
                let point = Rect::new(at.x, at.y, at.x, at.y);
                is_there.intersect(point).map(|_| around)
            });
            return holder.is_some().then_some(Drop { holder: out });
        }
        let under = under?;
        let is_around = Some(under) == holder || board.holders(*first).contains(&under);
        (!is_around).then_some(Drop {
            holder: Some(under),
        })
    }

    /// The element a stamp goes on at a place.
    pub fn stamped_at(&self, scene: &Scene, at: Point, pixel: f64) -> Option<i64> {
        let board = self.doc.editor.board();
        let found = hit::innermost(scene, at, pixel)
            .filter(|id| board.item(*id).is_some_and(|item| item.kind != "draw"));
        found.or_else(|| hit::group_at(board, scene, at, &[]))
    }

    fn click(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        let scene = self.doc.scene(ctx);
        match self.tool.clone() {
            Tool::Stamp { kind, words } => {
                self.put_stamp(&scene, &kind, &words, mouse.on_board, sight);
                return;
            }
            Tool::Text => {
                self.edit_text_at(ctx, mouse, sight);
                return;
            }
            Tool::Draw(_) => return,
            Tool::Select => {}
        }
        if self.cropping.is_some() || self.clicked_in_writing || self.pressed_in_pins {
            return;
        }
        if mouse.modifiers.command
            && let Some(link) = self.link_at(&scene, mouse.on_board, sight)
        {
            self.open_link(&link);
            return;
        }
        let found = self.hit_at(&scene, mouse.on_board, sight);
        if let Some(found) = found
            && !mouse.modifiers.any()
        {
            if self.click_in_note(&scene, found, mouse.on_board) {
                return;
            }
            self.doc.editor.select(vec![found.id]);
        } else if found.is_none() && !mouse.modifiers.shift && !mouse.modifiers.command {
            self.doc.editor.select(Vec::new());
        }
    }

    fn double_click(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        if self.tool != Tool::Select || self.clicked_in_writing || self.pressed_in_pins {
            return;
        }
        if self.cropping.is_some() {
            self.finish_crop(true);
            return;
        }
        let scene = self.doc.scene(ctx);
        let found = self.hit_at(&scene, mouse.on_board, sight);
        let Some(Hit { id, part }) = found else {
            return;
        };
        if self.click_in_note(&scene, Hit { id, part }, mouse.on_board) {
            return;
        }
        let kind = self
            .doc
            .editor
            .board()
            .item(id)
            .map(|item| item.kind.clone());
        match (kind.as_deref(), part) {
            (Some("text"), Part::Body) => {
                self.start_writing(ctx, id);
                self.put_cursor_at(ctx, mouse.on_board);
            }
            (Some("text" | "group" | "pixmap"), _) => {
                let is_locked = self
                    .doc
                    .editor
                    .board()
                    .item(id)
                    .is_some_and(|item| item.flag("locked"));
                if part != Part::Body || !is_locked {
                    self.start_naming(ctx, id);
                }
            }
            _ => {}
        }
    }

    /// What a click with the text tool would write in: an element, and
    /// whether in its title or caption.
    pub(crate) fn text_under(
        &self,
        scene: &Scene,
        at: Point,
        sight: &Sight,
    ) -> Option<(i64, bool)> {
        let Hit { id, part } = self.hit_at(scene, at, sight)?;
        let item = self.doc.editor.board().item(id)?;
        match (item.kind.as_str(), part) {
            ("text", Part::Body) => Some((id, false)),
            ("pixmap", _) if item.flag("link_card") => None,
            ("text" | "group", Part::Band) | ("pixmap", _) => Some((id, true)),
            _ => None,
        }
    }

    /// Whether a click with the text tool would make a note here: on the
    /// board, or in a group, with nothing under the mouse.
    pub(crate) fn is_free_for_note(&self, scene: &Scene, at: Point, sight: &Sight) -> bool {
        !self.is_over_pins(sight.screen(at)) && self.hit_at(scene, at, sight).is_none()
    }

    /// One click of the text tool: it writes in the words that are there, or
    /// in a new note. On anything else it waits for the next one.
    fn edit_text_at(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        let scene = self.doc.scene(ctx);
        let Some((id, is_name)) = self.text_under(&scene, mouse.on_board, sight) else {
            if self.is_free_for_note(&scene, mouse.on_board, sight) {
                self.tool = Tool::Select;
                // The first line goes where the click was, not below it.
                let corner = sight.board(mouse.at - egui::vec2(5.0, 15.0));
                self.new_note_at(ctx, corner, sight, |_| {});
            }
            return;
        };
        self.tool = Tool::Select;
        if is_name {
            self.start_naming(ctx, id);
            self.put_cursor_in_name(ctx, mouse.on_board);
        } else {
            self.start_writing(ctx, id);
            self.put_cursor_at(ctx, mouse.on_board);
        }
    }

    /// A point of the board in an element's own coordinates.
    pub fn in_element(&mut self, ctx: &egui::Context, id: i64, at: Point) -> Option<Point> {
        let scene = self.doc.scene(ctx);
        Some(self.node_now(&scene, id)?.to_board.inverse()?.apply(at))
    }

    /// Clicks on parts of a note that do something: the circle of a task,
    /// the band over the finished ones, the envelope of an email.
    pub fn click_in_note(&mut self, scene: &Scene, found: Hit, at: Point) -> bool {
        let Some(node) = self.node_now(scene, found.id) else {
            return false;
        };
        let (Look::Note { body, mail, .. }, Some(inside)) = (&*node.look, node.to_board.inverse())
        else {
            return false;
        };
        let at = inside.apply(at);
        if mail.is_some_and(|mail| holds(&mail.grown(0.2 * mail.width()), at)) {
            self.open_mail(found.id);
            return true;
        }
        if let Some(task) = body.tasks.iter().find(|task| holds(&task.rect, at)) {
            let line = task.line;
            if let Some(mut typing) = self.words_of(found.id) {
                typing.toggle_task(line);
                self.show_words(found.id, "Task", &typing);
                self.doc.editor.finish();
            }
            return true;
        }
        let on_band = body
            .finished
            .as_ref()
            .is_some_and(|finished| holds(&finished.rect, at));
        if on_band {
            self.toggle_finished(found.id);
        }
        on_band
    }

    pub fn toggle_finished(&mut self, id: i64) {
        self.doc.editor.change("Finished Tasks", |edit| {
            edit.update(id, |item| {
                let is_open = item.data.get("tasks_collapsed") == Some(&false.into());
                item.set("tasks_collapsed", Some(is_open.into()));
            });
        });
    }

    /// The words of a note, ready to be changed.
    pub fn words_of(&self, id: i64) -> Option<Typing> {
        let item = self.doc.editor.board().item(id)?;
        let typing = Typing::new(board_core::scene::text_of(item));
        Some(typing.with_numbered_tasks(item.flag("tasks_numbered")))
    }

    /// Puts words into a note, as a change that is not finished yet.
    pub fn show_words(&mut self, id: i64, name: &'static str, typing: &Typing) {
        self.doc
            .editor
            .live(name, |edit| write_typing(edit, id, typing));
    }

    /// Presses on a task's circle or the edge of a column can become a
    /// drag.
    pub(crate) fn grab_in_note(
        &mut self,
        scene: &Scene,
        found: Hit,
        mouse: &Mouse,
        sight: &Sight,
    ) -> bool {
        let Some(node) = self.node_now(scene, found.id) else {
            return false;
        };
        let (Look::Note { body, .. }, Some(inside)) = (&*node.look, node.to_board.inverse()) else {
            return false;
        };
        let at = inside.apply(mouse.on_board);
        let pixel = sight.pixel() / node.to_board.scale();
        let is_chosen = self.doc.editor.selection() == [found.id];
        let is_written = self.writing.as_ref().is_some_and(|w| w.id == found.id);
        let Some(typing) = self.words_of(found.id) else {
            return false;
        };
        if is_chosen || is_written {
            let edge = body
                .cells
                .iter()
                .find(|cell| {
                    (cell.rect.right - at.x).abs() <= 4.0 * pixel
                        && at.y >= cell.rect.top
                        && at.y <= cell.rect.bottom
                })
                .copied();
            if let Some(cell) = edge
                && let Some(board_core::text::Block::Table(table)) =
                    typing.text().blocks.get(cell.block)
            {
                let this = &table.cells[cell.cell];
                let column = this.column + this.column_span - 1;
                let left = body
                    .cells
                    .iter()
                    .filter(|other| other.block == cell.block)
                    .find(|other| table.cells[other.cell].column == column)
                    .map_or(cell.rect.left, |other| other.rect.left);
                self.drag = Some(Drag::Column {
                    id: found.id,
                    block: cell.block,
                    column,
                    // The border and the room inside it.
                    left: left + 1.0,
                    base: Box::new(typing),
                });
                return true;
            }
        }
        let task = body.tasks.iter().filter(|task| !task.is_done).find(|task| {
            holds(&self.task_grip(task), at) || ((is_chosen || is_written) && holds(&task.rect, at))
        });
        if let Some(task) = task {
            let line = task.line;
            if !is_chosen && !is_written {
                self.doc.editor.select(vec![found.id]);
            }
            self.drag = Some(Drag::Task {
                id: found.id,
                line,
                base: Box::new(typing),
                before: None,
            });
            return true;
        }
        false
    }

    /// The note whose task has its dots under the mouse.
    fn task_grip_at(&self, scene: &Scene, mouse: &Mouse, sight: &Sight) -> Option<Hit> {
        let found = self.hit_at(scene, mouse.on_board, sight)?;
        if self.touch.is_finger() && self.doc.editor.selection() != [found.id] {
            // A finger cannot be over it first, and has not seen the dots.
            return None;
        }
        let node = self.node_now(scene, found.id)?;
        let Look::Note { body, .. } = &*node.look else {
            return None;
        };
        let at = node.to_board.inverse()?.apply(mouse.on_board);
        let mut open = body.tasks.iter().filter(|task| !task.is_done);
        open.any(|task| holds(&self.task_grip(task), at))
            .then_some(found)
    }

    /// The task whose dots show: the one that is dragged, or the one under
    /// the mouse.
    fn task_with_grip(
        &self,
        scene: &Scene,
        mouse: Option<Pos2>,
    ) -> Option<(board_core::scene::Node, usize)> {
        if let Some(Drag::Task { id, line, .. }) = &self.drag {
            return Some((self.node_now(scene, *id)?, *line));
        }
        if self.drag.is_some() || self.tool != Tool::Select || self.cropping.is_some() {
            return None;
        }
        let sight = self.sight?;
        let at = sight.board(mouse?);
        let found = self.hit_at(scene, at, &sight)?;
        let node = self.node_now(scene, found.id)?;
        let Look::Note { body, .. } = &*node.look else {
            return None;
        };
        let at = node.to_board.inverse()?.apply(at);
        let line = body
            .rows
            .iter()
            .find(|row| at.y >= row.top && at.y < row.top + row.height)?
            .line;
        let mut open = body.tasks.iter().filter(|task| !task.is_done);
        open.any(|task| task.line == line).then_some((node, line))
    }

    /// The line a dragged task would go before.
    fn task_place(
        &mut self,
        ctx: &egui::Context,
        id: i64,
        line: usize,
        at: Point,
    ) -> Option<usize> {
        let at = self.in_element(ctx, id, at)?;
        let scene = self.doc.scene(ctx);
        let look = self.node_now(&scene, id)?.look;
        let Look::Note { body, .. } = &*look else {
            return None;
        };
        let open: Vec<_> = body.tasks.iter().filter(|task| !task.is_done).collect();
        let own = open.iter().find(|task| task.line == line)?;
        if (at.y - own.rect.center().y).abs() < own.rect.height() * 0.7 {
            return None;
        }
        let next = open.iter().find(|task| task.rect.center().y > at.y);
        Some(next.map_or(open.last()?.line + 1, |task| task.line))
    }

    fn show_cursor(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) {
        let icon = self.cursor_at(ctx, mouse, sight);
        ctx.set_cursor_icon(icon);
    }

    /// No system has a pointer for turning, so it is drawn over the board,
    /// around the middle of what turns. It is there while turning too.
    fn show_turning(&mut self, ctx: &egui::Context, middle: Pos2) -> CursorIcon {
        self.turns_around = Some(middle);
        ctx.set_cursor_icon(CursorIcon::None);
        CursorIcon::None
    }

    fn cursor_at(&mut self, ctx: &egui::Context, mouse: &Mouse, sight: &Sight) -> CursorIcon {
        match &self.tool {
            Tool::Draw(_) => return CursorIcon::Crosshair,
            Tool::Stamp { .. } => return CursorIcon::None,
            Tool::Text => return CursorIcon::Text,
            Tool::Select => {}
        }
        if self.cropping.is_some() {
            return self.crop_cursor(mouse, sight);
        }
        let scene = self.doc.scene(ctx);
        if self.is_on_name(&scene, mouse, sight) {
            return CursorIcon::Text;
        }
        if self.task_grip_at(&scene, mouse, sight).is_some() {
            return CursorIcon::Grab;
        }
        if self.writing.is_none()
            && self.naming.is_none()
            && let Some(frame) = self.frame(&scene)
            && let Some(grip) = frame.grip(mouse.at, sight, self.touch.reach())
        {
            if matches!(grip, Grip::Turn) {
                let middle = sight.screen(frame.to_board.apply(frame.body.center()));
                return self.show_turning(ctx, middle);
            }
            return grip.cursor(&frame, sight);
        }
        let pixel = sight.pixel();
        if mouse.modifiers.command && self.link_at(&scene, mouse.on_board, sight).is_some() {
            return CursorIcon::PointingHand;
        }
        if self.panels.moves_window {
            return CursorIcon::Grab;
        }
        if let Some(icon) = self.pins_cursor(&scene, mouse.at) {
            return icon;
        }
        let Some(found) = self.hit_at(&scene, mouse.on_board, sight) else {
            return CursorIcon::Default;
        };
        if let Some(node) = self.node_now(&scene, found.id)
            && let Look::Note { body, mail, .. } = &*node.look
            && let Some(inside) = node.to_board.inverse()
        {
            let at = inside.apply(mouse.on_board);
            let on_band = body.finished.as_ref().is_some_and(|f| holds(&f.rect, at))
                || mail.is_some_and(|mail| holds(&mail, at));
            if on_band || body.tasks.iter().any(|task| holds(&task.rect, at)) {
                return CursorIcon::PointingHand;
            }
            let is_written = self.writing.as_ref().is_some_and(|w| w.id == found.id);
            let near = 4.0 * pixel / node.to_board.scale();
            let on_edge = body.cells.iter().any(|cell| {
                (cell.rect.right - at.x).abs() <= near
                    && at.y >= cell.rect.top
                    && at.y <= cell.rect.bottom
            });
            if on_edge && (is_written || board_selection(self) == [found.id]) {
                return CursorIcon::ResizeHorizontal;
            }
            if is_written && found.part == Part::Body {
                return CursorIcon::Text;
            }
        }
        match found.part {
            Part::Edge => CursorIcon::Grab,
            _ => CursorIcon::Default,
        }
    }

    pub fn see(&mut self, bounds: Option<Rect>) {
        let area = self.canvas_area;
        if let Some(bounds) = bounds {
            self.doc.look_at(crate::document::showing(bounds, area));
        }
    }

    pub fn zoom_by(&mut self, factor: f64) {
        // Pressed again before it is there, it goes on from where it was going.
        let before = self.doc.view().zooming.take().map_or(0.0, |zoom| zoom.left);
        self.doc.view().zooming = Some(Zooming {
            at: Point::default(),
            left: before + factor.ln(),
        });
    }

    /// Whether a place is on the circle of a task in the note being written.
    fn is_on_circle(&mut self, ctx: &egui::Context, id: i64, line: usize, at: Point) -> bool {
        if self.writing.as_ref().is_none_or(|writing| writing.id != id) {
            return false;
        }
        let Some(at) = self.in_element(ctx, id, at) else {
            return false;
        };
        let scene = self.doc.scene(ctx);
        self.node_now(&scene, id).is_some_and(|node| {
            let Look::Note { body, .. } = &*node.look else {
                return false;
            };
            let mut tasks = body.tasks.iter();
            tasks.any(|task| task.line == line && holds(&task.rect, at))
        })
    }

    /// Where something new goes: under the mouse if it is over the board,
    /// or in the middle of the window. Never behind the pinned notes.
    pub fn place_for_new(&self, ctx: &egui::Context) -> Option<(Point, Sight)> {
        let sight = self.sight?;
        let mouse = ctx.input(|input| input.pointer.latest_pos());
        let at = mouse
            .filter(|at| sight.area.contains(*at) && self.is_over_canvas(ctx, *at))
            .unwrap_or(sight.area.center());
        let at = self.menu_at.map_or(at, |menu| sight.screen(menu));
        Some((sight.board(self.beside_pins(at, sight.area)), sight))
    }

    pub fn is_over_canvas(&self, ctx: &egui::Context, at: Pos2) -> bool {
        ctx.layer_id_at(at)
            .is_none_or(|layer| layer.order == egui::Order::Background)
    }
}

fn board_selection(app: &App) -> &[i64] {
    app.doc.editor.selection()
}

/// Where dragged elements go.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub holder: Option<i64>,
}

/// What of the frame is under the mouse.
#[derive(Clone, Copy, Debug)]
enum Grip {
    Corner(Handle),
    Side(Handle),
    Turn,
    End(&'static str),
    Pull(usize),
}

impl Frame {
    fn on_screen(&self, handle: Handle, sight: &Sight) -> Pos2 {
        sight.screen(self.to_board.apply(handle.on(&self.body)))
    }

    /// The handles would cover what they are for.
    fn is_tiny(&self, sight: &Sight) -> bool {
        let across = self
            .on_screen(Handle::CORNERS[0], sight)
            .distance(self.on_screen(Handle::CORNERS[2], sight));
        across < 14.0
    }

    /// What is at a place of the window; `reach` is how much further away
    /// than usual it may be.
    fn grip(&self, at: Pos2, sight: &Sight, reach: f32) -> Option<Grip> {
        if let Some(ends) = &self.ends {
            let is_near =
                |place: &Point| sight.screen(*place).distance(at) <= HANDLE_REACH * reach + 1.0;
            let end = ["start", "end"]
                .into_iter()
                .zip(ends)
                .find(|(_, end)| is_near(end))
                .map(|(name, _)| Grip::End(name));
            let pull = || self.pulls.iter().flatten().position(is_near);
            return end.or_else(|| pull().map(Grip::Pull));
        }
        if self.is_tiny(sight) {
            return None;
        }
        // Between the handles there has to be room to move it.
        let corner = |x, y| self.on_screen(Handle { x, y }, sight);
        let wide = corner(-1, -1).distance(corner(1, -1));
        let high = corner(-1, -1).distance(corner(-1, 1));
        let reach = reach.min((wide.min(high) / 45.0).max(1.0));
        let near = Handle::CORNERS
            .into_iter()
            .find(|corner| self.on_screen(*corner, sight).distance(at) <= HANDLE_REACH * reach);
        if let Some(corner) = near.filter(|_| self.corners) {
            return Some(Grip::Corner(corner));
        }
        for side in Handle::SIDES {
            let can = if side.x != 0 {
                self.sides[0]
            } else {
                self.sides[1]
            };
            if !can {
                continue;
            }
            let (from, to) = if side.x != 0 {
                (Handle { x: side.x, y: -1 }, Handle { x: side.x, y: 1 })
            } else {
                (Handle { x: -1, y: side.y }, Handle { x: 1, y: side.y })
            };
            let point = |p: Pos2| Point::new(p.x.into(), p.y.into());
            let distance = hit::distance_to_line(
                point(at),
                point(self.on_screen(from, sight)),
                point(self.on_screen(to, sight)),
            );
            if distance <= 5.0 * f64::from(reach) {
                return Some(Grip::Side(side));
            }
        }
        let outside = {
            let inside = self.to_board.inverse()?.apply(sight.board(at));
            !holds(&self.body, inside)
        };
        let near_corner = Handle::CORNERS
            .into_iter()
            .any(|corner| self.on_screen(corner, sight).distance(at) <= TURN_REACH);
        (self.turns && outside && near_corner).then_some(Grip::Turn)
    }
}

impl Grip {
    fn cursor(self, frame: &Frame, sight: &Sight) -> CursorIcon {
        match self {
            // It has a pointer of its own.
            Self::Turn => CursorIcon::None,
            Self::End(_) | Self::Pull(_) => CursorIcon::Crosshair,
            Self::Corner(handle) | Self::Side(handle) => {
                let middle = sight.screen(frame.to_board.apply(frame.body.center()));
                let by = frame.on_screen(handle, sight) - middle;
                if matches!(self, Self::Corner(_)) {
                    return if by.x * by.y >= 0.0 {
                        CursorIcon::ResizeNwSe
                    } else {
                        CursorIcon::ResizeNeSw
                    };
                }
                if by.x.abs() > by.y.abs() {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::ResizeVertical
                }
            }
        }
    }
}

pub fn holds(rect: &Rect, at: Point) -> bool {
    at.x >= rect.left && at.x <= rect.right && at.y >= rect.top && at.y <= rect.bottom
}

/// Puts words into a note: with their looks, and plain for searching.
pub fn write_words(edit: &mut board_core::edit::Edit<'_>, id: i64, text: &Text) {
    edit.update(id, |item| {
        item.set("html", Some(text.to_html().into()));
        item.set("text", Some(text.to_plain().into()));
        ops::note_edited(item);
    });
}

/// The same, with whether its tasks have numbers.
pub fn write_typing(edit: &mut board_core::edit::Edit<'_>, id: i64, typing: &Typing) {
    write_words(edit, id, typing.text());
    edit.update(id, |item| {
        if item.flag("tasks_numbered") != typing.numbers_tasks() {
            item.set("tasks_numbered", Some(typing.numbers_tasks().into()));
        }
    });
}

/// How far the wheel turned, in notches, away from the user being more.
fn wheel(events: &[Event]) -> Vec<(f32, Modifiers)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } => {
                // With Shift, some systems already turn the wheel sideways.
                let turned = if delta.y == 0.0 { delta.x } else { delta.y };
                let notches = match unit {
                    MouseWheelUnit::Line => turned,
                    MouseWheelUnit::Point => turned / 50.0,
                    MouseWheelUnit::Page => turned * 10.0,
                };
                Some((notches, *modifiers))
            }
            _ => None,
        })
        .collect()
}
