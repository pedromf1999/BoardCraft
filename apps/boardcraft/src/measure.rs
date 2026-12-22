//! Measuring how smooth the board is: `boardcraft board.bcraft --measure`.

use std::time::Instant;

use board_core::geom::Point;
use board_render::Camera;
use eframe::egui::{Context, ViewportCommand};

/// How long each movement lasts.
const SECONDS: f64 = 6.0;

/// Moves the board alone and times every frame.
pub struct Measurement {
    started: Instant,
    shown: Option<f64>,
    movement: Option<Movement>,
    finished: bool,
    left: Vec<Kind>,
}

#[derive(Clone, Copy)]
enum Kind {
    /// Round in a circle, with the whole board in view.
    Move,
    /// In to 200 times closer and out again, around the middle.
    Zoom,
}

struct Movement {
    kind: Kind,
    started: Instant,
    last: Instant,
    milliseconds: Vec<f64>,
}

impl Measurement {
    /// `started` is when the program did.
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            shown: None,
            movement: None,
            finished: false,
            left: vec![Kind::Zoom, Kind::Move],
        }
    }

    /// Call it once a frame. It takes over the camera.
    pub fn frame(&mut self, ctx: &Context, camera: &mut Camera, everything: Camera, sharp: bool) {
        ctx.request_repaint();
        let now = Instant::now();
        let since_start = self.started.elapsed().as_secs_f64();
        let Some(shown) = self.shown else {
            println!("board on screen {since_start:.2} s after starting");
            self.shown = Some(since_start);
            return;
        };
        let Some(movement) = &mut self.movement else {
            // The background gets its first work in the first frames.
            if sharp && !self.finished && since_start > shown + 0.5 {
                println!("every picture opened {since_start:.2} s after starting");
                self.start_next(ctx, now);
            }
            return;
        };
        movement
            .milliseconds
            .push((now - movement.last).as_secs_f64() * 1000.0);
        movement.last = now;
        let part = (now - movement.started).as_secs_f64() / SECONDS;
        if part >= 1.0 {
            movement.report();
            *camera = everything;
            self.start_next(ctx, now);
            return;
        }
        *camera = everything;
        let turn = part * std::f64::consts::TAU;
        match movement.kind {
            Kind::Move => camera.drag(Point::new(300.0 * turn.sin(), 200.0 * (2.0 * turn).sin())),
            Kind::Zoom => {
                let closer = (200.0_f64.ln() * (1.0 - turn.cos()) / 2.0).exp();
                camera.zoom_at(Point::new(120.0, -80.0), closer);
            }
        }
    }

    fn start_next(&mut self, ctx: &Context, now: Instant) {
        self.movement = self.left.pop().map(|kind| Movement {
            kind,
            started: now,
            last: now,
            milliseconds: Vec::new(),
        });
        if self.movement.is_none() {
            self.finished = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl Movement {
    fn report(&mut self) {
        let times = &mut self.milliseconds;
        times.sort_by(f64::total_cmp);
        let Some(worst) = times.last() else {
            return;
        };
        let name = match self.kind {
            Kind::Move => "move",
            Kind::Zoom => "zoom",
        };
        println!(
            "{name}: {} frames, average {:.2} ms, 99 of 100 under {:.2} ms, worst {worst:.2} ms",
            times.len(),
            times.iter().sum::<f64>() / times.len() as f64,
            times[times.len() * 99 / 100],
        );
    }
}
