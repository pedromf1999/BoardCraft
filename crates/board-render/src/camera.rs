//! Which part of the board the window shows.

use board_core::geom::{Point, Rect, Transform};

/// The closest zoom: one board unit is this many points on the screen.
const CLOSEST: f64 = 10_000.0;
/// The furthest zoom, far beyond the size of any real board.
const FURTHEST: f64 = 1e-15;
/// The space around the board when all of it is shown, as a part of the
/// window.
const FIT_MARGIN: f64 = 0.04;

/// Looks at the board from above. Positions on the screen are in points,
/// from the middle of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The board point in the middle of the window.
    pub center: Point,
    /// Screen points for each board unit.
    pub zoom: f64,
}

impl Camera {
    /// Shows all of `bounds` in a window of this size.
    pub fn showing(bounds: Rect, width: f64, height: f64) -> Self {
        let room = 1.0 - 2.0 * FIT_MARGIN;
        let zoom = (width * room / bounds.width().max(f64::MIN_POSITIVE))
            .min(height * room / bounds.height().max(f64::MIN_POSITIVE));
        Self {
            center: bounds.center(),
            zoom: zoom.clamp(FURTHEST, CLOSEST),
        }
    }

    /// Zooms so that the board stays still under `at`, a screen position.
    pub fn zoom_at(&mut self, at: Point, factor: f64) {
        let before = self.zoom;
        self.zoom = (before * factor).clamp(FURTHEST, CLOSEST);
        let shift = 1.0 / before - 1.0 / self.zoom;
        self.center.x += at.x * shift;
        self.center.y += at.y * shift;
    }

    /// Moves the board with the hand, by a distance on the screen.
    pub fn drag(&mut self, by: Point) {
        self.center.x -= by.x / self.zoom;
        self.center.y -= by.y / self.zoom;
    }

    /// From an element's own coordinates to the screen. The camera's place
    /// is taken off before anything becomes `f32`, so elements stay steady
    /// however far from the origin they are.
    pub fn to_screen(&self, to_board: &Transform) -> Transform {
        Transform {
            a: to_board.a * self.zoom,
            b: to_board.b * self.zoom,
            c: to_board.c * self.zoom,
            d: to_board.d * self.zoom,
            x0: (to_board.x0 - self.center.x) * self.zoom,
            y0: (to_board.y0 - self.center.y) * self.zoom,
        }
    }
}
