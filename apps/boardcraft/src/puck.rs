//! Moving the board with a 3D mouse, such as a SpaceMouse. The board
//! follows the cap, as a part does in a CAD program.

use board_core::geom::Point;
use board_puck::{Puck, Push, Status};
use eframe::egui::{self, RichText, Ui};

use crate::app::App;
use crate::language::tl;
use crate::settings::Settings;
use crate::theme;

/// A hand on the cap is never quite still.
const STILL: f64 = 0.05;
/// More than 1, so that a light touch is slow and exact.
const CURVE: f64 = 1.7;
/// With the cap pushed all the way, for each step of the speed: pixels in
/// a second, and how fast it zooms.
const MOVE_SPEED: f64 = 400.0;
const ZOOM_SPEED: f64 = 0.4;

#[derive(Default)]
pub struct Mouse {
    /// Only while it is wanted in the settings.
    puck: Option<Puck>,
    /// Stands in for the device in tests.
    pub pretended: Option<Push>,
}

fn shaped(axis: f64) -> f64 {
    let beyond = ((axis.abs() - STILL) / (1.0 - STILL)).max(0.0);
    beyond.powf(CURVE).copysign(axis)
}

/// How far the board goes on the screen in this time, in points, and how
/// many times closer it comes.
fn step(push: Push, settings: &Settings, seconds: f64) -> (Point, f64) {
    let [right, back, down] = [push.right, push.back, push.down].map(shaped);
    let (down, closer) = if settings.puck_lift_zooms {
        (back, -down)
    } else {
        (down, back)
    };
    let turned = |axis: f64, at: usize| {
        if settings.puck_inverted[at] {
            -axis
        } else {
            axis
        }
    };
    let far = MOVE_SPEED * settings.puck_move_speed * seconds;
    let zoom = ZOOM_SPEED * settings.puck_zoom_speed * seconds;
    (
        Point::new(turned(right, 0) * far, turned(down, 1) * far),
        (turned(closer, 2) * zoom).exp(),
    )
}

impl App {
    pub fn follow_puck(&mut self, ui: &Ui) {
        if !self.settings.puck {
            self.puck.puck = None;
            return;
        }
        if !self.is_alone && self.puck.puck.is_none() {
            let ctx = ui.ctx().clone();
            self.puck.puck = Some(Puck::start(move || ctx.request_repaint()));
        }
        let (is_in_use, seconds) =
            ui.input(|input| (input.focused, f64::from(input.stable_dt.min(0.1))));
        if let Some(puck) = &self.puck.puck {
            puck.set_in_use(is_in_use);
        }
        let real = self.puck.puck.as_ref().map(Puck::push);
        let push = self.puck.pretended.or(real).unwrap_or_default();
        let (by, closer) = step(push, &self.settings, seconds);
        if !is_in_use || (by == Point::default() && closer == 1.0) {
            return;
        }
        let view = self.doc.view();
        if let Some(camera) = &mut view.camera {
            camera.zoom_at(Point::default(), closer);
            camera.drag(by);
            view.zooming = None;
        }
        // Until it is let go.
        ui.ctx().request_repaint();
    }

    pub fn puck_fields(&mut self, ui: &mut Ui) {
        let status = self.puck.puck.as_ref().map(Puck::status);
        let settings = &mut self.settings;
        ui.label("SpaceMouse");
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.puck, tl("Use it"));
            let words = match status {
                _ if !settings.puck => String::new(),
                None | Some(Status::NotPluggedIn) => tl("Not plugged in").to_owned(),
                Some(Status::Unavailable) => tl("Not on this system yet").to_owned(),
                Some(Status::Refused) => tl("Found, but another program keeps it").to_owned(),
                Some(Status::Ready(name)) if name.is_empty() => tl("✔ Connected").to_owned(),
                Some(Status::Ready(name)) => format!("✔ {name}"),
            };
            ui.label(RichText::new(words).color(theme::faint()));
        });
        ui.end_row();
        if !settings.puck {
            return;
        }
        ui.label(tl("Zoom by"));
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut settings.puck_lift_zooms,
                false,
                tl("Pushing and pulling"),
            );
            ui.radio_value(
                &mut settings.puck_lift_zooms,
                true,
                tl("Lifting and pressing"),
            );
        });
        ui.end_row();
        for (name, speed) in [
            (tl("Speed of moving"), &mut settings.puck_move_speed),
            (tl("Speed of zooming"), &mut settings.puck_zoom_speed),
        ] {
            ui.label(name);
            ui.add(egui::Slider::new(speed, 1.0..=10.0).step_by(1.0));
            ui.end_row();
        }
        ui.label(tl("The other way round"));
        ui.horizontal(|ui| {
            let names = [tl("Left and right"), tl("Up and down"), tl("Zoom")];
            for (name, is_inverted) in names.into_iter().zip(&mut settings.puck_inverted) {
                ui.checkbox(is_inverted, name);
            }
        });
        ui.end_row();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: f64 = 1.0;

    fn pushed(right: f64, back: f64, down: f64) -> Push {
        Push { right, back, down }
    }

    #[test]
    fn the_board_follows_the_cap() {
        let mut settings = Settings::default();
        let (by, closer) = step(pushed(1.0, 0.0, 1.0), &settings, SECOND);
        assert_eq!((by.x, by.y, closer), (2000.0, 2000.0, 1.0));
        let (by, closer) = step(pushed(0.0, 1.0, 0.0), &settings, SECOND);
        assert!(by == Point::default() && closer > 1.0);
        settings.puck_lift_zooms = true;
        let (by, closer) = step(pushed(0.0, 1.0, -1.0), &settings, SECOND);
        assert!(by.y > 0.0 && closer > 1.0);
        settings.puck_inverted = [true; 3];
        let (by, closer) = step(pushed(1.0, 1.0, -1.0), &settings, SECOND);
        assert!(by.x < 0.0 && by.y < 0.0 && closer < 1.0);
    }

    #[test]
    fn a_resting_hand_moves_nothing_and_a_light_one_little() {
        let settings = Settings::default();
        let still = step(pushed(0.04, -0.05, 0.02), &settings, SECOND);
        assert_eq!(still, (Point::default(), 1.0));
        let (light, _) = step(pushed(0.3, 0.0, 0.0), &settings, SECOND);
        assert!(light.x > 0.0 && light.x < 0.15 * 2000.0, "{}", light.x);
    }
}
