//! The window that lets an AI read the boards: any app that speaks the Model
//! Context Protocol, or any other, which is given the words of one board.

use std::path::{Path, PathBuf};

use board_core::connect::apps::{self, AiApp, Connection};
use board_core::{connect, links, tell};
use board_render::FontMeasure;
use eframe::egui::{self, Align, Align2, Layout, RichText, Ui, vec2};

use crate::app::App;
use crate::language::{fill, tl};
use crate::theme;

const WIDTH: f32 = 440.0;

#[derive(Default)]
pub struct Assistant {
    pub is_open: bool,
    /// Whether the apps that are connected now may change boards.
    can_edit: bool,
    /// What was chosen here.
    folder: Option<PathBuf>,
    /// The AI apps on this computer and what they were told, as it was when
    /// the window opened or when that last changed.
    apps: Vec<(AiApp, Option<Connection>)>,
    /// The app that has to be opened again.
    changed: Option<&'static str>,
}

enum Change {
    Connect,
    Disconnect,
}

/// Things to ask, about the open board when it has a name.
fn examples(board: Option<&str>, group: Option<&str>) -> Vec<String> {
    let board = board.unwrap_or(tl("my last board"));
    let mut examples = vec![
        fill("Give me an overview of {board}", &[("board", board)]),
        fill("What changed on {board} this month?", &[("board", board)]),
        fill("What is still to do on {board}?", &[("board", board)]),
    ];
    examples.push(match group {
        Some(group) => fill(
            "Describe the pictures in \"{group}\" on {board}",
            &[("group", group), ("board", board)],
        ),
        None => fill("Describe the pictures on {board}", &[("board", board)]),
    });
    examples
}

fn heading(ui: &mut Ui, words: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(words).strong());
}

fn faint(words: &str) -> RichText {
    RichText::new(words).small().color(theme::faint())
}

impl App {
    pub fn open_assistant(&mut self) {
        self.assistant.is_open = !self.assistant.is_open;
        self.assistant.changed = None;
        self.look_for_ai_apps();
        let mut told = self
            .assistant
            .apps
            .iter()
            .filter_map(|(_, told)| told.as_ref());
        self.assistant.can_edit = told.any(|told| told.can_edit);
    }

    fn look_for_ai_apps(&mut self) {
        let places = if self.is_alone {
            apps::Places::pretended()
        } else {
            apps::Places::here()
        };
        let found = places.map(|places| apps::found(&places));
        let found = found.into_iter().flatten();
        self.assistant.apps = found
            .map(|app| {
                let connection = app.connection();
                (app, connection)
            })
            .collect();
    }

    pub fn assistant_window(&mut self, ctx: &egui::Context) {
        if !self.assistant.is_open {
            return;
        }
        let mut is_open = true;
        egui::Window::new(tl("Connect to AI"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                // In a low window it scrolls, and only then.
                let room = self.canvas_area.height() - 90.0;
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        self.assistant_fields(ui);
                    });
            });
        self.assistant.is_open &= is_open;
    }

    /// The folder that is offered: what was chosen, or where the open board
    /// is, or the last one.
    fn assistant_folder(&self) -> Option<PathBuf> {
        let last = self.settings.recent.first();
        let around = self.doc.path.as_ref().or(last);
        let chosen = self.assistant.folder.as_deref();
        chosen
            .or_else(|| around.and_then(|board| board.parent()))
            .map(Path::to_owned)
    }

    fn assistant_fields(&mut self, ui: &mut Ui) {
        ui.label(tl(
            "Ask an AI about your boards: what is written on them and where, what was done \
             when, and what the pictures show.",
        ));
        heading(ui, tl("AI apps with MCP"));
        self.assistant_connection(ui);
        heading(ui, tl("Any other AI"));
        ui.label(tl(
            "Copy everything written on this board and paste it in the AI. The pictures do not \
             go along.",
        ));
        if ui.button(tl("Copy Board Text")).clicked() {
            let board = self.doc.editor.board();
            let links = links::all(board, &mut FontMeasure(ui.ctx()));
            let words = tell::read(board, &links);
            self.clipboard.set_text(&words);
            self.say(tl("Copied. Paste it in the AI."));
        }
        self.assistant_examples(ui);
        ui.add_space(6.0);
        ui.separator();
        ui.label(faint(if self.assistant.can_edit {
            tl(
                "An AI app works on the saved file. Save before you ask, and press Reload here \
                 after it changed something. What it reads goes to that AI, like anything you \
                 write there.",
            )
        } else {
            tl(
                "An AI app reads the saved file, so save first. It cannot change a board. What \
                 it reads goes to that AI, like anything you write there.",
            )
        }));
    }

    fn assistant_connection(&mut self, ui: &mut Ui) {
        let folder = self.assistant_folder();
        ui.horizontal(|ui| {
            if ui.button(tl("Choose…")).clicked() && !self.is_alone {
                let mut dialog = rfd::FileDialog::new();
                if let Some(folder) = &folder {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(chosen) = dialog.pick_folder() {
                    self.assistant.folder = Some(chosen);
                }
            }
            let text = match &folder {
                Some(folder) => folder.display().to_string(),
                None => tl("No folder chosen").to_owned(),
            };
            // The end says which folder it is, so the beginning gives way.
            let name = folder.as_ref().and_then(|folder| folder.file_name());
            let shown = match name {
                Some(name) if text.chars().count() > 48 => {
                    let name = name.to_string_lossy();
                    format!("…{}{name}", std::path::MAIN_SEPARATOR)
                }
                _ => text.clone(),
            };
            ui.add(egui::Label::new(shown).wrap_mode(egui::TextWrapMode::Truncate))
                .on_hover_text(text);
        });
        ui.label(faint(tl(
            "All boards in this folder, and in the folders inside it.",
        )));
        if let (Some(folder), Some(board)) = (&folder, &self.doc.path)
            && !board.starts_with(folder)
        {
            let words = tl("The board that is open is not in this folder.");
            ui.label(RichText::new(words).small().color(theme::warning()));
        }
        let Some(program) = connect::program() else {
            let words = tl(
                "The part of BoardCraft that the AI talks to is missing. Install BoardCraft \
                 again.",
            );
            ui.label(RichText::new(words).color(theme::warning()));
            return;
        };
        let folder = folder.unwrap_or_default();
        ui.checkbox(
            &mut self.assistant.can_edit,
            tl("Let the AI change the boards too"),
        );
        if self.assistant.can_edit {
            ui.label(faint(&fill(
                "It can add notes, tasks, groups and arrows, change words and move things. It \
                 cannot delete anything. Before that, a copy of the board is kept beside it, in \
                 the folder {folder}.",
                &[("folder", connect::KEPT)],
            )));
        }
        let to = Connection {
            program,
            folder,
            can_edit: self.assistant.can_edit,
        };
        if !self.assistant.apps.is_empty() {
            self.assistant_apps(ui, &to);
            heading(ui, tl("Other AI apps with MCP"));
        }
        ui.label(tl(
            "Paste this in the settings of the AI app, where it says MCP. Then close the app \
             completely and open it again.",
        ));
        ui.horizontal(|ui| {
            let is_ready = !to.folder.as_os_str().is_empty();
            let settings =
                egui::Button::new(tl("Copy Settings")).fill(theme::accent().gamma_multiply(0.6));
            let command = egui::Button::new(tl("Copy Command"));
            for (button, text) in [
                (settings, connect::settings(&to)),
                (command, connect::command(&to)),
            ] {
                let button = button.min_size(vec2(120.0, 30.0));
                let button = ui.add_enabled(is_ready, button).on_hover_text(&text);
                if button.clicked() && self.has_reader() {
                    self.clipboard.set_text(&text);
                    self.say(tl("Copied. Paste it in the AI."));
                }
            }
        });
    }

    /// Puts the program that the AI app will start in its place. Without it
    /// there is nothing to connect to.
    fn has_reader(&mut self) -> bool {
        let Err(error) = connect::ready() else {
            return true;
        };
        self.say(&fill(
            "The part of BoardCraft that the AI talks to could not be copied: {error}",
            &[("error", &error.to_string())],
        ));
        false
    }

    /// The AI apps that were found, each with its buttons.
    fn assistant_apps(&mut self, ui: &mut Ui, to: &Connection) {
        heading(ui, tl("On this computer"));
        let mut asked = None;
        for (at, (app, connection)) in self.assistant.apps.iter().enumerate() {
            let row = vec2(ui.available_width(), 30.0);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                let has_folder = !to.folder.as_os_str().is_empty();
                let button = |ui: &mut Ui, words, is_main: bool| {
                    let mut button = egui::Button::new(words).min_size(vec2(92.0, 26.0));
                    if is_main {
                        button = button.fill(theme::accent().gamma_multiply(0.6));
                    }
                    // The hover names the app: several buttons say the same.
                    ui.add_enabled(!is_main || has_folder, button)
                        .on_hover_text(app.name)
                        .clicked()
                };
                if connection.is_some() && button(ui, tl("Remove"), false) {
                    asked = Some((at, Change::Disconnect));
                }
                let words = match connection {
                    None => Some(tl("Add")),
                    Some(now) if has_folder && now != to => Some(tl("Update")),
                    Some(_) => None,
                };
                if words.is_some_and(|words| button(ui, words, true)) {
                    asked = Some((at, Change::Connect));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(app.name);
                    let Some(now) = connection else {
                        return;
                    };
                    let name = now.folder.file_name().unwrap_or(now.folder.as_os_str());
                    let name = name.to_string_lossy();
                    let words = if now.can_edit {
                        fill("Reads and changes {folder}", &[("folder", &name)])
                    } else {
                        fill("Reads {folder}", &[("folder", &name)])
                    };
                    let label = egui::Label::new(faint(&words)).truncate();
                    ui.add(label)
                        .on_hover_text(now.folder.display().to_string());
                });
            });
        }
        if let Some(app) = self.assistant.changed {
            let words = fill(
                "Now close {app} completely and open it again.",
                &[("app", app)],
            );
            ui.label(RichText::new(words).color(theme::warning()));
        }
        ui.label(faint(tl(
            "Before each change, a copy of the settings of the app is kept beside them.",
        )));
        if let Some((at, change)) = asked {
            self.change_ai_app(at, &change, to);
        }
    }

    fn change_ai_app(&mut self, at: usize, change: &Change, to: &Connection) {
        if matches!(change, Change::Connect) && !self.has_reader() {
            return;
        }
        let app = &self.assistant.apps[at].0;
        let name = app.name;
        let done = match change {
            Change::Connect => app.connect(to),
            Change::Disconnect => app.disconnect(),
        };
        match done {
            Ok(()) => self.assistant.changed = Some(name),
            Err(problem) => {
                eprintln!("boardcraft: {name}: {problem}");
                self.assistant.changed = None;
                self.say(&fill(
                    "The settings of {app} could not be changed, and are as they were. Use Copy \
                     Settings.",
                    &[("app", name)],
                ));
            }
        }
        self.look_for_ai_apps();
    }

    fn assistant_examples(&mut self, ui: &mut Ui) {
        let path = self.doc.path.as_ref();
        let board = path.and_then(|path| path.file_stem());
        let board = board.map(|name| name.to_string_lossy().into_owned());
        let group = {
            let board = self.doc.editor.board();
            let chosen = self.doc.editor.selection().iter();
            let mut groups = chosen
                .filter_map(|id| board.item(*id))
                .chain(board.items.values().map(AsRef::as_ref))
                .filter(|item| item.kind == "group")
                .map(|item| item.text("title").trim());
            groups.find(|title| !title.is_empty()).map(str::to_owned)
        };
        heading(ui, tl("Then ask, for example"));
        for example in examples(board.as_deref(), group.as_deref()) {
            let button = egui::Button::new(&example)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .min_size(vec2(WIDTH, 26.0));
            if ui.add(button).on_hover_text(tl("Copy")).clicked() {
                self.clipboard.set_text(&example);
                self.say(tl("Copied. Paste it in the AI."));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_name_the_board_and_a_group() {
        let named = examples(Some("Radio"), Some("Battery"));
        assert!(named.iter().all(|example| example.contains("Radio")));
        assert!(named[3].contains("\"Battery\""));
        let unnamed = examples(None, None);
        assert!(
            unnamed
                .iter()
                .all(|example| example.contains("my last board"))
        );
    }
}
