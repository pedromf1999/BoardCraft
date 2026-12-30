//! Questions that have to be answered before going on.

use std::path::PathBuf;

use board_core::blk;
use eframe::egui::{self, Id, Key, Modal};

use crate::app::App;
use crate::canvas::Tool;
use crate::language::{fill, tl};
use crate::theme;

pub enum Question {
    SaveFirst(After),
    /// Someone else saved over the file.
    SavedElsewhere,
    Compact,
    DeletePage(usize),
    StampWords {
        words: String,
        keep: bool,
    },
}

/// What to do once the open board is left.
#[derive(Clone, Debug)]
pub enum After {
    New,
    ChooseFile,
    Open(PathBuf),
    Reload,
    Tutorial,
    /// Install the new version that is here, and come back.
    Update,
    Quit,
}

/// The letters a word stamp may have.
const STAMP_LETTERS: usize = 10;

impl App {
    /// Whether something waits for an answer or for a board, and nothing
    /// else can be done until then.
    pub fn is_waiting(&self) -> bool {
        self.question.is_some() || self.opening.is_some()
    }

    /// Nothing can be done to a board while another is on its way to take
    /// its place: it would be lost.
    fn wait_for_opening(&mut self, ctx: &egui::Context) {
        let Some(opening) = &self.opening else {
            return;
        };
        let (name, is_slow) = (opening.name(), opening.is_slow());
        let mut modal = Modal::new(Id::unique("opening"));
        modal = if is_slow {
            modal.frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20.0))
        } else {
            modal
                .frame(egui::Frame::NONE)
                .backdrop_color(egui::Color32::TRANSPARENT)
        };
        let modal = modal.show(ctx, |ui| {
            if !is_slow {
                return false;
            }
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(fill("Opening {name}…", &[("name", &name)]));
                ui.add_space(12.0);
                ui.button(tl("Cancel")).clicked()
            })
            .inner
        });
        let is_escape = ctx.input(|input| input.key_pressed(Key::Escape));
        if modal.inner || is_escape {
            self.opening = None;
        }
    }

    pub fn ask(&mut self, ctx: &egui::Context) {
        if self.opening.is_some() {
            self.wait_for_opening(ctx);
            return;
        }
        let Some(mut question) = self.question.take() else {
            return;
        };
        let name = self.doc.name();
        let (title, text, answers): (&str, String, &[&str]) = match &question {
            Question::SaveFirst(_) => (
                tl("Save the changes?"),
                fill(
                    "\"{name}\" has changes that are not in its file yet.",
                    &[("name", &name)],
                ),
                &[tl("Save"), tl("Don't Save"), tl("Cancel")],
            ),
            Question::SavedElsewhere => (
                tl("Saved somewhere else"),
                fill(
                    "\"{name}\" was saved by another computer or program since it was \
                     opened here. Replacing it loses what was done there.",
                    &[("name", &name)],
                ),
                &[tl("Save as a Copy…"), tl("Replace It"), tl("Cancel")],
            ),
            Question::Compact => (
                tl("Compact the file?"),
                tl(
                    "Large pictures become JPEG files, a little less exact and much smaller. \
                 PDFs and transparent pictures stay as they are. The board is not saved \
                 until you save it, and this can be undone until then.",
                )
                .to_owned(),
                &[tl("Compact"), tl("Cancel")],
            ),
            Question::DeletePage(page) => {
                let pages = &self.doc.editor.board().pages;
                let page = pages.get(*page);
                let page = page.map_or(String::new(), |page| crate::bars::page_name(&page.name));
                (
                    tl("Delete the page?"),
                    fill(
                        "\"{page}\" goes with everything on it. This cannot be undone.",
                        &[("page", &page)],
                    ),
                    &[tl("Delete"), tl("Cancel")],
                )
            }
            Question::StampWords { .. } => (
                tl("Word Stamp"),
                tl("Up to 10 letters.").to_owned(),
                &[tl("Use It"), tl("Cancel")],
            ),
        };
        let mut answer = None;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(20.0);
        let modal = Modal::new(Id::unique("question"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(400.0);
                ui.heading(title);
                ui.add_space(4.0);
                ui.label(text);
                if let Question::StampWords { words, keep } = &mut question {
                    ui.add_space(4.0);
                    let field = egui::TextEdit::singleline(words)
                        .char_limit(STAMP_LETTERS)
                        .desired_width(f32::INFINITY);
                    let field = ui.add(field);
                    if !field.has_focus() && !field.lost_focus() {
                        field.request_focus();
                    }
                    ui.checkbox(keep, tl("Keep it in this board"));
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (at, words) in answers.iter().enumerate().rev() {
                        let mut button = egui::Button::new(*words);
                        if at == 0 {
                            button = button.fill(theme::accent().gamma_multiply(0.6));
                        }
                        if ui.add(button).clicked() {
                            answer = Some(at);
                        }
                    }
                });
            });
        if ctx.input(|input| input.key_pressed(Key::Enter)) {
            answer = Some(0);
        } else if modal.should_close() {
            answer = Some(answers.len() - 1);
        }
        let Some(answer) = answer else {
            self.question = Some(question);
            return;
        };
        let is_cancelled = answer == answers.len() - 1;
        match question {
            _ if is_cancelled => {}
            Question::SaveFirst(after) => {
                if answer == 1 || self.save(ctx) {
                    self.go_on(ctx, after);
                }
            }
            Question::SavedElsewhere => {
                if answer == 0 {
                    self.save_as_copy(ctx);
                } else if let Some(path) = self.doc.path.clone() {
                    self.save_to(ctx, &path, true);
                }
            }
            Question::Compact => self.compact(),
            Question::DeletePage(page) => {
                self.forget_search();
                self.doc.editor.delete_page(page);
            }
            Question::StampWords { words, keep } => {
                let words = words.trim().to_owned();
                if words.is_empty() {
                    return;
                }
                if keep {
                    self.doc.editor.change_pages(|board| {
                        if !board.stamp_words.contains(&words) {
                            board.stamp_words.push(words.clone());
                        }
                    });
                }
                self.panels.last_words.clone_from(&words);
                self.tool = Tool::Stamp {
                    kind: "text".to_owned(),
                    words,
                };
            }
        }
    }

    /// Makes large pictures JPEG files, as one step that can be undone.
    /// Saving then writes them, and gives the free space back.
    fn compact(&mut self) {
        let small: Vec<(i64, Vec<u8>)> = {
            let board = self.doc.editor.board();
            let sketches: Vec<i64> = board
                .pages
                .iter()
                .filter(|page| page.sketch().is_some())
                .map(|page| page.id)
                .collect();
            let items = board.items.values();
            let mut found = Vec::new();
            for item in items {
                // Layers of sketches are kept as they are.
                if sketches.contains(&item.page) {
                    continue;
                }
                if let Some(bytes) = &item.picture
                    && let Some(smaller) = board_core::picture::as_jpeg(bytes)
                {
                    found.push((item.id, smaller));
                }
            }
            found
        };
        self.doc.to_compact |= !small.is_empty();
        let mut saved = 0;
        self.doc.editor.change("Compact", |edit| {
            for (id, bytes) in small {
                edit.update(id, |item| {
                    saved += item.picture.as_ref().map_or(0, |old| old.len()) - bytes.len();
                    item.picture = Some(bytes.into());
                    if let Some((stem, _)) = item.picture_name.rsplit_once('.') {
                        item.picture_name = format!("{stem}.jpg");
                    }
                });
            }
        });
        let megabytes = saved as f64 / 1e6;
        if !self.doc.has_unsaved_changes()
            && let Some(path) = &self.doc.path
            && !self.is_saved_elsewhere(path)
        {
            // Nothing to make smaller, but maybe free space inside.
            match blk::compact(path) {
                Ok(state) => self.doc.state = Some(state),
                Err(error) => {
                    self.say(&error.to_string());
                    return;
                }
            }
        }
        self.say(&fill(
            "The pictures are {size} MB smaller.",
            &[("size", &format!("{megabytes:.1}"))],
        ));
    }
}
