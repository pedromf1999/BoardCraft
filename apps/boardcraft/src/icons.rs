//! The pictures on the buttons. They are drawn here, from a few lines each
//! on a square of 24 by 24, so they are sharp at any size.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy)]
enum Part {
    /// A line through these points.
    Line(&'static [(f32, f32)]),
    /// A shape's outline.
    Outline(&'static [(f32, f32)]),
    Fill(&'static [(f32, f32)]),
    /// A circle: its middle and radius.
    Ring(f32, f32, f32),
    Disc(f32, f32, f32),
    /// A box with round corners: left, top, right, bottom, radius.
    Frame(f32, f32, f32, f32, f32),
    /// Part of a circle: middle, radius, from and to in quarter turns,
    /// clockwise from the right.
    Arc(f32, f32, f32, f32, f32),
    /// Fainter than the rest.
    Faint(&'static [(f32, f32)]),
}

use Part::{Arc, Disc, Faint, Fill, Frame, Line, Outline, Ring};

macro_rules! icons {
    ($($name:ident: [$($part:expr),* $(,)?];)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            fn parts(self) -> &'static [Part] {
                match self { $(Self::$name => &[$($part),*]),* }
            }
        }
    };
}

icons! {
    Select: [Outline(&[(6.0, 4.0), (6.0, 18.5), (10.0, 14.8), (12.8, 20.5), (15.2, 19.3), (12.5, 13.8), (18.0, 13.4)])];
    Picture: [Frame(3.5, 5.0, 20.5, 19.0, 2.0), Ring(8.5, 9.8, 1.6), Line(&[(4.0, 17.5), (10.0, 13.0), (13.5, 15.8), (17.0, 12.0), (20.5, 15.5)])];
    EditText: [Line(&[(5.5, 8.5), (5.5, 5.5), (18.5, 5.5), (18.5, 8.5)]), Line(&[(12.0, 5.5), (12.0, 18.5)]), Line(&[(9.0, 18.5), (15.0, 18.5)])];
    Note: [Frame(4.0, 4.0, 20.0, 20.0, 2.5), Line(&[(8.0, 9.0), (16.0, 9.0)]), Line(&[(12.0, 9.0), (12.0, 16.0)])];
    Tasks: [Ring(6.0, 7.0, 2.4), Line(&[(11.5, 7.0), (20.0, 7.0)]), Ring(6.0, 16.5, 2.4), Line(&[(4.9, 16.5), (5.8, 17.4), (7.3, 15.5)]), Line(&[(11.5, 16.5), (20.0, 16.5)])];
    Table: [Frame(3.5, 5.0, 20.5, 19.0, 1.5), Line(&[(3.5, 9.8), (20.5, 9.8)]), Line(&[(3.5, 14.4), (20.5, 14.4)]), Line(&[(11.0, 5.0), (11.0, 19.0)])];
    AddRow: [Outline(&[(4.0, 5.0), (20.0, 5.0), (20.0, 11.0), (4.0, 11.0)]), Line(&[(12.0, 5.0), (12.0, 11.0)]), Line(&[(12.0, 14.0), (12.0, 21.0)]), Line(&[(8.5, 17.5), (15.5, 17.5)])];
    AddColumn: [Outline(&[(5.0, 4.0), (11.0, 4.0), (11.0, 20.0), (5.0, 20.0)]), Line(&[(5.0, 12.0), (11.0, 12.0)]), Line(&[(14.0, 12.0), (21.0, 12.0)]), Line(&[(17.5, 8.5), (17.5, 15.5)])];
    Draw: [Line(&[(4.0, 17.0), (6.0, 11.5), (9.0, 9.0), (10.5, 11.0), (9.5, 14.5), (11.5, 16.0), (15.0, 12.5), (17.5, 8.5), (20.0, 6.0)])];
    Line: [Line(&[(5.0, 19.0), (19.0, 5.0)])];
    Curve: [Line(&[(4.0, 17.0), (6.0, 11.0), (9.0, 8.0), (12.0, 10.0), (14.0, 14.0), (17.0, 14.5), (20.0, 7.0)]), Disc(4.0, 17.0, 1.6), Disc(20.0, 7.0, 1.6)];
    Arrow: [Line(&[(5.0, 19.0), (18.5, 5.5)]), Line(&[(10.5, 5.0), (19.0, 5.0), (19.0, 13.5)])];
    CurvedArrow: [Line(&[(5.0, 19.0), (5.4, 14.5), (7.5, 10.5), (11.5, 8.5), (18.5, 8.5)]), Line(&[(14.0, 4.0), (19.0, 8.5), (14.0, 13.0)])];
    FillColor: [Fill(&[(6.0, 4.0), (18.0, 4.0), (18.0, 15.0), (6.0, 15.0)])];
    OutlineColor: [Outline(&[(6.5, 4.5), (17.5, 4.5), (17.5, 14.5), (6.5, 14.5)])];
    Circle: [Ring(12.0, 12.0, 7.5)];
    Square: [Outline(&[(5.0, 5.0), (19.0, 5.0), (19.0, 19.0), (5.0, 19.0)])];
    Triangle: [Outline(&[(12.0, 5.0), (20.0, 18.5), (4.0, 18.5)])];
    Pentagon: [Outline(&[(12.0, 4.5), (19.8, 10.2), (16.8, 19.3), (7.2, 19.3), (4.2, 10.2)])];
    Hexagon: [Outline(&[(12.0, 4.0), (18.9, 8.0), (18.9, 16.0), (12.0, 20.0), (5.1, 16.0), (5.1, 8.0)])];
    Stamp: [Line(&[(5.0, 20.0), (19.0, 20.0)]), Outline(&[(5.5, 16.5), (5.5, 13.5), (10.3, 13.0), (10.6, 10.0), (13.4, 10.0), (13.7, 13.0), (18.5, 13.5), (18.5, 16.5)]), Ring(12.0, 6.8, 3.2)];
    Grid: [Faint(&[(4.0, 8.0), (20.0, 8.0)]), Faint(&[(4.0, 16.0), (20.0, 16.0)]), Faint(&[(8.0, 4.0), (8.0, 20.0)]), Faint(&[(16.0, 4.0), (16.0, 20.0)]), Disc(8.0, 8.0, 1.7), Disc(16.0, 8.0, 1.7), Disc(8.0, 16.0, 1.7), Disc(16.0, 16.0, 1.7)];
    Snap: [Arc(12.0, 12.5, 7.2, 0.0, 2.0), Arc(12.0, 12.5, 2.8, 0.0, 2.0), Line(&[(4.8, 12.5), (4.8, 4.5), (9.2, 4.5), (9.2, 12.5)]), Line(&[(14.8, 12.5), (14.8, 4.5), (19.2, 4.5), (19.2, 12.5)]), Line(&[(4.8, 8.5), (9.2, 8.5)]), Line(&[(14.8, 8.5), (19.2, 8.5)])];
    Reading: [Line(&[(2.8, 18.5), (7.4, 5.5), (8.6, 5.5), (13.2, 18.5)]), Line(&[(4.0, 18.5), (8.0, 7.2), (12.0, 18.5)]), Line(&[(5.0, 14.2), (11.0, 14.2)]), Line(&[(5.0, 13.4), (11.0, 13.4)]), Ring(17.3, 15.2, 3.2), Line(&[(20.7, 11.5), (20.7, 18.5)])];
    Search: [Ring(10.5, 10.5, 5.5), Line(&[(14.6, 14.6), (19.5, 19.5)])];
    Layers: [Outline(&[(12.0, 4.5), (20.0, 9.0), (12.0, 13.5), (4.0, 9.0)]), Line(&[(4.0, 13.5), (12.0, 18.0), (20.0, 13.5)])];
    Legend: [Disc(6.0, 7.0, 2.0), Disc(6.0, 12.0, 2.0), Disc(6.0, 17.0, 2.0), Line(&[(11.0, 7.0), (20.0, 7.0)]), Line(&[(11.0, 12.0), (18.0, 12.0)]), Line(&[(11.0, 17.0), (19.0, 17.0)])];
    Calculator: [Frame(5.0, 3.5, 19.0, 20.5, 2.0), Line(&[(8.5, 8.0), (15.5, 8.0)]), Disc(8.7, 12.6, 1.05), Disc(12.0, 12.6, 1.05), Disc(15.3, 12.6, 1.05), Disc(8.7, 16.6, 1.05), Disc(12.0, 16.6, 1.05), Disc(15.3, 16.6, 1.05)];
    SaveFile: [Line(&[(12.0, 4.0), (12.0, 14.5)]), Line(&[(7.5, 10.2), (12.0, 14.7), (16.5, 10.2)]), Line(&[(4.5, 15.5), (4.5, 19.5), (19.5, 19.5), (19.5, 15.5)])];
    Copy: [Frame(8.5, 8.5, 19.5, 19.5, 2.0), Line(&[(15.5, 8.0), (15.5, 6.0), (14.5, 5.0), (6.0, 5.0), (5.0, 6.0), (5.0, 14.5), (6.0, 15.5), (8.0, 15.5)])];
    Music: [Disc(7.5, 17.5, 2.6), Disc(17.0, 15.5, 2.6), Line(&[(9.4, 17.0), (9.4, 6.5), (18.9, 4.5), (18.9, 15.0)]), Line(&[(9.4, 9.8), (18.9, 7.8)])];
    Assistant: [Line(&[(9.0, 17.0), (6.0, 20.0), (6.0, 17.0), (5.0, 17.0), (3.8, 15.8), (3.8, 5.7), (5.0, 4.5), (19.0, 4.5), (20.2, 5.7), (20.2, 15.8), (19.0, 17.0), (9.0, 17.0)]), Outline(&[(12.0, 6.5), (13.1, 9.6), (16.2, 10.7), (13.1, 11.8), (12.0, 14.9), (10.9, 11.8), (7.8, 10.7), (10.9, 9.6)])];
    Play: [Fill(&[(8.0, 5.0), (19.0, 12.0), (8.0, 19.0)])];
    Pause: [Fill(&[(7.0, 5.5), (10.5, 5.5), (10.5, 18.5), (7.0, 18.5)]), Fill(&[(13.5, 5.5), (17.0, 5.5), (17.0, 18.5), (13.5, 18.5)])];
    NextSong: [Fill(&[(6.0, 6.5), (15.0, 12.0), (6.0, 17.5)]), Fill(&[(15.8, 6.5), (18.0, 6.5), (18.0, 17.5), (15.8, 17.5)])];
    PreviousSong: [Fill(&[(18.0, 6.5), (18.0, 17.5), (9.0, 12.0)]), Fill(&[(6.0, 6.5), (8.2, 6.5), (8.2, 17.5), (6.0, 17.5)])];
    Undo: [Line(&[(8.0, 5.0), (4.0, 9.0), (8.0, 13.0)]), Line(&[(4.0, 9.0), (14.0, 9.0)]), Arc(14.0, 13.75, 4.75, 3.0, 5.0), Line(&[(14.0, 18.5), (9.0, 18.5)])];
    Redo: [Line(&[(16.0, 5.0), (20.0, 9.0), (16.0, 13.0)]), Line(&[(20.0, 9.0), (10.0, 9.0)]), Arc(10.0, 13.75, 4.75, 1.0, 3.0), Line(&[(10.0, 18.5), (15.0, 18.5)])];
    Bold: [Line(&[(8.0, 5.0), (8.0, 19.0)]), Line(&[(8.0, 5.0), (12.5, 5.0)]), Arc(12.5, 8.3, 3.3, 3.0, 5.0), Line(&[(8.0, 11.6), (13.3, 11.6)]), Arc(13.3, 15.3, 3.7, 3.0, 5.0), Line(&[(8.0, 19.0), (13.3, 19.0)]), Line(&[(9.2, 5.0), (9.2, 19.0)])];
    Italic: [Line(&[(10.0, 5.0), (17.0, 5.0)]), Line(&[(7.0, 19.0), (14.0, 19.0)]), Line(&[(13.5, 5.0), (10.5, 19.0)])];
    Underline: [Line(&[(7.5, 4.5), (7.5, 11.0)]), Arc(12.0, 11.0, 4.5, 0.0, 2.0), Line(&[(16.5, 11.0), (16.5, 4.5)]), Line(&[(6.0, 19.5), (18.0, 19.5)])];
    Strike: [Line(&[(4.5, 12.0), (19.5, 12.0)]), Arc(12.0, 8.5, 3.6, 1.4, 3.8), Arc(12.0, 15.6, 3.6, -0.6, 1.8)];
    Larger: [Line(&[(3.5, 18.5), (9.0, 5.0), (14.5, 18.5)]), Line(&[(5.4, 14.0), (12.6, 14.0)]), Line(&[(18.5, 6.0), (18.5, 12.0)]), Line(&[(15.5, 9.0), (21.5, 9.0)])];
    Smaller: [Line(&[(5.0, 18.5), (9.5, 7.5), (14.0, 18.5)]), Line(&[(6.6, 14.6), (12.4, 14.6)]), Line(&[(15.5, 9.0), (21.5, 9.0)])];
    AlignLeft: [Line(&[(4.0, 6.0), (20.0, 6.0)]), Line(&[(4.0, 12.0), (14.0, 12.0)]), Line(&[(4.0, 18.0), (17.0, 18.0)])];
    AlignCenter: [Line(&[(4.0, 6.0), (20.0, 6.0)]), Line(&[(7.0, 12.0), (17.0, 12.0)]), Line(&[(5.5, 18.0), (18.5, 18.0)])];
    AlignRight: [Line(&[(4.0, 6.0), (20.0, 6.0)]), Line(&[(10.0, 12.0), (20.0, 12.0)]), Line(&[(7.0, 18.0), (20.0, 18.0)])];
    List: [Disc(5.5, 6.5, 1.5), Disc(5.5, 12.0, 1.5), Disc(5.5, 17.5, 1.5), Line(&[(10.0, 6.5), (20.0, 6.5)]), Line(&[(10.0, 12.0), (20.0, 12.0)]), Line(&[(10.0, 17.5), (20.0, 17.5)])];
    Numbers: [Line(&[(4.5, 6.0), (6.3, 4.6), (6.3, 10.2)]), Line(&[(4.3, 15.0), (6.0, 13.8), (7.4, 15.0), (4.4, 19.2), (7.6, 19.2)]), Line(&[(11.0, 7.5), (20.0, 7.5)]), Line(&[(11.0, 16.8), (20.0, 16.8)])];
    SpaceOut: [Line(&[(10.5, 5.0), (20.0, 5.0)]), Line(&[(10.5, 12.0), (20.0, 12.0)]), Line(&[(10.5, 19.0), (20.0, 19.0)]), Line(&[(5.5, 5.0), (5.5, 19.0)]), Line(&[(3.3, 7.3), (5.5, 5.0), (7.7, 7.3)]), Line(&[(3.3, 16.7), (5.5, 19.0), (7.7, 16.7)])];
    Title: [Frame(3.5, 4.5, 20.5, 19.5, 2.0), Fill(&[(4.5, 5.5), (19.5, 5.5), (19.5, 10.0), (4.5, 10.0)]), Line(&[(7.5, 14.5), (16.5, 14.5)])];
    Pin: [Outline(&[(9.0, 4.0), (15.0, 4.0), (14.2, 10.0), (17.5, 13.5), (6.5, 13.5), (9.8, 10.0)]), Line(&[(12.0, 13.5), (12.0, 20.5)])];
    Link: [Line(&[(10.0, 14.0), (14.0, 10.0)]), Line(&[(11.0, 7.5), (13.5, 5.0), (16.2, 4.6), (18.8, 6.2), (19.4, 9.0), (18.5, 11.0), (16.2, 13.2)]), Line(&[(13.0, 16.5), (10.5, 19.0), (7.8, 19.4), (5.2, 17.8), (4.6, 15.0), (5.5, 13.0), (7.8, 10.8)])];
    Card: [Frame(3.0, 6.5, 21.0, 17.5, 1.5), Fill(&[(4.0, 7.5), (10.5, 7.5), (10.5, 16.5), (4.0, 16.5)]), Line(&[(13.0, 10.5), (18.5, 10.5)]), Line(&[(13.0, 13.8), (17.0, 13.8)])];
    Crop: [Line(&[(7.0, 3.5), (7.0, 17.0), (20.5, 17.0)]), Line(&[(3.5, 7.0), (17.0, 7.0), (17.0, 20.5)])];
    Gray: [Ring(12.0, 12.0, 7.5), Fill(&[(12.0, 4.5), (15.8, 5.5), (18.5, 8.3), (19.5, 12.0), (18.5, 15.7), (15.8, 18.5), (12.0, 19.5)])];
    FlipHorizontal: [Faint(&[(12.0, 3.5), (12.0, 20.5)]), Outline(&[(9.5, 6.0), (9.5, 18.0), (3.5, 18.0)]), Fill(&[(14.5, 6.0), (14.5, 18.0), (20.5, 18.0)])];
    FlipVertical: [Faint(&[(3.5, 12.0), (20.5, 12.0)]), Outline(&[(6.0, 9.5), (18.0, 9.5), (18.0, 3.5)]), Fill(&[(6.0, 14.5), (18.0, 14.5), (18.0, 20.5)])];
    Caption: [Frame(3.5, 4.5, 20.5, 19.5, 2.0), Fill(&[(4.5, 14.5), (19.5, 14.5), (19.5, 18.5), (4.5, 18.5)])];
    Group: [Frame(3.5, 3.5, 20.5, 20.5, 2.5), Fill(&[(7.0, 7.0), (12.5, 7.0), (12.5, 12.0), (7.0, 12.0)]), Outline(&[(11.0, 13.8), (17.0, 13.8), (17.0, 17.5), (11.0, 17.5)])];
    Ungroup: [Faint(&[(3.5, 8.0), (3.5, 3.5), (8.0, 3.5)]), Faint(&[(16.0, 20.5), (20.5, 20.5), (20.5, 16.0)]), Outline(&[(6.0, 6.0), (12.5, 6.0), (12.5, 11.5), (6.0, 11.5)]), Outline(&[(11.5, 14.0), (18.0, 14.0), (18.0, 18.5), (11.5, 18.5)])];
    Lock: [Frame(5.5, 10.5, 18.5, 20.0, 2.0), Arc(12.0, 8.0, 3.8, 2.0, 4.0), Line(&[(8.2, 8.0), (8.2, 10.5)]), Line(&[(15.8, 8.0), (15.8, 10.5)]), Disc(12.0, 15.2, 1.4)];
    Unlock: [Frame(5.5, 10.5, 18.5, 20.0, 2.0), Arc(12.0, 7.0, 3.8, 2.0, 3.8), Line(&[(8.2, 7.0), (8.2, 10.5)]), Disc(12.0, 15.2, 1.4)];
    Arrange: [Frame(3.5, 4.0, 11.0, 12.5, 1.0), Frame(13.5, 4.0, 20.5, 8.5, 1.0), Frame(13.5, 11.0, 20.5, 20.0, 1.0), Frame(3.5, 15.0, 11.0, 20.0, 1.0)];
    Previous: [Line(&[(14.5, 5.5), (8.0, 12.0), (14.5, 18.5)])];
    Next: [Line(&[(9.5, 5.5), (16.0, 12.0), (9.5, 18.5)])];
    Close: [Line(&[(6.0, 6.0), (18.0, 18.0)]), Line(&[(18.0, 6.0), (6.0, 18.0)])];
    Minimize: [Line(&[(6.0, 12.0), (18.0, 12.0)])];
    Plus: [Line(&[(12.0, 5.5), (12.0, 18.5)]), Line(&[(5.5, 12.0), (18.5, 12.0)])];
    Delete: [Line(&[(4.5, 7.0), (19.5, 7.0)]), Line(&[(9.0, 7.0), (9.5, 4.0), (14.5, 4.0), (15.0, 7.0)]), Outline(&[(6.3, 7.0), (7.3, 20.0), (16.7, 20.0), (17.7, 7.0)]), Line(&[(10.0, 10.5), (10.3, 16.5)]), Line(&[(14.0, 10.5), (13.7, 16.5)])];
    Ink: [Line(&[(6.5, 16.0), (12.0, 4.0), (17.5, 16.0)]), Line(&[(8.4, 12.0), (15.6, 12.0)])];
    Highlight: [Outline(&[(8.0, 13.0), (15.5, 4.5), (19.5, 8.0), (12.0, 16.5)]), Fill(&[(8.0, 13.0), (12.0, 16.5), (9.5, 17.5), (6.5, 17.0)])];
}

pub fn draw(icon: Icon, painter: &Painter, area: Rect, color: Color32) {
    let scale = area.width().min(area.height()) / 24.0;
    let corner = area.center() - vec2(12.0, 12.0) * scale;
    let at = |x: f32, y: f32| -> Pos2 { corner + vec2(x, y) * scale };
    let points =
        |points: &[(f32, f32)]| -> Vec<Pos2> { points.iter().map(|(x, y)| at(*x, *y)).collect() };
    let stroke = Stroke::new((1.5 * scale).max(1.0), color);
    let round = |line: &[Pos2]| {
        // Round ends and corners.
        for point in line {
            painter.circle_filled(*point, stroke.width / 2.0, color);
        }
    };
    for part in icon.parts() {
        match *part {
            Line(line) => {
                let line = points(line);
                round(&line);
                painter.add(Shape::line(line, stroke));
            }
            Faint(line) => {
                let stroke = Stroke::new(stroke.width, color.gamma_multiply(0.45));
                painter.add(Shape::line(points(line), stroke));
            }
            Outline(shape) => {
                painter.add(Shape::closed_line(points(shape), stroke));
            }
            Fill(shape) => {
                painter.add(Shape::convex_polygon(points(shape), color, Stroke::NONE));
            }
            Ring(x, y, radius) => {
                painter.circle_stroke(at(x, y), radius * scale, stroke);
            }
            Disc(x, y, radius) => {
                painter.circle_filled(at(x, y), radius * scale, color);
            }
            Frame(left, top, right, bottom, radius) => {
                let frame = Rect::from_two_pos(at(left, top), at(right, bottom));
                painter.rect_stroke(frame, radius * scale, stroke, StrokeKind::Middle);
            }
            Arc(x, y, radius, from, to) => {
                let line: Vec<Pos2> = (0..=16)
                    .map(|step| {
                        let turn = from + (to - from) * step as f32 / 16.0;
                        let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
                        at(x + cos * radius, y + sin * radius)
                    })
                    .collect();
                painter.add(Shape::line(line, stroke));
            }
        }
    }
}

/// The picture of the program itself: its side, and the colours of its
/// pixels.
pub fn app_icon() -> (u32, Vec<u8>) {
    const FILE: &[u8] = include_bytes!("../../../assets/app-icon/boardcraft-256.png");
    // A window without its icon is still a window.
    image::load_from_memory(FILE).map_or((0, Vec::new()), |icon| {
        (icon.width(), icon.into_rgba8().into_raw())
    })
}

#[cfg(test)]
mod tests {
    use image::imageops::{FilterType, resize};

    /// Run it after changing the icon. `boardcraft.svg` is the drawing, and
    /// `boardcraft-1024.png` that drawing as a browser shows it. Every other
    /// size is made here: `cargo test -p boardcraft write_the_icon_files --
    /// --ignored`.
    #[test]
    #[ignore = "it writes the icon files in assets/"]
    fn write_the_icon_files() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/app-icon");
        let large = image::open(folder.join("boardcraft-1024.png")).unwrap();
        // What cannot be seen has no say in the colours at the edge.
        let mut large = large.into_rgba32f();
        for pixel in large.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = [r * a, g * a, b * a, a];
        }
        let png = |size: u32| {
            let small = resize(&large, size, size, FilterType::Lanczos3);
            let pixels: Vec<u8> = small
                .pixels()
                .flat_map(|pixel| {
                    let [r, g, b, a] = pixel.0;
                    let whole = a.max(1e-6);
                    [r / whole, g / whole, b / whole, a]
                })
                .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect();
            board_core::picture::as_png(&pixels, [size, size]).unwrap()
        };
        std::fs::write(folder.join("boardcraft-256.png"), png(256)).unwrap();

        // An .ico file: a list of where each size is, and then the PNGs.
        let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
        let mut list = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut files = Vec::new();
        let start = 6 + 16 * sizes.len();
        for size in sizes {
            let file = png(size);
            // 256 is written as 0.
            list.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
            list.extend((file.len() as u32).to_le_bytes());
            list.extend(((start + files.len()) as u32).to_le_bytes());
            files.extend(file);
        }
        list.extend(files);
        std::fs::write(folder.join("boardcraft.ico"), list).unwrap();
    }
}
