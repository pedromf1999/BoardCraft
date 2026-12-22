//! Files that are let go over the window.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use board_core::blk::is_named_board;
use eframe::egui::{self, Event};

use crate::app::App;

/// How long files wait for the mouse to tell where it is.
const LONGEST_WAIT: Duration = Duration::from_millis(400);

/// While something is dragged from another program, the window is not told
/// where the mouse is. It is again as soon as the mouse moves, which it does
/// right after letting go, so the files wait for that.
#[derive(Default)]
pub struct Dropping {
    files: Vec<PathBuf>,
    since: Option<Instant>,
}

impl App {
    pub fn take_dropped(&mut self, ctx: &egui::Context) {
        let (files, has_moved) = ctx.input(|input| {
            let files = input.raw.dropped_files.iter();
            let files: Vec<PathBuf> = files.map(|file| file.path().to_path_buf()).collect();
            let moved = |event: &Event| matches!(event, Event::PointerMoved(_));
            (files, input.raw.events.iter().any(moved))
        });
        let is_new = !files.is_empty();
        self.dropping.files.extend(files);
        if is_new {
            self.dropping.since = Some(Instant::now());
        }
        let Some(since) = self.dropping.since else {
            return;
        };
        // A move in the same frame may be from before.
        if (has_moved && !is_new) || since.elapsed() >= LONGEST_WAIT {
            let files = std::mem::take(&mut self.dropping).files;
            self.drop_files(ctx, files);
        } else {
            ctx.request_repaint_after(LONGEST_WAIT.saturating_sub(since.elapsed()));
        }
    }

    pub fn drop_files(&mut self, ctx: &egui::Context, files: Vec<PathBuf>) {
        if !self.may_drop(ctx) {
            return;
        }
        if let Some(board) = files.iter().find(|path| is_named_board(path)) {
            self.leave_board(ctx, crate::questions::After::Open(board.clone()));
            return;
        }
        self.add_files(ctx, &files);
    }

    /// Not under a question that waits for its answer. What was being
    /// written, named or cropped is finished first.
    fn may_drop(&mut self, ctx: &egui::Context) -> bool {
        if self.question.is_some() {
            return false;
        }
        self.finish_crop(true);
        self.finish_naming();
        self.finish_writing(ctx);
        true
    }
}
