//! The boards opened last, on a board with nothing in it: each with the
//! small picture that is in its file, of what was in view when it was saved.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use board_core::blk;
use eframe::egui::{
    self, ColorImage, Context, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, vec2,
};

use crate::app::App;
use crate::canvas::color32;
use crate::document::file_name;
use crate::icons::{self, Icon};
use crate::language::tl;
use crate::theme;

/// The width of the welcome with two boards beside each other or none.
const NARROW: f32 = 420.0;
/// The width of a card when there are more.
const CARD: f32 = 190.0;
const GAP: f32 = 12.0;
/// The height of a picture, as a part of its width.
const SHAPE: f32 = 0.6;
const NAME: f32 = 22.0;
/// More than a file should have; larger ones are made smaller.
const LARGEST: u32 = 640;

/// The pictures, read while the welcome is there and forgotten with it.
#[derive(Default)]
pub struct Recent {
    pictures: HashMap<PathBuf, TextureHandle>,
    reading: Option<Receiver<(PathBuf, ColorImage)>>,
}

impl Recent {
    /// Reads them in the background: a board may be on a slow disk.
    fn read(&mut self, ctx: &Context, paths: &[PathBuf]) {
        let reading = self.reading.get_or_insert_with(|| {
            let (sender, reading) = channel();
            let (paths, ctx) = (paths.to_vec(), ctx.clone());
            thread::spawn(move || {
                for path in paths {
                    let Some(picture) = picture_of(&path) else {
                        continue;
                    };
                    if sender.send((path, picture)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            reading
        });
        for (path, picture) in reading.try_iter() {
            let texture = ctx.load_texture("recent board", picture, TextureOptions::LINEAR);
            self.pictures.insert(path, texture);
        }
    }
}

fn picture_of(path: &Path) -> Option<ColorImage> {
    let picture = image::load_from_memory(&blk::thumbnail(path)?).ok()?;
    let picture = if picture.width().max(picture.height()) > LARGEST {
        picture.thumbnail(LARGEST, LARGEST)
    } else {
        picture
    };
    let size = [picture.width() as usize, picture.height() as usize];
    let rgba = picture.into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(size, &rgba))
}

/// How many boards are beside each other, and how wide they are together.
fn columns(boards: usize, room: f32) -> (usize, f32) {
    let wide = |columns: usize| columns as f32 * (CARD + GAP) - GAP;
    match (3..=4)
        .rev()
        .find(|&columns| boards >= columns && wide(columns) <= room)
    {
        Some(columns) => (columns, wide(columns)),
        None => (2, NARROW),
    }
}

impl App {
    /// How wide the welcome is: what the boards need, if there is room.
    pub fn welcome_width(&self, room: f32) -> f32 {
        columns(self.settings.recent.len(), room).1
    }

    /// Returns the board that was clicked.
    pub fn recent_boards(&mut self, ui: &mut Ui, room: Vec2) -> Option<PathBuf> {
        self.recent.read(ui.ctx(), &self.settings.recent);
        let (columns, width) = columns(self.settings.recent.len(), room.x);
        let card = (width - GAP * (columns - 1) as f32) / columns as f32;
        let mut chosen = None;
        ui.label(RichText::new(tl("Opened last")).color(theme::faint()));
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .max_height(room.y)
            .min_scrolled_height(room.y)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                for row in self.settings.recent.chunks(columns) {
                    ui.horizontal(|ui| {
                        for path in row {
                            if self.recent_board(ui, path, card) {
                                chosen = Some(path.clone());
                            }
                        }
                    });
                }
            });
        chosen
    }

    fn recent_board(&self, ui: &mut Ui, path: &Path, width: f32) -> bool {
        let size = vec2(width, width * SHAPE + NAME);
        let (area, response) = ui.allocate_exact_size(size, Sense::click());
        let name = file_name(path);
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
        let place = Rect::from_min_size(area.min, vec2(width, width * SHAPE));
        let painter = ui.painter();
        painter.rect_filled(place, 6.0, color32(self.settings.canvas));
        if let Some(picture) = self.recent.pictures.get(path) {
            // All of it, as it was: the window may have had another shape.
            let size = picture.size_vec2();
            let size = size * (place.size() / size).min_elem();
            egui::Image::new((picture.id(), size))
                .corner_radius(6.0)
                .paint_at(ui, Rect::from_center_size(place.center(), size));
        } else {
            let middle = Rect::from_center_size(place.center(), Vec2::splat(28.0));
            icons::draw(Icon::Picture, painter, middle, theme::edge());
        }
        let is_marked = response.hovered() || response.has_focus();
        let edge = if is_marked {
            Stroke::new(2.0, theme::accent())
        } else {
            Stroke::new(1.0, theme::edge())
        };
        painter.rect_stroke(place, 6.0, edge, StrokeKind::Inside);

        let mut words = egui::text::LayoutJob::simple_singleline(
            name.clone(),
            FontId::proportional(13.0),
            if is_marked {
                theme::strong()
            } else {
                theme::ink()
            },
        );
        words.wrap = egui::text::TextWrapping::truncate_at_width(width);
        let words = painter.layout_job(words);
        let top = place.bottom() + (NAME - words.size().y) / 2.0 + 1.0;
        painter.galley(egui::pos2(place.left() + 1.0, top), words, theme::ink());

        let folder = path.parent().unwrap_or(path).to_string_lossy();
        let response = response.on_hover_text(format!("{name}\n{folder}"));
        response.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_use_the_room_there_is() {
        assert_eq!(columns(0, 2000.0), (2, NARROW));
        assert_eq!(columns(2, 2000.0), (2, NARROW));
        assert_eq!(columns(3, 2000.0).0, 3);
        assert_eq!(columns(12, 2000.0).0, 4);
        assert_eq!(columns(12, 700.0).0, 3);
        assert_eq!(columns(12, 300.0), (2, NARROW));
    }
}
