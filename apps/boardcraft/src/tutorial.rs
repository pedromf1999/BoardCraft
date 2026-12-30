//! The tutorial: a card that points at one tool after the other, on an
//! example board that is only for practice.

use std::path::PathBuf;

use board_core::blk;
use board_core::board::Board;
use board_core::geom::Rect;
use board_render::Camera;
use eframe::egui::{
    self, Align2, Area, Button, Context, Id, Order, Pos2, Rect as Place, RichText, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::app::App;
use crate::canvas::Tool;
use crate::commands::{Menu, with_key_names};
use crate::files::Opening;
use crate::icons::Icon;
use crate::language::{fill, tl};
use crate::questions::After;
use crate::theme;

/// The board of the picture on the project's page, with one of everything.
const EXAMPLE: &[u8] = include_bytes!("../../../assets/example/desk-lamp.bcraft");

const CARD: f32 = 330.0;
/// Between the card and what it points at.
/// Between them is room for the bar that some tools open.
const GAP: f32 = 64.0;
/// The room at the top of the board for the toolbar.
const TOOLBAR: f32 = 64.0;
/// How long the board takes to go where the next step is, in seconds.
const GLIDE: f64 = 0.45;

/// Something the card can point at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Button(Icon),
    Menu(Menu),
    /// The tabs of the pages.
    Tabs,
    Pins,
    /// The tools of a sketch page, and its layers.
    Brushes,
    SketchLayers,
    /// An element of the example, by its title or caption.
    Element(&'static str),
}

/// Where these were when they were last drawn.
#[derive(Clone, Default)]
struct Marks(Vec<(Spot, u64, Place)>);

/// Remembers where something is in the window. The first one of a frame
/// counts: the toolbar has its buttons before other bars have the same.
pub fn mark(ctx: &Context, spot: Spot, place: Place) {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let marks: &mut Marks = data.get_temp_mut_or_default(Id::NULL);
        match marks.0.iter_mut().find(|mark| mark.0 == spot) {
            Some(mark) if mark.1 != now => *mark = (spot, now, place),
            Some(_) => {}
            None => marks.0.push((spot, now, place)),
        }
    });
}

/// Before the buttons of the toolbar are drawn: a panel may have had some of
/// the same.
pub fn forget_buttons(ctx: &Context) {
    ctx.data_mut(|data| {
        let marks: &mut Marks = data.get_temp_mut_or_default(Id::NULL);
        marks.0.retain(|mark| !matches!(mark.0, Spot::Button(_)));
    });
}

fn marked(ctx: &Context, spot: Spot) -> Option<Place> {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let marks: &mut Marks = data.get_temp_mut_or_default(Id::NULL);
        let mark = marks.0.iter().find(|mark| mark.0 == spot)?;
        (now.saturating_sub(mark.1) <= 1).then_some(mark.2)
    })
}

/// What the board was like when a step began, to see that it was tried.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Counts {
    zoom: f64,
    changes: u64,
    drawings: usize,
    groups: usize,
    stamps: usize,
    pins: usize,
}

struct Step {
    title: &'static str,
    words: &'static str,
    page: usize,
    /// The elements in view, or everything.
    view: &'static [&'static str],
    /// The first is what the card points at; all of them have a ring.
    spots: &'static [Spot],
    /// The panels at the side are open.
    has_panels: bool,
    is_done: Option<fn(&App, &Counts, &Counts) -> bool>,
}

fn steps() -> Vec<Step> {
    use Spot::{Brushes, Button, Element, Menu as InMenu, Pins, SketchLayers, Tabs};
    let step = |title, words, page, view, spots| Step {
        title,
        words,
        page,
        view,
        spots,
        has_panels: false,
        is_done: None,
    };
    let tried = |step: Step, is_done| Step {
        is_done: Some(is_done),
        ..step
    };
    vec![
        step(
            tl("Welcome to BoardCraft"),
            tl(
                "This is an example board to practise on. Change anything you like: nothing is saved.",
            ),
            0,
            &[],
            &[],
        ),
        tried(
            step(
                tl("Move around"),
                tl(
                    "Turn the wheel to zoom and hold the middle button to move. Press 1 to see everything.",
                ),
                0,
                &[],
                &[Element("B. Arc")],
            ),
            |_, before, now| (now.zoom / before.zoom).ln().abs() > 0.1,
        ),
        tried(
            step(
                tl("Choose and move"),
                tl(
                    "Drag an element to move it and pull a corner to resize it. Drag from just outside a corner to turn it.",
                ),
                0,
                &["Concepts"],
                &[Element("A. Mushroom"), Button(Icon::Select)],
            ),
            |app, _, _| !app.doc.editor.selection().is_empty(),
        ),
        step(
            tl("Pictures and PDFs"),
            tl(
                "Drop files on the board, paste them or use this button. A chosen picture can be cropped, turned grey and given a caption.",
            ),
            1,
            &["One picture, five ways", "Drawing, sheet 2"],
            &[Button(Icon::Picture), Element("One picture, five ways")],
        ),
        tried(
            step(
                tl("Notes"),
                tl("Press T and click a text to write in it, or an empty place for a new note."),
                0,
                &["Brief", "Next steps"],
                &[Button(Icon::EditText), Element("Brief")],
            ),
            |app, _, _| app.writing.is_some() || app.naming.is_some(),
        ),
        tried(
            step(
                tl("Tasks"),
                tl(
                    "Click a circle to finish a task. Drag the dots in front of it to change the order.",
                ),
                0,
                &["Brief", "Next steps"],
                &[Element("Next steps"), Button(Icon::Tasks)],
            ),
            |_, before, now| now.changes != before.changes,
        ),
        step(
            tl("Table"),
            tl(
                "Double-click a cell to write in it. The right mouse button adds rows and colours cells.",
            ),
            0,
            &["Compared", "Materials"],
            &[Button(Icon::Table), Element("Compared")],
        ),
        tried(
            step(
                tl("Lines and shapes"),
                tl(
                    "Draw lines, arrows and shapes. An arrow that ends on an element stays attached when you move it.",
                ),
                1,
                &["From drawing to lamp"],
                &[Button(Icon::Draw), Element("From drawing to lamp")],
            ),
            |_, before, now| now.drawings > before.drawings,
        ),
        tried(
            step(
                tl("Groups"),
                tl("Hold Shift to choose several elements, then press Ctrl+G."),
                0,
                &["Materials", "Compared"],
                &[Element("Materials"), InMenu(Menu::Arrange)],
            ),
            |_, before, now| now.groups > before.groups,
        ),
        tried(
            step(
                tl("Stamps"),
                tl("Choose a stamp and click an element to mark it. A stamp can also be a word."),
                0,
                &["Concepts"],
                &[Button(Icon::Stamp)],
            ),
            |_, before, now| now.stamps > before.stamps,
        ),
        tried(
            step(
                tl("Pins"),
                tl("Choose a note or a picture and press Ctrl+P to keep it in view."),
                0,
                &[],
                &[Pins],
            ),
            |_, before, now| now.pins > before.pins,
        ),
        Step {
            has_panels: true,
            ..step(
                tl("Find things"),
                tl("Search all words, and see the layers, what the colours mean and all PDFs."),
                0,
                &[],
                &[
                    Button(Icon::Search),
                    Button(Icon::Layers),
                    Button(Icon::Legend),
                    Button(Icon::Pdfs),
                ],
            )
        },
        step(
            tl("Grid and fast reading"),
            tl(
                "Show the grid, snap elements to it, and make the beginnings of words bold to read faster.",
            ),
            0,
            &["Brief", "Next steps"],
            &[
                Button(Icon::Grid),
                Button(Icon::Snap),
                Button(Icon::Reading),
            ],
        ),
        step(
            tl("Page"),
            tl("The + adds a page: one like this, or a sketch page."),
            1,
            &[],
            &[Tabs],
        ),
        tried(
            step(
                tl("Sketch Page"),
                tl("Paint with pencils, pens and brushes. They feel how hard you press a pen."),
                2,
                &[],
                &[Brushes],
            ),
            |app, _, _| {
                let session = app.doc.sketch();
                session.is_some_and(|session| session.sketch.next_steps().0.is_some())
            },
        ),
        step(
            tl("Layers"),
            tl(
                "Each layer has its own opacity and blending. The button above them copies the whole sketch.",
            ),
            2,
            &[],
            &[SketchLayers, Button(Icon::Copy)],
        ),
        step(
            tl("Small helpers"),
            tl("Music, a calculator that converts units, and a clock with timer and alarms."),
            1,
            &[],
            &[
                Button(Icon::Music),
                Button(Icon::Calculator),
                Button(Icon::Clock),
            ],
        ),
        step(
            tl("Connect to AI"),
            tl("It can answer questions about your boards, and change them if you let it."),
            1,
            &[],
            &[Button(Icon::Assistant)],
        ),
        step(
            tl("Save and settings"),
            tl(
                "Ctrl+S saves everything in one file. The settings have the theme, the language and the shortcuts.",
            ),
            0,
            &[],
            &[InMenu(Menu::File)],
        ),
        step(
            tl("That is all"),
            tl("You find the tutorial and all shortcuts in this menu."),
            0,
            &[],
            &[InMenu(Menu::Help)],
        ),
    ]
}

/// What comes back when the tutorial ends.
struct Before {
    board: Option<(PathBuf, Option<(i64, Camera)>)>,
    /// Layers, legend, PDFs, and the layers of sketches.
    panels: [bool; 4],
}

pub struct Tutorial {
    step: usize,
    /// It has to be set up in the next frame.
    is_new: bool,
    before: Before,
    counts: Option<Counts>,
    is_done: bool,
    glide: Option<(Camera, Camera, f64)>,
    /// The rest of the window is darker until something is done in it.
    is_dim: bool,
    size: Vec2,
    at: Option<Pos2>,
    window: Vec2,
}

enum Move {
    To(usize),
    /// Back to the board that was open.
    End,
    /// The example stays, as a board like any other.
    Keep,
}

fn example() -> Option<Board> {
    // Boards are read from files.
    let name = format!("boardcraft-example-{}.bcraft", std::process::id());
    let file = std::env::temp_dir().join(name);
    std::fs::write(&file, EXAMPLE).ok()?;
    let board = blk::open(&file).ok();
    let _ = std::fs::remove_file(&file);
    board
}

impl App {
    pub fn start_tutorial(&mut self, ctx: &Context) {
        if let Some(tutorial) = &mut self.tutorial {
            tutorial.go(0);
            return;
        }
        let Some(board) = example() else {
            self.say(tl("The board could not be read."));
            return;
        };
        let camera = self.doc.view().camera;
        let keep = camera.map(|camera| (self.doc.editor.page_id(), camera));
        let board_before = self.doc.path.clone().map(|path| (path, keep));
        let panels = &self.panels;
        let before = Before {
            board: board_before,
            panels: [
                panels.layers,
                panels.legend,
                panels.pdfs,
                self.settings.sketch_layers,
            ],
        };
        self.show_board(ctx, board);
        self.doc.is_practice = true;
        self.panels.hints = false;
        self.panels.settings = false;
        self.panels.about = false;
        self.panels.news = false;
        self.assistant.is_open = false;
        self.tutorial = Some(Tutorial {
            step: 0,
            is_new: true,
            before,
            counts: None,
            is_done: false,
            glide: None,
            is_dim: true,
            size: vec2(CARD, 170.0),
            at: None,
            window: Vec2::ZERO,
        });
    }

    fn end_tutorial(&mut self, ctx: &Context, keeps_board: bool) {
        let Some(tutorial) = self.tutorial.take() else {
            return;
        };
        self.leave_step(ctx);
        self.restore_panels(&tutorial);
        self.doc.is_practice = false;
        if self.doc.path.is_some() {
            // The person saved it to keep it, so it is left like any other.
            if !keeps_board {
                let board = tutorial.before.board;
                self.leave_board(ctx, board.map_or(After::New, |(path, _)| After::Open(path)));
            }
            return;
        }
        // What was tried does not have to be saved, only what comes now.
        self.doc.write_sketches();
        self.doc.editor.mark_saved();
        if keeps_board {
            return;
        }
        self.show_board(ctx, self.settings.new_board());
        if let Some((path, keep)) = tutorial.before.board {
            self.opening = Some(Opening::start(path).keeping(keep));
        }
    }

    /// Another board is opened while the tutorial runs.
    pub fn drop_tutorial(&mut self) {
        if let Some(tutorial) = self.tutorial.take() {
            self.restore_panels(&tutorial);
        }
    }

    fn restore_panels(&mut self, tutorial: &Tutorial) {
        let [layers, legend, pdfs, sketch_layers] = tutorial.before.panels;
        self.panels.layers = layers;
        self.panels.legend = legend;
        self.panels.pdfs = pdfs;
        self.settings.sketch_layers = sketch_layers;
    }

    /// Puts down what the hand holds, before another step.
    fn leave_step(&mut self, ctx: &Context) {
        self.finish_naming();
        self.finish_writing(ctx);
        self.finish_crop(true);
        self.let_hand_go();
        self.drag = None;
        self.tool = Tool::Select;
        self.last_stamp = None;
        self.panels.bars.strip = None;
        if !self.doc.is_sketch() {
            self.doc.editor.select(Vec::new());
        }
    }

    fn counts(&mut self) -> Counts {
        let zoom = self.doc.view().camera.map_or(1.0, |camera| camera.zoom);
        let board = self.doc.editor.board();
        let of = |kind: &str| {
            board
                .items
                .values()
                .filter(|item| item.kind == kind)
                .count()
        };
        Counts {
            zoom,
            changes: self.doc.editor.revision(),
            drawings: of("draw"),
            groups: of("group"),
            stamps: of("stamp"),
            pins: board.items.values().filter(|item| item.is_pinned()).count(),
        }
    }

    fn titled(&self, name: &str) -> Option<i64> {
        let page = self.doc.editor.page_id();
        let mut items = self.doc.editor.board().items.values();
        let found = items.find(|item| {
            item.page == page && (item.text("title") == name || item.text("caption") == name)
        });
        Some(found?.id)
    }

    fn place_of(&self, ctx: &Context, spot: Spot) -> Option<Place> {
        let Spot::Element(name) = spot else {
            return marked(ctx, spot);
        };
        let bounds = self.doc.last_scene().bounds_of(self.titled(name)?)?;
        let place = self.sight?.rect(&bounds);
        // One that was moved away is not pointed at.
        self.canvas_area.intersects(place).then_some(place)
    }

    /// Shows the page and the part of it that a step is about.
    fn begin_step(&mut self, ctx: &Context, step: &Step) {
        self.leave_step(ctx);
        let Some(tutorial) = &self.tutorial else {
            return;
        };
        let [layers, legend, pdfs, _] = tutorial.before.panels;
        let wanted = [layers, legend, pdfs].map(|was_open| was_open || step.has_panels);
        let panels = &mut self.panels;
        let open = [&mut panels.layers, &mut panels.legend, &mut panels.pdfs];
        let mut is_other_size = false;
        for (is_open, wanted) in open.into_iter().zip(wanted) {
            is_other_size |= std::mem::replace(is_open, wanted) != wanted;
        }
        self.settings.sketch_layers = true;
        let page = step.page.min(self.doc.editor.board().pages.len() - 1);
        let is_other = self.doc.editor.page() != page;
        self.show_page(ctx, page);
        if is_other_size || is_other {
            // The next frame goes on, with the size and the pins as they are.
            ctx.request_repaint();
            return;
        }
        let mut glide = None;
        if !self.doc.is_sketch() {
            let scene = self.doc.scene(ctx);
            let named = step.view.iter().filter_map(|name| self.titled(name));
            let bounds = named
                .filter_map(|id| scene.bounds_of(id))
                .reduce(|all, next| all.union(next));
            let to = self.camera_of(bounds, ctx);
            let from = self.doc.view().camera;
            match from {
                Some(from) => glide = Some((from, to, ctx.input(|input| input.time))),
                None => self.doc.look_at(to),
            }
        }
        if let Some(tutorial) = &mut self.tutorial {
            tutorial.glide = glide;
            tutorial.is_new = false;
            tutorial.is_dim = !step.spots.is_empty();
        }
        ctx.request_repaint();
    }

    fn camera_of(&mut self, bounds: Option<Rect>, ctx: &Context) -> Camera {
        let area = self.canvas_area;
        let Some(bounds) = bounds else {
            return crate::document::everything(&self.doc.scene(ctx), area);
        };
        // Beside the pins and the card, and under the toolbar.
        let mut free = area;
        free.min.y += TOOLBAR;
        if let Some(pins) = marked(ctx, Spot::Pins).filter(|pins| pins.center().x > area.center().x)
        {
            free.max.x = pins.left();
        }
        if free.width() > 3.0 * CARD {
            free.min.x += CARD + 16.0;
        }
        if !free.is_positive() {
            free = area;
        }
        let mut camera = crate::document::showing(bounds, free);
        let aside = free.center() - area.center();
        camera.center.x -= f64::from(aside.x) / camera.zoom;
        camera.center.y -= f64::from(aside.y) / camera.zoom;
        camera
    }

    /// Follows the way to the place of a step. Whoever moves the board
    /// meanwhile goes first.
    fn glide(&mut self, ctx: &Context) {
        let Some(tutorial) = &mut self.tutorial else {
            return;
        };
        let Some((from, to, since)) = tutorial.glide else {
            return;
        };
        let is_moved = ctx
            .input(|input| input.pointer.any_pressed() || input.smooth_scroll_delta != Vec2::ZERO);
        let part = ((ctx.input(|input| input.time) - since) / GLIDE).clamp(0.0, 1.0);
        if part >= 1.0 || is_moved {
            tutorial.glide = None;
        }
        if is_moved {
            return;
        }
        let part = part * part * (3.0 - 2.0 * part);
        self.doc.look_at(between(from, to, part));
        ctx.request_repaint();
    }

    /// The card, over everything else in the window.
    pub fn tutorial_card(&mut self, ctx: &Context) {
        if self.tutorial.is_none() || self.is_waiting() {
            return;
        }
        let steps = steps();
        let at = self.tutorial.as_ref().map_or(0, |tutorial| tutorial.step);
        let step = &steps[at];
        if self
            .tutorial
            .as_ref()
            .is_some_and(|tutorial| tutorial.is_new)
        {
            self.begin_step(ctx, step);
            // What it points at is there in the next frame.
            return;
        }
        self.glide(ctx);
        let rings: Vec<Place> = step
            .spots
            .iter()
            .filter_map(|spot| self.place_of(ctx, *spot))
            .collect();
        let is_gliding = self.tutorial.as_ref().is_some_and(|t| t.glide.is_some());
        if !is_gliding {
            let now = self.counts();
            let before = self.tutorial.as_ref().and_then(|tutorial| tutorial.counts);
            let is_done = before.is_some_and(|before| {
                step.is_done
                    .is_some_and(|is_done| is_done(self, &before, &now))
            });
            if let Some(tutorial) = &mut self.tutorial {
                tutorial.counts.get_or_insert(now);
                tutorial.is_done |= is_done;
            }
        }
        let Some(tutorial) = &mut self.tutorial else {
            return;
        };
        let window = ctx.content_rect();
        if tutorial.window != window.size() {
            tutorial.window = window.size();
            tutorial.at = None;
        }
        let place = tutorial.at.unwrap_or_else(|| {
            let canvas = self.canvas_area;
            card_place(window, canvas, tutorial.size, &rings)
        });
        let card = Place::from_min_size(place, tutorial.size);
        let (pressed, over) = ctx.input(|input| {
            let at = input.pointer.interact_pos();
            (
                input.pointer.any_pressed(),
                at.is_some_and(|at| card.contains(at)),
            )
        });
        if (pressed && !over) || ctx.input(|input| input.smooth_scroll_delta != Vec2::ZERO) {
            tutorial.is_dim = false;
        }
        let dim = ctx.animate_bool_with_time(Id::unique("tutorial dim"), tutorial.is_dim, 0.25);
        let mut next = None;
        let shown = Area::new(Id::unique("tutorial"))
            .order(Order::Foreground)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(place)
            .constrain(false)
            .show(ctx, |ui| {
                paint_rings(ui, window, &rings, card, dim);
                theme::floating()
                    .inner_margin(egui::Margin::same(16))
                    .stroke(Stroke::new(1.5, theme::accent()))
                    .show(ui, |ui| {
                        ui.set_width(CARD - 32.0);
                        next = card_words(ui, &steps, at, tutorial.is_done);
                    });
            });
        let size = shown.response.rect.size();
        let is_settled = (size - tutorial.size).length() < 1.0;
        if is_settled && tutorial.glide.is_none() {
            tutorial.at = Some(place);
        } else {
            tutorial.size = size;
            ctx.request_repaint();
        }
        match next {
            Some(Move::To(step)) => tutorial.go(step),
            Some(Move::End) => self.end_tutorial(ctx, false),
            Some(Move::Keep) => self.end_tutorial(ctx, true),
            None => {}
        }
    }
}

impl Tutorial {
    pub fn go(&mut self, step: usize) {
        self.step = step;
        self.is_new = true;
        self.is_done = false;
        self.counts = None;
        self.at = None;
    }
}

/// Part of the way from one look at the board to another.
fn between(from: Camera, to: Camera, part: f64) -> Camera {
    let mix = |a: f64, b: f64| a + (b - a) * part;
    Camera {
        center: board_core::geom::Point::new(
            mix(from.center.x, to.center.x),
            mix(from.center.y, to.center.y),
        ),
        zoom: mix(from.zoom.ln(), to.zoom.ln()).exp(),
    }
}

/// Beside the first of the rings, and over as little of the others as can be.
fn card_place(window: Place, canvas: Place, size: Vec2, rings: &[Place]) -> Pos2 {
    let Some(first) = rings.first() else {
        return canvas.center() - size / 2.0;
    };
    let clamp = |at: Pos2| {
        let most = (window.max - size - Vec2::splat(12.0)).max(window.min);
        at.clamp(window.min + Vec2::splat(12.0).min(most - window.min), most)
    };
    let middle = first.center() - size / 2.0;
    let places = [
        pos2(first.center().x - 40.0, first.bottom() + GAP),
        pos2(middle.x, first.bottom() + GAP),
        pos2(first.right() + GAP, middle.y),
        pos2(first.left() - GAP - size.x, middle.y),
        pos2(middle.x, first.top() - GAP - size.y),
        canvas.right_bottom() - size - vec2(16.0, 24.0),
        pos2(canvas.left() + 16.0, canvas.bottom() - size.y - 24.0),
    ];
    let covered = |at: Pos2| -> f32 {
        let card = Place::from_min_size(at, size);
        let over = |ring: &Place| {
            let both = card.intersect(ring.expand(8.0));
            both.width().max(0.0) * both.height().max(0.0)
        };
        // Covering what it is about is worst.
        over(first) * 4.0 + rings[1..].iter().map(over).sum::<f32>()
    };
    let places = places.map(clamp);
    let mut best = places[0];
    for place in places {
        if covered(place) + 1.0 < covered(best) {
            best = place;
        }
    }
    best
}

/// The window without these parts of it.
fn around(window: Place, holes: &[Place]) -> Vec<Place> {
    let mut parts = vec![window];
    for hole in holes {
        parts = parts
            .into_iter()
            .flat_map(|part| {
                let cut = part.intersect(*hole);
                if !cut.is_positive() {
                    return vec![part];
                }
                let left = Place::from_min_max(part.min, pos2(cut.left(), part.bottom()));
                let right = Place::from_min_max(pos2(cut.right(), part.top()), part.max);
                let top = Place::from_min_max(pos2(cut.left(), part.top()), cut.right_top());
                let bottom =
                    Place::from_min_max(cut.left_bottom(), pos2(cut.right(), part.bottom()));
                [left, right, top, bottom]
                    .into_iter()
                    .filter(|part| part.is_positive())
                    .collect()
            })
            .collect();
    }
    parts
}

/// A ring around each, everything else darker, and an arrow to the first.
fn paint_rings(ui: &Ui, window: Place, rings: &[Place], card: Place, dim: f32) {
    let painter = ui.painter().with_clip_rect(window);
    // Buttons beside each other have one ring.
    let mut holes: Vec<Place> = Vec::new();
    for hole in rings.iter().map(|ring| ring.expand(6.0)) {
        match holes.last_mut().filter(|last| last.intersects(hole)) {
            Some(last) => *last = last.union(hole),
            None => holes.push(hole),
        }
    }
    if dim > 0.0 && !holes.is_empty() {
        for part in around(window, &holes) {
            painter.rect_filled(part, 0.0, theme::veil(0.4 * dim));
        }
    }
    let line = Stroke::new(2.5, theme::accent());
    for hole in &holes {
        painter.rect_stroke(*hole, 8.0, line, StrokeKind::Outside);
    }
    let Some(first) = holes.first() else {
        return;
    };
    let to = first.clamp(card.center());
    let from = card.clamp(to);
    let way = to - from;
    // From far away it would go over what the ring shows.
    if !(14.0..260.0).contains(&way.length()) || first.intersects(card) {
        return;
    }
    let along = way.normalized();
    let tip = to - along * 5.0;
    let neck = tip - along * 13.0;
    painter.line_segment([from, neck], line);
    let side = along.rot90() * 7.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, neck + side, neck - side],
        theme::accent(),
        Stroke::NONE,
    ));
}

fn card_words(ui: &mut Ui, steps: &[Step], at: usize, is_done: bool) -> Option<Move> {
    let step = &steps[at];
    let mut next = None;
    ui.horizontal(|ui| {
        let count = fill(
            "{step} of {count}",
            &[
                ("step", &(at + 1).to_string()),
                ("count", &steps.len().to_string()),
            ],
        );
        // All of them, to go straight to one.
        ui.menu_button(RichText::new(count).small().color(theme::faint()), |ui| {
            for (other, step) in steps.iter().enumerate() {
                let name = format!("{}. {}", other + 1, step.title);
                if ui.selectable_label(other == at, name).clicked() {
                    next = Some(Move::To(other));
                    ui.close();
                }
            }
        });
        if step.is_done.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if is_done {
                    let words = format!("✔ {}", tl("Well done"));
                    ui.label(RichText::new(words).color(theme::accent()).strong());
                } else {
                    ui.label(RichText::new(tl("Try it")).color(theme::faint()));
                }
            });
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(step.title).size(19.0).strong());
    ui.add_space(2.0);
    ui.label(with_key_names(step.words));
    ui.add_space(12.0);
    let main = |words: &str| Button::new(words).fill(theme::accent().gamma_multiply(0.6));
    let is_last = at + 1 == steps.len();
    let waits = step.is_done.is_some() && !is_done;
    let skip_all = RichText::new(tl("Skip the Tutorial")).color(theme::faint());
    // Beside the other buttons, or below them where a language has long words.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = [
        tl("Skip the Tutorial"),
        tl("Back"),
        if waits { tl("Skip") } else { tl("Next") },
    ];
    let wide: f32 = words
        .iter()
        .map(|words| {
            let words = (*words).to_owned();
            let text = ui
                .painter()
                .layout_no_wrap(words, font.clone(), theme::ink());
            text.size().x + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
        })
        .sum();
    let has_room = wide < ui.available_width();
    ui.horizontal(|ui| {
        if is_last {
            if ui.button(tl("Keep This Board")).clicked() {
                next = Some(Move::Keep);
            }
        } else if has_room && ui.add(Button::new(skip_all.clone()).frame(false)).clicked() {
            next = Some(Move::End);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if is_last {
                if ui.add(main(tl("Done"))).clicked() {
                    next = Some(Move::End);
                }
            } else {
                let button = if waits {
                    Button::new(tl("Skip"))
                } else {
                    main(tl("Next"))
                };
                if ui.add(button).clicked() {
                    next = Some(Move::To(at + 1));
                }
            }
            if at > 0 && ui.button(tl("Back")).clicked() {
                next = Some(Move::To(at - 1));
            }
        });
    });
    if !is_last && !has_room && ui.add(Button::new(skip_all).frame(false)).clicked() {
        next = Some(Move::End);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_has_all_that_the_steps_name() {
        let board = example().expect("the example can be read");
        for step in steps() {
            let page = board.pages[step.page].id;
            let of_spots = step.spots.iter().filter_map(|spot| match spot {
                Spot::Element(name) => Some(name),
                _ => None,
            });
            for name in step.view.iter().chain(of_spots) {
                let is_there = board.items.values().any(|item| {
                    item.page == page
                        && (item.text("title") == *name || item.text("caption") == *name)
                });
                assert!(is_there, "{name} on page {}", step.page);
            }
            let is_sketch = board.pages[step.page].sketch().is_some();
            let on_sketch = [Spot::Brushes, Spot::SketchLayers];
            assert_eq!(
                is_sketch,
                step.spots.iter().any(|spot| on_sketch.contains(spot))
            );
        }
    }

    #[test]
    fn the_card_is_in_the_window_and_not_over_what_it_points_at() {
        let window = Place::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
        let size = vec2(CARD, 180.0);
        for (x, y, width, height) in [
            (20.0, 70.0, 30.0, 30.0),
            (960.0, 70.0, 30.0, 30.0),
            (0.0, 100.0, 45.0, 600.0),
            (700.0, 60.0, 300.0, 640.0),
            (400.0, 640.0, 60.0, 50.0),
        ] {
            let ring = Place::from_min_size(pos2(x, y), vec2(width, height));
            let card = Place::from_min_size(card_place(window, window, size, &[ring]), size);
            assert!(window.contains_rect(card), "{card} for {ring}");
            assert!(!card.intersects(ring), "{card} is over {ring}");
        }
    }

    #[test]
    fn everything_but_the_holes_is_darker() {
        let window = Place::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let hole = |x: f32, y: f32| Place::from_min_size(pos2(x, y), vec2(20.0, 20.0));
        let size = |parts: &[Place]| parts.iter().map(|part| part.area()).sum::<f32>();
        assert_eq!(size(&around(window, &[hole(10.0, 10.0)])), 9600.0);
        let two = around(window, &[hole(10.0, 10.0), hole(20.0, 20.0)]);
        assert_eq!(size(&two), 9300.0);
    }
}
