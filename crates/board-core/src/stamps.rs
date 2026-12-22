//! The shapes of the stamps, drawn here so that they are the same on every
//! computer. Each has a dark edge, to be readable on any picture.

use crate::board::Color;
use crate::geom::Point;
use crate::scene::STAMP_SIZE;

/// What is around every stamp, so that it is seen on any picture.
pub const EDGE: Color = Color([24, 24, 24, 255]);

pub enum Shape {
    /// Without hollows.
    Fill(Vec<Point>, Color),
    /// With round ends.
    Line(Vec<Point>, f64, Color),
}

/// The kinds of stamps, in the order they are offered. The one with words
/// is `text`.
pub const STAMP_KINDS: [&str; 7] = [
    "question",
    "eye",
    "cross",
    "check",
    "warning",
    "hourglass",
    "text",
];

pub fn stamp_color(kind: &str) -> Color {
    match kind {
        "eye" => Color([72, 149, 239, 255]),
        "cross" => Color([232, 63, 63, 255]),
        "check" => Color([62, 190, 96, 255]),
        "warning" => Color([245, 140, 36, 255]),
        "hourglass" => Color([164, 104, 232, 255]),
        "text" => Color::WHITE,
        // One a newer version knows is a question to this one.
        _ => Color([250, 204, 34, 255]),
    }
}

/// The bottom one first, in the stamp's own units.
pub fn shapes(kind: &str) -> Vec<Shape> {
    let color = stamp_color(kind);
    let half = STAMP_SIZE / 2.0;
    let at = |x: f64, y: f64| Point::new(x * half, y * half);
    let circle = |x: f64, y: f64, r: f64| -> Vec<Point> {
        (0..=32)
            .map(|step| {
                let (sin, cos) = (f64::from(step) * std::f64::consts::TAU / 32.0).sin_cos();
                at(x + r * cos, y + r * sin)
            })
            .collect()
    };
    // Lines of the symbol, each drawn first wider in the dark colour.
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut thickness = 0.24;
    let mut fills: Vec<Vec<Point>> = Vec::new();
    let mut marks: Vec<Shape> = Vec::new();
    match kind {
        "eye" => {
            let lid = |down: f64| -> Vec<Point> {
                (0..=20)
                    .map(|step| {
                        let x = f64::from(step) / 10.0 - 1.0;
                        at(x * 0.84, down * 0.5 * (1.0 - x * x))
                    })
                    .collect()
            };
            let mut around = lid(-1.0);
            around.extend(lid(1.0).into_iter().rev().skip(1));
            lines.push(around);
            thickness = 0.17;
            fills.push(circle(0.0, 0.0, 0.25));
        }
        "cross" => {
            lines.push(vec![at(-0.6, -0.6), at(0.6, 0.6)]);
            lines.push(vec![at(0.6, -0.6), at(-0.6, 0.6)]);
            thickness = 0.3;
        }
        "check" => {
            lines.push(vec![at(-0.7, 0.05), at(-0.2, 0.55), at(0.7, -0.52)]);
            thickness = 0.3;
        }
        "warning" => {
            let triangle = vec![
                at(0.0, -0.68),
                at(0.76, 0.6),
                at(-0.76, 0.6),
                at(0.0, -0.68),
            ];
            fills.push(triangle.clone());
            lines.push(triangle);
            thickness = 0.2;
            marks.push(Shape::Line(
                vec![at(0.0, -0.2), at(0.0, 0.18)],
                0.15 * half,
                EDGE,
            ));
            marks.push(Shape::Fill(circle(0.0, 0.42, 0.09), EDGE));
        }
        "hourglass" => {
            fills.push(vec![at(-0.42, -0.66), at(0.42, -0.66), at(0.0, 0.02)]);
            fills.push(vec![at(0.0, -0.02), at(0.42, 0.66), at(-0.42, 0.66)]);
            lines.push(vec![
                at(-0.46, -0.7),
                at(0.46, -0.7),
                at(-0.46, 0.7),
                at(0.46, 0.7),
                at(-0.46, -0.7),
            ]);
            thickness = 0.18;
            marks.push(Shape::Fill(
                vec![at(-0.22, -0.4), at(0.22, -0.4), at(0.0, -0.08)],
                EDGE,
            ));
            marks.push(Shape::Fill(
                vec![at(0.0, 0.32), at(0.3, 0.58), at(-0.3, 0.58)],
                EDGE,
            ));
        }
        _ => {
            let mut hook: Vec<Point> = (0..=20)
                .map(|step| {
                    let turn = -170.0 + f64::from(step) * 11.5;
                    let (sin, cos) = turn.to_radians().sin_cos();
                    at(0.4 * cos, -0.32 + 0.4 * sin)
                })
                .collect();
            hook.push(at(0.0, 0.24));
            lines.push(hook);
            fills.push(circle(0.0, 0.66, 0.14));
        }
    }
    let width = thickness * half;
    let edge = 0.16 * half;
    let mut shapes = Vec::new();
    for line in &lines {
        shapes.push(Shape::Line(line.clone(), width + edge, EDGE));
    }
    for fill in &fills {
        // The dark edge of a filled shape is a line around it.
        let mut around = fill.clone();
        around.extend(fill.first().copied());
        shapes.push(Shape::Line(around, edge, EDGE));
    }
    shapes.extend(fills.into_iter().map(|fill| Shape::Fill(fill, color)));
    shapes.extend(
        lines
            .into_iter()
            .map(|line| Shape::Line(line, width, color)),
    );
    shapes.extend(marks);
    shapes
}
