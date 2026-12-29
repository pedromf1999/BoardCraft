//! A small panel over the board that can be dragged anywhere on it, such as
//! the music player and the calculator.

use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};

/// Between the panel and the edges of the board.
const GAP: f32 = 12.0;

#[derive(Default)]
pub struct Floater {
    size: Vec2,
    /// From the mouse to the corner of the panel, while it is dragged.
    held: Option<Vec2>,
    dragged_to: Pos2,
}

impl Floater {
    /// Where the panel is now. `rests` is how far across and down it was
    /// put, or a corner of the board; there it goes beyond what is `taken`.
    /// `size` is how large it is about, before it was shown.
    pub fn place(&self, board: Rect, size: Vec2, rests: [f32; 2], taken: &[Option<Rect>]) -> Pos2 {
        let size = if self.size == Vec2::ZERO {
            size
        } else {
            self.size
        };
        if self.held.is_some() {
            within(board, size, self.dragged_to)
        } else if rests.iter().all(|part| [0.0, 1.0].contains(part)) {
            corner_place(board, size, rests, taken)
        } else {
            let room = (board.size() - size).max(Vec2::ZERO);
            board.min + room * Vec2::from(rests)
        }
    }

    /// It follows the mouse. Where it is let go is where it rests from then
    /// on.
    pub fn drag(&mut self, response: &egui::Response, at: Pos2, board: Rect) -> Option<[f32; 2]> {
        self.size = response.rect.size();
        let Some(mouse) = response
            .interact_pointer_pos()
            .filter(|_| response.dragged_by(egui::PointerButton::Primary))
        else {
            self.held.take()?;
            response.ctx.request_repaint();
            return Some(resting_place(board, response.rect));
        };
        // The drag starts a little after the press, where it was taken.
        let taken = response.ctx.input(|input| input.pointer.press_origin());
        let grab = at - taken.unwrap_or(mouse);
        let held = *self.held.get_or_insert(grab);
        self.dragged_to = mouse + held;
        None
    }
}

/// The left top corner of a panel when it rests in a corner of the
/// board: 0 for left and top, 1 for right and bottom. Where a bar is there
/// already, it goes beyond it, if there is room.
fn corner_place(board: Rect, size: Vec2, corner: [f32; 2], taken: &[Option<Rect>]) -> Pos2 {
    let along = |corner: f32, low: f32, high: f32, side: f32| {
        let at = if corner < 0.5 {
            low + GAP
        } else {
            high - GAP - side
        };
        at.max(low)
    };
    let at = pos2(
        along(corner[0], board.left(), board.right(), size.x),
        along(corner[1], board.top(), board.bottom(), size.y),
    );
    let mut place = Rect::from_min_size(at, size);
    // One may stand behind the other, so both are looked at twice.
    for bar in taken.iter().flatten().cycle().take(6) {
        if place.intersects(*bar) {
            let y = if corner[1] < 0.5 {
                bar.bottom() + GAP
            } else {
                bar.top() - GAP - size.y
            };
            place = Rect::from_min_size(pos2(at.x, y), size);
        }
    }
    if board.contains_rect(place) {
        place.min
    } else {
        at
    }
}

/// The closest left top corner with which all of it is on the board.
fn within(board: Rect, size: Vec2, at: Pos2) -> Pos2 {
    let room = (board.size() - size).max(Vec2::ZERO);
    board.min + (at - board.min).clamp(Vec2::ZERO, room)
}

/// Where the panel was put, as parts of the way across and down that it can
/// go, so that it stays on the board when the window gets another size.
/// Never exactly 0 or 1: those are the corners it starts from.
fn resting_place(board: Rect, panel: Rect) -> [f32; 2] {
    let room = (board.size() - panel.size()).max(vec2(1.0, 1.0));
    let part = (panel.min - board.min) / room;
    [part.x, part.y].map(|part| part.clamp(0.0001, 0.9999))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_rests_in_a_corner_and_never_starts_outside() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(320.0, 90.0);
        let free = [None, None];
        let place = |corner| corner_place(board, size, corner, &free);
        assert_eq!(place([0.0, 0.0]), pos2(12.0, 62.0));
        assert_eq!(place([1.0, 1.0]), pos2(668.0, 748.0));
        let narrow = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 60.0));
        assert_eq!(
            corner_place(narrow, size, [1.0, 1.0], &free),
            pos2(0.0, 0.0)
        );
    }

    #[test]
    fn the_panel_goes_beyond_the_bars_in_its_corner() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(320.0, 90.0);
        let bar = Rect::from_min_size(pos2(12.0, 62.0), vec2(500.0, 40.0));
        let pins = Rect::from_min_size(pos2(12.0, 110.0), vec2(150.0, 200.0));
        let place = |corner, taken: [Option<Rect>; 2]| corner_place(board, size, corner, &taken);
        assert_eq!(place([0.0, 0.0], [Some(bar), None]), pos2(12.0, 114.0));
        // The pins are where it would have gone next.
        assert_eq!(
            place([0.0, 0.0], [Some(bar), Some(pins)]),
            pos2(12.0, 322.0)
        );
        assert_eq!(place([1.0, 0.0], [Some(bar), None]), pos2(668.0, 62.0));
        let below = Rect::from_min_size(pos2(600.0, 800.0), vec2(388.0, 40.0));
        assert_eq!(place([1.0, 1.0], [Some(below), None]), pos2(668.0, 698.0));
        // Without room anywhere, it stays in the corner.
        let all = Some(board);
        assert_eq!(place([0.0, 0.0], [all, None]), pos2(12.0, 62.0));
    }

    #[test]
    fn the_panel_stays_where_it_is_put() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(300.0, 100.0);
        let put = |at| {
            let at = within(board, size, at);
            let place = resting_place(board, Rect::from_min_size(at, size));
            (at, board.min + (board.size() - size) * Vec2::from(place))
        };
        for at in [pos2(350.0, 400.0), pos2(3.0, 60.0), pos2(690.0, 749.0)] {
            let (dropped, rests) = put(at);
            assert_eq!(dropped, at);
            assert!(rests.distance(at) < 0.1, "{rests} {at}");
        }
        let (dropped, rests) = put(pos2(-80.0, 2000.0));
        assert_eq!(dropped, pos2(0.0, 750.0));
        assert!(rests.distance(dropped) < 0.2);
        // Larger than the board, it starts at its corner.
        assert_eq!(
            within(board, vec2(2000.0, 900.0), pos2(9.0, 90.0)),
            board.min
        );
    }
}
