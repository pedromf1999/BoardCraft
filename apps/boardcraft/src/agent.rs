//! AI apps at work on the board that is open: they see it as it is here, and
//! what they change shows at once and is not saved.

use std::time::Duration;

use board_core::changes;
use board_core::door::{Answer, Door, Request, Wanted};
use board_render::FontMeasure;
use eframe::egui;

use crate::app::App;
use crate::bars::page_name;
use crate::commands::with_key_names;
use crate::language::{fill, tl};
use crate::theme;

/// What a step of undo is called that an AI app made.
const STEP: &str = "Changes of an AI";
/// How long an AI app waits for the person to finish what they are doing.
const PATIENCE: Duration = Duration::from_secs(15);

/// How many pages the notice names.
const MOST_NAMES: usize = 3;
const MOST_LETTERS: usize = 24;

#[derive(Default)]
pub struct Agent {
    door: Option<Door>,
    /// It could not be opened, and is not tried again.
    has_failed: bool,
    waiting: Option<Request>,
    /// The person has read that something was changed.
    is_seen: bool,
}

impl App {
    /// Whether an AI app changed something that is not saved.
    pub fn has_changes_of_agent(&self) -> bool {
        !self.doc.editor.pages_with_unsaved(STEP).is_empty()
    }

    /// Runs also while the window is minimised.
    pub fn answer_agents(&mut self, ctx: &egui::Context) {
        // Windows of tests have settings of their own, or nobody comes in.
        let is_apart = self.is_alone && std::env::var_os("BOARDCRAFT_SETTINGS").is_none();
        if is_apart || self.agent.has_failed || self.measurement.is_some() {
            return;
        }
        if self.agent.door.is_none() && self.doc.path.is_some() {
            let ctx = ctx.clone();
            let folder = crate::settings::folder();
            let door =
                folder.and_then(|folder| Door::new(&folder, move || ctx.request_repaint()).ok());
            self.agent.has_failed = door.is_none();
            self.agent.door = door;
        }
        let Some(door) = &mut self.agent.door else {
            return;
        };
        door.show(self.doc.path.as_deref());
        while let Some(request) = self.agent.waiting.take().or_else(|| {
            let door = self.agent.door.as_ref();
            door.and_then(Door::next)
        }) {
            let answer = match &request.wanted {
                Wanted::State => Answer::IsUnsaved(self.may_have_changes()),
                Wanted::Board => {
                    self.doc.write_sketches();
                    let mut board = self.doc.editor.board().clone();
                    board.current_page = self.doc.editor.page();
                    // Its layers one by one say nothing to a reader.
                    let board = board_sketch::store::flattened(board);
                    Answer::Board(Box::new(board))
                }
                Wanted::Changes(..) if self.is_in_the_middle() => {
                    if request.since.elapsed() < PATIENCE {
                        self.agent.waiting = Some(request);
                        ctx.request_repaint_after(Duration::from_millis(200));
                        return;
                    }
                    Answer::No(
                        "the user is in the middle of writing or moving something. Ask them to \
                         finish that, and try again"
                            .to_owned(),
                    )
                }
                Wanted::Changes(wanted, pictures) => {
                    self.doc.write_sketches();
                    let mut board = self.doc.editor.board().clone();
                    board.current_page = self.doc.editor.page();
                    match changes::make(board, wanted, pictures, &mut FontMeasure(ctx)) {
                        Ok((board, done)) => {
                            self.doc.editor.take_over(STEP, board);
                            self.agent.is_seen = false;
                            ctx.request_repaint();
                            Answer::Done(done)
                        }
                        Err(problem) => Answer::No(problem),
                    }
                }
            };
            request.answer(answer);
        }
    }

    /// Whether the person is doing something that a change would disturb.
    fn is_in_the_middle(&self) -> bool {
        self.is_waiting()
            || self.writing.is_some()
            || self.naming.is_some()
            || self.drag.is_some()
            || self.hand.is_busy()
            || self.cropping.is_some()
            || self.exporting.is_some()
            || self.doc.editor.is_live()
    }

    /// The names of pages, as they are said in a sentence.
    fn names_of(&self, pages: &[i64]) -> String {
        let all = self.doc.editor.board().pages.iter();
        let mut names: Vec<String> = all
            .filter(|page| pages.contains(&page.id))
            .map(|page| {
                let whole = page_name(&page.name);
                let mut name: String = whole.chars().take(MOST_LETTERS).collect();
                if name.len() < whole.len() {
                    name.push('…');
                }
                format!("\"{name}\"")
            })
            .collect();
        // They have to fit in the notice.
        let more = names.len().saturating_sub(MOST_NAMES);
        names.truncate(MOST_NAMES);
        let names = names.join(", ");
        if more > 0 {
            format!("{names} +{more}")
        } else {
            names
        }
    }

    /// Takes back the last request, on every page that it changed.
    fn undo_agent(&mut self, ctx: &egui::Context) {
        self.finish_naming();
        self.finish_writing(ctx);
        self.drag = None;
        match self.doc.editor.undo_last(STEP) {
            Ok(()) => self.after_undo(STEP, tl("Undone")),
            Err(pages) => {
                let words = fill(
                    "You changed {pages} after the AI did. Press Ctrl+Z there first.",
                    &[("pages", &self.names_of(&pages))],
                );
                self.say(&with_key_names(&words));
            }
        }
    }

    pub fn agent_bar(&mut self, ctx: &egui::Context) {
        let pages = self.doc.editor.pages_with_unsaved(STEP);
        if self.agent.is_seen || pages.is_empty() {
            return;
        }
        let words = if self.doc.editor.board().pages.len() == 1 {
            tl("An AI changed this board. Nothing is saved until you save.").to_owned()
        } else {
            fill(
                "An AI changed {pages}. Nothing is saved until you save.",
                &[("pages", &self.names_of(&pages))],
            )
        };
        let last = self.names_of(&self.doc.editor.pages_of_last(STEP));
        let hint = fill(
            "Takes back the last request of the AI: {pages}",
            &[("pages", &last)],
        );
        // Under the other one, when both are there.
        let down = if self.watch.is_changed { 112.0 } else { 64.0 };
        let mut is_undone = false;
        egui::Area::new(egui::Id::unique("changed by an AI"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(self.canvas_area.center_top() + egui::vec2(0.0, down))
            .show(ctx, |ui| {
                theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(words);
                        is_undone = ui.button(tl("Undo")).on_hover_text(hint).clicked();
                        if ui.button("OK").clicked() {
                            self.agent.is_seen = true;
                        }
                    });
                });
            });
        if is_undone {
            self.undo_agent(ctx);
        }
    }
}
