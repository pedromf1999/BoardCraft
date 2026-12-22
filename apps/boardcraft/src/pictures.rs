//! What is done to pictures: grey, outlines, opacity, pages of a PDF, links.

use board_core::ops;
use board_core::picture;
use board_core::scene::CARD_BAND;
use board_core::scene::Look;
use board_core::text::{self, Text};
use eframe::egui;

use crate::app::App;
use crate::canvas::write_words;
use crate::clipboard::is_address;
use crate::commands::Command;
use crate::language::tl;

/// One press of the size buttons.
const STEP: f64 = 1.1;
/// How high a new link card is on the screen, in points.
pub const CARD_HEIGHT: f64 = 84.0;

impl App {
    /// `false` when it is not a command for pictures, or none are chosen.
    pub fn run_on_pictures(&mut self, ctx: &egui::Context, command: Command) -> bool {
        let pictures = self.chosen_of("pixmap");
        match command {
            Command::LinkPreview => {
                let notes = self.chosen_link_notes();
                self.finish_writing(ctx);
                for (id, link) in notes {
                    self.fetch_preview(ctx, id, &link);
                }
                return true;
            }
            _ if pictures.is_empty() => return false,
            Command::Larger | Command::Smaller => {
                let factor = if command == Command::Larger {
                    STEP
                } else {
                    1.0 / STEP
                };
                self.resize_pictures(ctx, &pictures, factor);
            }
            Command::Crop => {
                if self.cropping.is_some() {
                    self.finish_crop(true);
                } else if let &[id] = &pictures[..] {
                    self.start_crop(id);
                }
            }
            Command::Gray => {
                let on = !pictures.iter().all(|id| self.has_flag(*id, "grayscale"));
                self.set_on(&pictures, "Grey", "grayscale", on.into());
            }
            Command::ThickerOutline | Command::ThinnerOutline => {
                let thicker = command == Command::ThickerOutline;
                self.change_outlines(&pictures, thicker);
            }
            Command::MoreOpaque | Command::LessOpaque => {
                let by = if command == Command::MoreOpaque {
                    0.1
                } else {
                    -0.1
                };
                self.doc.editor.change("Opacity", |edit| {
                    for id in &pictures {
                        edit.update(*id, |item| {
                            let now = item.number("opacity").unwrap_or(1.0);
                            let new = ((now + by) * 10.0).round() / 10.0;
                            item.set("opacity", Some(new.clamp(0.1, 1.0).into()));
                        });
                    }
                });
            }
            Command::NextPdfPage => self.turn_pdf_page(true),
            Command::PreviousPdfPage => self.turn_pdf_page(false),
            Command::LinkCard => self.toggle_cards(),
            Command::LinkText => self.links_to_text(ctx),
            _ => return false,
        }
        true
    }

    fn resize_pictures(&mut self, ctx: &egui::Context, ids: &[i64], factor: f64) {
        let board = self.doc.editor.board();
        let is_pinned = |id: &&i64| board.item(**id).is_some_and(|item| item.is_pinned());
        let pinned: Vec<i64> = ids.iter().filter(is_pinned).copied().collect();
        if !pinned.is_empty() {
            self.resize_pinned(&pinned, factor);
        }
        let ids: Vec<i64> = ids
            .iter()
            .filter(|id| !pinned.contains(id))
            .copied()
            .collect();
        let scene = self.doc.scene(ctx);
        let Some(bounds) = scene.bounds_of_all(&ids) else {
            return;
        };
        self.doc.change_places("Resize", &scene, |edit| {
            ops::scale_around(edit, &ids, bounds.center(), factor);
        });
    }

    fn change_outlines(&mut self, ids: &[i64], thicker: bool) {
        self.doc.editor.change("Outline", |edit| {
            for id in ids {
                edit.update(*id, |item| {
                    // As thick on a small picture as on a large one.
                    let step = outline_step(item);
                    let now = item.number("outline_width").unwrap_or(0.0);
                    let new = if thicker { now + step } else { now - step };
                    let new = if new < step * 0.5 { 0.0 } else { new };
                    item.set("outline_width", Some(new.into()));
                });
            }
        });
    }

    /// A colour for an outline that is not there would change nothing.
    pub fn show_outlines(&mut self, ids: &[i64]) {
        let board = self.doc.editor.board();
        let without: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|id| {
                let width = board
                    .item(*id)
                    .and_then(|item| item.number("outline_width"));
                width.unwrap_or(0.0) <= 0.0
            })
            .collect();
        if without.is_empty() {
            return;
        }
        self.doc.editor.finish();
        self.doc.editor.change("Outline", |edit| {
            for id in without {
                edit.update(id, |item| {
                    let step = outline_step(item);
                    item.set("outline_width", Some((2.0 * step).into()));
                });
            }
        });
        self.doc.editor.join_last_two();
    }

    /// The page that shows and how many there are, when one PDF with
    /// several is chosen.
    pub fn chosen_pdf(&self) -> Option<(u32, u32)> {
        let &[id] = self.doc.editor.selection() else {
            return None;
        };
        let Look::Picture(look) = &*self.doc.last_scene().node(id)?.look else {
            return None;
        };
        (look.pages > 1).then_some((look.page.min(look.pages - 1), look.pages))
    }

    fn turn_pdf_page(&mut self, forward: bool) {
        let (Some((page, pages)), &[id]) = (self.chosen_pdf(), self.doc.editor.selection()) else {
            return;
        };
        let to = if forward {
            (page + 1).min(pages - 1)
        } else {
            page.saturating_sub(1)
        };
        if to == page {
            return;
        }
        self.doc.editor.change("Turn the Page", |edit| {
            edit.update(id, |item| {
                let Some(file) = item.picture.clone() else {
                    return;
                };
                item.set("page", Some(to.into()));
                let (old, new) = (picture::size_of(&file, page), picture::size_of(&file, to));
                if old != new
                    && let Some([width, height]) = new
                {
                    let whole = [0.0, 0.0, f64::from(width), f64::from(height)];
                    item.set("crop", Some(serde_json::json!(whole)));
                }
            });
        });
    }

    /// Chosen pictures whose caption is only an address.
    pub fn chosen_links(&self) -> Vec<i64> {
        let board = self.doc.editor.board();
        let mut ids = self.chosen_of("pixmap");
        ids.retain(|id| {
            board
                .item(*id)
                .is_some_and(|item| is_address(item.text("caption")))
        });
        ids
    }

    /// Chosen notes that are only an address, without a title.
    pub fn chosen_link_notes(&self) -> Vec<(i64, String)> {
        let board = self.doc.editor.board();
        self.chosen_of("text")
            .into_iter()
            .filter_map(|id| {
                let item = board.item(id)?;
                let words = item.text("text").trim();
                (item.text("title").is_empty() && is_address(words)).then(|| (id, words.to_owned()))
            })
            .collect()
    }

    fn toggle_cards(&mut self) {
        let ids = self.chosen_links();
        let on = !ids.iter().all(|id| self.has_flag(*id, "link_card"));
        let name = if on {
            tl("Show as Card")
        } else {
            tl("Show as Picture")
        };
        self.set_on(&ids, name, "link_card", on.into());
    }

    /// Links that show a picture become notes with the address, in the same
    /// place.
    fn links_to_text(&mut self, ctx: &egui::Context) {
        let ids = self.chosen_links();
        let scene = self.doc.scene(ctx);
        let color = self.settings.note_color;
        let look = text::Look::default();
        self.doc.editor.change("Show Link as Text", |edit| {
            let mut notes = Vec::new();
            for id in ids {
                let Some(old) = edit.item(id).cloned() else {
                    continue;
                };
                let mut note = ops::new_note(color);
                note.position = old.position;
                note.z = old.z;
                note.rotation = old.rotation;
                // About as wide as the picture was.
                let width = scene.node(id).map_or(300.0, |node| node.bounds.width());
                note.scale = old.scale * width / 320.0;
                note.set("pin", old.data.get("pin").cloned());
                let new = edit.add(note);
                let text = Text::plain(old.text("caption").trim(), &look);
                write_words(edit, new, &text);
                edit.update(new, |item| {
                    item.set_parent(old.parent());
                    item.set("created", old.data.get("created").cloned());
                });
                edit.remove(id);
                notes.push(new);
            }
            edit.select(notes);
        });
    }
}

fn outline_step(item: &board_core::board::Item) -> f64 {
    let crop = item.numbers("crop").unwrap_or_default();
    let side = match crop[..] {
        [_, _, width, height] => width.min(height),
        _ => 400.0,
    };
    (side / 200.0).max(0.5)
}

/// How wide a card is for its height, to place it.
pub fn card_width(height: f64) -> f64 {
    height * (1.0 + CARD_BAND)
}
