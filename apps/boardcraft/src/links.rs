//! Links: opening them, and getting the picture of a page that was pasted.
//!
//! Only pasting an address, or asking for its preview, goes to the
//! internet, and only to that address and the pictures its page names.

mod page;

use std::process::Command as Process;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use base64::Engine;
use board_core::board::Item;
use board_core::ops;
use board_core::picture;
use eframe::egui;

use crate::app::App;
use crate::language::{fill, tl};
use crate::pictures::{CARD_HEIGHT, card_width};
use page::Page;

/// The most that is read of a page, a picture and a PDF.
const PAGE_BYTES: u64 = 3_000_000;
const PICTURE_BYTES: u64 = 40_000_000;
/// Smaller pictures are buttons and logos.
const SMALLEST_PICTURE: u32 = 100;
const ICON_SIDE: u32 = 128;
/// Some shops take their time.
const LONGEST_WAIT: Duration = Duration::from_secs(25);
/// What this program is called on the internet: only its name.
const AGENT: &str = concat!(
    "Mozilla/5.0 (compatible; BoardCraft/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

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

struct Preview {
    picture: Vec<u8>,
    title: String,
    icon: Option<Vec<u8>>,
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
            let result = preview(&whole);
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

pub struct Answer {
    pub bytes: Vec<u8>,
    kind: String,
    /// Where it came from in the end.
    address: String,
}

pub fn get(address: &str, most: u64) -> Result<Answer, String> {
    get_within(address, most, LONGEST_WAIT)
}

pub fn get_within(address: &str, most: u64, wait: Duration) -> Result<Answer, String> {
    use std::io::Read;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(wait))
        .user_agent(AGENT)
        .build()
        .into();
    let mut answer = agent
        .get(address)
        .header("Accept-Language", "en,*;q=0.5")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(code) => fill(
                "The site refused with number {code}.",
                &[("code", &code.to_string())],
            ),
            _ => tl("The site could not be reached.").to_owned(),
        })?;
    let kind = answer.headers().get("content-type");
    let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or("");
    let kind = kind.to_ascii_lowercase();
    let address = ureq::ResponseExt::get_uri(&answer).to_string();
    let mut bytes = Vec::new();
    let most = if kind.contains("pdf") {
        PICTURE_BYTES
    } else {
        most
    };
    answer
        .body_mut()
        .as_reader()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(|_| tl("The site stopped answering.").to_owned())?;
    Ok(Answer {
        bytes,
        kind,
        address,
    })
}

fn preview(link: &str) -> Result<Preview, String> {
    if let Some(video) = page::video(link)
        && let Some(preview) = video_preview(&video, link)
    {
        return Ok(preview);
    }
    let answer = get(link, PAGE_BYTES)?;
    let name = file_title(&answer.address);
    if picture::is_pdf(&answer.bytes) {
        let is_readable = picture::size_of(&answer.bytes, 0).is_some();
        if !is_readable {
            return Err(tl("The PDF could not be read.").to_owned());
        }
        return Ok(Preview {
            picture: answer.bytes,
            title: name,
            icon: None,
        });
    }
    if answer.kind.starts_with("image/") {
        let bytes = whole_picture(link, answer)?;
        return Ok(Preview {
            picture: bytes,
            title: name,
            icon: None,
        });
    }
    let words = String::from_utf8_lossy(&answer.bytes);
    let page = Page::read(&words, &answer.address);
    let icons = page.icons.clone();
    let icon = thread::spawn(move || icons.iter().take(4).find_map(|icon| small_icon(icon)));
    let found = page.pictures.iter().take(6).find_map(|address| {
        let answer = get(address, PICTURE_BYTES).ok()?;
        let size = picture::size_of(&answer.bytes, 0)?;
        let is_whole = !picture::is_pdf(&answer.bytes);
        (is_whole && size.iter().all(|side| *side >= SMALLEST_PICTURE)).then_some(answer.bytes)
    });
    let icon = icon.join().ok().flatten();
    match found {
        Some(picture) => Ok(Preview {
            picture,
            title: page.title,
            icon,
        }),
        None => Err(tl("This page has no picture to show.").to_owned()),
    }
}

/// A picture that is itself the link may be larger than a page.
fn whole_picture(link: &str, answer: Answer) -> Result<Vec<u8>, String> {
    let bytes = if answer.bytes.len() as u64 >= PAGE_BYTES {
        get(link, PICTURE_BYTES)?.bytes
    } else {
        answer.bytes
    };
    match picture::size_of(&bytes, 0) {
        Some(_) => Ok(bytes),
        None => Err(tl("This picture cannot be read.").to_owned()),
    }
}

/// The cover of a video, which YouTube gives away without its page.
fn video_preview(video: &str, link: &str) -> Option<Preview> {
    let covers = ["maxresdefault", "hqdefault"];
    let picture = covers.iter().find_map(|cover| {
        let address = format!("https://i.ytimg.com/vi/{video}/{cover}.jpg");
        let bytes = get(&address, PICTURE_BYTES).ok()?.bytes;
        let [width, _] = picture::size_of(&bytes, 0)?;
        // 120 pixels wide is their picture for "there is none".
        (width > 200).then_some(bytes)
    })?;
    let about = format!(
        "https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v={video}"
    );
    let title = get(&about, PAGE_BYTES).ok().and_then(|answer| {
        let about: serde_json::Value = serde_json::from_slice(&answer.bytes).ok()?;
        Some(about.get("title")?.as_str()?.to_owned())
    });
    Some(Preview {
        picture,
        title: title.unwrap_or_else(|| page::site(link)),
        icon: small_icon("https://www.youtube.com/favicon.ico"),
    })
}

/// An icon as a PNG that is not larger than needed.
fn small_icon(address: &str) -> Option<Vec<u8>> {
    let bytes = get(address, PAGE_BYTES).ok()?.bytes;
    let bytes = page::picture_in_icon(&bytes).unwrap_or(bytes);
    let icon = image::load_from_memory(&bytes).ok()?;
    let icon = if icon.width().max(icon.height()) > ICON_SIDE {
        icon.resize(ICON_SIDE, ICON_SIDE, image::imageops::FilterType::Triangle)
    } else {
        icon
    };
    let icon = icon.into_rgba8();
    picture::as_png(&icon, [icon.width(), icon.height()])
}

/// `Data Sheet` of `https://site/files/Data%20Sheet.pdf`
fn file_title(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or("");
    let name = path.rsplit('/').next().unwrap_or("");
    let name = page::without_codes(name);
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    stem.replace(['_', '+'], " ").trim().to_owned()
}
