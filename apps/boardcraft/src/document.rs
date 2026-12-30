//! The open board: what is in it, what is seen of it, and its file.

use crate::language::tl;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use board_core::blk::{self, FileState, SaveError, SaveOptions};
use board_core::board::{Board, Color};
use board_core::edit::{Edit, Editor};
use board_core::geom::{Point, Rect};
use board_core::ops;
use board_core::pins::Room;
use board_core::scene::{Looks, Scene};
use board_render::{BoardPainter, Camera, FontMeasure};
use eframe::egui::{Context, Rect as Area};

pub struct Document {
    /// Tells this board from those open before it in the same window.
    pub number: u64,
    pub editor: Editor,
    /// The example of the tutorial: what is tried on it is not saved.
    pub is_practice: bool,
    pub path: Option<PathBuf>,
    /// The file as it was when it was last read or written.
    pub state: Option<FileState>,
    /// The next save also gives back the room of what is gone.
    pub to_compact: bool,
    pub painter: BoardPainter,
    views: HashMap<i64, View>,
    looks: Looks,
    /// What the Pins panel has for its notes.
    pub pins_room: Option<Room>,
    /// The element whose title or caption is being written: it has room for
    /// one, even without words.
    pub open_band: Option<i64>,
    /// The sketch pages that are open, the last one last.
    pub(crate) sketches: Vec<(i64, crate::sketching::Session)>,
    /// What is seen through clear notes.
    pub board_color: Color,
    scene: Arc<Scene>,
    /// What the scene was made from.
    seen: Option<Seen>,
}

/// What is seen of a page.
#[derive(Default)]
pub struct View {
    pub camera: Option<Camera>,
    pub zooming: Option<Zooming>,
    /// How far down the Pins panel was scrolled.
    pub pins_scroll: f32,
}

/// A zoom on its way.
pub struct Zooming {
    /// The screen point that stays still, from the middle of the window.
    pub at: Point,
    /// How much is left, as a natural logarithm.
    pub left: f64,
}

#[derive(PartialEq)]
struct Seen {
    revision: u64,
    page: i64,
    open_band: Option<i64>,
    board_color: Color,
    pins_room: Option<Room>,
}

impl Document {
    pub fn new(board: Board, painter: BoardPainter) -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        Self {
            number: COUNT.fetch_add(1, Ordering::Relaxed),
            is_practice: false,
            editor: Editor::new(board),
            path: None,
            state: None,
            to_compact: false,
            painter,
            views: HashMap::new(),
            looks: Looks::default(),
            pins_room: None,
            open_band: None,
            sketches: Vec::new(),
            board_color: board_core::scene::BOARD,
            scene: Arc::default(),
            seen: None,
        }
    }

    /// The page in view, ready to draw. It is made again only after a
    /// change.
    pub fn scene(&mut self, ctx: &Context) -> Arc<Scene> {
        let now = Seen {
            revision: self.editor.revision(),
            page: self.editor.page_id(),
            open_band: self.open_band,
            board_color: self.board_color,
            pins_room: self.pins_room,
        };
        if self.seen.as_ref() != Some(&now) {
            self.looks.open_band = self.open_band;
            self.looks.board = Some(self.board_color);
            self.looks.pins = self.pins_room;
            self.scene = Arc::new(Scene::build(
                self.editor.board(),
                self.editor.page_id(),
                &mut FontMeasure(ctx),
                &mut self.looks,
            ));
            self.seen = Some(now);
        }
        self.scene.clone()
    }

    /// The same, to hold on to while the board changes.
    pub fn drawn(&self) -> Arc<Scene> {
        self.scene.clone()
    }

    /// The page as it was last drawn.
    pub fn last_scene(&self) -> &Scene {
        &self.scene
    }

    pub fn view(&mut self) -> &mut View {
        self.views.entry(self.editor.page_id()).or_default()
    }

    pub fn camera(&mut self, ctx: &Context, area: Area) -> Camera {
        let scene = self.scene(ctx);
        *self
            .view()
            .camera
            .get_or_insert_with(|| everything(&scene, area))
    }

    /// Every page comes closer by this much, for when a point of the window
    /// becomes another size.
    pub fn zoom_views(&mut self, factor: f64) {
        for camera in self
            .views
            .values_mut()
            .filter_map(|view| view.camera.as_mut())
        {
            camera.zoom *= factor;
        }
        for (_, session) in &mut self.sketches {
            session.zoom_whole(factor);
        }
    }

    pub fn look_at(&mut self, camera: Camera) {
        let view = self.view();
        view.camera = Some(camera);
        view.zooming = None;
    }

    /// Changes the places or sizes of elements: lines that are fastened to
    /// them follow. `scene` is the board before.
    pub fn change_places<T>(
        &mut self,
        name: &'static str,
        scene: &Scene,
        change: impl FnOnce(&mut Edit<'_>) -> T,
    ) -> T {
        self.editor.change(name, |edit| {
            let result = change(edit);
            ops::carry_lines(edit, scene);
            result
        })
    }

    pub fn name(&self) -> String {
        match &self.path {
            Some(path) => file_name(path),
            None if self.is_practice => tl("Tutorial").to_owned(),
            None => tl("New Board").to_owned(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.path.is_none() && self.editor.board().items.is_empty()
    }

    /// Writes the board. `replace` is for a file that someone else changed.
    pub fn save(
        &mut self,
        path: &Path,
        replace: bool,
        thumbnail: Option<String>,
    ) -> Result<(), SaveError> {
        let page = self.editor.page();
        self.write_sketches();
        self.editor.finish();
        let mut board = self.editor.board().clone();
        board.current_page = page;
        let options = SaveOptions {
            source: self.path.clone(),
            replace,
            thumbnail,
            compact: self.to_compact,
        };
        let state = blk::save(path, &board, &options)?;
        self.path = Some(path.to_owned());
        self.state = Some(state);
        self.to_compact = false;
        self.editor.mark_saved();
        Ok(())
    }
}

pub fn everything(scene: &Scene, area: Area) -> Camera {
    let bounds = scene
        .bounds
        .unwrap_or(Rect::new(-400.0, -400.0, 400.0, 400.0));
    showing(bounds, area)
}

/// A look at a part of the board, with some room around it.
pub fn showing(bounds: Rect, area: Area) -> Camera {
    let mut camera = Camera::showing(bounds, area.width().into(), area.height().into());
    // One small element should not fill the window with its pixels.
    camera.zoom = camera.zoom.min(1e6);
    camera
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
