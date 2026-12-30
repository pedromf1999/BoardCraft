//! Opening and saving, and files that come from elsewhere.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use board_core::blk::{self, FileState, OpenError};
use board_core::board::{Board, Item};
use board_core::ops::{self, Arrangement};
use board_core::picture;
use board_render::{BoardPainter, Camera};
use eframe::egui;

use crate::app::App;
use crate::document::{Document, file_name};
use crate::language::{fill, tl};
use crate::questions::{After, Question};

/// How often the disk is asked whether the file is still the same.
const WATCH_EVERY: Duration = Duration::from_secs(2);
/// How much of the window new pictures take.
const NEW_PICTURE: f64 = 0.5;

/// How the names of files end that come in as pictures.
pub const PICTURES: [&str; 7] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "pdf"];

/// A file being read in the background.
pub struct Opening {
    path: PathBuf,
    result: Receiver<Result<Opened, OpenError>>,
    since: Instant,
    /// Reading the same file again: the place that was in view stays.
    keep: Option<(i64, Camera)>,
}

struct Opened {
    board: Board,
    state: Option<FileState>,
    /// The last save had been cut short, and was taken back.
    is_recovered: bool,
}

/// How long opening goes on before it is worth telling.
const QUICK: Duration = Duration::from_millis(300);

impl Opening {
    pub fn start(path: PathBuf) -> Self {
        let (sender, result) = channel();
        let file = path.clone();
        thread::spawn(move || {
            // What keeps it from being put right also shows when it is opened.
            let is_recovered = blk::recover(&file).unwrap_or(false);
            // The state first: a save in between shows as a change.
            let state = FileState::read(&file);
            let _ = sender.send(blk::open(&file).map(|board| Opened {
                board,
                state,
                is_recovered,
            }));
        });
        Self {
            path,
            result,
            since: Instant::now(),
            keep: None,
        }
    }

    /// Shows this page of it, from there.
    pub fn keeping(self, keep: Option<(i64, Camera)>) -> Self {
        Self { keep, ..self }
    }

    pub fn name(&self) -> String {
        file_name(&self.path)
    }

    pub fn is_slow(&self) -> bool {
        self.since.elapsed() >= QUICK
    }
}

/// Looks out for the open file being saved by another program or computer.
#[derive(Default)]
pub struct Watch {
    asked: Option<Instant>,
    /// The file as it was found when it had changed.
    found: Option<FileState>,
    /// The person knows, and goes on.
    dismissed: Option<FileState>,
    pub is_changed: bool,
}

/// When the board is saved without being asked.
#[derive(Default)]
pub struct Autosave {
    /// Since when there is something to save.
    since: Option<Instant>,
    /// When the mouse or a key was used last.
    busy: Option<Instant>,
}

/// How long nothing is done before it saves, so that no one has to wait in
/// the middle of something.
const PAUSE: Duration = Duration::from_millis(1200);

impl App {
    /// Saves every few minutes when something changed. A board that has no
    /// file yet, or whose file is no longer there, is left for the person to
    /// save. While the window is hidden nothing can be drawn.
    pub fn save_by_itself(&mut self, ctx: &egui::Context, can_draw: bool) {
        let is_used = |input: &egui::InputState| {
            let is_real = |event: &egui::Event| !matches!(event, egui::Event::ModifiersChanged(_));
            input.events.iter().any(is_real) || input.pointer.any_down() || input.any_touches()
        };
        if can_draw && ctx.input(is_used) {
            self.autosave.busy = Some(Instant::now());
        }
        let path = self.doc.path.clone();
        let path = path.filter(|path| !blk::has_ending(path, "bee"));
        // What an AI app changed is for the person to save, or to leave by
        // closing without saving.
        let is_on =
            self.settings.autosave && self.measurement.is_none() && !self.has_changes_of_agent();
        let (Some(path), true, true) = (path, is_on, self.doc.has_unsaved_changes()) else {
            self.autosave.since = None;
            return;
        };
        let since = *self.autosave.since.get_or_insert_with(Instant::now);
        let every = Duration::from_secs_f64(self.settings.autosave_minutes * 60.0);
        let mut wait = every.saturating_sub(since.elapsed());
        if can_draw && let Some(busy) = self.autosave.busy {
            wait = wait.max(PAUSE.saturating_sub(busy.elapsed()));
        }
        // These are over soon, or wait for an answer.
        let is_in_between = self.is_waiting()
            || self.drag.is_some()
            || self.hand.is_busy()
            || self.naming.is_some()
            || self.cropping.is_some()
            || self.exporting.is_some();
        if wait > Duration::ZERO || is_in_between {
            ctx.request_repaint_after(wait.max(Duration::from_millis(500)));
            return;
        }
        self.autosave.since = None;
        ctx.request_repaint_after(every);
        // The bar about this is shown already.
        if !path.exists() || self.is_saved_elsewhere(&path) {
            return;
        }
        if let Err(error) = self.write_to(ctx, &path, false, can_draw) {
            self.say(&error.to_string());
        }
    }

    /// Whether something is not in the file, or could be: writing counts
    /// before it is finished.
    pub fn may_have_changes(&self) -> bool {
        self.doc.has_unsaved_changes() || self.writing.is_some() || self.naming.is_some()
    }

    fn write_to(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        replace: bool,
        can_draw: bool,
    ) -> Result<(), blk::SaveError> {
        if self.writing.is_some() {
            // What is written so far counts, and writing goes on.
            self.show_writing();
        }
        self.let_hand_go();
        let thumbnail = can_draw.then(|| self.thumbnail(ctx)).flatten();
        self.doc.save(path, replace, thumbnail)?;
        self.watch = Watch::default();
        Ok(())
    }

    pub fn open_file(&mut self, path: PathBuf) {
        self.opening = Some(Opening::start(path));
    }

    pub fn finish_opening(&mut self, ctx: &egui::Context) {
        let Some(opening) = &mut self.opening else {
            return;
        };
        let result = match opening.result.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(10));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(tl("The board could not be read.").to_owned()),
            Ok(result) => result.map_err(|error| error.to_string()),
        };
        let (path, keep) = (std::mem::take(&mut opening.path), opening.keep.take());
        self.opening = None;
        match result {
            Err(error) => {
                // A cloud or a drive that is away for now comes back.
                let is_gone = !path.exists() && path.parent().is_some_and(Path::exists);
                if is_gone {
                    self.settings.recent.retain(|recent| *recent != path);
                    self.settings_changed = true;
                }
                self.say(&format!("{}: {error}", file_name(&path)));
            }
            Ok(opened) => {
                self.show_board(ctx, opened.board);
                self.doc.path = Some(path.clone());
                self.doc.state = opened.state;
                if let Some((page, camera)) = keep {
                    let pages = &self.doc.editor.board().pages;
                    if let Some(at) = pages.iter().position(|other| other.id == page) {
                        self.doc.editor.show_page(at);
                        self.doc.look_at(camera);
                    }
                }
                if let Some(camera) = self.first_view.take() {
                    self.doc.look_at(camera);
                }
                self.settings.opened(&path);
                self.settings_changed = true;
                if opened.is_recovered {
                    self.say(tl(
                        "The last save was cut short. This is the board as it was before it.",
                    ));
                }
            }
        }
    }

    pub fn show_board(&mut self, ctx: &egui::Context, board: Board) {
        self.drop_tutorial();
        self.writing = None;
        self.naming = None;
        self.exporting = None;
        self.cropping = None;
        self.drag = None;
        self.hand = crate::sketching::Hand::default();
        self.last_stamp = None;
        self.forget_search();
        self.watch = Watch::default();
        self.recent = crate::recent::Recent::default();
        self.doc = Document::new(board, BoardPainter::new(&self.render, ctx));
        self.library = crate::library::Library::default();
    }

    /// Leaves the open board for something else, unless there is something
    /// to save first.
    pub fn leave_board(&mut self, ctx: &egui::Context, after: After) {
        self.opening = None;
        self.finish_crop(true);
        if self.doc.has_unsaved_changes() {
            self.question = Some(Question::SaveFirst(after));
        } else {
            self.go_on(ctx, after);
        }
    }

    pub fn go_on(&mut self, ctx: &egui::Context, after: After) {
        match after {
            After::New => self.show_board(ctx, self.settings.new_board()),
            After::ChooseFile if self.is_alone => {}
            After::ChooseFile => {
                let dialog = rfd::FileDialog::new()
                    .add_filter(tl("Boards"), &blk::ENDINGS)
                    .add_filter(tl("All files"), &["*"]);
                if let Some(path) = dialog.pick_file() {
                    self.open_file(path);
                }
            }
            After::Open(path) => self.open_file(path),
            After::Reload => {
                let keep = self
                    .doc
                    .view()
                    .camera
                    .map(|camera| (self.doc.editor.page_id(), camera));
                if let Some(path) = self.doc.path.clone() {
                    let mut opening = Opening::start(path);
                    opening.keep = keep;
                    self.opening = Some(opening);
                }
            }
            After::Tutorial => self.start_tutorial(ctx),
            After::Update => self.install_update(ctx),
            After::Quit => self.close(ctx),
        }
    }

    /// Returns whether the board is in its file now.
    pub fn save(&mut self, ctx: &egui::Context) -> bool {
        let path = self.doc.path.clone();
        // A board of BeeRef keeps its file; ours goes beside it. One of
        // Blackboard is saved where it is, for whoever goes on using it there.
        let path = path.filter(|path| !blk::has_ending(path, "bee"));
        let Some(path) = path else {
            return self.save_as(ctx);
        };
        if self.is_saved_elsewhere(&path) {
            self.question = Some(Question::SavedElsewhere);
            return false;
        }
        self.save_to(ctx, &path, false)
    }

    /// A file that is there and cannot be read counts as well: nobody knows
    /// what is in it.
    pub fn is_saved_elsewhere(&self, path: &Path) -> bool {
        let Some(state) = &self.doc.state else {
            return false;
        };
        if state.looks_unchanged(path) || !path.exists() {
            return false;
        }
        FileState::read(path).is_none_or(|now| !now.is_same_save(state))
    }

    fn is_open_file(&self, path: &Path) -> bool {
        let whole = |path: &Path| path.canonicalize().ok();
        let open = self.doc.path.as_deref().and_then(whole);
        open.is_some() && open == whole(path)
    }

    /// Also how a board is converted: the dialog offers both endings.
    pub fn save_as(&mut self, ctx: &egui::Context) -> bool {
        let path = self.doc.path.as_deref().unwrap_or(Path::new("Board"));
        let name = file_name(&path.with_extension(blk::OURS));
        self.ask_where_to_save(ctx, &name)
    }

    /// `Board (PC-NAME).bcraft`, beside the file that was changed elsewhere.
    pub fn save_as_copy(&mut self, ctx: &egui::Context) -> bool {
        let computer = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "copy".to_owned());
        let stem = self.doc.path.as_deref().and_then(Path::file_stem);
        let stem = stem.unwrap_or_default().to_string_lossy();
        let path = self.doc.path.as_deref();
        let is_blackboard = path.is_some_and(|path| blk::has_ending(path, blk::BLACKBOARD));
        let ending = if is_blackboard {
            blk::BLACKBOARD
        } else {
            blk::OURS
        };
        self.ask_where_to_save(ctx, &format!("{stem} ({computer}).{ending}"))
    }

    fn ask_where_to_save(&mut self, ctx: &egui::Context, name: &str) -> bool {
        if self.is_alone {
            // Nobody is there to answer.
            return false;
        }
        // The first is what a name without an ending gets.
        let mut kinds = [("BoardCraft", blk::OURS), ("Blackboard", blk::BLACKBOARD)];
        if blk::has_ending(Path::new(name), blk::BLACKBOARD) {
            kinds.reverse();
        }
        let mut dialog = rfd::FileDialog::new().set_file_name(name);
        for (kind, ending) in kinds {
            dialog = dialog.add_filter(kind, &[ending]);
        }
        if let Some(folder) = self.doc.path.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(folder);
        }
        let Some(path) = dialog.save_file() else {
            return false;
        };
        let path = blk::named_as_board(&path);
        if self.is_open_file(&path) && self.is_saved_elsewhere(&path) {
            self.question = Some(Question::SavedElsewhere);
            return false;
        }
        self.save_to(ctx, &path, false)
    }

    pub fn save_to(&mut self, ctx: &egui::Context, path: &Path, replace: bool) -> bool {
        match self.write_to(ctx, path, replace, true) {
            Ok(()) => {
                self.settings.opened(path);
                self.settings_changed = true;
                self.say(&fill("Saved {name}.", &[("name", &file_name(path))]));
                true
            }
            Err(error) => {
                self.say(&error.to_string());
                false
            }
        }
    }

    /// Asks the disk now and then. A file that changed has to be the same
    /// twice in a row, so that one still arriving is left alone.
    pub fn watch_file(&mut self, ctx: &egui::Context) {
        let (Some(path), Some(state)) = (&self.doc.path, &self.doc.state) else {
            return;
        };
        if self.measurement.is_some() {
            return;
        }
        let is_time = self
            .watch
            .asked
            .is_none_or(|asked| asked.elapsed() >= WATCH_EVERY);
        ctx.request_repaint_after(WATCH_EVERY);
        if !is_time || self.opening.is_some() {
            return;
        }
        self.watch.asked = Some(Instant::now());
        if state.looks_unchanged(path) {
            self.watch.found = None;
            self.watch.is_changed = false;
            return;
        }
        let is_still = self
            .watch
            .found
            .as_ref()
            .is_some_and(|found| found.looks_unchanged(path));
        if !is_still {
            self.watch.found = FileState::read(path);
            return;
        }
        let found = self.watch.found.as_ref();
        let is_other = found.is_some_and(|found| !found.is_same_save(state));
        self.watch.is_changed = is_other && self.watch.found != self.watch.dismissed;
    }

    pub fn saved_elsewhere_bar(&mut self, ctx: &egui::Context) {
        if !self.watch.is_changed {
            return;
        }
        let mut choice = None;
        egui::Area::new(egui::Id::unique("saved elsewhere"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(self.canvas_area.center_top() + egui::vec2(0.0, 64.0))
            .show(ctx, |ui| {
                crate::theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(tl("This board was saved somewhere else."));
                        if self.doc.has_unsaved_changes() {
                            if ui.button(tl("Save Mine as a Copy…")).clicked() {
                                choice = Some(0);
                            }
                            if ui.button(tl("Reload, Losing Mine")).clicked() {
                                choice = Some(1);
                            }
                        } else if ui.button(tl("Reload")).clicked() {
                            choice = Some(1);
                        }
                        if ui.button(tl("Not Now")).clicked() {
                            choice = Some(2);
                        }
                    });
                });
            });
        match choice {
            Some(0) => {
                self.save_as_copy(ctx);
            }
            Some(1) => self.go_on(ctx, After::Reload),
            Some(_) => {
                self.watch.dismissed.clone_from(&self.watch.found);
                self.watch.is_changed = false;
            }
            None => {}
        }
    }

    /// Asks for pictures and puts them on the board.
    pub fn choose_pictures(&mut self, ctx: &egui::Context) {
        if self.is_alone {
            // Nobody is there to answer.
            return;
        }
        let dialog = rfd::FileDialog::new()
            .add_filter(tl("Pictures and PDFs"), &PICTURES)
            .add_filter(tl("All files"), &["*"]);
        if let Some(files) = dialog.pick_files() {
            self.add_files(ctx, &files);
        }
    }

    /// Pictures become pictures, saved emails become notes.
    pub fn add_files(&mut self, ctx: &egui::Context, files: &[PathBuf]) {
        let mut items = Vec::new();
        let mut unread = Vec::new();
        if self.doc.is_sketch() {
            let mut pictures = Vec::new();
            for path in files {
                let name = file_name(path);
                match std::fs::read(path) {
                    Ok(bytes) => pictures.push((bytes.into(), name)),
                    Err(_) => unread.push(name),
                }
            }
            unread.extend(self.add_layers("Insert", pictures));
            self.tell_unread(&unread);
            return;
        }
        for path in files {
            let name = file_name(path);
            let is_mail = path
                .extension()
                .is_some_and(|ending| ending.eq_ignore_ascii_case("eml"));
            let item = std::fs::read(path).ok().and_then(|bytes| {
                if is_mail {
                    Some(board_core::mail::note(
                        &bytes,
                        &name,
                        self.settings.note_color,
                    ))
                } else {
                    ops::new_picture(bytes.into(), Some(&name))
                }
            });
            match item {
                Some(item) => items.push(item),
                None => unread.push(name),
            }
        }
        self.add_items(ctx, "Insert", items);
        self.tell_unread(&unread);
    }

    fn tell_unread(&mut self, unread: &[String]) {
        if let Some(first) = unread.first() {
            self.say(&match unread.len() {
                1 => fill("{name} could not be read.", &[("name", first)]),
                count => fill(
                    "{count} files could not be read.",
                    &[("count", &count.to_string())],
                ),
            });
        }
    }

    pub fn add_picture(&mut self, ctx: &egui::Context, bytes: Vec<u8>) {
        match ops::new_picture(bytes.into(), None) {
            Some(item) => self.add_items(ctx, "Paste Picture", vec![item]),
            None => self.say(tl("This picture cannot be read.")),
        }
    }

    /// New elements at the mouse, side by side when there are several.
    /// Pictures come in as large as half of the window.
    pub fn add_items(&mut self, ctx: &egui::Context, name: &'static str, items: Vec<Item>) {
        let Some((at, sight)) = self.place_for_new(ctx) else {
            return;
        };
        if items.is_empty() {
            return;
        }
        self.menu_at = None;
        let scene = self.doc.scene(ctx);
        let holder = board_core::hit::group_at(self.doc.editor.board(), &scene, at, &[]);
        let area = sight.area.size();
        let pixel = sight.pixel();
        let is_one = items.len() == 1;
        let are_notes = items.iter().all(|item| item.kind == "text");
        let ids = self.doc.editor.change(name, |edit| {
            let mut z = ops::above_all(edit.board(), edit.page_id(), None);
            let mut ids = Vec::new();
            for mut item in items {
                let size = item
                    .picture
                    .as_ref()
                    .and_then(|file| picture::size_of(file, 0));
                item.position = at;
                item.scale = pixel;
                if let Some([width, height]) = size.map(|size| size.map(f64::from)) {
                    let across = f64::from(area.x) * NEW_PICTURE / width;
                    let down = f64::from(area.y) * NEW_PICTURE / height;
                    let scale = across.min(down) * pixel;
                    item.scale = scale;
                    item.position.x -= width * scale / 2.0;
                    item.position.y -= height * scale / 2.0;
                }
                item.z = z;
                z += 1.0;
                ids.push(edit.add(item));
            }
            edit.select(ids.clone());
            ids
        });
        if !is_one {
            // Side by side needs their sizes, which the scene knows.
            let scene = self.doc.scene(ctx);
            let how = if are_notes {
                Arrangement::Column
            } else {
                Arrangement::Optimal
            };
            let gap = 8.0 * pixel;
            self.doc.editor.change(name, |edit| {
                ops::arrange(edit, &scene, &ids, how, gap);
            });
            self.doc.editor.join_last_two();
            let scene = self.doc.scene(ctx);
            if let Some(bounds) = scene.bounds_of_all(&ids) {
                let middle = bounds.center();
                self.doc.editor.change(name, |edit| {
                    let by = board_core::geom::Point::new(at.x - middle.x, at.y - middle.y);
                    ops::move_by(edit, &ids, by);
                });
                self.doc.editor.join_last_two();
            }
        }
        if holder.is_some() {
            self.doc
                .editor
                .change(name, |edit| ops::put_in(edit, &ids, holder));
            self.doc.editor.join_last_two();
        }
    }

    /// The picture or PDF that is chosen: a name for its file, and the whole
    /// file as it came to the board.
    pub fn chosen_file(&self) -> Option<(String, Arc<[u8]>)> {
        let &[id] = self.doc.editor.selection() else {
            return None;
        };
        let item = self.doc.editor.board().item(id)?;
        let bytes = item.picture.clone()?;
        Some((file_of(item, &bytes), bytes))
    }

    /// Writes the chosen picture or PDF where it is asked for, to send it to
    /// somebody.
    pub fn save_original(&mut self) {
        if let Some((name, bytes)) = self.chosen_file() {
            self.save_file(&name, &bytes);
        }
    }

    /// Asks where to, and writes it there.
    pub fn save_file(&mut self, name: &str, bytes: &[u8]) {
        if self.is_alone {
            // Nobody is there to answer.
            return;
        }
        let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else {
            return;
        };
        self.say(&match std::fs::write(&path, bytes) {
            Ok(()) => fill("Saved as {name}.", &[("name", &file_name(&path))]),
            Err(error) => fill(
                "It could not be written: {error}",
                &[("error", &error.to_string())],
            ),
        });
    }

    /// Every picture of the page as a file of its own, as it came.
    pub fn export_pictures(&mut self) {
        if self.is_alone {
            // Nobody is there to answer.
            return;
        }
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.doc.write_sketches();
        let page = self.doc.editor.page_id();
        let mut count = 0;
        let mut error = None;
        for item in self.doc.editor.board().items.values() {
            let Some(bytes) = item.picture.as_ref().filter(|_| item.page == page) else {
                continue;
            };
            let name = file_of(item, bytes);
            match std::fs::write(free_name(&folder, &name), bytes) {
                Ok(()) => count += 1,
                Err(problem) => error = Some(problem),
            }
        }
        self.say(&match error {
            Some(error) => fill(
                "Some pictures could not be written: {error}",
                &[("error", &error.to_string())],
            ),
            None => fill(
                "{count} pictures are in {name}.",
                &[("count", &count.to_string()), ("name", &file_name(&folder))],
            ),
        });
    }
}

/// What the file of a picture is called, or its number when it came without
/// a name.
fn file_of(item: &Item, bytes: &[u8]) -> String {
    if item.picture_name.is_empty() {
        format!("{:04}.{}", item.id, picture::file_ending(bytes))
    } else {
        file_name(Path::new(&item.picture_name))
    }
}

/// `house.png`, or `house (2).png` when there is one already.
fn free_name(folder: &Path, name: &str) -> PathBuf {
    let whole = folder.join(name);
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "png"));
    std::iter::once(whole)
        .chain((2..).map(|count| folder.join(format!("{stem} ({count}).{ending}"))))
        .find(|path| !path.exists())
        .unwrap_or_default()
}
