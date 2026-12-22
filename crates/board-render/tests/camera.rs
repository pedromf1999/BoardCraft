use board_core::geom::{Point, Rect};
use board_render::Camera;

/// The board point under a screen point.
fn under(camera: &Camera, at: Point) -> Point {
    Point::new(
        camera.center.x + at.x / camera.zoom,
        camera.center.y + at.y / camera.zoom,
    )
}

#[test]
fn zooming_keeps_the_board_still_under_the_mouse_however_far_away() {
    let mut camera = Camera {
        center: Point::new(4e9, -3e9),
        zoom: 1e-3,
    };
    let mouse = Point::new(320.0, -150.0);
    let before = under(&camera, mouse);
    for _ in 0..40 {
        camera.zoom_at(mouse, 1.25);
    }
    let after = under(&camera, mouse);
    // A twentieth of a point on the screen.
    assert!((after.x - before.x).abs() * camera.zoom < 0.05);
    assert!((after.y - before.y).abs() * camera.zoom < 0.05);
}

#[test]
fn seeing_everything_fits_the_longer_side() {
    let board = Rect::new(-1000.0, 0.0, 3000.0, 100.0);
    let camera = Camera::showing(board, 800.0, 600.0);
    assert_eq!(camera.center, Point::new(1000.0, 50.0));
    let width = board.width() * camera.zoom;
    assert!(width <= 800.0 && width > 700.0, "{width}");
}
