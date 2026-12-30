//! Sketch pages: the paper, its layers, and the tools that paint on them.

mod bars;
mod hand;
mod layers;
mod screen;

use std::sync::Arc;

use board_core::board::{Item, Page, Paper};
use board_core::geom::{Point, Rect, Transform};
use board_render::Camera;
use board_sketch::placed::Picture;
use board_sketch::sketch::Refusal;
use board_sketch::{Area, Sketch};
use eframe::egui::{self, Pos2, Sense};

pub use hand::Hand;

use crate::app::App;
use crate::canvas::color32;
use crate::clipboard::{Image, Pasted};
use crate::commands::Command;
use crate::document::{Document, showing};
use crate::language::{fill, tl};
use crate::sight::Sight;
use hand::Tool;
use screen::Screen;

/// How many sketches stay open. The others are read again from the board.
const MOST_OPEN: usize = 3;
/// How far one step turns the paper, in degrees.
const TURN: f64 = 15.0;

/// What new paper can be: its name, and its size in pixels.
pub const PAPERS: [(&str, [u32; 2]); 5] = [
    ("A4 Landscape", [3508, 2480]),
    ("A4 Portrait", [2480, 3508]),
    ("4K Screen", [3840, 2160]),
    ("Full HD Screen", [1920, 1080]),
    ("Square", [3000, 3000]),
];

/// A sketch that is open.
pub struct Session {
    pub sketch: Sketch,
    /// What of it is on the board.
    written: u64,
    /// How the paper lies in the view, in degrees.
    angle: f64,
    is_mirrored: bool,
    screen: Screen,
    /// The view of the whole paper, and the room it was made for. It goes
    /// with the window as long as nobody looks somewhere else.
    whole: Option<(Camera, Rect)>,
}

impl Session {
    fn new(sketch: Sketch) -> Self {
        Self {
            written: sketch.number(),
            sketch,
            angle: 0.0,
            is_mirrored: false,
            screen: Screen::default(),
            whole: None,
        }
    }

    /// Looks at the whole paper.
    fn see_all(&mut self, area: egui::Rect) -> Camera {
        let Paper { width, height, .. } = self.sketch.paper();
        let paper = Rect::new(0.0, 0.0, width.into(), height.into());
        let camera = showing(self.turned().bounds_of(&paper), area);
        self.whole = Some((camera, room(area)));
        camera
    }

    /// The view was made larger along with the interface: it still is the
    /// one that shows the whole paper, and fits it again.
    pub fn zoom_whole(&mut self, factor: f64) {
        if let Some((camera, _)) = &mut self.whole {
            camera.zoom *= factor;
        }
    }

    /// From the paper to how it lies in the view, around its middle.
    fn turned(&self) -> Transform {
        let Paper { width, height, .. } = self.sketch.paper();
        let (x, y) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        let side = if self.is_mirrored { -1.0 } else { 1.0 };
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let (a, b, c, d) = (cos * side, sin * side, -sin, cos);
        Transform {
            a,
            b,
            c,
            d,
            x0: x - (a * x + c * y),
            y0: y - (b * x + d * y),
        }
    }

    fn sheet(&self, sight: Sight) -> Sheet {
        let turned = self.turned();
        Sheet {
            sight,
            turned,
            back: turned.inverse().unwrap_or(Transform::IDENTITY),
        }
    }

    fn write(&mut self, page: i64, editor: &mut board_core::edit::Editor) {
        if self.sketch.number() == self.written {
            return;
        }
        let sketch = &mut self.sketch;
        editor.change_pages(|board| sketch.write(board, page));
        self.written = self.sketch.number();
    }
}

/// From the paper to the window and back.
#[derive(Clone, Copy)]
pub struct Sheet {
    sight: Sight,
    turned: Transform,
    back: Transform,
}

impl Sheet {
    pub fn screen(&self, at: Point) -> Pos2 {
        self.sight.screen(self.turned.apply(at))
    }

    pub fn paper(&self, at: Pos2) -> Point {
        self.back.apply(self.sight.board(at))
    }

    pub fn zoom(&self) -> f32 {
        self.sight.camera.zoom as f32
    }

    /// The part of the paper in the window.
    fn visible(&self) -> Area {
        let window = self.sight.visible();
        let seen = self.back.bounds_of(&window);
        let side = |at: f64| at.clamp(-1e6, 1e6) as i32;
        Area::new(
            side(seen.left.floor()),
            side(seen.top.floor()),
            side(seen.right.ceil()),
            side(seen.bottom.ceil()),
        )
    }
}

/// Whether the view still is the one that showed the whole paper, and the
/// window has another size since.
fn no_longer_fits(whole: Option<(Camera, Rect)>, now: Option<Camera>, area: egui::Rect) -> bool {
    whole.is_some_and(|(camera, own)| now == Some(camera) && own != room(area))
}

fn room(area: egui::Rect) -> Rect {
    let [left, top, right, bottom] =
        [area.left(), area.top(), area.right(), area.bottom()].map(f64::from);
    Rect::new(left, top, right, bottom)
}

impl Document {
    /// Whether the page in view is a sketch.
    pub fn is_sketch(&self) -> bool {
        self.editor.board().pages[self.editor.page()]
            .sketch()
            .is_some()
    }

    /// The sketch in view, which is read from the board the first time.
    pub fn session(&mut self) -> Option<&mut Session> {
        if !self.is_sketch() {
            return None;
        }
        let page = self.editor.page_id();
        let at = match self.sketches.iter().position(|(other, _)| *other == page) {
            Some(at) => at,
            None => {
                let sketch = Sketch::read(self.editor.board(), page)?;
                self.forget_sketches();
                self.sketches.push((page, Session::new(sketch)));
                self.sketches.len() - 1
            }
        };
        Some(&mut self.sketches[at].1)
    }

    /// The sketch in view, once it is open.
    pub fn sketch(&self) -> Option<&Session> {
        let page = self.editor.page_id();
        let mut all = self.sketches.iter();
        all.find(|(other, _)| *other == page && self.is_sketch())
            .map(|(_, session)| session)
    }

    /// Closes what was open for the longest time, and pages that are gone.
    fn forget_sketches(&mut self) {
        let board = self.editor.board();
        let pages: Vec<i64> = board.pages.iter().map(|page| page.id).collect();
        self.sketches.retain(|(page, _)| pages.contains(page));
        while self.sketches.len() >= MOST_OPEN {
            let (page, mut session) = self.sketches.remove(0);
            session.write(page, &mut self.editor);
        }
    }

    /// Puts what was painted on the board, where it is saved, shown to AI
    /// apps and exported from. A stroke that is being made is not in it.
    pub fn write_sketches(&mut self) {
        let board = self.editor.board();
        let pages: Vec<i64> = board.pages.iter().map(|page| page.id).collect();
        self.sketches.retain(|(page, _)| pages.contains(page));
        for (page, session) in &mut self.sketches {
            if !session.sketch.is_painting() {
                session.write(*page, &mut self.editor);
            }
        }
    }

    pub fn has_unsaved_changes(&self) -> bool {
        if self.is_practice && self.path.is_none() {
            return false;
        }
        self.editor.has_unsaved_changes()
            || self
                .sketches
                .iter()
                .any(|(_, session)| session.sketch.number() != session.written)
    }

    /// What `undo` and `redo` would do on this page.
    pub fn next_steps(&self) -> (Option<&'static str>, Option<&'static str>) {
        match self.sketch() {
            Some(session) => session.sketch.next_steps(),
            None => self.editor.next_steps(),
        }
    }
}

impl App {
    /// A page with paper to paint on.
    pub fn add_sketch(&mut self, [width, height]: [u32; 2]) {
        self.doc.editor.change_pages(|board| {
            let name = (1..)
                .map(|count| format!("Sketch {count}"))
                .find(|name| board.pages.iter().all(|page| page.name != *name));
            let mut page = Page::new(board.new_page_id(), &name.unwrap_or_default());
            page.set_sketch(Paper {
                width,
                height,
                color: [255; 3],
                is_clear: false,
            });
            board.pages.push(page);
        });
        let last = self.doc.editor.board().pages.len() - 1;
        self.forget_search();
        self.doc.editor.select(Vec::new());
        self.doc.editor.show_page(last);
    }

    /// The paper in the window, in place of the board.
    pub fn sketch_canvas(&mut self, ui: &mut egui::Ui) {
        let response = ui.allocate_response(ui.available_size(), Sense::click_and_drag());
        let area = response.rect;
        self.canvas_area = area;
        self.canvas_id = Some(response.id);
        self.pins.panel = None;
        self.pins.body = None;
        let Some(session) = self.doc.session() else {
            return;
        };
        let whole = session.whole;
        let now = self.doc.view().camera;
        if now.is_none() || (!self.hand.is_busy() && no_longer_fits(whole, now, area)) {
            self.see_whole_paper();
        }

        let has_two = self.two_fingers(ui, &response);
        self.look_around(ui, &response);
        if let Some(sheet) = self.sheet() {
            self.use_hand(ui, &response, &sheet, has_two);
        }
        // Looking around, or a key, may have moved it.
        let Some(sheet) = self.sheet() else {
            return;
        };
        self.sight = Some(sheet.sight);
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, color32(self.settings.canvas));
        if let Some(session) = self.doc.session() {
            session.screen.paint(&painter, &mut session.sketch, &sheet);
        }
        self.paint_hand(ui, &painter, &response, &sheet);
        self.sketch_menu(&response);
    }

    fn see_whole_paper(&mut self) {
        let area = self.canvas_area;
        if let Some(session) = self.doc.session() {
            let camera = session.see_all(area);
            self.doc.look_at(camera);
        }
    }

    fn sheet(&mut self) -> Option<Sheet> {
        let camera = self.doc.view().camera?;
        let area = self.canvas_area;
        Some(self.doc.session()?.sheet(Sight { camera, area }))
    }

    /// Everything of the paper has been drawn as it is.
    pub fn is_sketch_sharp(&self) -> bool {
        self.doc
            .sketch()
            .is_some_and(|session| session.screen.is_sharp())
    }

    /// The point of the paper in the middle of the window, or that of the
    /// paper when it is out of sight.
    fn middle_of_view(&mut self) -> Point {
        let at = self.canvas_area.center();
        let seen = self.sheet().map(|sheet| sheet.paper(at));
        let Some(session) = self.doc.session() else {
            return Point::default();
        };
        let Paper { width, height, .. } = session.sketch.paper();
        let (width, height) = (f64::from(width), f64::from(height));
        let is_on = |at: &Point| (0.0..=width).contains(&at.x) && (0.0..=height).contains(&at.y);
        seen.filter(is_on)
            .unwrap_or(Point::new(width / 2.0, height / 2.0))
    }

    /// Turns or mirrors how the paper lies, and leaves what is in the
    /// middle of the window there.
    pub(crate) fn turn_paper(&mut self, change: impl FnOnce(&mut f64, &mut bool)) {
        let Some(mut camera) = self.doc.view().camera else {
            return;
        };
        let Some(session) = self.doc.session() else {
            return;
        };
        let back = session.turned().inverse().unwrap_or(Transform::IDENTITY);
        let middle = back.apply(camera.center);
        change(&mut session.angle, &mut session.is_mirrored);
        session.angle = session.angle.rem_euclid(360.0);
        camera.center = session.turned().apply(middle);
        self.doc.look_at(camera);
    }

    /// Says why something was not done.
    fn refuse(&mut self, refusal: Refusal) {
        self.say(match refusal {
            Refusal::Hidden => tl("This layer is hidden."),
            Refusal::Locked => tl("This layer is locked."),
            Refusal::Nothing => tl("There is nothing here on this layer."),
        });
    }

    /// Does something to the sketch, and says so when it cannot be done.
    fn on_sketch(&mut self, act: impl FnOnce(&mut Sketch) -> Result<(), Refusal>) -> bool {
        self.finish_layer_name();
        let result = self.doc.session().map(|session| act(&mut session.sketch));
        match result {
            Some(Ok(())) => true,
            Some(Err(refusal)) => {
                self.refuse(refusal);
                false
            }
            None => false,
        }
    }

    /// Runs a command on a sketch page. `false` when it is the same there
    /// as on every page.
    pub fn run_on_sketch(&mut self, ctx: &egui::Context, command: Command) -> bool {
        if !crate::commands::is_on_sketches(command) {
            return true;
        }
        if let Some(tool) = Tool::of(command) {
            self.hand.take(tool);
            return true;
        }
        if self.hand.is_busy() {
            // The stroke that is being made comes first.
            self.let_hand_go();
        }
        let simple = |act: fn(&mut Sketch)| {
            move |sketch: &mut Sketch| {
                act(sketch);
                Ok(())
            }
        };
        match command {
            Command::Undo | Command::Redo => {
                let is_undo = command == Command::Undo;
                let Some(session) = self.doc.session() else {
                    return true;
                };
                let step = if is_undo {
                    session.sketch.undo()
                } else {
                    session.sketch.redo()
                };
                if let Some(name) = step {
                    self.after_undo(
                        name,
                        if is_undo {
                            tl("Undone")
                        } else {
                            tl("Done again")
                        },
                    );
                }
            }
            Command::Copy | Command::CopySketch => self.copy_sketch(),
            Command::CopyLayer => {
                self.copy_layer();
            }
            Command::Cut => {
                if self.copy_layer() {
                    self.on_sketch(|sketch| sketch.clear("Cut"));
                }
            }
            Command::Delete => {
                self.on_sketch(|sketch| sketch.clear("Delete"));
            }
            Command::SelectAll => {
                self.on_sketch(simple(Sketch::choose_all));
            }
            Command::SelectNone => {
                self.on_sketch(simple(|sketch| sketch.choose(None)));
            }
            Command::TurnChoice => {
                self.on_sketch(simple(Sketch::turn_choice));
            }
            Command::NewLayer => {
                self.on_sketch(simple(Sketch::add_layer));
            }
            Command::DuplicateLayer => {
                self.on_sketch(simple(Sketch::duplicate_layer));
            }
            Command::DeleteLayer => {
                self.on_sketch(simple(|sketch| {
                    sketch.delete_layer();
                }));
            }
            Command::MergeLayer => {
                self.on_sketch(simple(|sketch| {
                    sketch.merge_down();
                }));
            }
            Command::ToTop | Command::ToBottom => {
                let is_up = command == Command::ToTop;
                self.on_sketch(|sketch| {
                    let from = sketch.active();
                    let to = if is_up {
                        from + 1
                    } else {
                        from.saturating_sub(1)
                    };
                    sketch.move_layer(from, to);
                    sketch.end_step();
                    Ok(())
                });
            }
            Command::FlipHorizontal => {
                self.on_sketch(|sketch| sketch.turn("Flip", [true, false], 0.0));
            }
            Command::FlipVertical => {
                self.on_sketch(|sketch| sketch.turn("Flip", [false, true], 0.0));
            }
            Command::TurnLeft => {
                self.on_sketch(|sketch| sketch.turn("Turn", [false; 2], -90.0));
            }
            Command::TurnRight => {
                self.on_sketch(|sketch| sketch.turn("Turn", [false; 2], 90.0));
            }
            Command::ThinnerBrush => self.size_brush(false),
            Command::ThickerBrush => self.size_brush(true),
            Command::Mirror => self.hand.is_mirrored = !self.hand.is_mirrored,
            Command::LastTool => self.hand.take_last(),
            Command::TurnViewLeft => self.turn_paper(|angle, _| *angle -= TURN),
            Command::TurnViewRight => self.turn_paper(|angle, _| *angle += TURN),
            Command::FlipView => self.turn_paper(|angle, is_mirrored| {
                // Mirrored as it is seen now, however it is turned.
                *angle = -*angle;
                *is_mirrored = !*is_mirrored;
            }),
            Command::UprightView => self.turn_paper(|angle, is_mirrored| {
                *angle = 0.0;
                *is_mirrored = false;
            }),
            Command::SeeAll => self.see_whole_paper(),
            Command::Layers => self.switch(|settings| {
                settings.sketch_layers = !settings.sketch_layers;
            }),
            Command::Paste => self.paste_on_sketch(ctx),
            _ => return false,
        }
        ctx.request_repaint();
        true
    }

    /// The whole sketch as it is seen, or the part that is chosen, as a
    /// picture for any program.
    fn copy_sketch(&mut self) {
        let Some(session) = self.doc.session() else {
            return;
        };
        let is_part = session.sketch.choice().is_some();
        let ([width, height], pixels) = session.sketch.picture(true);
        self.clipboard.set_image(Image {
            width: width as usize,
            height: height as usize,
            pixels,
        });
        self.say(if is_part {
            tl("The selected part is copied. Paste it wherever you like.")
        } else {
            tl("The sketch is copied. Paste it wherever you like.")
        });
    }

    /// Only what is on the layer, as large as that is.
    fn copy_layer(&mut self) -> bool {
        let Some(session) = self.doc.session() else {
            return false;
        };
        let Some(([width, height], pixels)) = session.sketch.picture_of_layer() else {
            self.refuse(Refusal::Nothing);
            return false;
        };
        self.clipboard.set_image(Image {
            width: width as usize,
            height: height as usize,
            pixels,
        });
        self.say(tl("The layer is copied."));
        true
    }

    fn paste_on_sketch(&mut self, ctx: &egui::Context) {
        match self.clipboard.get() {
            Some(Pasted::Files(files)) => self.add_files(ctx, &files),
            Some(Pasted::Image(image)) => {
                let size = [image.width as u32, image.height as u32];
                match board_core::picture::as_png(&image.pixels, size) {
                    Some(file) => {
                        self.add_layers("Paste Picture", vec![(file.into(), String::new())]);
                    }
                    None => self.say(tl("This picture cannot be read.")),
                }
            }
            Some(Pasted::Elements(clip)) => {
                let pictures: Vec<(Arc<[u8]>, String)> = clip
                    .items()
                    .iter()
                    .filter_map(|item: &Item| {
                        Some((item.picture.clone()?, item.picture_name.clone()))
                    })
                    .collect();
                if pictures.is_empty() {
                    self.say(tl("Only pictures can be pasted on a sketch."));
                } else {
                    self.add_layers("Paste Picture", pictures);
                }
            }
            Some(Pasted::Html { .. } | Pasted::Text(_)) => {
                self.say(tl("Only pictures can be pasted on a sketch."));
            }
            None => self.say(tl("There is nothing to paste.")),
        }
    }

    /// Each picture on a layer of its own, ready to be moved and sized.
    /// Returns the names of those that could not be read.
    pub fn add_layers(
        &mut self,
        name: &'static str,
        pictures: Vec<(Arc<[u8]>, String)>,
    ) -> Vec<String> {
        self.finish_layer_name();
        let middle = self.middle_of_view();
        let mut unread = Vec::new();
        let mut has_new = false;
        for (file, own) in pictures {
            let Some(picture) = Picture::open(file, &own) else {
                unread.push(own);
                continue;
            };
            if let Some(session) = self.doc.session() {
                session.sketch.add_picture(name, picture, middle);
                has_new = true;
            }
        }
        if has_new {
            self.hand.take(Tool::Move);
            self.settings.sketch_layers = true;
        }
        unread
    }

    /// The sketch as a picture in a file.
    pub fn export_sketch(&mut self, file: &std::path::Path) {
        let Some(session) = self.doc.session() else {
            return;
        };
        let (size, pixels) = session.sketch.picture(false);
        let result = match board_core::picture::as_png(&pixels, size) {
            Some(bytes) => std::fs::write(file, bytes).map_err(|error| error.to_string()),
            None => Err(tl("This picture cannot be read.").to_owned()),
        };
        self.say(&match result {
            Ok(()) => fill(
                "Exported {name}.",
                &[("name", &crate::document::file_name(file))],
            ),
            Err(error) => fill("It could not be written: {error}", &[("error", &error)]),
        });
    }

    /// The right button of the mouse, or of the pen.
    fn sketch_menu(&mut self, response: &egui::Response) {
        if response.long_touched() {
            return;
        }
        let ctx = response.ctx.clone();
        let mut run = None;
        egui::Popup::context_menu(response).show(|ui| {
            ui.set_min_width(230.0);
            let lines: [&[Command]; 4] = [
                &[Command::CopySketch, Command::CopyLayer, Command::Paste],
                &[Command::SelectAll, Command::SelectNone, Command::TurnChoice],
                &[Command::NewLayer, Command::DuplicateLayer],
                &[Command::SeeAll, Command::FlipView, Command::UprightView],
            ];
            for (at, commands) in lines.into_iter().enumerate() {
                if at > 0 {
                    ui.separator();
                }
                for command in commands {
                    if self.menu_entry(ui, *command) {
                        run = Some(*command);
                    }
                }
            }
            if self.settings.hide_menu {
                ui.separator();
                if self.menu_entry(ui, Command::HideMenu) {
                    run = Some(Command::HideMenu);
                }
            }
        });
        if let Some(command) = run {
            self.run(&ctx, command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect as Area, pos2};

    #[test]
    fn the_paper_fits_again_when_the_window_or_the_interface_changes_size() {
        let mut session = Session::new(Sketch::new(Paper {
            width: 3508,
            height: 2480,
            color: [255; 3],
            is_clear: false,
        }));
        let small = Area::from_min_max(pos2(0.0, 0.0), pos2(500.0, 400.0));
        let large = Area::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 800.0));
        let camera = session.see_all(small);
        assert!(!no_longer_fits(session.whole, Some(camera), small));
        assert!(no_longer_fits(session.whole, Some(camera), large));

        // The interface became larger, and every view with it.
        let mut larger = camera;
        larger.zoom *= 1.25;
        session.zoom_whole(1.25);
        assert!(no_longer_fits(session.whole, Some(larger), large));

        // The user looked closer: that stays as it is.
        larger.zoom *= 2.0;
        assert!(!no_longer_fits(session.whole, Some(larger), large));
    }
}
