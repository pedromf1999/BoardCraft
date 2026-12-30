//! The tools beside the paper, and what can be set about them above it.

use board_core::board::Color;
use board_sketch::Kind;
use board_sketch::brush::{LARGEST, SMALLEST};
use eframe::egui::{self, RichText, ScrollArea, Slider, Ui, Vec2, vec2};

use super::hand::Tool;
use crate::app::App;
use crate::commands::Command;
use crate::icons::Icon;
use crate::language::tl;
use crate::theme;
use crate::widgets::{Picked, button_side, color_button, divider, icon_button, named_button};

/// A slider in hundredths for something from 0 to 1.
fn percent(ui: &mut Ui, name: &str, value: &mut f32, least: f32) -> bool {
    let mut shown = *value * 100.0;
    let slider = Slider::new(&mut shown, least * 100.0..=100.0)
        .fixed_decimals(0)
        .suffix("%");
    let is_changed = labeled(ui, name, slider);
    if is_changed {
        *value = shown / 100.0;
    }
    is_changed
}

fn labeled(ui: &mut Ui, name: &str, slider: Slider<'_>) -> bool {
    // The name and the slider stay on one line.
    let words = RichText::new(name).color(theme::faint());
    let width = 90.0 + 48.0 + 8.0 * name.chars().count() as f32 + 12.0;
    ui.allocate_ui_with_layout(
        vec2(width, button_side(ui)),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().slider_width = 90.0;
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(words);
            ui.add(slider).changed()
        },
    )
    .inner
}

impl App {
    /// A button that runs a command, and shows whether it is on.
    fn sketch_button(&mut self, ui: &mut Ui, icon: Icon, command: Command) -> bool {
        let is_on = self.is_on(command);
        let hint = self.hint(command);
        ui.add_enabled_ui(self.can_run(command), |ui| {
            icon_button(ui, icon, is_on, &hint).clicked()
        })
        .inner
    }

    pub fn sketch_tools(&mut self, ui: &mut Ui) {
        let tools: [&[(Icon, Command)]; 4] = [
            &[
                (Icon::Pencil, Command::Pencil),
                (Icon::Pen, Command::Pen),
                (Icon::Marker, Command::Marker),
                (Icon::Paint, Command::Paint),
                (Icon::Airbrush, Command::Airbrush),
                (Icon::Smudge, Command::Smudge),
                (Icon::Eraser, Command::Eraser),
            ],
            &[
                (Icon::Bucket, Command::Fill),
                (Icon::Dropper, Command::PickColor),
                (Icon::Line, Command::PaintLine),
                (Icon::Square, Command::PaintBox),
                (Icon::Circle, Command::PaintOval),
            ],
            &[
                (Icon::ChooseBox, Command::ChooseBox),
                (Icon::Lasso, Command::Lasso),
                (Icon::Move, Command::MoveLayer),
            ],
            &[
                (Icon::Mirror, Command::Mirror),
                (Icon::TurnLeft, Command::TurnViewLeft),
                (Icon::TurnRight, Command::TurnViewRight),
                (Icon::FlipHorizontal, Command::FlipView),
            ],
        ];
        let side = button_side(ui);
        let mut run = None;
        let bar = egui::Panel::left("sketch tools")
            .resizable(false)
            .exact_size(side + 10.0)
            .frame(egui::Frame::new().fill(theme::panel()).inner_margin(5))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                        for (at, group) in tools.into_iter().enumerate() {
                            if at > 0 {
                                divider(ui);
                            }
                            for (icon, command) in group {
                                if self.sketch_button(ui, *icon, *command) {
                                    run = Some(*command);
                                }
                            }
                        }
                    });
            });
        crate::tutorial::mark(ui.ctx(), crate::tutorial::Spot::Brushes, bar.response.rect);
        if let Some(command) = run {
            self.run(ui.ctx(), command);
        }
    }

    pub fn sketch_bar(&mut self, ui: &mut Ui) {
        let mut run = None;
        egui::Panel::top("sketch bar").show(ui, |ui| {
            ui.add_space(2.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let has_part = self
                    .doc
                    .sketch()
                    .is_some_and(|session| session.sketch.choice().is_some());
                let name = if has_part {
                    tl("Copy the Selection")
                } else {
                    tl("Copy the Sketch")
                };
                let hint = tl("As a picture, to paste in any program or AI app");
                ui.scope(|ui| {
                    if named_button(ui, Icon::Copy, name, hint).clicked() {
                        run = Some(Command::CopySketch);
                    }
                });
                divider(ui);
                let room = vec2(ui.available_width(), 0.0);
                let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
                ui.allocate_ui_with_layout(room, layout, |ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
                    for (icon, command) in
                        [(Icon::Undo, Command::Undo), (Icon::Redo, Command::Redo)]
                    {
                        if self.sketch_button(ui, icon, command) {
                            run = Some(command);
                        }
                    }
                    divider(ui);
                    self.tool_fields(ui, &mut run);
                });
            });
            ui.add_space(2.0);
        });
        if let Some(command) = run {
            self.run(ui.ctx(), command);
        }
    }

    /// What can be set about the tool in the hand.
    fn tool_fields(&mut self, ui: &mut Ui, run: &mut Option<Command>) {
        let tool = self.hand.tool;
        let kind = match tool {
            Tool::Fill => Some(self.hand.painter),
            _ => self.hand.brush(),
        };
        let Some(kind) = kind else {
            self.placing_buttons(ui, run);
            return;
        };
        let mut brush = self.settings.brush(kind);
        let before = brush;
        if !matches!(kind, Kind::Eraser | Kind::Smudge) {
            let Color([r, g, b, _]) = self.settings.sketch_color;
            let now = Color([r, g, b, (brush.opacity * 255.0).round() as u8]);
            let picked = color_button(ui, None, Some(now), &[], tl("Colour"), None);
            if let Some(Picked::Color(Color([r, g, b, a]))) = picked {
                self.settings.sketch_color = Color([r, g, b, 255]);
                self.settings_changed = true;
                if a != now.0[3] {
                    brush.opacity = (f32::from(a) / 255.0).max(0.01);
                }
            }
        }
        if tool != Tool::Fill {
            let slider = Slider::new(&mut brush.size, SMALLEST..=LARGEST)
                .logarithmic(true)
                .fixed_decimals(0);
            labeled(ui, tl("Size"), slider);
        }
        percent(ui, tl("Opacity"), &mut brush.opacity, 0.01);
        if tool == Tool::Fill {
            percent(ui, tl("Similar colours"), &mut self.hand.tolerance, 0.0);
        } else {
            percent(ui, tl("Hardness"), &mut brush.hardness, 0.0);
        }
        if let Tool::Brush(_) = tool {
            percent(ui, tl("Steady hand"), &mut brush.steady, 0.0);
            divider(ui);
            if icon_button(
                ui,
                Icon::Pressure,
                brush.size_by_pressure,
                tl("Pressing the pen harder makes the line wider"),
            )
            .clicked()
            {
                brush.size_by_pressure = !brush.size_by_pressure;
            }
            if icon_button(
                ui,
                Icon::Gray,
                brush.opacity_by_pressure,
                tl("Pressing the pen harder makes the colour stronger"),
            )
            .clicked()
            {
                brush.opacity_by_pressure = !brush.opacity_by_pressure;
            }
        }
        if brush != before {
            self.settings.set_brush(brush);
            self.settings_changed = true;
        }
    }

    /// For the tools that choose and move.
    fn placing_buttons(&mut self, ui: &mut Ui, run: &mut Option<Command>) {
        let hint = match self.hand.tool {
            Tool::Pick => tl("Click the colour you want."),
            Tool::Move => {
                tl("Drag to move. The corners resize it, and just outside them it turns.")
            }
            _ => tl("Drag around what you want. Shift adds to it, Alt takes away."),
        };
        if self.hand.tool != Tool::Pick {
            for (icon, command) in [
                (Icon::FlipHorizontal, Command::FlipHorizontal),
                (Icon::FlipVertical, Command::FlipVertical),
                (Icon::TurnLeft, Command::TurnLeft),
                (Icon::TurnRight, Command::TurnRight),
                (Icon::Delete, Command::Delete),
            ] {
                if self.sketch_button(ui, icon, command) {
                    *run = Some(command);
                }
            }
            divider(ui);
            for command in [Command::SelectNone, Command::TurnChoice] {
                let button = egui::Button::new(tl(crate::commands::entry(command).name));
                if ui.add_enabled(self.can_run(command), button).clicked() {
                    *run = Some(command);
                }
            }
        }
        ui.label(RichText::new(hint).color(theme::faint()));
    }
}
