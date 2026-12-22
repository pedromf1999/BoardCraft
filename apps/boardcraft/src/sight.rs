//! From the board to the window and back.

use board_core::geom::{Point, Rect};
use board_render::Camera;
use eframe::egui::{Pos2, Rect as Area, pos2};

/// What a camera sees in a part of the window.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub camera: Camera,
    pub area: Area,
}

impl Sight {
    /// The size of a screen pixel on the board.
    pub fn pixel(&self) -> f64 {
        1.0 / self.camera.zoom
    }

    pub fn board(&self, at: Pos2) -> Point {
        let middle = self.area.center();
        Point::new(
            self.camera.center.x + f64::from(at.x - middle.x) / self.camera.zoom,
            self.camera.center.y + f64::from(at.y - middle.y) / self.camera.zoom,
        )
    }

    /// Far outside the window the place is only roughly right, but still on
    /// the right side.
    pub fn screen(&self, at: Point) -> Pos2 {
        let middle = self.area.center();
        let near = |by: f64| (by * self.camera.zoom).clamp(-1e6, 1e6) as f32;
        pos2(
            middle.x + near(at.x - self.camera.center.x),
            middle.y + near(at.y - self.camera.center.y),
        )
    }

    pub fn rect(&self, rect: &Rect) -> Area {
        Area::from_two_pos(
            self.screen(Point::new(rect.left, rect.top)),
            self.screen(Point::new(rect.right, rect.bottom)),
        )
    }

    /// The part of the board in the window.
    pub fn visible(&self) -> Rect {
        let (from, to) = (self.board(self.area.min), self.board(self.area.max));
        Rect::new(from.x, from.y, to.x, to.y)
    }
}
