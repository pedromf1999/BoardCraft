//! Fingers and pens. The window library makes a mouse of the first touch;
//! this knows what it really was, and lets each do what it is good at.

use board_core::geom::{Point, Rect};
use board_core::ops;
use board_core::scene::{Look, Scene};
use board_pen::{Screens, Tip};
use eframe::egui::{self, Event, PointerButton, Response, RichText, TouchPhase, Ui};

use crate::app::App;
use crate::canvas::{Drag, Mouse, Tool};
use crate::language::tl;
use crate::settings::{Settings, SideButton};
use crate::sight::Sight;
use crate::theme;

/// A touch comes with what the mouse would have done, in this many events.
const COMES_WITH: u8 = 2;

#[derive(Default)]
pub struct Touch {
    /// What moved the pointer last. `None` for a mouse.
    tip: Option<Tip>,
    id: Option<u64>,
    /// How many of the next events belong to a touch.
    follow: u8,
    /// What the button of the pen was taken for when it went down.
    pressed_as: Option<PointerButton>,
    /// How hard the pen pressed: the sum, and of how many times.
    force: (f64, u32),
    /// Two fingers were down, and not all are up yet.
    two: bool,
    /// The system took the touch away.
    cancelled: bool,
    /// Stands in for what the system says, in tests.
    pub pretended: Option<Tip>,
    screens: Option<Screens>,
}

impl Touch {
    /// Looks at what comes in before the window does.
    pub fn read(&mut self, events: &mut Vec<Event>, settings: &Settings) {
        self.let_go(events);
        for event in events {
            match event {
                Event::Touch {
                    id, phase, force, ..
                } => {
                    self.follow = COMES_WITH;
                    let is_new = self.id != Some(id.0) || self.tip.is_none();
                    // A second finger does not change what the first is.
                    if (*phase == TouchPhase::Start && !self.two) || is_new && self.id.is_none() {
                        self.id = Some(id.0);
                        let told = self.pretended.or_else(|| board_pen::tip(id.0));
                        self.tip = Some(told.unwrap_or_else(|| board_pen::guess(*force)));
                        self.force = (0.0, 0);
                    }
                    if let Some(force) = force {
                        self.force.0 += f64::from(*force);
                        self.force.1 += 1;
                    }
                    if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                        self.id = None;
                    }
                }
                Event::PointerMoved(_) | Event::PointerGone if self.follow > 0 => self.follow -= 1,
                Event::PointerButton {
                    button, pressed, ..
                } if self.follow > 0 => {
                    self.follow -= 1;
                    if *pressed {
                        let side = self.tip == Some(Tip::PenWithButton);
                        self.pressed_as = side.then_some(match settings.pen_button {
                            SideButton::Menu => PointerButton::Secondary,
                            SideButton::Move => PointerButton::Middle,
                            SideButton::Tip => PointerButton::Primary,
                        });
                    }
                    if let Some(other) = self.pressed_as {
                        *button = other;
                    }
                    if !*pressed {
                        self.pressed_as = None;
                    }
                }
                Event::PointerMoved(_) | Event::PointerButton { .. } => self.tip = None,
                _ => {}
            }
        }
    }

    /// A touch that the system takes away leaves the button down.
    fn let_go(&mut self, events: &mut Vec<Event>) {
        let is_end = |pair: &[Event]| match pair {
            [
                Event::Touch {
                    phase: TouchPhase::Cancel,
                    pos,
                    ..
                },
                Event::PointerGone,
            ] => Some(*pos),
            _ => None,
        };
        let ends = events.windows(2).enumerate();
        let Some((at, pos)) = ends
            .filter_map(|(at, pair)| Some((at, is_end(pair)?)))
            .next()
        else {
            return;
        };
        self.cancelled = true;
        let up = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        };
        events.insert(at + 1, up);
    }

    pub fn take_cancelled(&mut self) -> bool {
        std::mem::take(&mut self.cancelled)
    }

    pub fn has_two(&self) -> bool {
        self.two
    }

    pub fn is_mouse(&self) -> bool {
        self.tip.is_none()
    }

    /// How hard a pen presses at this moment, from 0 to 1. A mouse and a
    /// finger always press the same.
    pub fn pressure(&self, settings: &Settings, force: Option<f32>) -> f32 {
        match (self.tip, force) {
            (None | Some(Tip::Finger), _) | (_, None) => 1.0,
            _ if !settings.pen_pressure => 1.0,
            (_, Some(force)) => force.clamp(0.0, 1.0),
        }
    }

    pub fn is_finger(&self) -> bool {
        self.tip == Some(Tip::Finger)
    }

    /// How much further than a mouse it may miss a handle.
    pub fn reach(&self) -> f32 {
        match self.tip {
            None => 1.0,
            Some(Tip::Finger) => 2.4,
            Some(_) => 1.4,
        }
    }

    /// How much thicker the line gets that a pen draws. One line is of one
    /// width, so it is by how hard it was pressed on the whole.
    pub fn thickness(&self, settings: &Settings) -> f64 {
        let (sum, times) = self.force;
        let is_pen = matches!(self.tip, Some(Tip::Pen | Tip::PenWithButton));
        if settings.pen_pressure && is_pen && times > 0 {
            0.4 + 1.2 * (sum / f64::from(times)).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

impl App {
    /// Two fingers move the board and zoom it. `true` as long as they do.
    pub(crate) fn two_fingers(&mut self, ui: &Ui, response: &Response) -> bool {
        let (fingers, any) = ui.input(|input| (input.multi_touch(), input.any_touches()));
        let Some(fingers) = fingers else {
            let was = self.touch.two;
            self.touch.two &= any;
            return was;
        };
        if !self.touch.two && !response.contains_pointer() {
            return false;
        }
        if !self.touch.two {
            // What the first finger began was not meant.
            self.touch.two = true;
            self.stop_dragging();
            self.drop_hand();
        }
        let middle = response.rect.center();
        let at = fingers.center_pos - middle;
        let view = self.doc.view();
        if let Some(camera) = &mut view.camera {
            let by = fingers.translation_delta;
            camera.drag(Point::new(by.x.into(), by.y.into()));
            if self.settings.fingers_zoom {
                let at = Point::new(at.x.into(), at.y.into());
                camera.zoom_at(at, fingers.zoom_delta.into());
            }
            view.zooming = None;
        }
        if self.doc.is_sketch() && fingers.rotation_delta != 0.0 {
            let by = f64::from(fingers.rotation_delta.to_degrees());
            self.turn_paper(|angle, _| *angle += by);
        }
        true
    }

    /// Whether a finger that goes down here moves the board, and not what
    /// is on it: everywhere but on what is chosen.
    pub(crate) fn finger_looks(&self, scene: &Scene, mouse: &Mouse, sight: &Sight) -> bool {
        if !self.touch.is_finger() || self.cropping.is_some() || self.panels.moves_window {
            return false;
        }
        match self.tool {
            Tool::Draw(_) => return !self.settings.fingers_draw,
            Tool::Select => {}
            _ => return false,
        }
        if !self.settings.finger_moves
            || self
                .pins
                .panel
                .is_some_and(|panel| panel.contains(mouse.at))
        {
            return false;
        }
        if self.is_on_handle(scene, mouse.at, sight) {
            return false;
        }
        let Some(found) = self.hit_at(scene, mouse.on_board, sight) else {
            return true;
        };
        let board = self.doc.editor.board();
        let chosen = self.doc.editor.selection();
        let is_chosen = chosen.contains(&found.id)
            || board.holders(found.id).iter().any(|h| chosen.contains(h));
        let is_written = self.writing.as_ref().is_some_and(|w| w.id == found.id);
        !is_chosen && !is_written
    }

    /// Whether a finger that stays where it is asks for the menu.
    pub(crate) fn waits_for_menu(&self) -> bool {
        self.tool == Tool::Select
            && matches!(
                self.drag,
                None | Some(Drag::Pressed | Drag::Look { moves: false, .. })
            )
    }

    pub(crate) fn starts_erasing(&self) -> bool {
        self.settings.pen_erases && self.touch.tip == Some(Tip::Eraser)
    }

    /// Takes away the drawings between two places.
    pub(crate) fn erase(
        &mut self,
        scene: &Scene,
        ids: &mut Vec<i64>,
        from: Point,
        to: Point,
        sight: &Sight,
    ) {
        const STEPS: i32 = 8;
        let before = ids.len();
        for step in 0..=STEPS {
            let part = f64::from(step) / f64::from(STEPS);
            let at = Point::new(
                from.x + (to.x - from.x) * part,
                from.y + (to.y - from.y) * part,
            );
            if let Some(found) = self.hit_at(scene, at, sight)
                && !ids.contains(&found.id)
                && let Some(node) = scene.node(found.id)
                && matches!(&*node.look, Look::Stroke { .. })
            {
                ids.push(found.id);
            }
        }
        if ids.len() > before {
            self.doc
                .editor
                .live("Erase", |edit| ops::delete(edit, scene, ids));
        }
    }

    /// The room before a task's circle where it is dragged by; more of it
    /// for a finger.
    pub(crate) fn task_grip(&self, task: &board_core::layout::TaskBox) -> Rect {
        let grip = task.grip();
        if self.touch.is_finger() {
            Rect {
                left: grip.left - 1.2 * grip.width(),
                ..grip
            }
        } else {
            grip
        }
    }

    pub fn touch_fields(&mut self, ui: &mut Ui) {
        let screens = *self.touch.screens.get_or_insert_with(board_pen::screens);
        let settings = &mut self.settings;
        let state = |ui: &mut Ui, name: &str, is_there: bool| {
            ui.label(name);
            let words = if is_there {
                tl("✔ Found on this computer")
            } else {
                tl("Not found on this computer")
            };
            ui.label(RichText::new(words).color(theme::faint()));
            ui.end_row();
        };
        state(ui, tl("Touch screen"), screens.touch);
        ui.label(tl("One finger"));
        ui.vertical(|ui| {
            ui.radio_value(&mut settings.finger_moves, true, tl("Moves the board"));
            ui.radio_value(
                &mut settings.finger_moves,
                false,
                tl("Works like the mouse"),
            );
        });
        ui.end_row();
        ui.label(tl("Two fingers"));
        ui.checkbox(&mut settings.fingers_zoom, tl("Zoom as well as move"));
        ui.end_row();
        ui.label(tl("Drawing"));
        ui.checkbox(
            &mut settings.fingers_draw,
            tl("With fingers too, not only the pen"),
        );
        ui.end_row();
        ui.label(tl("Buttons"));
        ui.checkbox(&mut settings.large_buttons, tl("Larger, easier to touch"));
        ui.end_row();
        state(ui, tl("Pen"), screens.pen);
        ui.label(tl("Pressing harder"));
        ui.checkbox(&mut settings.pen_pressure, tl("Draws thicker lines"));
        ui.end_row();
        ui.label(tl("Button on the pen"));
        ui.vertical(|ui| {
            for (button, name) in [
                (SideButton::Menu, tl("Opens the menu")),
                (SideButton::Move, tl("Moves the board")),
                (SideButton::Tip, tl("Nothing special")),
            ] {
                ui.radio_value(&mut settings.pen_button, button, name);
            }
        });
        ui.end_row();
        ui.label(tl("Eraser of the pen"));
        ui.checkbox(&mut settings.pen_erases, tl("Takes drawings away"));
        ui.end_row();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, TouchDeviceId, TouchId, pos2};

    fn touch(phase: TouchPhase, force: f32) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(7),
            phase,
            pos: pos2(1.0, 1.0),
            force: Some(force),
        }
    }

    fn button(pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(1.0, 1.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn taken_for(events: &[Event]) -> Vec<PointerButton> {
        let button = |event: &Event| match event {
            Event::PointerButton { button, .. } => Some(*button),
            _ => None,
        };
        events.iter().filter_map(button).collect()
    }

    #[test]
    fn the_button_of_a_pen_is_another_button_of_the_mouse() {
        let mut state = Touch {
            pretended: Some(Tip::PenWithButton),
            ..Touch::default()
        };
        let mut settings = Settings::default();
        for (setting, wanted) in [
            (SideButton::Menu, PointerButton::Secondary),
            (SideButton::Move, PointerButton::Middle),
            (SideButton::Tip, PointerButton::Primary),
        ] {
            settings.pen_button = setting;
            let moved = Event::PointerMoved(pos2(1.0, 1.0));
            let mut events = vec![
                touch(TouchPhase::Start, 0.3),
                moved,
                button(true),
                touch(TouchPhase::End, 0.3),
                button(false),
                Event::PointerGone,
            ];
            state.read(&mut events, &settings);
            assert_eq!(taken_for(&events), [wanted; 2]);
        }
        // The mouse itself stays as it is.
        let mut events = vec![button(true), button(false)];
        state.read(&mut events, &settings);
        assert_eq!(taken_for(&events), [PointerButton::Primary; 2]);
        assert!(state.tip.is_none());
    }

    #[test]
    fn a_pen_that_presses_harder_draws_thicker() {
        let settings = Settings::default();
        let thickness = |tip, force| {
            let mut state = Touch {
                pretended: Some(tip),
                ..Touch::default()
            };
            let mut events = vec![
                touch(TouchPhase::Start, force),
                touch(TouchPhase::Move, force),
            ];
            state.read(&mut events, &settings);
            state.thickness(&settings)
        };
        assert_eq!(thickness(Tip::Pen, 0.5), 1.0);
        assert!(thickness(Tip::Pen, 0.9) > 1.4 && thickness(Tip::Pen, 0.1) < 0.6);
        assert_eq!(thickness(Tip::Finger, 0.9), 1.0);
    }
}
