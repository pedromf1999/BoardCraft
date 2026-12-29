//! Painting, layers, going back, and what comes back from a file.

use board_core::board::{Board, Paper};
use board_core::geom::{Point, Transform};
use board_sketch::placed::Picture;
use board_sketch::sketch::Refusal;
use board_sketch::{Area, Blend, Brush, Kind, Sample, Sketch};

const RED: [u8; 3] = [200, 0, 0];

fn paper(width: u32, height: u32) -> Paper {
    Paper {
        width,
        height,
        color: [255; 3],
        is_clear: false,
    }
}

fn pixel(sketch: &Sketch, x: i32, y: i32) -> [u8; 4] {
    sketch.seen(Area::new(x, y, x + 1, y + 1))[0]
}

fn plain(kind: Kind, size: f32) -> Brush {
    Brush {
        size,
        opacity: 1.0,
        hardness: 1.0,
        steady: 0.0,
        ..Brush::usual(kind)
    }
}

fn line(sketch: &mut Sketch, brush: Brush, color: [u8; 3], places: &[(f32, f32, f32)]) {
    let samples: Vec<Sample> = places
        .iter()
        .map(|&(x, y, pressure)| Sample::new(x, y, pressure))
        .collect();
    sketch
        .start_stroke("Pen", brush, color, false, samples[0])
        .unwrap();
    for sample in &samples[1..] {
        sketch.stroke_to(*sample);
    }
    sketch.end_stroke(samples.last().copied());
}

/// How many pixels of a column are painted.
fn thickness(sketch: &Sketch, x: i32) -> usize {
    let height = sketch.area().height();
    let column = sketch.seen(Area::new(x, 0, x + 1, height));
    column.iter().filter(|pixel| pixel[1] < 128).count()
}

#[test]
fn pressing_harder_makes_a_line_thicker() {
    let mut sketch = Sketch::new(paper(600, 200));
    let brush = plain(Kind::Pen, 40.0);
    let places: Vec<_> = (0..=20)
        .map(|at| {
            let at = at as f32;
            (50.0 + at * 25.0, 100.0, at / 20.0)
        })
        .collect();
    line(&mut sketch, brush, RED, &places);
    let (thin, middle, thick) = (
        thickness(&sketch, 80),
        thickness(&sketch, 300),
        thickness(&sketch, 540),
    );
    assert!(thin < middle && middle < thick, "{thin} {middle} {thick}");
    assert!((34..=40).contains(&thick), "{thick}");
}

#[test]
fn pressing_harder_makes_paint_stronger() {
    let mut sketch = Sketch::new(paper(300, 100));
    let brush = Brush {
        size_by_pressure: false,
        ..plain(Kind::Paint, 30.0)
    };
    line(&mut sketch, brush, [0; 3], &[(50.0, 50.0, 0.2)]);
    line(&mut sketch, brush, [0; 3], &[(200.0, 50.0, 1.0)]);
    let (soft, hard) = (pixel(&sketch, 50, 50)[0], pixel(&sketch, 200, 50)[0]);
    assert!(soft > 150 && hard < 5, "{soft} {hard}");
}

#[test]
fn a_stroke_over_itself_is_not_stronger() {
    let mut sketch = Sketch::new(paper(300, 100));
    let brush = Brush {
        opacity: 0.5,
        ..plain(Kind::Marker, 30.0)
    };
    let there_and_back = [
        (50.0, 50.0, 1.0),
        (250.0, 50.0, 1.0),
        (50.0, 50.0, 1.0),
        (250.0, 50.0, 1.0),
    ];
    line(&mut sketch, brush, [0; 3], &there_and_back);
    let once = pixel(&sketch, 150, 50)[0];
    assert!((126..=129).contains(&once), "{once}");
    line(&mut sketch, brush, [0; 3], &there_and_back);
    let twice = pixel(&sketch, 150, 50)[0];
    assert!((62..=66).contains(&twice), "{twice}");
}

#[test]
fn the_airbrush_gets_stronger_where_it_stays() {
    let brush = Brush {
        opacity_by_pressure: false,
        ..plain(Kind::Airbrush, 60.0)
    };
    let mut once = Sketch::new(paper(300, 100));
    line(
        &mut once,
        brush,
        [0; 3],
        &[(50.0, 50.0, 1.0), (250.0, 50.0, 1.0)],
    );
    let mut more = Sketch::new(paper(300, 100));
    let ways: Vec<_> = (0..8)
        .map(|at| (if at % 2 == 0 { 50.0 } else { 250.0 }, 50.0, 1.0))
        .collect();
    line(&mut more, brush, [0; 3], &ways);
    assert!(pixel(&more, 150, 50)[0] < pixel(&once, 150, 50)[0]);
}

#[test]
fn every_brush_paints_and_is_undone() {
    for kind in Kind::ALL {
        let mut sketch = Sketch::new(paper(400, 300));
        // Something to erase and to smudge.
        line(
            &mut sketch,
            plain(Kind::Pen, 60.0),
            RED,
            &[(150.0, 40.0, 1.0), (150.0, 260.0, 1.0)],
        );
        let before = sketch.seen(sketch.area());
        let brush = Brush::usual(kind);
        line(
            &mut sketch,
            brush,
            [0, 0, 200],
            &[(60.0, 150.0, 0.8), (340.0, 150.0, 0.8)],
        );
        let after = sketch.seen(sketch.area());
        assert!(after != before, "{kind:?}");
        assert_eq!(sketch.undo(), Some("Pen"));
        assert!(sketch.seen(sketch.area()) == before, "{kind:?}");
        assert_eq!(sketch.redo(), Some("Pen"));
        assert!(sketch.seen(sketch.area()) == after, "{kind:?}");
    }
}

#[test]
fn what_is_shown_anew_is_all_that_changed() {
    for kind in Kind::ALL {
        for mirror in [false, true] {
            let mut sketch = Sketch::new(paper(900, 700));
            line(
                &mut sketch,
                plain(Kind::Pen, 200.0),
                RED,
                &[(450.0, 100.0, 1.0), (450.0, 600.0, 1.0)],
            );
            sketch.take_changed();
            let mut shown = sketch.seen(sketch.area());
            let update = |sketch: &mut Sketch, shown: &mut Vec<[u8; 4]>| {
                let Some(area) = sketch.take_changed() else {
                    return;
                };
                let rows = sketch.seen(area);
                let width = area.width() as usize;
                for (row, own) in rows.chunks_exact(width).enumerate() {
                    let at = (area.top as usize + row) * 900 + area.left as usize;
                    shown[at..at + width].copy_from_slice(own);
                }
            };
            let brush = Brush::usual(kind);
            let start = Sample::new(300.0, 200.0, 0.4);
            sketch
                .start_stroke("Pen", brush, [0, 90, 0], mirror, start)
                .unwrap();
            for at in 1..30 {
                let at = at as f32;
                sketch.stroke_to(Sample::new(
                    300.0 + at * 9.0,
                    200.0 + at * 11.0,
                    0.4 + at / 60.0,
                ));
                update(&mut sketch, &mut shown);
            }
            sketch.end_stroke(Some(Sample::new(600.0, 560.0, 0.1)));
            update(&mut sketch, &mut shown);
            assert!(shown == sketch.seen(sketch.area()), "{kind:?} {mirror}");
            sketch.undo();
            update(&mut sketch, &mut shown);
            assert!(
                shown == sketch.seen(sketch.area()),
                "undo {kind:?} {mirror}"
            );
        }
    }
}

#[test]
fn a_mirror_paints_both_sides() {
    let mut sketch = Sketch::new(paper(400, 100));
    let at = Sample::new(60.0, 50.0, 1.0);
    sketch
        .start_stroke("Pen", plain(Kind::Pen, 20.0), RED, true, at)
        .unwrap();
    sketch.end_stroke(Some(at));
    assert_eq!(pixel(&sketch, 60, 50), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 340, 50), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 200, 50), [255; 4]);
}

#[test]
fn blending_is_what_the_formulas_say() {
    let mix = |blend: Blend, back: f32, own: f32| blend.mix([back; 3], [own; 3])[0];
    let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
    assert!(near(mix(Blend::Multiply, 0.5, 0.4), 0.2));
    assert!(near(mix(Blend::Screen, 0.5, 0.4), 0.7));
    assert!(near(mix(Blend::Overlay, 0.25, 0.4), 0.2));
    assert!(near(mix(Blend::HardLight, 0.4, 0.25), 0.2));
    assert!(near(mix(Blend::Darken, 0.5, 0.4), 0.4));
    assert!(near(mix(Blend::Lighten, 0.5, 0.4), 0.5));
    assert!(near(mix(Blend::Add, 0.8, 0.4), 1.0));
    assert!(near(mix(Blend::LinearBurn, 0.8, 0.4), 0.2));
    assert!(near(mix(Blend::ColorDodge, 0.3, 0.4), 0.5));
    assert!(near(mix(Blend::ColorBurn, 0.8, 0.4), 0.5));
    assert!(near(mix(Blend::Difference, 0.3, 0.8), 0.5));
    // Half grey changes nothing in these two.
    assert!(near(mix(Blend::SoftLight, 0.3, 0.5), 0.3));
    assert!(near(mix(Blend::HardLight, 0.3, 0.5), 0.3));
    for blend in Blend::all() {
        assert_eq!(Blend::from_id(blend.id()), Some(blend));
        for back in [[0.0; 3], [1.0; 3], [0.9, 0.2, 0.4]] {
            for own in [[0.0; 3], [1.0; 3], [0.1, 0.8, 0.5]] {
                let mixed = blend.mix(back, own);
                let is_color = mixed.iter().all(|part| (-1e-4..=1.0001).contains(part));
                assert!(is_color, "{blend:?} {back:?} {own:?} {mixed:?}");
            }
        }
    }
}

#[test]
fn layers_mix_hide_and_clip() {
    let mut sketch = Sketch::new(paper(100, 100));
    let brush = plain(Kind::Pen, 40.0);
    line(&mut sketch, brush, [128, 255, 255], &[(50.0, 50.0, 1.0)]);
    sketch.add_layer();
    line(
        &mut sketch,
        plain(Kind::Pen, 400.0),
        [255, 128, 255],
        &[(50.0, 50.0, 1.0)],
    );
    assert_eq!(pixel(&sketch, 50, 50), [255, 128, 255, 255]);
    sketch.set("Blend Mode", 1, |layer| layer.blend = Blend::Multiply);
    assert_eq!(pixel(&sketch, 50, 50), [128, 128, 255, 255]);
    sketch.set("Layer Opacity", 1, |layer| layer.opacity = 0.0);
    assert_eq!(pixel(&sketch, 50, 50), [128, 255, 255, 255]);
    sketch.set("Layer Opacity", 1, |layer| layer.opacity = 1.0);
    // Beside the lower layer there is nothing to be inside of.
    assert_eq!(pixel(&sketch, 5, 5), [255, 128, 255, 255]);
    sketch.set("Clip Layer", 1, |layer| layer.clips = true);
    assert_eq!(pixel(&sketch, 5, 5), [255; 4]);
    assert_eq!(pixel(&sketch, 50, 50), [128, 128, 255, 255]);
    sketch.set("Hide Layer", 0, |layer| layer.is_hidden = true);
    assert_eq!(pixel(&sketch, 50, 50), [255; 4]);
}

#[test]
fn merging_layers_looks_the_same() {
    let mut sketch = Sketch::new(paper(200, 200));
    line(
        &mut sketch,
        plain(Kind::Pen, 120.0),
        [120, 200, 90],
        &[(100.0, 100.0, 1.0)],
    );
    sketch.add_layer();
    let brush = Brush {
        opacity: 0.6,
        ..plain(Kind::Marker, 60.0)
    };
    line(
        &mut sketch,
        brush,
        [200, 90, 60],
        &[(80.0, 100.0, 1.0), (120.0, 100.0, 1.0)],
    );
    sketch.set("Blend Mode", 1, |layer| layer.blend = Blend::Multiply);
    let before = sketch.seen(sketch.area());
    assert!(sketch.merge_down());
    assert_eq!(sketch.layers().len(), 1);
    let after = sketch.seen(sketch.area());
    let is_near = before
        .iter()
        .zip(&after)
        .all(|(a, b)| (0..4).all(|i| a[i].abs_diff(b[i]) <= 2));
    assert!(is_near);
    sketch.undo();
    assert_eq!(sketch.layers().len(), 2);
    assert!(sketch.seen(sketch.area()) == before);
}

#[test]
fn locked_and_hidden_layers_are_left_alone() {
    let mut sketch = Sketch::new(paper(100, 100));
    let at = Sample::new(50.0, 50.0, 1.0);
    let brush = plain(Kind::Pen, 20.0);
    sketch.set("Lock Layer", 0, |layer| layer.is_locked = true);
    assert_eq!(
        sketch.start_stroke("Pen", brush, RED, false, at),
        Err(Refusal::Locked)
    );
    sketch.undo();
    sketch.set("Hide Layer", 0, |layer| layer.is_hidden = true);
    assert_eq!(
        sketch.start_stroke("Pen", brush, RED, false, at),
        Err(Refusal::Hidden)
    );
    assert_eq!(sketch.fill((5.0, 5.0), RED, 1.0, 0.1), Err(Refusal::Hidden));
}

#[test]
fn a_locked_opacity_only_changes_the_colour() {
    let mut sketch = Sketch::new(paper(200, 100));
    line(
        &mut sketch,
        plain(Kind::Pen, 40.0),
        RED,
        &[(50.0, 50.0, 1.0)],
    );
    sketch.set("Lock Transparency", 0, |layer| layer.keeps_alpha = true);
    line(
        &mut sketch,
        plain(Kind::Pen, 90.0),
        [0, 0, 200],
        &[(50.0, 50.0, 1.0), (150.0, 50.0, 1.0)],
    );
    assert_eq!(pixel(&sketch, 50, 50), [0, 0, 200, 255]);
    assert_eq!(pixel(&sketch, 150, 50), [255; 4]);
}

#[test]
fn filling_stops_at_lines() {
    let mut sketch = Sketch::new(paper(300, 300));
    let brush = plain(Kind::Pen, 8.0);
    let ring: Vec<_> = (0..=60)
        .map(|at| {
            let turn = at as f32 / 60.0 * std::f32::consts::TAU;
            (150.0 + turn.cos() * 80.0, 150.0 + turn.sin() * 80.0, 1.0)
        })
        .collect();
    line(&mut sketch, brush, [0; 3], &ring);
    sketch.fill((150.0, 150.0), RED, 1.0, 0.2).unwrap();
    assert_eq!(pixel(&sketch, 150, 150), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 90, 150), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 20, 20), [255; 4]);
    assert_eq!(
        sketch.fill((-5.0, 10.0), RED, 1.0, 0.2),
        Err(Refusal::Nothing)
    );
}

#[test]
fn only_what_is_chosen_changes() {
    let mut sketch = Sketch::new(paper(200, 200));
    sketch.choose_within(&[[20.0, 20.0], [100.0, 20.0], [100.0, 180.0], [20.0, 180.0]]);
    line(
        &mut sketch,
        plain(Kind::Pen, 30.0),
        RED,
        &[(0.0, 100.0, 1.0), (200.0, 100.0, 1.0)],
    );
    assert_eq!(pixel(&sketch, 60, 100), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 150, 100), [255; 4]);
    sketch.turn_choice();
    line(
        &mut sketch,
        plain(Kind::Pen, 30.0),
        [0, 0, 200],
        &[(0.0, 100.0, 1.0), (200.0, 100.0, 1.0)],
    );
    assert_eq!(pixel(&sketch, 60, 100), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 150, 100), [0, 0, 200, 255]);
    sketch.turn_choice();
    sketch.clear("Clear").unwrap();
    assert_eq!(pixel(&sketch, 60, 100), [255; 4]);
    assert_eq!(pixel(&sketch, 150, 100), [0, 0, 200, 255]);
    // A copy of the choice is only that part.
    let (size, _) = sketch.picture(true);
    assert_eq!(size, [80, 160]);
    // Beside the choice nothing is done, and there is nothing to undo.
    let before = sketch.number();
    line(
        &mut sketch,
        plain(Kind::Pen, 10.0),
        RED,
        &[(190.0, 10.0, 1.0)],
    );
    assert_eq!(sketch.number(), before);
}

#[test]
fn choices_can_be_joined_and_taken_away() {
    let sketch = Sketch::new(paper(100, 100));
    let part = |from: f32, to: f32| {
        let line = [[from, 10.0], [to, 10.0], [to, 50.0], [from, 50.0]];
        board_sketch::Choice::within(&line, sketch.area()).unwrap()
    };
    let both = part(10.0, 40.0).joined(&part(30.0, 80.0), true).unwrap();
    assert_eq!(both.bounds(), Some(Area::new(10, 10, 80, 50)));
    // One line around both, and not two that cross.
    assert_eq!(both.outlines.len(), 1);
    assert_eq!(both.outlines[0].len(), 4);
    let rest = part(10.0, 40.0).joined(&part(30.0, 80.0), false).unwrap();
    assert_eq!(rest.bounds(), Some(Area::new(10, 10, 30, 50)));
    assert!(part(10.0, 40.0).joined(&part(0.0, 90.0), false).is_none());
}

#[test]
fn a_choice_that_is_too_small_is_none() {
    let mut sketch = Sketch::new(paper(100, 100));
    sketch.choose_all();
    assert!(sketch.choice().is_some());
    sketch.choose_within(&[[5.0, 5.0], [5.0, 5.0], [5.0, 5.0]]);
    assert!(sketch.choice().is_none());
    sketch.choose_within(&[[-50.0, -50.0], [-10.0, -50.0], [-10.0, -10.0]]);
    assert!(sketch.choice().is_none());
}

#[test]
fn moving_a_part_leaves_the_rest() {
    let mut sketch = Sketch::new(paper(400, 200));
    let brush = plain(Kind::Pen, 30.0);
    line(&mut sketch, brush, RED, &[(50.0, 100.0, 1.0)]);
    line(&mut sketch, brush, [0, 0, 200], &[(150.0, 100.0, 1.0)]);
    let steps = sketch.number();
    sketch.choose_within(&[[20.0, 60.0], [90.0, 60.0], [90.0, 140.0], [20.0, 140.0]]);
    sketch.take_up("Move").unwrap();
    let place = sketch.active_layer().placed.as_ref().unwrap().place;
    for by in [40.0, 120.0, 200.0] {
        sketch.place(
            "Move",
            Transform {
                x0: place.x0 + by,
                ..place
            },
        );
    }
    sketch.end_step();
    assert_eq!(pixel(&sketch, 50, 100), [255; 4]);
    assert_eq!(pixel(&sketch, 250, 100), [200, 0, 0, 255]);
    assert_eq!(pixel(&sketch, 150, 100), [0, 0, 200, 255]);
    // All of it is one step.
    assert_eq!(sketch.undo(), Some("Move"));
    assert_eq!(sketch.number(), steps);
    assert_eq!(pixel(&sketch, 50, 100), [200, 0, 0, 255]);
}

#[test]
fn a_placed_picture_comes_back_as_sharp_as_it_was() {
    let rows: Vec<[u8; 4]> = (0..64 * 48)
        .map(|at| [(at % 251) as u8, (at / 64) as u8, 7, 255])
        .collect();
    let mut sketch = Sketch::new(paper(300, 300));
    sketch.add_picture(
        "Paste Picture",
        Picture::new(64, 48, rows.clone()),
        Point::new(150.0, 150.0),
    );
    let there = Area::new(118, 126, 182, 174);
    assert!(sketch.seen(there) == rows);
    let place = sketch.active_layer().placed.as_ref().unwrap().place;
    let small = Transform {
        a: 0.05,
        d: 0.05,
        ..place
    };
    sketch.place("Resize", small);
    assert!(sketch.seen(there) != rows);
    sketch.place("Resize", place);
    assert!(sketch.seen(there) == rows);
    sketch.turn("Flip", [true, false], 0.0).unwrap();
    assert!(sketch.seen(there) != rows);
    sketch.turn("Flip", [true, false], 0.0).unwrap();
    assert!(sketch.seen(there) == rows);
    for _ in 0..4 {
        sketch.turn("Turn", [false, false], 90.0).unwrap();
    }
    assert!(sketch.seen(there) == rows);
}

#[test]
fn a_large_picture_fits_on_the_paper() {
    let rows = vec![[10, 20, 30, 255]; 2000 * 1000];
    let mut sketch = Sketch::new(paper(400, 400));
    sketch.add_picture(
        "Paste Picture",
        Picture::new(2000, 1000, rows),
        Point::new(200.0, 200.0),
    );
    let bounds = sketch.active_layer().pixels.bounds().unwrap();
    assert!(bounds.width() <= 362 && bounds.width() >= 358, "{bounds:?}");
    assert_eq!(pixel(&sketch, 200, 200), [10, 20, 30, 255]);
}

fn board_with(sketch: &mut Sketch) -> (Board, i64) {
    let mut board = Board::default();
    let page = board.pages[0].id;
    sketch.write(&mut board, page);
    (board, page)
}

#[test]
fn a_sketch_comes_back_from_a_board() {
    let mut sketch = Sketch::new(Paper {
        color: [250, 240, 230],
        ..paper(600, 500)
    });
    line(
        &mut sketch,
        Brush::usual(Kind::Pencil),
        RED,
        &[(50.0, 60.0, 0.5), (500.0, 400.0, 0.9)],
    );
    sketch.add_layer();
    line(
        &mut sketch,
        Brush::usual(Kind::Airbrush),
        [0, 0, 200],
        &[(300.0, 300.0, 1.0), (320.0, 330.0, 1.0)],
    );
    sketch.set("Blend Mode", 1, |layer| {
        layer.blend = Blend::Multiply;
        layer.opacity = 0.7;
        layer.name = "Shade".to_owned();
        layer.clips = true;
    });
    let file = board_core::picture::as_png(&[90, 80, 70, 255].repeat(40 * 30), [40, 30]).unwrap();
    let picture = Picture::open(file.clone().into(), "chair.png").unwrap();
    sketch.add_picture("Insert", picture, Point::new(100.0, 400.0));
    sketch.turn("Turn", [true, false], 30.0).unwrap();
    // An empty one, and a hidden one.
    sketch.add_layer();
    sketch.set("Hide Layer", 3, |layer| layer.is_hidden = true);
    sketch.activate(1);

    let (mut board, page) = board_with(&mut sketch);
    assert_eq!(board.items.len(), 4);
    let mut back = Sketch::read(&board, page).unwrap();
    assert_eq!(back.paper(), sketch.paper());
    assert_eq!(back.active(), 1);
    let looks = |sketch: &Sketch| {
        let layers = sketch.layers().iter();
        let own = layers.map(|l| {
            (
                l.name.clone(),
                l.opacity,
                l.blend,
                l.is_hidden,
                l.clips,
                l.placed.is_some(),
            )
        });
        own.collect::<Vec<_>>()
    };
    assert_eq!(looks(&back), looks(&sketch));
    assert_eq!(back.layers()[2].name, "chair");
    let is_near = |a: &Sketch, b: &Sketch| {
        let (a, b) = (a.seen(a.area()), b.seen(b.area()));
        a.iter()
            .zip(&b)
            .all(|(a, b)| (0..4).all(|i| a[i].abs_diff(b[i]) <= 1))
    };
    assert!(is_near(&back, &sketch));
    // The picture is the file that came in.
    let pictures: Vec<_> = board
        .items
        .values()
        .filter_map(|item| item.picture.as_deref())
        .collect();
    assert!(pictures.contains(&&file[..]));

    // Writing it again changes nothing, and neither does it for the first.
    let before = board.clone();
    back.write(&mut board, page);
    assert!(board.items == before.items && board.pages == before.pages);
    sketch.write(&mut board, page);
    assert!(board.items == before.items && board.pages == before.pages);

    // A layer that is gone is gone, and undone it is the same element.
    sketch.delete_layer();
    sketch.write(&mut board, page);
    assert_eq!(board.items.len(), 3);
    sketch.undo();
    sketch.write(&mut board, page);
    assert_eq!(board.items.len(), 4);
    assert!(is_near(&Sketch::read(&board, page).unwrap(), &sketch));
}

#[test]
fn a_stretched_picture_is_kept_as_it_looks() {
    let rows = vec![[10, 200, 30, 255]; 40 * 40];
    let bytes = board_sketch::pixels::as_bytes(&rows);
    let file = board_core::picture::as_png(&bytes, [40, 40]).unwrap();
    let mut sketch = Sketch::new(paper(200, 200));
    let picture = Picture::open(file.into(), "a.png").unwrap();
    sketch.add_picture("Insert", picture, Point::new(100.0, 100.0));
    // Turned and then stretched: no element can be placed like that.
    let place = Transform {
        a: 1.4,
        b: 1.4,
        c: -0.5,
        d: 0.8,
        x0: 60.0,
        y0: 40.0,
    };
    sketch.place("Resize", place);
    let (board, page) = board_with(&mut sketch);
    let back = Sketch::read(&board, page).unwrap();
    assert!(back.seen(back.area()) == sketch.seen(sketch.area()));
}

#[test]
fn what_is_done_after_saving_is_not_saved() {
    let mut sketch = Sketch::new(paper(100, 100));
    sketch.set("Layer Opacity", 0, |layer| layer.opacity = 0.9);
    board_with(&mut sketch);
    let saved = sketch.number();
    sketch.set("Layer Opacity", 0, |layer| layer.opacity = 0.8);
    assert_ne!(sketch.number(), saved);
}

#[test]
fn writing_again_changes_nothing() {
    let mut sketch = Sketch::new(paper(100, 100));
    line(
        &mut sketch,
        plain(Kind::Pen, 30.0),
        RED,
        &[(50.0, 40.0, 1.0)],
    );
    let (mut board, page) = board_with(&mut sketch);
    let before = board.items.clone();
    sketch.write(&mut board, page);
    assert_eq!(board.items, before);
    assert!(
        board
            .items
            .values()
            .all(|item| !item.text("created").is_empty())
    );
}

#[test]
fn others_see_a_sketch_as_one_picture() {
    let mut sketch = Sketch::new(paper(120, 80));
    line(
        &mut sketch,
        plain(Kind::Pen, 30.0),
        RED,
        &[(50.0, 40.0, 1.0)],
    );
    sketch.add_layer();
    sketch.set("Hide Layer", 0, |layer| layer.is_hidden = true);
    let (board, page) = board_with(&mut sketch);
    // Hidden is clear for a program that knows no layers.
    let shown: Vec<_> = board
        .items
        .values()
        .map(|item| item.number("opacity"))
        .collect();
    assert_eq!(shown, [Some(0.0), Some(1.0)]);
    let back = Sketch::read(&board, page).unwrap();
    assert_eq!(back.layers()[0].opacity, 1.0);
    let flat = board_sketch::store::flattened(board);
    let [item] = &flat.items.values().collect::<Vec<_>>()[..] else {
        panic!("one picture");
    };
    let size = board_core::picture::size_of(item.picture.as_ref().unwrap(), 0);
    assert_eq!(size, Some([120, 80]));
}

#[test]
fn a_board_in_a_file_keeps_its_sketch() {
    let mut sketch = Sketch::new(Paper {
        is_clear: true,
        ..paper(300, 200)
    });
    line(
        &mut sketch,
        plain(Kind::Pen, 30.0),
        RED,
        &[(50.0, 60.0, 1.0), (250.0, 150.0, 1.0)],
    );
    let (board, page) = board_with(&mut sketch);
    let folder = std::env::temp_dir().join(format!("boardcraft-sketch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("sketch.bcraft");
    board_core::blk::save(&path, &board, &board_core::blk::SaveOptions::default()).unwrap();
    let read = board_core::blk::open(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let back = Sketch::read(&read, page).unwrap();
    assert!(back.paper().is_clear);
    assert!(back.seen(back.area()) == sketch.seen(sketch.area()));
    assert_eq!(pixel(&back, 290, 10), [0; 4]);
}

#[test]
fn undo_is_a_step_for_each_thing() {
    let mut sketch = Sketch::new(paper(100, 100));
    // A slider that is dragged is one step.
    for at in 1..10 {
        sketch.set("Layer Opacity", 0, |layer| {
            layer.opacity = 1.0 - at as f32 / 20.0
        });
    }
    sketch.end_step();
    sketch.set("Layer Opacity", 0, |layer| layer.opacity = 0.2);
    sketch.undo();
    assert_eq!(sketch.active_layer().opacity, 0.55);
    sketch.undo();
    assert_eq!(sketch.active_layer().opacity, 1.0);
    assert_eq!(sketch.undo(), None);
    assert_eq!(sketch.number(), 0);
    sketch.redo();
    assert_eq!(sketch.active_layer().opacity, 0.55);
    // A stroke that is broken off was never there.
    let number = sketch.number();
    let at = Sample::new(50.0, 50.0, 1.0);
    sketch
        .start_stroke("Pen", plain(Kind::Pen, 20.0), RED, false, at)
        .unwrap();
    sketch.cancel();
    assert_eq!(sketch.number(), number);
    assert!(sketch.active_layer().pixels.is_empty());
}

/// Only to see how fast it is: `cargo test -p board-sketch -- --ignored
/// --nocapture`.
#[test]
#[ignore = "it measures"]
fn how_fast() {
    use std::time::Instant;
    let mut sketch = Sketch::new(paper(3508, 2480));
    for at in 0..6 {
        if at > 0 {
            sketch.add_layer();
        }
        sketch
            .fill((5.0, 5.0), [at * 30, 100, 200], 0.5, 1.0)
            .unwrap();
    }
    sketch.set("Blend Mode", 4, |layer| layer.blend = Blend::Multiply);
    for kind in Kind::ALL {
        let brush = Brush::usual(kind);
        sketch
            .start_stroke("Pen", brush, RED, false, Sample::new(200.0, 200.0, 0.5))
            .unwrap();
        sketch.take_changed();
        let (mut paint, mut mix) = (0.0f64, 0.0f64);
        for at in 1..=200 {
            let at = at as f32;
            let start = Instant::now();
            sketch.stroke_to(Sample::new(
                200.0 + at * 14.0,
                1000.0 + (at / 12.0).sin() * 700.0,
                0.7,
            ));
            paint = paint.max(start.elapsed().as_secs_f64());
            let start = Instant::now();
            if let Some(area) = sketch.take_changed() {
                sketch.seen(area);
            }
            mix = mix.max(start.elapsed().as_secs_f64());
        }
        let start = Instant::now();
        sketch.end_stroke(None);
        let end = start.elapsed().as_secs_f64();
        println!(
            "{kind:?}: paint {:.1} ms, mix {:.1} ms, end {:.1} ms",
            paint * 1e3,
            mix * 1e3,
            end * 1e3
        );
    }
    let time = |name: &str, work: &mut dyn FnMut()| {
        let start = Instant::now();
        work();
        println!("{name}: {:.0} ms", start.elapsed().as_secs_f64() * 1e3);
    };
    time("everything", &mut || drop(sketch.seen(sketch.area())));
    let mut board = Board::default();
    let page = board.pages[0].id;
    time("write", &mut || sketch.write(&mut board, page));
    time("write again", &mut || sketch.write(&mut board, page));
    time("read", &mut || drop(Sketch::read(&board, page)));
    time("take up", &mut || sketch.take_up("Move").unwrap());
    let place = sketch.active_layer().placed.as_ref().unwrap().place;
    time("move", &mut || {
        sketch.place("Move", Transform { x0: 40.0, ..place })
    });
    let turned = Transform {
        a: 0.8,
        b: 0.6,
        c: -0.6,
        d: 0.8,
        x0: 900.0,
        y0: 100.0,
    };
    time("turn", &mut || sketch.place("Move", turned));
}
