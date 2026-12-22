use board_core::geom::{Point, Transform};

fn assert_near(actual: Point, expected: (f64, f64)) {
    let near = (actual.x - expected.0).abs() < 1e-4 && (actual.y - expected.1).abs() < 1e-4;
    assert!(near, "{actual:?} is not {expected:?}");
}

/// The vectors measured in Blackboard: `docs/FILE-FORMAT.md` §3.2. The flip
/// and the stretch come after the rotation, which is easy to get wrong.
#[test]
fn elements_are_placed_as_blackboard_places_them() {
    let turned = Transform::of_element(Point::new(10.0, 20.0), 2.0, 90.0, -1.0, (1.0, 1.0));
    assert_near(turned.apply(Point::new(0.0, 0.0)), (10.0, 20.0));
    assert_near(turned.apply(Point::new(100.0, 0.0)), (10.0, 220.0));
    assert_near(turned.apply(Point::new(0.0, 100.0)), (210.0, 20.0));

    let stretched = Transform::of_element(Point::new(5.0, 7.0), 1.5, 30.0, -1.0, (2.0, 3.0));
    assert_near(stretched.apply(Point::new(10.0, 20.0)), (9.0192, 107.4423));
}

#[test]
fn chained_transforms_apply_the_inner_one_first_and_can_be_undone() {
    let inner = Transform::of_element(Point::new(3.0, -8.0), 0.5, 20.0, -1.0, (1.0, 2.0));
    let outer = Transform::of_element(Point::new(-40.0, 9.0), 3.0, 200.0, 1.0, (1.0, 1.0));
    let point = Point::new(12.0, 7.0);
    let on_board = inner.then(&outer).apply(point);
    let stepwise = outer.apply(inner.apply(point));
    assert_near(on_board, (stepwise.x, stepwise.y));
    let back = inner
        .then(&outer)
        .inverse()
        .expect("not flat")
        .apply(on_board);
    assert_near(back, (point.x, point.y));
}
