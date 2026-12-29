//! The settings, in parts: what they are about on the left, and the
//! settings of that part beside it.

use board_core::board::Color;
use eframe::egui::{self, Align2, Key, RichText, Ui, vec2};

use crate::app::App;
use crate::commands::{COMMANDS, Command, Menu, Shortcuts, entry, meet, write_keys};
use crate::language::{self, fill, tl};
use crate::settings::Theme;
use crate::theme;
use crate::widgets::{Picked, color_button};

const SIZE: egui::Vec2 = vec2(700.0, 440.0);
const LIST_WIDTH: f32 = 150.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Board,
    Elements,
    Language,
    Mouse,
    Touch,
    Puck,
    Shortcuts,
}

impl Tab {
    pub const ALL: [(Self, &str); 8] = [
        (Self::General, "General"),
        (Self::Board, "Board"),
        (Self::Elements, "Elements"),
        (Self::Language, "Language"),
        (Self::Mouse, "Mouse"),
        (Self::Touch, "Pen and Touch"),
        (Self::Puck, "3D Mouse"),
        (Self::Shortcuts, "Shortcuts"),
    ];
}

/// Names on the left, and what can be changed on the right.
fn fields(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(("settings", id))
        .num_columns(2)
        .min_col_width(170.0)
        .spacing(vec2(20.0, 10.0))
        .show(ui, add);
}

impl App {
    pub fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.panels.settings {
            self.panels.new_keys = None;
            return;
        }
        let mut is_open = true;
        let room = self.canvas_area.size() - vec2(24.0, 60.0);
        egui::Window::new(tl("Settings"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(SIZE.min(room))
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                let size = ui.available_size();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(LIST_WIDTH);
                        ui.set_height(size.y);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        self.tab_list(ui);
                    });
                    let (line, _) = ui.allocate_exact_size(vec2(9.0, size.y), egui::Sense::hover());
                    let edge = egui::Stroke::new(1.0, theme::edge());
                    ui.painter().vline(line.center().x, line.y_range(), edge);
                    let tab = self.panels.settings_tab;
                    egui::ScrollArea::vertical()
                        .id_salt(("settings", tab as u8))
                        .auto_shrink(false)
                        .show(ui, |ui| ui.vertical(|ui| self.tab_fields(ui, tab)));
                });
            });
        self.panels.settings &= is_open;
    }

    fn tab_list(&mut self, ui: &mut Ui) {
        for (tab, name) in Tab::ALL {
            let is_chosen = self.panels.settings_tab == tab;
            let button = egui::Button::selectable(is_chosen, tl(name))
                .min_size(vec2(LIST_WIDTH, 30.0))
                .right_text("");
            if ui.add(button).clicked() {
                self.panels.settings_tab = tab;
                self.panels.new_keys = None;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let button = egui::Button::new(tl("Reset…")).min_size(vec2(LIST_WIDTH, 30.0));
            let button = ui.add(button);
            // What to reset is asked, so one wrong click changes nothing.
            egui::Popup::menu(&button).show(|ui| {
                ui.set_max_width(260.0);
                let words = tl("Your boards and the words you added stay as they are.");
                ui.label(RichText::new(words).color(theme::faint()));
                ui.add_space(4.0);
                if ui.button(tl("Only This Page")).clicked() {
                    self.reset_settings(ui.ctx(), Some(self.panels.settings_tab));
                }
                if ui.button(tl("All Settings")).clicked() {
                    self.reset_settings(ui.ctx(), None);
                }
            });
        });
    }

    fn reset_settings(&mut self, ctx: &egui::Context, only: Option<Tab>) {
        let before = self.settings.clone();
        self.settings.reset(only);
        self.panels.new_keys = None;
        self.use_shortcuts();
        if self.settings.language != before.language {
            self.speak(ctx);
        }
        // These two do more than change a setting.
        for (is_other, command) in [
            (
                self.settings.always_on_top != before.always_on_top,
                Command::OnTop,
            ),
            (
                self.settings.hide_menu != before.hide_menu,
                Command::HideMenu,
            ),
        ] {
            if is_other {
                match command {
                    Command::OnTop => self.settings.always_on_top = before.always_on_top,
                    _ => self.settings.hide_menu = before.hide_menu,
                }
                self.run(ctx, command);
            }
        }
    }

    fn tab_fields(&mut self, ui: &mut Ui, tab: Tab) {
        let before = self.settings.clone();
        match tab {
            Tab::General => self.general_fields(ui),
            Tab::Board => self.board_fields(ui),
            Tab::Elements => self.element_fields(ui),
            Tab::Language => self.language_fields(ui),
            Tab::Mouse => self.mouse_fields(ui),
            Tab::Touch => fields(ui, "touch", |ui| self.touch_fields(ui)),
            Tab::Puck => fields(ui, "puck", |ui| self.puck_fields(ui)),
            Tab::Shortcuts => self.shortcut_fields(ui),
        }
        if self.settings != before {
            self.settings_changed = true;
        }
    }

    fn color_field(&mut self, ui: &mut Ui, name: &str, color: fn(&mut Self) -> &mut Color) {
        ui.label(name);
        let legend = self.legend_colors();
        let now = *color(self);
        if let Some(Picked::Color(new)) = color_button(ui, None, Some(now), &legend, name, None) {
            *color(self) = new;
        }
        ui.end_row();
    }

    fn general_fields(&mut self, ui: &mut Ui) {
        let (mut on_top, mut hide_menu) = (self.settings.always_on_top, self.settings.hide_menu);
        fields(ui, "general", |ui| {
            self.theme_fields(ui);
            ui.label(tl("Size of buttons and menus"));
            size_choice(ui, &mut self.settings.interface_size);
            ui.end_row();
            ui.label(tl("Automatic saving"));
            ui.horizontal(|ui| {
                let settings = &mut self.settings;
                ui.checkbox(&mut settings.autosave, tl("Save every"));
                let minutes = egui::DragValue::new(&mut settings.autosave_minutes)
                    .range(1.0..=120.0)
                    .max_decimals(0)
                    .suffix(format!(" {}", tl("min")));
                ui.add_enabled(settings.autosave, minutes);
            });
            ui.end_row();
            ui.label(tl("Window"));
            ui.checkbox(&mut on_top, tl("Always on top"));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut hide_menu, tl("Hide the menu"));
            ui.end_row();
            ui.label(tl("Reading"));
            let reading = &mut self.settings.reading;
            ui.checkbox(reading, tl("Bold beginnings of words"));
            ui.end_row();
            ui.label(tl("Pasted links"));
            let previews = &mut self.settings.link_previews;
            ui.checkbox(previews, tl("Get the picture of the page"));
            ui.end_row();
            ui.label(tl("Music Player"));
            ui.checkbox(&mut self.settings.music, tl("Show it"));
            ui.end_row();
            for (name, size) in [
                (
                    tl("Size of the calculator"),
                    &mut self.settings.calculator_size,
                ),
                (tl("Size of the clock"), &mut self.settings.clock_size),
            ] {
                ui.label(name);
                let slider = egui::Slider::new(size, 0.7..=2.0)
                    .step_by(0.05)
                    .custom_formatter(|size, _| format!("{:.0} %", size * 100.0))
                    .custom_parser(|text| {
                        let percent = board_core::calc::read(text.trim_end_matches('%'))?;
                        Some(percent / 100.0)
                    });
                ui.add(slider);
                ui.end_row();
            }
            ui.label(tl("New versions"));
            let mut looks = self.settings.update_looks == Some(true);
            if ui
                .checkbox(&mut looks, tl("Look for one every day"))
                .changed()
            {
                self.settings.update_looks = Some(looks);
            }
            ui.end_row();
        });
        if on_top != self.settings.always_on_top {
            self.run(ui.ctx(), Command::OnTop);
        }
        if hide_menu != self.settings.hide_menu {
            self.run(ui.ctx(), Command::HideMenu);
        }
    }

    fn theme_fields(&mut self, ui: &mut Ui) {
        let mut theme = self.settings.theme;
        ui.label(tl("Theme"));
        ui.horizontal(|ui| {
            for (choice, name) in
                Theme::ALL
                    .into_iter()
                    .zip([tl("Dark"), tl("Light"), tl("Custom")])
            {
                ui.radio_value(&mut theme, choice, name);
            }
        });
        ui.end_row();
        self.settings.use_theme(theme);
        if theme == Theme::Custom {
            self.color_field(ui, tl("Panels"), |app| {
                &mut app.settings.custom_colors_mut()[0]
            });
            self.color_field(ui, tl("Text"), |app| {
                &mut app.settings.custom_colors_mut()[1]
            });
            self.color_field(ui, tl("Highlights"), |app| {
                &mut app.settings.custom_colors_mut()[2]
            });
            self.color_field(ui, tl("Background"), |app| &mut app.settings.canvas);
            self.color_field(ui, tl("Grid colour"), |app| &mut app.settings.grid_color);
        }
    }

    /// The language of the program and those of the notes, which have
    /// nothing to do with each other.
    fn language_fields(&mut self, ui: &mut Ui) {
        let mut language = self.settings.language.clone();
        ui.label(RichText::new(tl("Menus and buttons")).strong());
        ui.add_space(6.0);
        fields(ui, "language", |ui| {
            ui.label(tl("Language"));
            if language_choice(ui, &mut language) && !self.panels.has_every_letter {
                // Each language is written in itself.
                let mut letters = vec![language::spoken()];
                letters.extend(["zh-hans", "ko", "hi"]);
                board_render::install_fonts(ui.ctx(), &letters);
                self.panels.has_every_letter = true;
            }
            ui.end_row();
        });
        if language != self.settings.language {
            self.settings.language = language;
            self.speak(ui.ctx());
        }
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(RichText::new(tl("Spelling")).strong());
        let words = tl("The languages you write in. They do not change with the menus.");
        ui.label(RichText::new(words).color(theme::faint()));
        ui.add_space(6.0);
        fields(ui, "spelling", |ui| self.spelling_fields(ui));
    }

    /// Speaks the language that was chosen, from the next frame on.
    pub fn speak(&mut self, ctx: &egui::Context) {
        language::speak(&self.settings.language);
        board_render::install_fonts(ctx, &[language::spoken()]);
        self.panels.has_every_letter = false;
        ctx.request_repaint();
    }

    fn board_fields(&mut self, ui: &mut Ui) {
        fields(ui, "board", |ui| {
            self.color_field(ui, tl("Background"), |app| &mut app.settings.canvas);
            let settings = &mut self.settings;
            ui.label(tl("Grid"));
            ui.checkbox(&mut settings.grid, tl("Show it"));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut settings.snap_to_grid, tl("Snap to it"));
            ui.end_row();
            ui.label(tl("Made of"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.grid_dots, true, tl("Dots"));
                ui.radio_value(&mut settings.grid_dots, false, tl("Lines"));
            });
            ui.end_row();
            ui.label(tl("Distance"));
            ui.add(egui::DragValue::new(&mut settings.grid_size).range(4.0..=10_000.0));
            ui.end_row();
            self.color_field(ui, tl("Grid colour"), |app| &mut app.settings.grid_color);
        });
    }

    fn element_fields(&mut self, ui: &mut Ui) {
        fields(ui, "elements", |ui| {
            self.color_field(ui, tl("New notes"), |app| &mut app.settings.note_color);
            self.color_field(ui, tl("New lines"), |app| &mut app.settings.line_color);
            let settings = &mut self.settings;
            ui.label(tl("Gap when arranging"));
            ui.add(egui::DragValue::new(&mut settings.gap).range(0.0..=1000.0));
            ui.end_row();
            ui.label(tl("Text in the Pins panel"));
            let points = egui::DragValue::new(&mut settings.pin_points)
                .range(6.0..=48.0)
                .suffix(" pt");
            ui.add(points);
            ui.end_row();
        });
    }

    fn mouse_fields(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        fields(ui, "mouse", |ui| {
            ui.label(tl("Wheel towards you"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.wheel_pulls, true, tl("Comes closer"));
                ui.radio_value(&mut settings.wheel_pulls, false, tl("Goes away"));
            });
            ui.end_row();
            ui.label(tl("Zoom speed"));
            ui.add(egui::Slider::new(&mut settings.wheel_speed, 1.0..=10.0).step_by(1.0));
            ui.end_row();
        });
    }

    fn shortcut_fields(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new(tl(
                "Click the keys of a command, then press the new ones. Del for none.",
            ))
            .color(theme::faint()),
        );
        self.take_new_keys(ui.ctx());
        for (menu, name) in Menu::ALL {
            ui.add_space(6.0);
            ui.label(RichText::new(tl(name)).strong());
            egui::Grid::new(("shortcuts", name))
                .num_columns(3)
                .min_col_width(110.0)
                .spacing(vec2(20.0, 4.0))
                .striped(true)
                .show(ui, |ui| {
                    for entry in COMMANDS.iter().filter(|entry| entry.menu == menu) {
                        ui.label(tl(entry.name).trim_end_matches('…'));
                        let waits = self.panels.new_keys == Some(entry.command);
                        let keys = match self.shortcuts.text(entry.command) {
                            _ if waits => tl("Press the keys…").to_owned(),
                            keys if keys.is_empty() => "—".to_owned(),
                            keys => keys,
                        };
                        let button = egui::Button::new(keys).min_size(vec2(120.0, 0.0));
                        if ui.add(button.selected(waits)).clicked() {
                            self.panels.new_keys = (!waits).then_some(entry.command);
                        }
                        let is_changed = self
                            .settings
                            .shortcuts
                            .iter()
                            .any(|(id, _)| *id == entry.id);
                        if is_changed {
                            if ui.small_button(tl("Usual")).clicked() {
                                self.settings.shortcuts.retain(|(id, _)| *id != entry.id);
                                self.use_shortcuts();
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
        }
    }

    fn take_new_keys(&mut self, ctx: &egui::Context) {
        let Some(command) = self.panels.new_keys else {
            return;
        };
        let events = ctx.input(|input| input.events.clone());
        let pressed = events.into_iter().find_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((key, modifiers)),
            egui::Event::Copy => Some((Key::C, egui::Modifiers::COMMAND)),
            egui::Event::Cut => Some((Key::X, egui::Modifiers::COMMAND)),
            egui::Event::Paste(_) => Some((Key::V, egui::Modifiers::COMMAND)),
            _ => None,
        });
        let Some((key, modifiers)) = pressed else {
            return;
        };
        self.panels.new_keys = None;
        if key == Key::Escape {
            return;
        }
        let keys = if key == Key::Delete && !modifiers.any() {
            String::new()
        } else {
            let mut plain = egui::Modifiers::NONE;
            plain.alt = modifiers.alt;
            plain.shift = modifiers.shift;
            plain.command = modifiers.command || modifiers.ctrl;
            write_keys(egui::KeyboardShortcut::new(plain, key))
        };
        // Only one command can have them.
        let other = COMMANDS.iter().find(|entry| {
            entry.command != command
                && !keys.is_empty()
                && meet(entry.command, command)
                && self
                    .shortcuts
                    .all()
                    .iter()
                    .any(|(other, owner)| *owner == entry.command && write_keys(*other) == keys)
        });
        let mut change = |id: &str, keys: &str| {
            self.settings.shortcuts.retain(|(other, _)| other != id);
            self.settings
                .shortcuts
                .push((id.to_owned(), keys.to_owned()));
        };
        change(entry(command).id, &keys);
        if let Some(other) = other {
            change(other.id, "");
            let name = tl(other.name).trim_end_matches('…');
            self.say(&fill(
                "{keys} was for \"{name}\", which has no keys now.",
                &[("keys", &keys), ("name", name)],
            ));
        }
        self.use_shortcuts();
    }

    fn use_shortcuts(&mut self) {
        self.shortcuts = Shortcuts::new(&self.settings.shortcuts);
        self.settings_changed = true;
    }
}

/// The languages to choose from, and whether they are on show.
/// Interface sizes to choose from, in hundredths.
const SIZES: [u8; 8] = [75, 90, 100, 110, 125, 150, 175, 200];

fn size_choice(ui: &mut Ui, chosen: &mut Option<f64>) {
    let in_words = |size: f64| format!("{:.0} %", size * 100.0);
    let fits = tl("To fit the window");
    egui::ComboBox::from_id_salt("interface size")
        .selected_text(chosen.map_or(fits.to_owned(), in_words))
        .width(200.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, None, fits);
            for size in SIZES.map(|size| f64::from(size) / 100.0) {
                ui.selectable_value(chosen, Some(size), in_words(size));
            }
        });
}

fn language_choice(ui: &mut Ui, chosen: &mut String) -> bool {
    let all = language::all();
    let same = tl("Same as the computer");
    let now = all.iter().find(|(id, _)| id == chosen);
    egui::ComboBox::from_id_salt("language")
        .selected_text(now.map_or(same, |(_, name)| name))
        .width(200.0)
        .height(320.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, language::AUTO.to_owned(), same);
            for (id, name) in all {
                ui.selectable_value(chosen, id.to_owned(), name);
            }
        })
        .inner
        .is_some()
}
