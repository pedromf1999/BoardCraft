//! The window that lets an AI read the boards: any app that speaks the Model
//! Context Protocol, or any other, which is given the words of one board.

use std::path::{Path, PathBuf};

use board_core::{connect, tell};
use eframe::egui::{self, Align2, Color32, RichText, Ui, vec2};

use crate::app::App;
use crate::language::{fill, tl};
use crate::theme::{ACCENT, FAINT};

const WARNING: Color32 = Color32::from_rgb(242, 201, 76);
const WIDTH: f32 = 440.0;

#[derive(Default)]
pub struct Assistant {
    pub is_open: bool,
    /// What was chosen here.
    folder: Option<PathBuf>,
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
    RichText::new(words).small().color(FAINT)
}

impl App {
    pub fn open_assistant(&mut self) {
        self.assistant.is_open = !self.assistant.is_open;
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
                // In a low window it scrolls.
                egui::ScrollArea::vertical()
                    .max_height(self.canvas_area.height() - 90.0)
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
            let words = tell::read(self.doc.editor.board());
            self.clipboard.set_text(&words);
            self.say(tl("Copied. Paste it in the AI."));
        }
        self.assistant_examples(ui);
        ui.add_space(6.0);
        ui.separator();
        ui.label(faint(tl(
            "An AI app reads the saved file, so save first. It cannot change a board. What it \
             reads goes to that AI, like anything you write there.",
        )));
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
            ui.label(RichText::new(words).small().color(WARNING));
        }
        ui.label(tl(
            "Paste this in the settings of the AI app, where it says MCP. Then close the app \
             completely and open it again.",
        ));
        let Some(program) = connect::program() else {
            let words = tl(
                "The part of BoardCraft that the AI talks to is missing. Install BoardCraft \
                 again.",
            );
            ui.label(RichText::new(words).color(WARNING));
            return;
        };
        ui.horizontal(|ui| {
            let folder = folder.unwrap_or_default();
            let is_ready = !folder.as_os_str().is_empty();
            let settings = egui::Button::new(tl("Copy Settings")).fill(ACCENT.gamma_multiply(0.6));
            let command = egui::Button::new(tl("Copy Command"));
            for (button, text) in [
                (settings, connect::settings(&program, &folder)),
                (command, connect::command(&program, &folder)),
            ] {
                let button = button.min_size(vec2(120.0, 30.0));
                let button = ui.add_enabled(is_ready, button).on_hover_text(&text);
                if button.clicked() {
                    self.clipboard.set_text(&text);
                    self.say(tl("Copied. Paste it in the AI."));
                }
            }
        });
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
