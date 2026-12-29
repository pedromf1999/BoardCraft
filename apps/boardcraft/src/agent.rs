//! AI apps at work on the board that is open: they see it as it is here, and
//! what they change shows at once and is not saved.

use std::time::Duration;

use board_core::changes;
use board_core::door::{Answer, Door, Request, Wanted};
use board_render::FontMeasure;
use eframe::egui;

use crate::app::App;
use crate::commands::with_key_names;
use crate::language::tl;
use crate::theme;

/// What a step of undo is called that an AI app made.
const STEP: &str = "Changes of an AI";
/// How long an AI app waits for the person to finish what they are doing.
const PATIENCE: Duration = Duration::from_secs(15);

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
        self.doc.editor.has_unsaved(STEP)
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
                    let mut board = self.doc.editor.board().clone();
                    board.current_page = self.doc.editor.page();
                    Answer::Board(Box::new(board))
                }
                Wanted::Changes(_) if self.is_in_the_middle() => {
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
                Wanted::Changes(wanted) => {
                    let mut board = self.doc.editor.board().clone();
                    board.current_page = self.doc.editor.page();
                    match changes::make(board, wanted, &mut FontMeasure(ctx)) {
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
            || self.cropping.is_some()
            || self.exporting.is_some()
            || self.doc.editor.is_live()
    }

    pub fn agent_bar(&mut self, ctx: &egui::Context) {
        if self.agent.is_seen || !self.has_changes_of_agent() {
            return;
        }
        // Under the other one, when both are there.
        let down = if self.watch.is_changed { 112.0 } else { 64.0 };
        egui::Area::new(egui::Id::unique("changed by an AI"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(self.canvas_area.center_top() + egui::vec2(0.0, down))
            .show(ctx, |ui| {
                theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(with_key_names(tl(
                            "An AI changed this board. Nothing is saved until you save. Ctrl+Z \
                             takes it back.",
                        )));
                        if ui.button("OK").clicked() {
                            self.agent.is_seen = true;
                        }
                    });
                });
            });
    }
}
