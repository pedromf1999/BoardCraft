//! The window that lets Claude read the boards. What it does is in
//! `board_core::connect`, which the command line shares.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use board_core::connect::{self, Claude, State};
use eframe::egui::{self, Align2, Color32, RichText, Ui, vec2};

use crate::app::App;
use crate::language::{fill, tl};
use crate::theme::{ACCENT, FAINT};

const GOOD: Color32 = Color32::from_rgb(111, 207, 125);
const WARNING: Color32 = Color32::from_rgb(242, 201, 76);
const WIDTH: f32 = 440.0;

/// How Claude is on this computer.
struct Known {
    app: State,
    code: State,
}

struct Answer {
    known: Known,
    error: Option<String>,
}

#[derive(Default)]
pub struct Assistant {
    pub is_open: bool,
    known: Option<Known>,
    /// What was chosen here, before it is connected.
    folder: Option<PathBuf>,
    /// Asking Claude takes a second or two, so another thread does it.
    waiting: Option<Receiver<Answer>>,
    error: Option<String>,
    /// It was connected now, so the Claude app has not seen it yet.
    is_new: bool,
}

enum Order {
    Look,
    Connect(PathBuf),
    Disconnect,
}

impl Assistant {
    fn send(&mut self, ctx: &egui::Context, order: Order, is_alone: bool) {
        let (sender, receiver) = channel();
        self.waiting = Some(receiver);
        self.error = None;
        let ctx = ctx.clone();
        thread::spawn(move || {
            // A test never sees the user's Claude.
            let claude = if is_alone {
                let folder = crate::settings::folder().unwrap_or_default();
                Claude::in_home(&folder)
            } else {
                Claude::here()
            };
            let done = match order {
                Order::Look => Ok(()),
                Order::Connect(folder) => match connect::program() {
                    Some(program) => claude.connect(&program, &folder),
                    None => Err(tl("The part of BoardCraft that Claude talks to is \
                                    missing. Install BoardCraft again.")
                    .to_owned()),
                },
                Order::Disconnect => claude.disconnect(),
            };
            let known = Known {
                app: claude.app(),
                code: claude.code(),
            };
            // The window may be gone by now.
            let _ = sender.send(Answer {
                known,
                error: done.err(),
            });
            ctx.request_repaint();
        });
    }

    fn receive(&mut self) {
        let Some(waiting) = &self.waiting else { return };
        match waiting.try_recv() {
            Ok(answer) => {
                self.known = Some(answer.known);
                self.error = answer.error;
                self.waiting = None;
            }
            Err(TryRecvError::Disconnected) => self.waiting = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    /// The folder that Claude reads now.
    fn connected(&self) -> Option<&Path> {
        let known = self.known.as_ref()?;
        [&known.app, &known.code]
            .into_iter()
            .find_map(|state| match state {
                State::On(folder) => Some(folder.as_path()),
                _ => None,
            })
    }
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

impl App {
    pub fn open_assistant(&mut self, ctx: &egui::Context) {
        let assistant = &mut self.assistant;
        assistant.is_open = !assistant.is_open;
        if assistant.is_open && assistant.waiting.is_none() {
            assistant.is_new = false;
            assistant.folder = None;
            assistant.send(ctx, Order::Look, self.is_alone);
        }
    }

    pub fn assistant_window(&mut self, ctx: &egui::Context) {
        self.assistant.receive();
        if !self.assistant.is_open {
            return;
        }
        let mut is_open = true;
        egui::Window::new(tl("Connect to Claude"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 6.0;
                self.assistant_fields(ui);
            });
        self.assistant.is_open &= is_open;
    }

    /// The folder that is offered: what was chosen, what is connected, or
    /// where the open board is, or the last one.
    fn assistant_folder(&self) -> Option<PathBuf> {
        let chosen = self.assistant.folder.as_deref();
        let chosen = chosen.or_else(|| self.assistant.connected());
        let last = self.settings.recent.first();
        let around = self.doc.path.as_ref().or(last);
        chosen
            .or_else(|| around.and_then(|board| board.parent()))
            .map(Path::to_owned)
    }

    fn assistant_fields(&mut self, ui: &mut Ui) {
        ui.label(tl(
            "Ask Claude about your boards: what is written on them and where, what was done \
             when, and what the pictures show.",
        ));
        let Some(known) = &self.assistant.known else {
            ui.spinner();
            return;
        };
        let (app, code) = (known.app.clone(), known.code.clone());
        if (&app, &code) == (&State::Absent, &State::Absent) {
            ui.add_space(6.0);
            ui.label(tl("Claude is not on this computer yet."));
            ui.hyperlink_to(tl("Get the Claude app"), "https://claude.ai/download");
            return;
        }
        let folder = self.assistant_folder();
        let is_waiting = self.assistant.waiting.is_some();
        ui.add_space(8.0);
        ui.label(RichText::new(tl("Boards that Claude may read")).strong());
        ui.horizontal(|ui| {
            let choose = ui.add_enabled(!is_waiting, egui::Button::new(tl("Choose…")));
            if choose.clicked() && !self.is_alone {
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
            let label = egui::Label::new(&text).wrap_mode(egui::TextWrapMode::Truncate);
            let name = folder.as_ref().and_then(|folder| folder.file_name());
            let shown = match name {
                Some(name) if text.chars().count() > 48 => egui::Label::new(format!(
                    "…{}{}",
                    std::path::MAIN_SEPARATOR,
                    name.to_string_lossy()
                ))
                .wrap_mode(egui::TextWrapMode::Truncate),
                _ => label,
            };
            ui.add(shown).on_hover_text(text);
        });
        let faint = |text: &str| RichText::new(text).small().color(FAINT);
        ui.label(faint(tl(
            "All boards in this folder, and in the folders inside it.",
        )));
        if let (Some(folder), Some(board)) = (&folder, &self.doc.path)
            && !board.starts_with(folder)
        {
            let words = tl("The board that is open is not in this folder.");
            ui.label(RichText::new(words).small().color(WARNING));
        }

        ui.add_space(8.0);
        egui::Grid::new("claude")
            .num_columns(2)
            .spacing(vec2(24.0, 6.0))
            .show(ui, |ui| {
                for (name, state) in [(tl("Claude app"), &app), ("Claude Code", &code)] {
                    ui.label(name);
                    match state {
                        State::Absent => ui.label(RichText::new(tl("Not installed")).color(FAINT)),
                        State::Off => ui.label(RichText::new(tl("Not connected")).color(FAINT)),
                        State::On(_) => ui.label(RichText::new(tl("✔ Connected")).color(GOOD)),
                    };
                    ui.end_row();
                }
            });
        ui.add_space(4.0);
        let is_on = |state: &State| match (state, &folder) {
            (State::Absent, _) => true,
            (State::On(now), Some(folder)) => now == folder,
            _ => false,
        };
        let is_done = is_on(&app) && is_on(&code);
        let is_connected = self.assistant.connected().is_some();
        ui.horizontal(|ui| {
            if is_waiting {
                ui.spinner();
                return;
            }
            if !is_done {
                let words = if is_connected && self.assistant.folder.is_some() {
                    tl("Use This Folder")
                } else {
                    tl("Connect")
                };
                let button = egui::Button::new(words)
                    .fill(ACCENT.gamma_multiply(0.6))
                    .min_size(vec2(120.0, 30.0));
                let clicked = ui.add_enabled(folder.is_some(), button).clicked();
                if let Some(folder) = folder.clone().filter(|_| clicked) {
                    self.assistant.is_new = true;
                    let order = Order::Connect(folder);
                    self.assistant.send(ui.ctx(), order, self.is_alone);
                }
            }
            if is_connected && ui.button(tl("Disconnect")).clicked() {
                self.assistant.is_new = false;
                self.assistant.folder = None;
                let order = Order::Disconnect;
                self.assistant.send(ui.ctx(), order, self.is_alone);
            }
        });
        if let Some(error) = &self.assistant.error {
            ui.label(RichText::new(error).color(WARNING));
        }
        if is_done && is_connected {
            if self.assistant.is_new {
                let words =
                    tl("Close Claude completely and open it again, so that it sees the boards.");
                ui.label(RichText::new(words).color(WARNING));
            }
            self.assistant_examples(ui);
        }
        ui.add_space(6.0);
        ui.separator();
        ui.label(faint(
            "Claude reads the saved file, so save first. It cannot change a board. What it \
             reads goes to Claude, like anything you write there.",
        ));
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
        ui.add_space(8.0);
        ui.label(RichText::new(tl("Then ask Claude, for example")).strong());
        for example in examples(board.as_deref(), group.as_deref()) {
            let button = egui::Button::new(&example)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .min_size(vec2(WIDTH, 26.0));
            if ui.add(button).on_hover_text(tl("Copy")).clicked() {
                self.clipboard.set_text(&example);
                self.say(tl("Copied. Paste it in Claude."));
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
