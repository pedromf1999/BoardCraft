//! What the mouse, a pen or a finger does on the paper.

use board_core::geom::{Point, Transform};
use board_sketch::{Choice, Kind, Sample};
use eframe::egui::{
    self, Color32, CursorIcon, Event, Key, Modifiers, Painter, PointerButton, Pos2, Response,
    Shape, Stroke, TouchPhase, Ui, vec2,
};

use super::Sheet;
use crate::app::App;
use crate::commands::Command;
use crate::theme;

/// How close to a handle it has to be, in screen points.
const REACH: f32 = 9.0;
/// Outside the corners, up to this far, it turns.
const TURN_REACH: f32 = 30.0;
/// Less than this is a click, and not a drag.
const LEAST_MOVE: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Brush(Kind),
    Fill,
    Pick,
    Line,
    Box,
    Oval,
    Choose,
    Lasso,
    Move,
}

impl Tool {
    const ALL: [(Self, Command); 15] = [
        (Self::Brush(Kind::Pencil), Command::Pencil),
        (Self::Brush(Kind::Pen), Command::Pen),
        (Self::Brush(Kind::Marker), Command::Marker),
        (Self::Brush(Kind::Paint), Command::Paint),
        (Self::Brush(Kind::Airbrush), Command::Airbrush),
        (Self::Brush(Kind::Smudge), Command::Smudge),
        (Self::Brush(Kind::Eraser), Command::Eraser),
        (Self::Fill, Command::Fill),
        (Self::Pick, Command::PickColor),
        (Self::Line, Command::PaintLine),
        (Self::Box, Command::PaintBox),
        (Self::Oval, Command::PaintOval),
        (Self::Choose, Command::ChooseBox),
        (Self::Lasso, Command::Lasso),
        (Self::Move, Command::MoveLayer),
    ];

    pub fn of(command: Command) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, other)| *other == command);
        found.map(|(tool, _)| *tool)
    }

    pub fn command(self) -> Command {
        let found = Self::ALL.iter().find(|(tool, _)| *tool == self);
        found.map_or(Command::Pencil, |(_, command)| *command)
    }

    /// What a step of undo is called.
    fn step(self) -> &'static str {
        crate::commands::entry(self.command()).name
    }

    fn is_shape(self) -> bool {
        matches!(self, Self::Line | Self::Box | Self::Oval)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Move,
    /// Clockwise from the top left, as are the sides from the top.
    Corner(usize),
    Side(usize),
    Turn,
}

/// What is being placed, as it was.
struct Start {
    place: Transform,
    size: [f64; 2],
    corners: [Point; 4],
}

enum Drag {
    Stroke,
    Shape {
        tool: Tool,
        from: Point,
    },
    Choose {
        from: Pos2,
        to: Pos2,
        is_far: bool,
    },
    Lasso {
        line: Vec<Point>,
        last: Pos2,
    },
    Place {
        how: How,
        from: Pos2,
        /// Once it has really moved.
        start: Option<Start>,
    },
    Look(Pos2),
    Pick,
}

/// The tool in the hand, and what it is doing.
pub struct Hand {
    pub tool: Tool,
    last: Tool,
    /// The last brush that puts colour on the paper: shapes are drawn with
    /// it.
    pub painter: Kind,
    /// Everything is painted on both sides of the middle.
    pub is_mirrored: bool,
    /// How different a colour may be and still be filled, from 0 to 1.
    pub tolerance: f32,
    drag: Option<Drag>,
    pressure: f32,
    /// The space bar is down, and whether the paper was moved with it.
    space: Option<bool>,
    pub layers: super::layers::State,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            tool: Tool::Brush(Kind::Pencil),
            last: Tool::Brush(Kind::Eraser),
            painter: Kind::Pencil,
            is_mirrored: false,
            tolerance: 0.12,
            drag: None,
            pressure: 1.0,
            space: None,
            layers: super::layers::State::default(),
        }
    }
}

impl Hand {
    pub fn take(&mut self, tool: Tool) {
        if tool != self.tool {
            self.last = std::mem::replace(&mut self.tool, tool);
        }
        if let Tool::Brush(kind) = tool
            && !matches!(kind, Kind::Smudge | Kind::Eraser)
        {
            self.painter = kind;
        }
    }

    pub fn take_last(&mut self) {
        self.take(self.last);
    }

    pub fn is_busy(&self) -> bool {
        self.drag.is_some()
    }

    /// The brush that would paint now.
    pub fn brush(&self) -> Option<Kind> {
        match self.tool {
            Tool::Brush(kind) => Some(kind),
            tool if tool.is_shape() => Some(self.painter),
            _ => None,
        }
    }
}

/// Where a place is in the box around what is placed.
fn part_of(corners: &[Point; 4], which: usize) -> Point {
    corners[which % 4].towards(corners[(which + 1) % 4], 0.5)
}

impl App {
    fn color(&self) -> [u8; 3] {
        let [r, g, b, _] = self.settings.sketch_color.0;
        [r, g, b]
    }

    pub(super) fn use_hand(&mut self, ui: &Ui, response: &Response, sheet: &Sheet, has_two: bool) {
        let ctx = ui.ctx();
        if has_two {
            return;
        }
        if self.touch.take_cancelled() {
            self.drop_hand();
            return;
        }
        if self.touch.is_mouse() {
            self.hand.pressure = 1.0;
        }
        let is_over = response.contains_pointer();
        let (events, modifiers) = ui.input(|input| (input.events.clone(), input.modifiers));
        for event in events {
            match event {
                Event::Touch { phase, force, .. }
                    if !matches!(phase, TouchPhase::End | TouchPhase::Cancel) =>
                {
                    self.hand.pressure = self.touch.pressure(&self.settings, force);
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                } => {
                    if !pressed {
                        self.lift(pos, sheet, modifiers);
                    } else if is_over && self.is_over_canvas(ctx, pos) {
                        ctx.memory_mut(|memory| memory.request_focus(response.id));
                        self.touch_paper(pos, sheet, modifiers);
                    }
                }
                Event::PointerMoved(pos) => self.move_on(pos, sheet, modifiers),
                _ => {}
            }
        }
    }

    fn sample(&self, at: Point, pressure: f32) -> Sample {
        Sample::new(at.x as f32, at.y as f32, pressure)
    }

    fn touch_paper(&mut self, pos: Pos2, sheet: &Sheet, modifiers: Modifiers) {
        self.finish_layer_name();
        self.let_hand_go();
        if self.hand.space.is_some() || (self.touch.is_finger() && !self.settings.fingers_draw) {
            self.hand.drag = Some(Drag::Look(pos));
            return;
        }
        let at = sheet.paper(pos);
        let tool = if self.starts_erasing() {
            Tool::Brush(Kind::Eraser)
        } else {
            self.hand.tool
        };
        let picks = tool == Tool::Pick
            || modifiers.alt && (matches!(tool, Tool::Brush(_) | Tool::Fill) || tool.is_shape());
        if picks {
            self.hand.drag = Some(Drag::Pick);
            self.pick(at);
            return;
        }
        let color = self.color();
        let is_mirrored = self.hand.is_mirrored;
        match tool {
            Tool::Brush(kind) if !modifiers.shift => {
                let brush = self.settings.brush(kind);
                let first = self.sample(at, self.hand.pressure);
                if self.on_sketch(|sketch| {
                    sketch.start_stroke(tool.step(), brush, color, is_mirrored, first)
                }) {
                    self.hand.drag = Some(Drag::Stroke);
                }
            }
            Tool::Brush(_) | Tool::Line | Tool::Box | Tool::Oval => {
                let kind = match tool {
                    Tool::Brush(kind) => kind,
                    _ => self.hand.painter,
                };
                let brush = self.settings.brush(kind);
                let tool = if tool.is_shape() { tool } else { Tool::Line };
                if self
                    .on_sketch(|sketch| sketch.start_shape(tool.step(), brush, color, is_mirrored))
                {
                    self.hand.drag = Some(Drag::Shape { tool, from: at });
                }
            }
            Tool::Fill => {
                let opacity = self.settings.brush(self.hand.painter).opacity;
                let tolerance = self.hand.tolerance;
                let at = (at.x as f32, at.y as f32);
                self.on_sketch(|sketch| sketch.fill(at, color, opacity, tolerance));
            }
            Tool::Pick => {}
            Tool::Choose => {
                self.hand.drag = Some(Drag::Choose {
                    from: pos,
                    to: pos,
                    is_far: false,
                });
            }
            Tool::Lasso => {
                self.hand.drag = Some(Drag::Lasso {
                    line: vec![at],
                    last: pos,
                });
            }
            Tool::Move => {
                let how = self.how_at(pos, sheet).unwrap_or(How::Move);
                self.hand.drag = Some(Drag::Place {
                    how,
                    from: pos,
                    start: None,
                });
            }
        }
    }

    fn pick(&mut self, at: Point) {
        let color = self
            .doc
            .session()
            .and_then(|session| session.sketch.color_at(at.x as f32, at.y as f32));
        if let Some([r, g, b]) = color {
            self.settings.sketch_color = board_core::board::Color([r, g, b, 255]);
            self.settings_changed = true;
        }
    }

    fn move_on(&mut self, pos: Pos2, sheet: &Sheet, modifiers: Modifiers) {
        let Some(mut drag) = self.hand.drag.take() else {
            return;
        };
        // With the paper that is moved the sheet is from before.
        let at = sheet.paper(pos);
        match &mut drag {
            Drag::Stroke => {
                let sample = self.sample(at, self.hand.pressure);
                if let Some(session) = self.doc.session() {
                    session.sketch.stroke_to(sample);
                }
            }
            Drag::Shape { tool, from } => {
                let places = shape(*tool, *from, at, modifiers.shift);
                if let Some(session) = self.doc.session() {
                    session.sketch.reshape(&places);
                }
            }
            Drag::Choose { from, to, is_far } => {
                *to = pos;
                *is_far |= from.distance(pos) >= LEAST_MOVE;
            }
            Drag::Lasso { line, last } => {
                if last.distance(pos) >= 1.5 {
                    line.push(at);
                    *last = pos;
                }
            }
            Drag::Place { how, from, start } => {
                if start.is_none() && from.distance(pos) < LEAST_MOVE {
                    self.hand.drag = Some(drag);
                    return;
                }
                let name = match how {
                    How::Move => "Move",
                    How::Corner(_) | How::Side(_) => "Resize",
                    How::Turn => "Turn",
                };
                if start.is_none() {
                    if !self.on_sketch(|sketch| sketch.take_up(name)) {
                        return;
                    }
                    let session = self.doc.session();
                    let placed = session.and_then(|session| {
                        let placed = session.sketch.active_layer().placed.as_ref()?;
                        Some(Start {
                            place: placed.place,
                            size: [
                                f64::from(placed.picture.width),
                                f64::from(placed.picture.height),
                            ],
                            corners: placed.corners(),
                        })
                    });
                    *start = placed;
                }
                let from = sheet.paper(*from);
                if let Some(start) = start {
                    let place = placed(start, *how, from, at, modifiers.shift);
                    if let Some(session) = self.doc.session() {
                        session.sketch.place(name, place);
                    }
                }
            }
            Drag::Look(last) => {
                let by = pos - *last;
                *last = pos;
                if let Some(used) = &mut self.hand.space {
                    *used = true;
                }
                let view = self.doc.view();
                view.zooming = None;
                if let Some(camera) = &mut view.camera {
                    camera.drag(Point::new(by.x.into(), by.y.into()));
                }
            }
            Drag::Pick => self.pick(at),
        }
        self.hand.drag = Some(drag);
    }

    fn lift(&mut self, pos: Pos2, sheet: &Sheet, modifiers: Modifiers) {
        match self.hand.drag.take() {
            None | Some(Drag::Look(_) | Drag::Pick) => {}
            Some(Drag::Stroke) => {
                let end = self.sample(sheet.paper(pos), self.hand.pressure);
                if let Some(session) = self.doc.session() {
                    session.sketch.end_stroke(Some(end));
                }
            }
            Some(Drag::Shape { .. }) => {
                if let Some(session) = self.doc.session() {
                    session.sketch.end_shape();
                }
            }
            Some(Drag::Choose { from, to, is_far }) => {
                let line = if is_far {
                    around(from, to).map(|at| sheet.paper(at)).to_vec()
                } else {
                    Vec::new()
                };
                self.choose(&line, modifiers);
            }
            Some(Drag::Lasso { line, .. }) => self.choose(&line, modifiers),
            Some(Drag::Place { .. }) => {
                if let Some(session) = self.doc.session() {
                    session.sketch.end_step();
                }
            }
        }
    }

    /// Chooses what is inside a line. With Shift as well, with Alt no
    /// longer.
    fn choose(&mut self, line: &[Point], modifiers: Modifiers) {
        let line: Vec<[f32; 2]> = line.iter().map(|at| [at.x as f32, at.y as f32]).collect();
        let Some(session) = self.doc.session() else {
            return;
        };
        let sketch = &mut session.sketch;
        let new = Choice::within(&line, sketch.area());
        let (adds, takes) = (modifiers.shift, modifiers.alt);
        let choice = match (sketch.choice(), new) {
            (Some(old), Some(new)) if adds || takes => old.joined(&new, adds),
            (Some(old), None) if adds || takes => Some(old.clone()),
            (None, _) if takes => None,
            (_, new) => new,
        };
        sketch.choose(choice);
    }

    /// Ends what is being done as if the button had been let go.
    pub fn let_hand_go(&mut self) {
        let Some(drag) = self.hand.drag.take() else {
            return;
        };
        if let Some(session) = self.doc.session() {
            match drag {
                Drag::Stroke => session.sketch.end_stroke(None),
                Drag::Shape { .. } => session.sketch.end_shape(),
                _ => session.sketch.end_step(),
            }
        }
    }

    /// Takes back what is being done. `false` when that was nothing.
    pub fn drop_hand(&mut self) -> bool {
        let Some(drag) = self.hand.drag.take() else {
            return false;
        };
        if let Some(session) = self.doc.session() {
            match drag {
                Drag::Stroke | Drag::Shape { .. } => session.sketch.cancel(),
                Drag::Place { start: Some(_), .. } => {
                    session.sketch.end_step();
                    session.sketch.undo();
                }
                _ => {}
            }
        }
        true
    }

    pub fn escape_on_sketch(&mut self) -> bool {
        if self.drop_hand() {
            return true;
        }
        let Some(session) = self.doc.session() else {
            return false;
        };
        if session.sketch.choice().is_some() {
            session.sketch.choose(None);
            return true;
        }
        if self.hand.tool == Tool::Move {
            self.hand.take_last();
            return true;
        }
        false
    }

    /// Keys that are more than a command: the space bar moves the paper
    /// while it is held, and arrows move what is placed. `true` when it was
    /// one of them.
    pub fn sketch_key(&mut self, event: &Event) -> bool {
        let Event::Key {
            key,
            pressed,
            repeat,
            modifiers,
            ..
        } = event
        else {
            return false;
        };
        if *key == Key::Space && !modifiers.command && !modifiers.alt {
            if *pressed && !repeat && !self.hand.is_busy() {
                self.hand.space = Some(false);
            } else if !pressed && self.hand.space.take() == Some(false) {
                self.hand.take_last();
            }
            return true;
        }
        let by = match key {
            Key::ArrowLeft => (-1.0, 0.0),
            Key::ArrowRight => (1.0, 0.0),
            Key::ArrowUp => (0.0, -1.0),
            Key::ArrowDown => (0.0, 1.0),
            _ => return false,
        };
        if self.hand.tool != Tool::Move || self.hand.is_busy() || modifiers.command {
            return false;
        }
        if !*pressed {
            if let Some(session) = self.doc.session() {
                session.sketch.end_step();
            }
            return true;
        }
        let far = if modifiers.shift { 10.0 } else { 1.0 };
        self.on_sketch(|sketch| {
            sketch.take_up("Move")?;
            if let Some(placed) = &sketch.active_layer().placed {
                let mut place = placed.place;
                place.x0 += by.0 * far;
                place.y0 += by.1 * far;
                sketch.place("Move", place);
            }
            Ok(())
        });
        true
    }

    /// The space bar may be let go in another window.
    pub fn forget_space(&mut self) {
        self.hand.space = None;
    }

    pub(super) fn size_brush(&mut self, is_larger: bool) {
        let Some(kind) = self.hand.brush() else {
            return;
        };
        let mut brush = self.settings.brush(kind);
        let size = if is_larger {
            (brush.size * 1.15).max(brush.size + 1.0)
        } else {
            (brush.size / 1.15).min(brush.size - 1.0)
        };
        let [least, most] = [board_sketch::brush::SMALLEST, board_sketch::brush::LARGEST];
        brush.size = size.round().clamp(least, most);
        self.settings.set_brush(brush);
        self.settings_changed = true;
    }

    /// What the handles under the mouse would do.
    fn how_at(&mut self, pos: Pos2, sheet: &Sheet) -> Option<How> {
        let reach = REACH * self.touch.reach();
        let corners = self.doc.session()?.sketch.frame()?;
        let shown = corners.map(|corner| sheet.screen(corner));
        let near = |at: Pos2| at.distance(pos) <= reach;
        if let Some(corner) = shown.iter().position(|at| near(*at)) {
            return Some(How::Corner(corner));
        }
        let sides = [0, 1, 2, 3].map(|side| sheet.screen(part_of(&corners, side)));
        if let Some(side) = sides.iter().position(|at| near(*at)) {
            return Some(How::Side(side));
        }
        // Inside when it is on the same side of all four edges.
        let turns = [0, 1, 2, 3].map(|at| {
            let (from, to) = (shown[at], shown[(at + 1) % 4]);
            let (edge, there) = (to - from, pos - from);
            edge.x * there.y - edge.y * there.x
        });
        if turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0) {
            return Some(How::Move);
        }
        let is_close = shown.iter().any(|at| at.distance(pos) <= TURN_REACH);
        Some(if is_close { How::Turn } else { How::Move })
    }

    /// What is drawn over the paper: the selection, handles and the brush.
    pub(super) fn paint_hand(
        &mut self,
        ui: &Ui,
        painter: &Painter,
        response: &Response,
        sheet: &Sheet,
    ) {
        let ctx = ui.ctx();
        let Some(session) = self.doc.session() else {
            return;
        };
        let paper = session.sketch.paper();
        if let Some(choice) = session.sketch.choice() {
            for line in &choice.outlines {
                let mut line: Vec<Pos2> = line
                    .iter()
                    .map(|[x, y]| sheet.screen(Point::new((*x).into(), (*y).into())))
                    .collect();
                line.extend(line.first().copied());
                dashes(painter, &line);
            }
        }
        match &self.hand.drag {
            Some(Drag::Choose {
                from,
                to,
                is_far: true,
            }) => {
                let mut line = around(*from, *to).to_vec();
                line.push(*from);
                dashes(painter, &line);
            }
            Some(Drag::Lasso { line, .. }) => {
                let line: Vec<Pos2> = line.iter().map(|at| sheet.screen(*at)).collect();
                dashes(painter, &line);
            }
            _ => {}
        }
        if self.hand.is_mirrored {
            let x = f64::from(paper.width) / 2.0;
            let ends = [0.0, f64::from(paper.height)].map(|y| sheet.screen(Point::new(x, y)));
            painter.line_segment(ends, Stroke::new(1.0, theme::accent().gamma_multiply(0.7)));
        }
        if self.hand.tool == Tool::Move
            && let Some(corners) = session.sketch.frame()
        {
            let shown = corners.map(|corner| sheet.screen(corner));
            let line = Stroke::new(1.5, theme::accent());
            painter.add(Shape::closed_line(shown.to_vec(), line));
            let sides = [0, 1, 2, 3].map(|side| sheet.screen(part_of(&corners, side)));
            for at in shown.into_iter().chain(sides) {
                painter.circle(at, 4.5, Color32::WHITE, line);
            }
        }
        let hover = response
            .hover_pos()
            .filter(|at| self.is_over_canvas(ctx, *at));
        let at = match &self.hand.drag {
            Some(_) => ui.input(|input| input.pointer.latest_pos()),
            None => hover,
        };
        if let Some(at) = at {
            self.show_hand(ui, painter, at, sheet);
        }
    }

    fn show_hand(&mut self, ui: &Ui, painter: &Painter, at: Pos2, sheet: &Sheet) {
        let alt = ui.input(|input| input.modifiers.alt);
        let is_busy = self.hand.is_busy();
        if self.hand.space.is_some() || matches!(self.hand.drag, Some(Drag::Look(_))) {
            ui.ctx().set_cursor_icon(if is_busy {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
            return;
        }
        let is_picking = self.hand.tool == Tool::Pick || matches!(self.hand.drag, Some(Drag::Pick));
        let paints = self.hand.brush().is_some() || self.hand.tool == Tool::Fill;
        if is_picking || (alt && paints && !is_busy) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            let seen = sheet.paper(at);
            let color = self
                .doc
                .session()
                .and_then(|session| session.sketch.color_at(seen.x as f32, seen.y as f32));
            if let Some([r, g, b]) = color {
                let middle = at + vec2(22.0, -22.0);
                painter.circle(
                    middle,
                    13.0,
                    Color32::from_rgb(r, g, b),
                    Stroke::new(2.0, Color32::WHITE),
                );
                painter.circle_stroke(
                    middle,
                    14.5,
                    Stroke::new(1.0, Color32::from_black_alpha(140)),
                );
            }
            return;
        }
        if self.hand.tool == Tool::Move {
            let how = match &self.hand.drag {
                Some(Drag::Place { how, .. }) => Some(*how),
                _ => self.how_at(at, sheet),
            };
            let icon = match how {
                None => CursorIcon::Default,
                Some(How::Move) => CursorIcon::Move,
                Some(How::Turn) => {
                    let session = self.doc.session();
                    if let Some(frame) = session.and_then(|session| session.sketch.frame()) {
                        let middle = sheet.screen(frame[0].towards(frame[2], 0.5));
                        crate::widgets::turn_pointer(painter, at, middle);
                    }
                    CursorIcon::None
                }
                Some(How::Corner(_) | How::Side(_)) => CursorIcon::Crosshair,
            };
            ui.ctx().set_cursor_icon(icon);
            return;
        }
        let kind = if self.starts_erasing() {
            Some(Kind::Eraser)
        } else {
            self.hand.brush()
        };
        let size = kind.map_or(0.0, |kind| self.settings.brush(kind).size);
        let radius = size * sheet.zoom() / 2.0;
        if radius < 3.0 {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::None);
            // Light and dark, to be seen on every colour.
            painter.circle_stroke(at, radius, Stroke::new(1.0, Color32::from_white_alpha(220)));
            let dark = Stroke::new(1.0, Color32::from_black_alpha(170));
            painter.circle_stroke(at, radius + 1.0, dark);
            painter.circle_filled(at, 1.2, Color32::from_black_alpha(170));
        }
    }
}

/// A line that is seen on every colour.
fn dashes(painter: &Painter, line: &[Pos2]) {
    if line.len() < 2 {
        return;
    }
    let dark = Stroke::new(1.5, Color32::from_black_alpha(200));
    painter.add(Shape::line(line.to_vec(), dark));
    let light = Stroke::new(1.5, Color32::WHITE);
    painter.extend(Shape::dashed_line(line, light, 5.0, 5.0));
}

fn around(from: Pos2, to: Pos2) -> [Pos2; 4] {
    let area = egui::Rect::from_two_pos(from, to);
    [
        area.left_top(),
        area.right_top(),
        area.right_bottom(),
        area.left_bottom(),
    ]
}

/// The places a shape goes through. `is_even` makes squares and circles, and
/// turns lines in steps.
fn shape(tool: Tool, from: Point, to: Point, is_even: bool) -> Vec<Sample> {
    const PARTS: usize = 120;
    let (mut x, mut y) = (to.x - from.x, to.y - from.y);
    if is_even {
        if tool == Tool::Line {
            let step = std::f64::consts::PI / 12.0;
            let angle = (y.atan2(x) / step).round() * step;
            let far = x.hypot(y);
            (x, y) = (far * angle.cos(), far * angle.sin());
        } else {
            let side = x.abs().max(y.abs());
            (x, y) = (side.copysign(x), side.copysign(y));
        }
    }
    let at = |across: f64, down: f64| {
        let (x, y) = (from.x + x * across, from.y + y * down);
        Sample::new(x as f32, y as f32, 1.0)
    };
    match tool {
        Tool::Box => [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
            .map(|(across, down)| at(across, down))
            .to_vec(),
        Tool::Oval => (0..=PARTS)
            .map(|part| {
                let turn = part as f64 / PARTS as f64 * std::f64::consts::TAU;
                at(0.5 + turn.cos() / 2.0, 0.5 + turn.sin() / 2.0)
            })
            .collect(),
        _ => vec![at(0.0, 0.0), at(1.0, 1.0)],
    }
}

/// Where something goes that is dragged from one point of the paper to
/// another. `is_other` lets a corner change its shape, turns in steps, and
/// moves only along or across.
fn placed(start: &Start, how: How, from: Point, to: Point, is_other: bool) -> Transform {
    let place = start.place;
    let (mut x, mut y) = (to.x - from.x, to.y - from.y);
    let [width, height] = start.size;
    match how {
        How::Move => {
            if is_other {
                if x.abs() > y.abs() {
                    y = 0.0;
                } else {
                    x = 0.0;
                }
            }
            // On whole pixels it stays as sharp as it is.
            Transform {
                x0: place.x0 + x.round(),
                y0: place.y0 + y.round(),
                ..place
            }
        }
        How::Turn => {
            let middle = start.corners[0].towards(start.corners[2], 0.5);
            let angle = |at: Point| (at.y - middle.y).atan2(at.x - middle.x);
            let mut by = angle(to) - angle(from);
            if is_other {
                // Steps of the whole, not of what is added.
                let step = std::f64::consts::PI / 12.0;
                let before = place.b.atan2(place.a);
                by = ((before + by) / step).round() * step - before;
            }
            let (sin, cos) = by.sin_cos();
            place.then(&Transform {
                a: cos,
                b: sin,
                c: -sin,
                d: cos,
                x0: middle.x - (cos * middle.x - sin * middle.y),
                y0: middle.y - (sin * middle.x + cos * middle.y),
            })
        }
        How::Corner(_) | How::Side(_) => {
            // In the picture's own places, where its sides are straight.
            let own = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
            let point = |(x, y): (f64, f64)| Point::new(x, y);
            let own = own.map(point);
            let (held, still) = match how {
                How::Corner(at) => (own[at], own[(at + 2) % 4]),
                How::Side(at) => (part_of(&own, at), part_of(&own, at + 2)),
                _ => return place,
            };
            let (held_there, still_there) = (place.apply(held), place.apply(still));
            let wanted = Point::new(held_there.x + x, held_there.y + y);
            const LEAST: f64 = 0.01;
            let (across, down) = match how {
                How::Corner(_) if !is_other => {
                    let (x, y) = (held_there.x - still_there.x, held_there.y - still_there.y);
                    let along = (wanted.x - still_there.x) * x + (wanted.y - still_there.y) * y;
                    let part = (along / (x * x + y * y).max(1e-9)).max(LEAST);
                    (part, part)
                }
                _ => {
                    let Some(back) = place.inverse() else {
                        return place;
                    };
                    let wanted = back.apply(wanted);
                    let part = |held: f64, still: f64, wanted: f64| {
                        if (held - still).abs() < 1e-9 {
                            1.0
                        } else {
                            ((wanted - still) / (held - still)).max(LEAST)
                        }
                    };
                    (
                        part(held.x, still.x, wanted.x),
                        part(held.y, still.y, wanted.y),
                    )
                }
            };
            let larger = Transform {
                a: across,
                b: 0.0,
                c: 0.0,
                d: down,
                x0: still.x * (1.0 - across),
                y0: still.y * (1.0 - down),
            };
            larger.then(&place)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> Start {
        let place = Transform {
            x0: 100.0,
            y0: 50.0,
            ..Transform::IDENTITY
        };
        let own = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)];
        Start {
            place,
            size: [40.0, 20.0],
            corners: own.map(|(x, y)| place.apply(Point::new(x, y))),
        }
    }

    fn near(a: Point, b: Point) {
        assert!((a.x - b.x).abs() + (a.y - b.y).abs() < 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn a_corner_leaves_the_opposite_one_where_it_is() {
        let start = start();
        let (from, to) = (Point::new(140.0, 70.0), Point::new(180.0, 90.0));
        let place = placed(&start, How::Corner(2), from, to, false);
        near(place.apply(Point::new(0.0, 0.0)), Point::new(100.0, 50.0));
        near(place.apply(Point::new(40.0, 20.0)), Point::new(180.0, 90.0));
        // Freely, only one of its sides.
        let to = Point::new(180.0, 70.0);
        let place = placed(&start, How::Corner(2), from, to, true);
        near(place.apply(Point::new(40.0, 20.0)), to);
    }

    #[test]
    fn a_side_only_stretches_one_way() {
        let (from, to) = (Point::new(140.0, 60.0), Point::new(120.0, 95.0));
        let place = placed(&start(), How::Side(1), from, to, false);
        near(place.apply(Point::new(40.0, 20.0)), Point::new(120.0, 70.0));
    }

    #[test]
    fn turning_goes_around_the_middle() {
        let (from, to) = (Point::new(140.0, 60.0), Point::new(120.0, 80.0));
        let place = placed(&start(), How::Turn, from, to, false);
        near(place.apply(Point::new(20.0, 10.0)), Point::new(120.0, 60.0));
        near(place.apply(Point::new(40.0, 10.0)), Point::new(120.0, 80.0));
    }

    #[test]
    fn squares_and_straight_lines_with_shift() {
        let from = Point::new(10.0, 10.0);
        let line = shape(Tool::Line, from, Point::new(110.0, 14.0), true);
        assert!((line[1].y - 10.0).abs() < 1e-3);
        let square = shape(Tool::Box, from, Point::new(60.0, -20.0), true);
        assert_eq!((square[2].x, square[2].y), (60.0, -40.0));
    }

    #[test]
    fn the_last_tool_comes_back() {
        let mut hand = Hand::default();
        hand.take(Tool::Brush(Kind::Marker));
        hand.take(Tool::Move);
        hand.take_last();
        assert_eq!(hand.tool, Tool::Brush(Kind::Marker));
        hand.take_last();
        assert_eq!(hand.tool, Tool::Move);
        assert_eq!(hand.painter, Kind::Marker);
    }
}
