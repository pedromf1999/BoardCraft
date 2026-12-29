//! Links: opening them, and getting the picture of a page that was pasted.
//!
//! Only pasting an address, or asking for its preview, goes to the
//! internet, and only to that address and the pictures its page names.

use std::process::Command as Process;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use base64::Engine;
use board_core::board::Item;
use board_core::ops;
use board_core::picture;
use board_web::{Preview, Problem, Way};
use eframe::egui;

use crate::app::App;
use crate::language::{fill, tl};
use crate::pictures::{CARD_HEIGHT, card_width};

pub struct Links {
    sender: Sender<Found>,
    found: Receiver<Found>,
    /// What came back while something else was being done.
    waiting: Vec<Found>,
}

/// What came back for a note with a link.
struct Found {
    /// The note, and the board it was on.
    note: i64,
    board: u64,
    link: String,
    result: Result<Preview, String>,
}

impl Links {
    pub fn new(_ctx: &egui::Context) -> Self {
        let (sender, found) = channel();
        Self {
            sender,
            found,
            waiting: Vec::new(),
        }
    }
}

impl App {
    /// Opens an address in the browser or mail program. Anything that is
    /// not an address is left alone: a board may come from someone else.
    pub fn open_link(&mut self, link: &str) {
        let link = link.trim();
        let start = link.to_ascii_lowercase();
        let whole = if ["http://", "https://", "mailto:"]
            .iter()
            .any(|s| start.starts_with(s))
        {
            link.to_owned()
        } else if start.starts_with("www.") {
            format!("https://{link}")
        } else {
            self.say(tl(
                "Only links to the web and to mail addresses can be opened.",
            ));
            return;
        };
        if whole.contains(|c: char| c.is_control() || c.is_whitespace() || c == '"') {
            self.say(tl("This link is not a proper address."));
            return;
        }
        self.start_program_for(whole.as_ref());
    }

    /// Hands an address or a file to the program the system has for it.
    pub fn start_program_for(&mut self, what: &std::ffi::OsStr) {
        if self.is_alone {
            // A test must not open anything.
            self.say(&format!("Would open {}", what.to_string_lossy()));
            return;
        }
        let mut process = if cfg!(windows) {
            let mut process = Process::new("rundll32.exe");
            process.arg("url.dll,FileProtocolHandler").arg(what);
            process
        } else if cfg!(target_os = "macos") {
            let mut process = Process::new("open");
            process.arg(what);
            process
        } else {
            let mut process = Process::new("xdg-open");
            process.arg(what);
            process
        };
        if let Err(error) = process.spawn() {
            self.say(&fill(
                "It could not be opened: {error}",
                &[("error", &error.to_string())],
            ));
        }
    }

    /// Opens the email a note was made from, in the mail program.
    pub fn open_mail(&mut self, id: i64) {
        use board_core::mail::Kept;
        let kept = self
            .doc
            .editor
            .board()
            .item(id)
            .and_then(board_core::mail::kept);
        match kept {
            Some(Kept::Link(link)) => self.open_link(&link),
            Some(Kept::File { bytes, .. }) => {
                // The name is ours, so that nothing but an email can open.
                let file = std::env::temp_dir().join(format!("boardcraft-mail-{id}.eml"));
                if let Err(error) = std::fs::write(&file, bytes) {
                    self.say(&fill(
                        "The email could not be opened: {error}",
                        &[("error", &error.to_string())],
                    ));
                    return;
                }
                self.start_program_for(file.as_os_str());
            }
            None => self.say(tl("This email cannot be read.")),
        }
    }

    /// Gets the picture of a page in the background, to take the place of
    /// the note with its address.
    pub fn fetch_preview(&mut self, ctx: &egui::Context, note: i64, link: &str) {
        let sender = self.links.sender.clone();
        let (ctx, link) = (ctx.clone(), link.trim().to_owned());
        let board = self.doc.number;
        thread::spawn(move || {
            let whole = if link.contains("://") {
                link.clone()
            } else {
                format!("https://{link}")
            };
            let result = board_web::preview(&whole, Way::default()).map_err(told);
            let _ = sender.send(Found {
                note,
                board,
                link,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn take_links(&mut self, ctx: &egui::Context) {
        while let Ok(found) = self.links.found.try_recv() {
            self.links.waiting.push(found);
        }
        if self.links.waiting.is_empty() {
            return;
        }
        // A change of its own would end the one being made.
        let is_busy = self.drag.is_some()
            || self.cropping.is_some()
            || self.writing.is_some()
            || self.naming.is_some()
            || self.doc.editor.is_live();
        if is_busy {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        for found in std::mem::take(&mut self.links.waiting) {
            if found.board == self.doc.number {
                self.show_preview(ctx, found);
            }
        }
    }

    /// The picture takes the place of the note, unless the note was changed
    /// or is gone.
    fn show_preview(&mut self, ctx: &egui::Context, found: Found) {
        let is_same = |item: &Item| item.text("text").trim() == found.link;
        let board = self.doc.editor.board();
        let Some(note) = board.item(found.note).filter(|item| is_same(item)).cloned() else {
            return;
        };
        let is_written = self.writing.as_ref().is_some_and(|w| w.id == found.note);
        if is_written || note.is_pinned() {
            return;
        }
        let preview = match found.result {
            Ok(preview) => preview,
            Err(error) => {
                self.say(&error);
                return;
            }
        };
        let Some(mut item) = ops::new_picture(preview.picture.into(), None) else {
            return;
        };
        let scene = self.doc.scene(ctx);
        let Some(node) = scene.node(found.note) else {
            // On another page: the note stays.
            return;
        };
        let to_board = node.to_board;
        let middle = to_board.apply(node.bounds.center());
        let size = item
            .picture
            .as_ref()
            .and_then(|file| picture::size_of(file, 0));
        let Some([width, height]) = size.map(|size| size.map(f64::from)) else {
            return;
        };
        let pixel = self.sight.map_or(1.0, |sight| sight.pixel());
        let high = CARD_HEIGHT * pixel;
        item.scale = high / width.min(height);
        item.position.x = middle.x - card_width(high) / 2.0;
        item.position.y = middle.y - high / 2.0;
        item.z = note.z;
        item.set("caption", Some(found.link.into()));
        item.set("link_card", Some(true.into()));
        if !preview.title.is_empty() {
            item.set("link_title", Some(preview.title.into()));
        }
        if let Some(icon) = preview.icon {
            let icon = base64::engine::general_purpose::STANDARD.encode(icon);
            item.set("link_icon", Some(icon.into()));
        }
        let selected = self.doc.editor.selection().to_vec();
        self.doc.editor.change("Link Preview", |edit| {
            let id = edit.add(item);
            let holder = edit.board().holder(found.note);
            if holder.is_some() {
                ops::put_in(edit, &[id], holder);
                edit.update(id, |item| item.z = note.z);
            }
            edit.remove(found.note);
            edit.select(
                selected
                    .into_iter()
                    .map(|other| if other == found.note { id } else { other })
                    .collect(),
            );
        });
    }
}

/// Why a site did not give what was asked of it, as it is told to people.
fn told(problem: Problem) -> String {
    match problem {
        Problem::Refused(code) => fill(
            "The site refused with number {code}.",
            &[("code", &code.to_string())],
        ),
        Problem::Unreachable => tl("The site could not be reached.").to_owned(),
        Problem::Stopped => tl("The site stopped answering.").to_owned(),
        Problem::BadPdf => tl("The PDF could not be read.").to_owned(),
        Problem::BadPicture => tl("This picture cannot be read.").to_owned(),
        Problem::NoPicture => tl("This page has no picture to show.").to_owned(),
    }
}

pub fn get(address: &str, most: u64) -> Result<Vec<u8>, String> {
    get_within(address, most, Way::default().wait)
}

pub fn get_within(address: &str, most: u64, wait: Duration) -> Result<Vec<u8>, String> {
    let way = Way {
        wait,
        ..Way::default()
    };
    let answer = board_web::get(address, most, way).map_err(told)?;
    Ok(answer.bytes)
}
