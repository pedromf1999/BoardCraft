//! The Pins panel: notes and pictures that stay in the window whatever is
//! seen of the board.

use board_core::board::PinsPlace;
use board_core::geom::{Point, Rect, Transform};
use board_core::hit::{Hit, Part};
use board_core::pins;
use board_core::scene::{Look, Node, Scene};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect as Area, Stroke, StrokeKind,
    Vec2, pos2, vec2,
};

use crate::app::App;
use crate::canvas::{Drag, color32, holds};
use crate::icons::{self, Icon};
use crate::language::tl;
use crate::search::name_of;
use crate::sight::Sight;
use crate::theme;

const HEAD: f32 = 26.0;
const MARGIN: f32 = 8.0;
/// Between the panel and the sides of the window.
const EDGE: f32 = 8.0;
const NARROWEST: f32 = 104.0;
const LABEL_HEIGHT: f64 = 28.0;
/// Let go this far from the panel, a pin goes back to the board.
const TEAR_OFF: f32 = 40.0;
/// One notch of the wheel: three lines.
const NOTCH: f32 = 60.0;

/// The panel as it was laid out for this frame.
#[derive(Default)]
pub struct Pins {
    pub panel: Option<Area>,
    /// The part under the header, where the pins show.
    pub body: Option<Area>,
    height: f32,
    places: Vec<PinPlace>,
}

#[derive(Clone, Debug)]
struct PinPlace {
    id: i64,
    after: Option<i64>,
    area: Area,
    /// How large it is drawn.
    scale: f64,
    /// Its own coordinates to the window. `None` for a label.
    to_window: Option<Transform>,
}

/// What of the panel the mouse holds.
#[derive(Clone, Copy, Debug)]
pub enum PinDrag {
    Panel {
        grab: Vec2,
    },
    Pin {
        id: i64,
        grab: Vec2,
        from: Pos2,
        has_moved: bool,
    },
    Scroll {
        grab: f32,
    },
}

impl App {
    fn pins_place(&self) -> &PinsPlace {
        &self.doc.editor.board().pages[self.doc.editor.page()].pins
    }

    pub fn change_pins_place(&mut self, change: impl FnOnce(&mut PinsPlace)) {
        let page = self.doc.editor.page();
        self.doc
            .editor
            .change_pages(|board| change(&mut board.pages[page].pins));
    }

    /// Everything in the panel fits in the window, or the buttons at its
    /// right could not be reached.
    pub fn pins_room(&self) -> pins::Room {
        let width = self.canvas_area.width() - 2.0 * (EDGE + MARGIN);
        pins::Room {
            points: self.settings.pin_points,
            width: f64::from(width.max(NARROWEST)),
        }
    }

    /// Finds the place of everything in the panel for this frame.
    pub fn lay_pins(&mut self, scene: &Scene) {
        let window = self.canvas_area;
        let ids = pins::pinned(self.doc.editor.board(), self.doc.editor.page_id());
        self.pins = Pins::default();
        if ids.is_empty() {
            return;
        }
        let place = self.pins_place().clone();
        let room = self.pins_room();
        let board = self.doc.editor.board();
        let mut boxes = Vec::new();
        let mut drawn = Vec::new();
        for id in ids {
            let node = scene.pinned.iter().find(|node| node.id == id);
            let (Some(node), Some(item)) = (node, board.item(id)) else {
                continue;
            };
            let after = pins::spot(item).after;
            let mut scale = 1.0;
            let to_window = (!pins::is_folded(item)).then(|| {
                let text = match &*node.look {
                    Look::Note { text, .. } => Some(text.as_ref()),
                    _ => None,
                };
                scale = pins::scale(item, text, &node.bounds, room.points);
                let is_note = text.is_some();
                let (rotation, flip, stretch) = if is_note {
                    (0.0, 1.0, (1.0, 1.0))
                } else {
                    (item.rotation, item.flip, item.stretch())
                };
                let at =
                    |scale| Transform::of_element(Point::default(), scale, rotation, flip, stretch);
                // A wide table or picture is smaller in a narrow window.
                let width = at(scale).bounds_of(&node.bounds).width();
                scale *= (room.width / width).min(1.0);
                at(scale)
            });
            let size = match &to_window {
                Some(to_window) => {
                    let bounds = to_window.bounds_of(&node.bounds);
                    (bounds.width(), bounds.height())
                }
                None => {
                    let letters = name_of(board, id).chars().count().clamp(3, 28);
                    (24.0 + 7.4 * letters as f64, LABEL_HEIGHT)
                }
            };
            boxes.push((id, after, size));
            drawn.push((node.bounds, to_window, scale));
        }
        let places = pins::arrange(&boxes, room.width);
        let whole = places.iter().copied().reduce(Rect::union);
        let whole = whole.unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let width = (whole.right as f32 + 2.0 * MARGIN).max(NARROWEST + 2.0 * MARGIN);
        let content = whole.bottom as f32 + 2.0 * MARGIN;
        let height = if place.minimized {
            HEAD
        } else {
            HEAD + content
        };
        let panel = self.panel_place(&place, vec2(width, height), window);
        self.pins.panel = Some(panel);
        if place.minimized {
            return;
        }
        let body = Area::from_min_max(panel.min + vec2(0.0, HEAD), panel.max);
        self.pins.body = Some(body);
        self.pins.height = content;
        let most = (content - body.height()).max(0.0);
        let view = self.doc.view();
        view.pins_scroll = view.pins_scroll.clamp(0.0, most);
        let corner = body.min + vec2(MARGIN, MARGIN - view.pins_scroll);
        for (((id, after, _), place), (bounds, to_window, scale)) in
            boxes.iter().zip(places).zip(drawn)
        {
            let area = Area::from_min_size(
                corner + vec2(place.left as f32, place.top as f32),
                vec2(place.width() as f32, place.height() as f32),
            );
            let to_window = to_window.map(|mut to_window| {
                let now = to_window.bounds_of(&bounds);
                to_window.x0 = f64::from(area.left()) - now.left;
                to_window.y0 = f64::from(area.top()) - now.top;
                to_window
            });
            self.pins.places.push(PinPlace {
                id: *id,
                after: *after,
                area,
                scale,
                to_window,
            });
        }
    }

    /// The panel keeps its distance to a corner, stays in the window and
    /// out of the toolbar's way.
    fn panel_place(&self, place: &PinsPlace, size: Vec2, window: Area) -> Area {
        let mut room = window.shrink(EDGE);
        let [right, bottom] = place.corner;
        let x = if right < 0.5 {
            window.left() + place.offset[0] as f32
        } else {
            window.right() - place.offset[0] as f32 - size.x
        };
        let y = if bottom < 0.5 {
            window.top() + place.offset[1] as f32
        } else {
            window.bottom() - place.offset[1] as f32 - size.y.min(room.height())
        };
        let mut x = x.min(room.right() - size.x).max(room.left());
        if let Some(tools) = self.panels.bars.tools {
            let clear = tools.expand(8.0);
            let crosses = x < clear.right() && x + size.x > clear.left();
            if self.settings.bar_upright {
                let would = Area::from_min_size(pos2(x, y), size);
                if would.intersects(clear) {
                    x = if clear.center().x < window.center().x {
                        clear.right()
                    } else {
                        (clear.left() - size.x).max(room.left())
                    };
                }
            } else if crosses {
                if clear.center().y < window.center().y {
                    let would_cover = y < clear.bottom();
                    if would_cover {
                        room.min.y = clear.bottom();
                    }
                } else if y + size.y > clear.top() {
                    room.max.y = clear.top();
                }
            }
        }
        // As high as fits from its place on, but at least half of the room.
        let least = size.y.min(room.height() / 2.0);
        let y = y.min(room.bottom() - least).max(room.top());
        let height = if bottom < 0.5 {
            size.y.min(room.bottom() - y)
        } else {
            size.y.min(room.height())
        };
        let y = y.min(room.bottom() - height).max(room.top());
        Area::from_min_size(pos2(x, y), vec2(size.x, height))
    }

    /// An element with its place as it is seen now, pinned or not.
    pub fn node_now(&self, scene: &Scene, id: i64) -> Option<Node> {
        if let Some(node) = scene.node(id) {
            return Some(node.clone());
        }
        if let Some(stamp) = scene.pin_stamps.iter().find(|stamp| stamp.id == id) {
            let pin = self.node_now(scene, stamp.parent?)?;
            let to_board = stamp.on_pin(&pin.to_board);
            return Some(Node {
                to_board,
                ..stamp.clone()
            });
        }
        let place = self.pins.places.iter().find(|place| place.id == id)?;
        let sight = self.sight?;
        let mut node = scene.pinned.iter().find(|node| node.id == id)?.clone();
        // As if it were on the board, exactly where the window shows it.
        let to_window = place.to_window?;
        let zoom = sight.camera.zoom;
        let middle = sight.area.center();
        node.to_board = Transform {
            a: to_window.a / zoom,
            b: to_window.b / zoom,
            c: to_window.c / zoom,
            d: to_window.d / zoom,
            x0: (to_window.x0 - f64::from(middle.x)) / zoom + sight.camera.center.x,
            y0: (to_window.y0 - f64::from(middle.y)) / zoom + sight.camera.center.y,
        };
        Some(node)
    }

    pub fn is_in_panel(&self, id: i64) -> bool {
        self.pins.places.iter().any(|place| place.id == id)
    }

    /// Whether the note or title being written is one of the pins.
    pub fn writes_in_pins(&self) -> bool {
        let note = self.writing.as_ref().map(|writing| writing.id);
        let id = note.or(self.naming.as_ref().map(|naming| naming.id));
        id.is_some_and(|id| self.is_in_panel(id))
    }

    /// The pinned element that a click with a stamp would put it on.
    pub fn open_pin_at(&self, at: Pos2) -> Option<i64> {
        let place = self.pin_at(at)?;
        place.to_window.is_some().then_some(place.id)
    }

    /// The stamp on a pinned element at a place, the last one put first.
    fn pin_stamp_at(&self, scene: &Scene, pin: i64, at: Point) -> Option<i64> {
        let stamps = scene.pin_stamps.iter().rev();
        let mut stamps = stamps.filter(|stamp| stamp.parent == Some(pin));
        let is_at = |stamp: &&Node| {
            self.node_now(scene, stamp.id)
                .is_some_and(|node| holds(&node.board_bounds(), at))
        };
        stamps.find(is_at).map(|stamp| stamp.id)
    }

    /// For what goes over the pins, only where they show.
    pub fn pins_painter(&self, painter: &Painter) -> Option<Painter> {
        let body = self.pins.body?;
        Some(painter.with_clip_rect(body.intersect(painter.clip_rect())))
    }

    fn pin_at(&self, at: Pos2) -> Option<&PinPlace> {
        let body = self.pins.body?;
        let places = self.pins.places.iter();
        let mut under = places.filter(|place| place.area.contains(at));
        under.next().filter(|_| body.contains(at))
    }

    pub fn is_over_pins(&self, at: Pos2) -> bool {
        self.pins.panel.is_some_and(|panel| panel.contains(at))
    }

    /// The place itself, or the middle of the wider side of the panel when
    /// the panel is over it.
    pub fn beside_pins(&self, at: Pos2, window: Area) -> Pos2 {
        let Some(panel) = self.pins.panel.filter(|panel| panel.contains(at)) else {
            return at;
        };
        let (left, right) = (panel.left() - window.left(), window.right() - panel.right());
        if left >= right {
            pos2(window.left() + left / 2.0, at.y)
        } else {
            pos2(panel.right() + right / 2.0, at.y)
        }
    }

    /// What is under the mouse: a pin, or something of the board.
    pub fn hit_at(&self, scene: &Scene, at: Point, sight: &Sight) -> Option<Hit> {
        let mouse = sight.screen(at);
        if !self.is_over_pins(mouse) {
            return board_core::hit::hit(self.doc.editor.board(), scene, at, sight.pixel());
        }
        let place = self.pin_at(mouse)?;
        if let Some(id) = self.pin_stamp_at(scene, place.id, at) {
            return Some(Hit {
                id,
                part: Part::Body,
            });
        }
        let part = match (&place.to_window, self.node_now(scene, place.id)) {
            (Some(_), Some(node)) => {
                let inside = node.to_board.inverse()?.apply(at);
                let is_body = node.look.body().is_some_and(|body| holds(&body, inside));
                if is_body { Part::Body } else { Part::Band }
            }
            _ => Part::Band,
        };
        Some(Hit { id: place.id, part })
    }

    /// The link under the mouse, in a pin or on the board.
    pub fn link_at(&self, scene: &Scene, at: Point, sight: &Sight) -> Option<String> {
        let board = self.doc.editor.board();
        let mouse = sight.screen(at);
        if !self.is_over_pins(mouse) {
            return board_core::hit::link_at(scene, board, at, sight.pixel());
        }
        let node = self.node_now(scene, self.pin_at(mouse)?.id)?;
        board_core::hit::link_in(&node, board, at)
    }

    fn buttons(place: &PinPlace, look: Option<&Node>) -> [Area; 2] {
        // Inside the band of the title, or in the corner without one.
        let band = place
            .to_window
            .and_then(|to_window| Some(to_window.bounds_of(&look?.look.band()?.shape.rect)));
        let height = band.map_or(26.0, |band| band.height() as f32);
        let side = height.min(24.0);
        let right = place.area.right() - 4.0;
        let y = place.area.top() + height / 2.0;
        [1.0, 0.0]
            .map(|at| Area::from_center_size(pos2(right - side * (at + 0.5), y), Vec2::splat(side)))
    }

    /// Presses on the panel itself. `false` lets the pin under the mouse be
    /// chosen or written in like any element.
    pub fn press_pins(&mut self, scene: &Scene, at: Pos2) -> bool {
        let Some(panel) = self.pins.panel.filter(|panel| panel.contains(at)) else {
            return false;
        };
        if at.y < panel.top() + HEAD {
            if at.x > panel.right() - HEAD {
                self.fold_pins();
            } else {
                let grab = at - panel.min;
                self.drag = Some(Drag::Pins(PinDrag::Panel { grab }));
            }
            return true;
        }
        if let Some(bar) = self.scroll_bar()
            && at.x >= bar.left() - 5.0
        {
            let grab = if bar.y_range().contains(at.y) {
                at.y - bar.top()
            } else {
                bar.height() / 2.0
            };
            self.drag = Some(Drag::Pins(PinDrag::Scroll { grab }));
            return true;
        }
        let Some(place) = self.pin_at(at).cloned() else {
            // On the panel, beside its pins.
            self.drag = Some(Drag::Pressed);
            return true;
        };
        let node = scene.pinned.iter().find(|node| node.id == place.id);
        let [fold, unpin] = Self::buttons(&place, node);
        if fold.contains(at) {
            let on = place.to_window.is_some();
            self.doc.editor.change("Fold Pin", |edit| {
                pins::set(edit, place.id, "minimized", on.into());
            });
            return true;
        }
        if unpin.contains(at) {
            self.unpin_in_place(scene, &[place.id]);
            return true;
        }
        false
    }

    /// The mouse starts to move with a pin under it.
    pub fn grab_pin(&self, id: i64, at: Pos2) -> Option<Drag> {
        let place = self.pins.places.iter().find(|place| place.id == id)?;
        Some(Drag::Pins(PinDrag::Pin {
            id,
            grab: at - place.area.min,
            from: at,
            has_moved: false,
        }))
    }

    pub fn drag_pins(&mut self, drag: &mut PinDrag, at: Pos2) {
        let window = self.canvas_area;
        match drag {
            PinDrag::Panel { grab } => {
                let Some(panel) = self.pins.panel else {
                    return;
                };
                let panel = Area::from_min_size(at - *grab, panel.size());
                let is_right = panel.center().x > window.center().x;
                let is_low = panel.center().y > window.center().y;
                let x = if is_right {
                    window.right() - panel.right()
                } else {
                    panel.left() - window.left()
                };
                let y = if is_low {
                    window.bottom() - panel.bottom()
                } else {
                    panel.top() - window.top()
                };
                self.change_pins_place(|place| {
                    place.corner = [f64::from(u8::from(is_right)), f64::from(u8::from(is_low))];
                    place.offset = [x.max(0.0).into(), y.max(0.0).into()];
                });
            }
            PinDrag::Pin {
                from, has_moved, ..
            } => {
                *has_moved |= from.distance(at) > 6.0;
            }
            PinDrag::Scroll { grab } => {
                let (Some(body), Some(bar)) = (self.pins.body, self.scroll_bar()) else {
                    return;
                };
                let room = body.height() - 8.0 - bar.height();
                let part = (at.y - *grab - body.top() - 4.0) / room.max(1.0);
                let most = self.pins.height - body.height();
                self.doc.view().pins_scroll = part.clamp(0.0, 1.0) * most;
            }
        }
    }

    pub fn drop_pins(&mut self, scene: &Scene, drag: PinDrag, at: Pos2) {
        let PinDrag::Pin {
            id,
            grab,
            has_moved: true,
            ..
        } = drag
        else {
            if let PinDrag::Pin { id, .. } = drag {
                self.open_pin(id);
            }
            return;
        };
        let (Some(panel), Some(place), Some(body)) = (
            self.pins.panel,
            self.pins
                .places
                .iter()
                .find(|place| place.id == id)
                .cloned(),
            self.pins.body,
        ) else {
            return;
        };
        let dropped = place.area.translate(at - grab - place.area.min);
        if !panel.expand(TEAR_OFF).contains(dropped.center()) {
            // Out of the panel: on the board, where and as large as it is
            // in the hand.
            let (Some(sight), Some(node)) =
                (self.sight, scene.pinned.iter().find(|node| node.id == id))
            else {
                return;
            };
            let bounds = node.bounds;
            let corner = sight.board(dropped.min);
            let scale = place.scale * sight.pixel();
            self.doc.editor.change("Unpin", |edit| {
                pins::unpin(edit, id, &bounds, corner, Some(scale));
            });
            return;
        }
        let corner = body.min + vec2(MARGIN, MARGIN - self.doc.view().pins_scroll);
        let to = dropped.min - corner;
        let boxes: Vec<_> = self
            .pins
            .places
            .iter()
            .map(|place| {
                let size = place.area.size();
                (
                    place.id,
                    place.after,
                    (f64::from(size.x), f64::from(size.y)),
                )
            })
            .collect();
        let to = Point::new(to.x.into(), to.y.into());
        let order = pins::dropped(&boxes, id, to, self.pins_room().width);
        self.doc
            .editor
            .change("Move Pin", |edit| pins::set_order(edit, &order));
    }

    /// Opens a label again.
    fn open_pin(&mut self, id: i64) {
        self.doc.editor.change("Open Pin", |edit| {
            pins::set(edit, id, "minimized", false.into());
        });
    }

    /// The wheel over a panel with more in it than fits. `false` leaves it
    /// to the board.
    pub fn scroll_pins(&mut self, at: Pos2, notches: f32) -> bool {
        let Some(body) = self.pins.body.filter(|_| self.is_over_pins(at)) else {
            return false;
        };
        if self.pins.height <= body.height() + 0.5 {
            return false;
        }
        self.doc.view().pins_scroll -= notches * NOTCH;
        true
    }

    fn scroll_bar(&self) -> Option<Area> {
        let body = self.pins.body?;
        let most = self.pins.height - body.height();
        if most <= 0.5 {
            return None;
        }
        let room = body.height() - 8.0;
        let height = (room * body.height() / self.pins.height).max(24.0);
        let scroll = self.pins.places.first().map_or(0.0, |first| {
            // The first pin is at the top of what scrolls.
            body.top() + MARGIN - first.area.top()
        });
        let top = body.top() + 4.0 + (room - height) * (scroll / most).clamp(0.0, 1.0);
        Some(Area::from_min_size(
            pos2(body.right() - 6.0, top),
            vec2(4.0, height),
        ))
    }

    pub fn fold_pins(&mut self) {
        self.change_pins_place(|place| place.minimized = !place.minimized);
    }

    /// Ctrl+P: pins what is chosen, or puts it back on the board.
    pub fn toggle_pins(&mut self, ctx: &egui::Context) {
        let mut ids = self.chosen_of("text");
        ids.extend(self.chosen_of("pixmap"));
        if ids.is_empty() {
            self.say(tl("Choose a note or a picture to pin."));
            return;
        }
        let board = self.doc.editor.board();
        let is_pinned = |id: &i64| board.item(*id).is_some_and(|item| item.is_pinned());
        if ids.iter().all(is_pinned) {
            let scene = self.doc.scene(ctx);
            self.unpin_in_place(&scene, &ids);
        } else {
            self.doc.editor.change("Pin", |edit| pins::pin(edit, &ids));
            if self.pins_place().minimized {
                self.fold_pins();
            }
        }
    }

    /// Back to the board where they are seen, as large as they were there.
    fn unpin_in_place(&mut self, scene: &Scene, ids: &[i64]) {
        let Some(sight) = self.sight else {
            return;
        };
        let places: Vec<(i64, Rect, Point)> = ids
            .iter()
            .filter_map(|id| {
                let node = scene.pinned.iter().find(|node| node.id == *id)?;
                let place = self.pins.places.iter().find(|place| place.id == *id);
                let at = place.map_or(sight.area.center(), |place| place.area.min);
                Some((*id, node.bounds, sight.board(at)))
            })
            .collect();
        self.doc.editor.change("Unpin", |edit| {
            for (id, bounds, at) in places {
                pins::unpin(edit, id, &bounds, at, None);
            }
        });
    }

    pub fn resize_pinned(&mut self, ids: &[i64], factor: f64) {
        self.doc.editor.change("Resize Pin", |edit| {
            for id in ids {
                pins::widen(edit, *id, factor);
            }
        });
    }

    /// Brings a pin into view, for the search.
    pub fn show_pin(&mut self, id: i64) {
        if self.pins_place().minimized {
            self.fold_pins();
        }
        let is_folded = self
            .doc
            .editor
            .board()
            .item(id)
            .is_some_and(pins::is_folded);
        if is_folded {
            self.open_pin(id);
        }
        if let (Some(body), Some(place)) = (
            self.pins.body,
            self.pins.places.iter().find(|place| place.id == id),
        ) {
            let by = place.area.top() - body.top() - MARGIN;
            self.doc.view().pins_scroll += by;
        }
    }

    /// The bar of a pinned element stands beside the panel, at its height.
    /// With no room there it goes over or under the panel, never on the
    /// buttons at the right of the pins.
    pub fn pinned_bar_place(&self, ids: &[i64]) -> Option<Area> {
        let &[id] = ids else {
            return None;
        };
        let place = self.pins.places.iter().find(|place| place.id == id)?;
        let (panel, body) = (self.pins.panel?, self.pins.body?);
        let size = self.panels.bars.selection_size();
        let window = self.canvas_area;
        let is_right = panel.center().x > window.center().x;
        let room = if is_right {
            panel.left() - window.left()
        } else {
            window.right() - panel.right()
        };
        if room < size.x + 16.0 {
            let tools =
                self.panels.bars.tools.filter(|tools| {
                    !self.settings.bar_upright && tools.center().y < window.center().y
                });
            let top = tools.map_or(window.top(), |tools| tools.bottom());
            // Without room between the toolbar and the panel, under it.
            let is_free = panel.top() - size.y - 20.0 >= top;
            let top = if is_free { panel.top() } else { window.top() };
            return Some(Area::from_min_max(pos2(panel.left(), top), panel.max));
        }
        let x = if is_right {
            panel.left() - size.x / 2.0 - 8.0
        } else {
            panel.right() + size.x / 2.0 + 8.0
        };
        let y = place.area.top().max(body.top()) + size.y + 12.0;
        Some(Area::from_center_size(pos2(x, y), Vec2::ZERO))
    }

    pub fn paint_pins(&mut self, painter: &Painter, scene: &Scene, mouse: Option<Pos2>) {
        let Some(panel) = self.pins.panel else {
            return;
        };
        crate::tutorial::mark(painter.ctx(), crate::tutorial::Spot::Pins, panel);
        let radius = 10.0;
        painter.rect(
            panel,
            radius,
            theme::panel().gamma_multiply(0.96),
            Stroke::new(1.0, theme::edge()),
            StrokeKind::Inside,
        );
        let head = Area::from_min_size(panel.min, vec2(panel.width(), HEAD));
        let font = FontId::proportional(12.5);
        let left = head.left_center() + vec2(10.0, 0.0);
        painter.text(
            left,
            Align2::LEFT_CENTER,
            tl("Pins"),
            font.clone(),
            theme::ink(),
        );
        let button = Area::from_center_size(
            head.right_center() - vec2(HEAD / 2.0, 0.0),
            Vec2::splat(18.0),
        );
        let icon = if self.pins.body.is_some() {
            Icon::Minimize
        } else {
            Icon::Plus
        };
        let is_over = mouse.is_some_and(|mouse| button.contains(mouse));
        icons::draw(
            icon,
            painter,
            button,
            if is_over {
                theme::strong()
            } else {
                theme::faint()
            },
        );
        let Some(body) = self.pins.body else {
            return;
        };
        let inside = Area::from_min_max(body.min, body.max - vec2(0.0, 3.0));
        let clipped = painter.with_clip_rect(inside.intersect(painter.clip_rect()));
        let chosen = self.doc.editor.selection().to_vec();
        let held = match &self.drag {
            Some(Drag::Pins(PinDrag::Pin {
                id,
                grab,
                has_moved: true,
                ..
            })) => Some((*id, *grab)),
            _ => None,
        };
        let places = self.pins.places.clone();
        for place in &places {
            let Some(node) = scene.pinned.iter().find(|node| node.id == place.id) else {
                continue;
            };
            if held.is_some_and(|(id, _)| id == place.id) {
                clipped.rect_filled(place.area, 6.0, theme::tint(12));
                continue;
            }
            if !place.area.intersects(inside) {
                continue;
            }
            self.paint_pin(&clipped, scene, node, place, Vec2::ZERO);
            let is_over = mouse.is_some_and(|mouse| {
                place.area.contains(mouse) && inside.contains(mouse) && self.drag.is_none()
            });
            if chosen.contains(&place.id) {
                let line = Stroke::new(1.5, theme::accent());
                clipped.rect_stroke(place.area, 6.0, line, StrokeKind::Outside);
            }
            // They would be over the title being written.
            let is_named = self.naming.as_ref().is_some_and(|n| n.id == place.id);
            if is_over && !is_named {
                let icons = if place.to_window.is_some() {
                    [Icon::Minimize, Icon::Pin]
                } else {
                    [Icon::Plus, Icon::Pin]
                };
                for (area, icon) in Self::buttons(place, Some(node)).into_iter().zip(icons) {
                    let is_over = mouse.is_some_and(|mouse| area.contains(mouse));
                    let fill = if is_over {
                        theme::accent()
                    } else {
                        Color32::from_black_alpha(170)
                    };
                    clipped.rect_filled(area.shrink(1.0), 4.0, fill);
                    icons::draw(icon, &clipped, area.shrink(3.0), Color32::WHITE);
                }
            }
        }
        if let Some(bar) = self.scroll_bar() {
            painter.rect_filled(bar, 2.0, theme::tint(70));
        }
        // The one in the hand is over everything, wherever it is.
        if let (Some((id, grab)), Some(mouse)) = (held, mouse)
            && let Some(place) = places.iter().find(|place| place.id == id)
            && let Some(node) = scene.pinned.iter().find(|node| node.id == id)
        {
            let by = mouse - grab - place.area.min;
            self.paint_pin(painter, scene, node, place, by);
            let line = Stroke::new(1.5, theme::accent());
            painter.rect_stroke(place.area.translate(by), 6.0, line, StrokeKind::Outside);
        }
    }

    fn paint_pin(
        &mut self,
        painter: &Painter,
        scene: &Scene,
        node: &Node,
        place: &PinPlace,
        by: Vec2,
    ) {
        let middle = painter.clip_rect().center();
        let area = place.area.translate(by);
        if let Some(mut to_window) = place.to_window {
            to_window.x0 += f64::from(by.x - middle.x);
            to_window.y0 += f64::from(by.y - middle.y);
            // A clear one is made to be read on the board, not on the panel.
            let item = self.doc.editor.board().item(node.id);
            let color = item.and_then(|item| item.color("box_color"));
            if color.is_some_and(|color| color.0[3] < 255) {
                painter.rect_filled(area, 6.0, color32(self.settings.canvas));
            }
            self.doc.painter.paint_node(painter, node, &to_window);
            let stamps = scene.pin_stamps.iter();
            for stamp in stamps.filter(|stamp| stamp.parent == Some(node.id)) {
                let to_window = stamp.on_pin(&to_window);
                self.doc.painter.paint_node(painter, stamp, &to_window);
                if self.doc.editor.selection().contains(&stamp.id) {
                    let around = to_window.bounds_of(&stamp.bounds);
                    let around = Area::from_min_max(
                        middle + vec2(around.left as f32, around.top as f32),
                        middle + vec2(around.right as f32, around.bottom as f32),
                    );
                    let line = Stroke::new(1.5, theme::accent());
                    painter.rect_stroke(around, 4.0, line, StrokeKind::Outside);
                }
            }
            return;
        }
        let board = self.doc.editor.board();
        let color = board.item(place.id).and_then(|item| {
            let keys = ["header_color", "box_color", "caption_color"];
            keys.iter().find_map(|key| item.color(key))
        });
        let color = color.unwrap_or(board_core::scene::USUAL_BAND);

        painter.rect_filled(area, 6.0, color32(color));
        let name = name_of(board, place.id);
        let font = FontId::proportional(13.0);
        let ink = color32(color.ink());
        let mut job = egui::text::LayoutJob::simple_singleline(name, font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(area.width() - 16.0);
        let galley = painter.layout_job(job);
        let at = pos2(area.left() + 8.0, area.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, ink);
    }

    pub fn pins_cursor(&self, scene: &Scene, at: Pos2) -> Option<CursorIcon> {
        let panel = self.pins.panel.filter(|panel| panel.contains(at))?;
        if at.y < panel.top() + HEAD {
            let is_button = at.x > panel.right() - HEAD;
            return Some(if is_button {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Grab
            });
        }
        let place = self.pin_at(at)?;
        let node = scene.pinned.iter().find(|node| node.id == place.id);
        let buttons = Self::buttons(place, node);
        buttons
            .iter()
            .any(|button| button.contains(at))
            .then_some(CursorIcon::PointingHand)
    }

    /// While writing in a pin, the panel follows the cursor.
    pub fn scroll_to(&mut self, id: i64, cursor: Area) -> bool {
        let Some(body) = self.pins.body else {
            return false;
        };
        if !self.pins.places.iter().any(|place| place.id == id) {
            return false;
        }
        let room = body.shrink(MARGIN);
        let view = self.doc.view();
        if cursor.bottom() > room.bottom() {
            view.pins_scroll += cursor.bottom() - room.bottom();
        } else if cursor.top() < room.top() {
            view.pins_scroll -= room.top() - cursor.top();
        }
        true
    }
}
