//! Copying and pasting.

use board_core::board::Item;
use board_core::clip::Clip;
use board_core::geom::Point;
use board_core::mail::{self, is_email_link};
use board_core::ops;
use board_core::picture;
use board_core::scene::text_of;
use board_core::text::{Block, Look, Table, Text};
use eframe::egui;
use std::path::Path;

use crate::app::App;
use crate::canvas::write_words;
use crate::clipboard::{Image, Pasted, is_address};
use crate::language::tl;

/// In words copied from a note, so that a note knows them again.
const WORDS_MARK: &str = "<!--boardcraft-words-->";
/// How wide a pasted note may be before its lines break.
const WIDEST_NOTE: usize = 90;

impl App {
    pub fn copy(&mut self, ctx: &egui::Context) {
        let chosen = self.doc.editor.selection().to_vec();
        if chosen.is_empty() {
            return;
        }
        let scene = self.doc.scene(ctx);
        let board = self.doc.editor.board();
        let clip = Clip::copy(board, &scene, &chosen);
        // Other programs get the picture, or the words.
        let image = match &chosen[..] {
            &[id] => board
                .item(id)
                .and_then(|item| {
                    let page = item.number("page").unwrap_or(0.0).max(0.0) as u32;
                    picture::open(item.picture.as_ref()?, page, 0, item.flag("grayscale"))
                })
                .map(|mut pyramid| {
                    let level = pyramid.levels.swap_remove(0);
                    Image {
                        width: level.size[0] as usize,
                        height: level.size[1] as usize,
                        pixels: without_opacity(level.pixels),
                    }
                }),
            _ => None,
        };
        let mut html = String::new();
        let mut words = String::new();
        for item in clip.items().iter().filter(|item| item.kind != "stamp") {
            let own = readable(item);
            if own.is_empty() {
                continue;
            }
            if !words.is_empty() {
                words.push_str("\n\n");
            }
            words.push_str(&own);
            if item.kind == "text" {
                html.push_str(&with_title(item, text_of(item)).to_html());
            }
        }
        self.clipboard.set_elements(clip, image, &html, &words);
    }

    /// Copies the chosen words of what is being written. `false` without
    /// any.
    pub fn copy_words(&mut self) -> bool {
        let Some(typing) = self.typing_now().filter(|typing| typing.has_selection()) else {
            return false;
        };
        let words = typing.selected_text();
        self.put_words(&words);
        true
    }

    /// The same for a note. With all of it chosen, its title comes along.
    pub fn copy_note(&mut self) {
        let whole = self.writing.as_ref().and_then(|writing| {
            let item = self.doc.editor.board().item(writing.id)?;
            let is_whole = writing.typing.has_chosen_all() && !item.text("title").is_empty();
            is_whole.then(|| with_title(item, writing.typing.text().clone()))
        });
        match whole {
            Some(words) => self.put_words(&words),
            None => {
                self.copy_words();
            }
        }
    }

    fn put_words(&mut self, words: &Text) {
        let html = format!("{WORDS_MARK}{}", words.to_html());
        self.clipboard.set_words(&html, &words.to_readable());
    }

    /// Pastes among the words being written. `told` is what came with the
    /// keys, for when the clipboard cannot be read a second time.
    pub fn paste_in_writing(&mut self, ctx: &egui::Context, told: &str) {
        if let Some((text, is_ours)) = self.words_to_paste(told) {
            self.with_writing(ctx, |typing| typing.paste(&text, is_ours));
        } else {
            self.paste_below(ctx);
        }
    }

    /// Pictures do not go among words. While these are written, they come
    /// below their element.
    pub fn paste_below(&mut self, ctx: &egui::Context) {
        if self.clipboard.get().is_none() {
            self.say(tl("There is nothing to paste."));
            return;
        }
        let written = self.writing.as_ref().map(|writing| writing.id);
        let written = written.or(self.naming.as_ref().map(|naming| naming.id));
        self.finish_naming();
        self.finish_writing(ctx);
        let revision = self.doc.editor.revision();
        self.paste(ctx);
        let Some(sight) = self
            .sight
            .filter(|_| self.doc.editor.revision() != revision)
        else {
            return;
        };
        let new = self.doc.editor.selection().to_vec();
        let scene = self.doc.scene(ctx);
        let (Some(above), Some(new_place)) = (
            written.and_then(|id| scene.bounds_of_all(&[id])),
            scene.bounds_of_all(&new),
        ) else {
            return;
        };
        if new.iter().any(|id| Some(*id) == written) || above.intersect(new_place).is_none() {
            return;
        }
        let gap = self.settings.gap * sight.pixel();
        let by = Point::new(
            above.left - new_place.left,
            above.bottom + gap - new_place.top,
        );
        self.doc
            .editor
            .change("Paste", |edit| ops::move_by(edit, &new, by));
        self.doc.editor.join_last_two();
    }

    /// What was copied, as words, and whether they come from a note. `None`
    /// for pictures.
    pub fn words_to_paste(&mut self, told: &str) -> Option<(Text, bool)> {
        words_in(self.clipboard.get(), told)
    }

    pub fn paste(&mut self, ctx: &egui::Context) {
        let Some((at, _)) = self.place_for_new(ctx) else {
            return;
        };
        match self.clipboard.get() {
            Some(Pasted::Elements(clip)) => {
                let scene = self.doc.scene(ctx);
                let board = self.doc.editor.board();
                let holder = board_core::hit::group_at(board, &scene, at, &[]);
                self.menu_at = None;
                self.doc.editor.change("Paste", |edit| {
                    let ids = clip.paste(edit, Some(at), holder);
                    edit.select(ids);
                });
            }
            Some(Pasted::Files(files)) => self.add_files(ctx, &files),
            Some(Pasted::Image(image)) => {
                let size = [image.width as u32, image.height as u32];
                match picture::as_png(&image.pixels, size) {
                    Some(file) => self.add_picture(ctx, file),
                    None => self.say(tl("This picture cannot be read.")),
                }
            }
            Some(Pasted::Html { html, text }) => {
                let read = Text::from_html(&html);
                if let Some((link, subject)) = email_in(&read) {
                    self.add_email(ctx, &link, &subject);
                } else if is_address(&text) || text.starts_with("data:image/") {
                    self.paste_words(ctx, &text);
                } else {
                    if read.to_plain().trim().is_empty() {
                        self.paste_words(ctx, &text);
                    } else {
                        self.add_note(ctx, &for_a_note(read));
                    }
                }
            }
            Some(Pasted::Text(text)) => self.paste_words(ctx, &text),
            None => self.say(tl("There is nothing to paste.")),
        }
    }

    fn paste_words(&mut self, ctx: &egui::Context, words: &str) {
        let words = words.trim_matches(['\n', '\r']);
        if let Some(bytes) = picture_in_address(words) {
            self.add_picture(ctx, bytes);
        } else if is_email_link(words) {
            self.add_email(ctx, words, "");
        } else if is_address(words) {
            let ids = self.add_note(ctx, &Text::plain(words.trim(), &Look::default()));
            if self.settings.link_previews
                && let Some(id) = ids
            {
                self.fetch_preview(ctx, id, words.trim());
            }
        } else {
            self.add_note(ctx, &in_cells_or_lines(words));
        }
    }

    /// Its page is behind the sign-in of the mailbox, so there is no preview
    /// to fetch: it becomes a note with an envelope that opens it.
    fn add_email(&mut self, ctx: &egui::Context, link: &str, subject: &str) {
        let note = mail::link_note(link, subject, self.settings.note_color);
        self.add_items(ctx, "Paste Email", vec![note]);
    }

    fn add_note(&mut self, ctx: &egui::Context, text: &Text) -> Option<i64> {
        let mut item = ops::new_note(self.settings.note_color);
        let longest = text.lines().map(|line| line.len()).max().unwrap_or(0);
        if longest > WIDEST_NOTE {
            item.set("text_width", Some(480.0.into()));
        }
        self.add_items(ctx, "Paste Text", vec![item]);
        let &[id] = self.doc.editor.selection() else {
            return None;
        };
        self.doc
            .editor
            .change("Paste Text", |edit| write_words(edit, id, text));
        self.doc.editor.join_last_two();
        Some(id)
    }
}

/// The one email that all of these words are a link to, and the words if
/// they are more than the link itself.
fn email_in(text: &Text) -> Option<(String, String)> {
    let mut runs = text
        .lines()
        .flat_map(|line| &line.runs)
        .filter(|run| !run.text.trim().is_empty());
    let link = runs.next()?.look.link.clone()?;
    if !is_email_link(&link) || runs.any(|run| run.look.link.as_ref() != Some(&link)) {
        return None;
    }
    let words = text.to_plain();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let subject = if is_address(&words) { "" } else { &words };
    Some((link, subject.to_owned()))
}

/// The words of a note under its title, for places that have no titles.
fn with_title(item: &Item, mut words: Text) -> Text {
    let title = item.text("title");
    if title.is_empty() {
        return words;
    }
    let mut look = Look::default();
    look.set_bold(true);
    let mut whole = Text::plain(title, &look);
    if !words.to_plain().trim().is_empty() {
        whole.blocks.append(&mut words.blocks);
    }
    whole
}

/// What a person reads in an element.
pub fn readable(item: &Item) -> String {
    let mut words = item.text("title").to_owned();
    match item.kind.as_str() {
        "pixmap" => item.text("caption").clone_into(&mut words),
        "text" => {
            let body = text_of(item).to_readable();
            if !words.is_empty() && !body.is_empty() {
                words.push('\n');
            }
            words.push_str(&body);
        }
        _ => {}
    }
    words
}

/// The words of what was copied. Where there is nothing, those that came with
/// the keys.
fn words_in(pasted: Option<Pasted>, told: &str) -> Option<(Text, bool)> {
    Some(match pasted {
        Some(Pasted::Html { html, text }) => {
            let is_ours = html.contains(WORDS_MARK);
            let read = Text::from_html(&html);
            let read = if read.to_plain().trim().is_empty() {
                Text::plain(&text, &Look::default())
            } else {
                read
            };
            (read, is_ours)
        }
        Some(Pasted::Text(text)) => (in_cells_or_lines(&text), false),
        Some(Pasted::Elements(clip)) => {
            let words: Vec<String> = clip.items().iter().map(readable).collect();
            if words.iter().all(|words| words.trim().is_empty()) {
                return None;
            }
            (Text::plain(&words.join("\n"), &Look::default()), false)
        }
        Some(Pasted::Files(files)) if files.iter().any(|file| is_picture(file)) => {
            return None;
        }
        Some(Pasted::Files(files)) => {
            let names: Vec<String> = files
                .iter()
                .map(|file| file.to_string_lossy().into_owned())
                .collect();
            (Text::plain(&names.join("\n"), &Look::default()), false)
        }
        None if !told.trim().is_empty() => (in_cells_or_lines(told), false),
        Some(Pasted::Image(_)) | None => return None,
    })
}

fn is_picture(file: &Path) -> bool {
    let ending = file.extension().unwrap_or_default().to_string_lossy();
    crate::files::PICTURES
        .iter()
        .any(|known| ending.eq_ignore_ascii_case(known))
}

/// Cells of a spreadsheet become a table, the rest lines.
fn in_cells_or_lines(words: &str) -> Text {
    match Table::from_tabs(words) {
        Some(table) => Text {
            blocks: vec![Block::Table(table)],
        },
        None => Text::plain(&words.replace('\r', ""), &Look::default()),
    }
}

/// Words of a web page without its colours and sizes, which do not fit the
/// board.
fn for_a_note(mut text: Text) -> Text {
    for line in text.lines_mut() {
        let clean = |look: &mut Look| {
            look.size = None;
            look.color = None;
            look.background = None;
        };
        for run in &mut line.runs {
            clean(&mut run.look);
        }
        clean(&mut line.end);
    }
    text
}

/// The picture inside `data:image/png;base64,...`, which is what browsers
/// copy as the address of a small picture.
fn picture_in_address(words: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let words = words.trim().strip_prefix("data:image/")?;
    let (kind, data) = words.split_once(',')?;
    let is_coded = kind.ends_with(";base64");
    is_coded
        .then(|| base64::engine::general_purpose::STANDARD.decode(data))?
        .ok()
}

/// Colours that were multiplied by their opacity, as they were before.
fn without_opacity(mut pixels: Vec<u8>) -> Vec<u8> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for part in &mut pixel[..3] {
                *part = (u16::from(*part) * 255 / alpha).min(255) as u8;
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_comes_above_the_words_of_its_note() {
        let mut note = ops::new_note(board_core::board::Color::BLACK);
        let words = Text::plain("one\ntwo", &Look::default());
        assert_eq!(with_title(&note, words.clone()), words);
        note.set("title", Some("Parts".into()));
        let whole = with_title(&note, words);
        assert_eq!(whole.to_readable(), "Parts\none\ntwo");
        assert!(whole.lines().next().unwrap().runs[0].look.is_bold());
        let html = Text::from_html(&whole.to_html());
        assert_eq!(html.to_readable(), "Parts\none\ntwo");
    }

    #[test]
    fn pictures_do_not_go_among_words() {
        let files = |name: &str| Some(Pasted::Files(vec![name.into()]));
        let words = |pasted, told: &str| words_in(pasted, told).map(|(text, _)| text.to_plain());
        assert_eq!(words(files("C:/a/tampa.PNG"), ""), None);
        assert_eq!(
            words(files("C:/a/tampa.txt"), ""),
            Some("C:/a/tampa.txt".into())
        );
        let image = Image {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        };
        assert_eq!(
            words(Some(Pasted::Image(image)), "https://a.pt/b.png"),
            None
        );
        // The clipboard was busy, but the words came with the keys.
        assert_eq!(words(None, "tampa"), Some("tampa".into()));
        assert_eq!(words(None, ""), None);
    }

    const LINK: &str = "https://outlook.office.com/mail/inbox/id/AAQk";

    #[test]
    fn a_copied_link_to_an_email_brings_its_subject() {
        let read = |html: &str| email_in(&Text::from_html(html));
        let subject = |words: &str| Some((LINK.to_owned(), words.to_owned()));
        assert_eq!(
            read(&format!("<a href=\"{LINK}\">Tampa <b>nova</b></a>")),
            subject("Tampa nova")
        );
        assert_eq!(read(&format!("<a href=\"{LINK}\">{LINK}</a>")), subject(""));
        // Words around it make it a note like any other.
        assert_eq!(read(&format!("See <a href=\"{LINK}\">Tampa</a>")), None);
        assert_eq!(read("<a href=\"https://example.com/id/1\">Tampa</a>"), None);
        assert_eq!(read("<p>Tampa</p>"), None);
        assert_eq!(read(""), None);
    }
}
