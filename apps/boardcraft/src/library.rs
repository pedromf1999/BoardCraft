//! The PDFs of the board, in the panel at the side: a small picture of each,
//! and a window to look inside.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use board_core::board::Item;
use board_core::pdfs::{self, PdfFile};
use board_core::picture;
use eframe::egui::{
    self, Align, Align2, ColorImage, Context, Event, FontId, Id, Layout, MouseWheelUnit, Rect,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::app::App;
use crate::icons::{self, Icon};
use crate::language::{fill, tl};
use crate::panels::panel_head;
use crate::theme;
use crate::widgets::{button_side, icon_button};

/// The room for the small picture of a page.
const SMALL: Vec2 = vec2(60.0, 80.0);
const PAD: f32 = 6.0;
/// The most pixels along a side: what every graphics card can take.
const LARGEST: u32 = 8192;
/// A mouse wheel turns one page a notch. A touchpad has to go this far.
const FAR_ENOUGH: f32 = 60.0;

/// A page to be drawn, in the background: a large PDF takes a while.
struct Job {
    bytes: Arc<[u8]>,
    page: u32,
    /// How many pixels it has to be wide, or a little more.
    wide: u32,
    is_view: bool,
}

struct Drawn {
    job: Job,
    pages: u32,
    /// Nothing, when it is locked or broken.
    picture: Option<ColorImage>,
}

struct Work {
    jobs: Sender<Job>,
    drawn: Receiver<Drawn>,
}

struct Entry {
    file: PdfFile,
    is_asked: bool,
    pages: Option<u32>,
    picture: Option<TextureHandle>,
}

/// The one that is looked at.
struct View {
    name: String,
    bytes: Arc<[u8]>,
    places: Vec<i64>,
    page: u32,
    pages: u32,
    /// The page and width that were asked for last.
    asked: Option<(u32, u32)>,
    is_drawn: bool,
    picture: Option<TextureHandle>,
    scrolled: f32,
}

#[derive(Default)]
pub struct Library {
    /// The state of the board that they were read from.
    revision: Option<u64>,
    entries: Vec<Entry>,
    view: Option<View>,
    work: Option<Work>,
}

impl Library {
    pub fn is_looking(&self) -> bool {
        self.view.is_some()
    }

    pub fn close_view(&mut self) {
        self.view = None;
    }

    fn read(&mut self, files: impl FnOnce() -> Vec<PdfFile>, revision: u64) {
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        let mut before = std::mem::take(&mut self.entries);
        let entry = |file: PdfFile| {
            let is_same = |entry: &Entry| Arc::ptr_eq(&entry.file.bytes, &file.bytes);
            match before.iter().position(is_same) {
                Some(at) => Entry {
                    file,
                    ..before.swap_remove(at)
                },
                None => Entry {
                    file,
                    is_asked: false,
                    pages: None,
                    picture: None,
                },
            }
        };
        self.entries = files().into_iter().map(entry).collect();
    }

    fn draw(&mut self, ctx: &Context, job: Job) {
        let work = self.work.get_or_insert_with(|| start(ctx.clone()));
        // It ends only with the program.
        let _ = work.jobs.send(job);
    }

    fn take_drawn(&mut self, ctx: &Context) {
        let Some(work) = &self.work else {
            return;
        };
        for Drawn {
            job,
            pages,
            picture,
        } in work.drawn.try_iter()
        {
            let picture =
                picture.map(|picture| ctx.load_texture("PDF", picture, TextureOptions::LINEAR));
            if !job.is_view {
                let mut entries = self.entries.iter_mut();
                if let Some(entry) =
                    entries.find(|entry| Arc::ptr_eq(&entry.file.bytes, &job.bytes))
                {
                    entry.pages = Some(pages);
                    entry.picture = picture;
                }
            } else if let Some(view) = &mut self.view
                && Arc::ptr_eq(&view.bytes, &job.bytes)
                && view.asked == Some((job.page, job.wide))
            {
                view.pages = pages;
                view.picture = picture;
                view.is_drawn = true;
            }
        }
    }
}

/// Draws one page after the other, until nobody asks any more.
fn start(ctx: Context) -> Work {
    let (jobs, waiting) = channel::<Job>();
    let (sender, drawn) = channel();
    thread::spawn(move || {
        let mut todo: Vec<Job> = Vec::new();
        loop {
            if todo.is_empty() {
                let Ok(job) = waiting.recv() else {
                    return;
                };
                todo.push(job);
            }
            todo.extend(waiting.try_iter());
            // The page that somebody waits for comes first, and those that
            // were only passed on the way to it are left out.
            let last = todo.iter().rposition(|job| job.is_view);
            let job = todo.remove(last.unwrap_or(0));
            if last.is_some() {
                todo.retain(|job| !job.is_view);
            }
            let done = Drawn {
                pages: picture::page_count(&job.bytes),
                picture: page_picture(&job.bytes, job.page, job.wide),
                job,
            };
            if sender.send(done).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    });
    Work { jobs, drawn }
}

fn page_picture(bytes: &[u8], page: u32, wide: u32) -> Option<ColorImage> {
    let detail = picture::detail(bytes);
    let whole = picture::size_of(bytes, page)?.map(|side| side.saturating_mul(detail));
    let is_right = |times: &u32| {
        let [_, height] = picture::halved(whole, *times);
        let [next, _] = picture::halved(whole, times + 1);
        next < wide && height <= LARGEST && picture::halved(whole, *times)[0] <= LARGEST
    };
    let skip = (0..32).find(is_right)?;
    let (size, pixels) = picture::pixels_of(bytes, page, skip)?;
    let size = size.map(|side| side as usize);
    Some(ColorImage::from_rgba_premultiplied(size, &pixels))
}

/// What somebody wants done with a PDF.
enum Wish {
    LookInside,
    See,
    Save,
}

impl App {
    pub fn pdf_panel(&mut self, ui: &mut Ui) {
        panel_head(ui, tl("PDF Library"), &mut self.panels.pdfs);
        let editor = &self.doc.editor;
        self.library
            .read(|| pdfs::on(editor.board()), editor.revision());
        let count = self.library.entries.len();
        if count == 0 {
            let words = tl("The PDFs of all pages of this board show up here.");
            ui.label(RichText::new(words).color(theme::faint()));
        }
        let mut wish = None;
        let all = egui::ScrollArea::vertical()
            .id_salt("PDFs")
            .auto_shrink(false);
        all.show(ui, |ui| {
            for at in 0..count {
                if let Some(done) = self.pdf_row(ui, at) {
                    wish = Some((at, done));
                }
            }
        });
        let Some((at, wish)) = wish else {
            return;
        };
        let entry = &self.library.entries[at];
        let (name, bytes) = (entry.file.name.clone(), entry.file.bytes.clone());
        let places = entry.file.places.clone();
        match wish {
            Wish::LookInside => {
                self.library.view = Some(View {
                    name,
                    bytes,
                    places,
                    page: 0,
                    pages: entry.pages.unwrap_or(1),
                    asked: None,
                    is_drawn: false,
                    picture: None,
                    scrolled: 0.0,
                });
            }
            Wish::See => self.see_one_of(ui.ctx(), &places),
            Wish::Save => self.save_file(&name, &bytes),
        }
    }

    fn pdf_row(&mut self, ui: &mut Ui, at: usize) -> Option<Wish> {
        let size = vec2(ui.available_width(), SMALL.y + 2.0 * PAD);
        let (area, response) = ui.allocate_exact_size(size, Sense::click());
        if !ui.is_rect_visible(area) {
            return None;
        }
        let entry = &mut self.library.entries[at];
        if !entry.is_asked {
            entry.is_asked = true;
            let job = Job {
                bytes: entry.file.bytes.clone(),
                page: 0,
                wide: (SMALL.x * ui.pixels_per_point() * 1.5) as u32,
                is_view: false,
            };
            self.library.draw(ui.ctx(), job);
        }
        let entry = &self.library.entries[at];
        let board = self.doc.editor.board();
        let mut wish = None;
        let painter = ui.painter_at(area);
        if response.hovered() || response.has_focus() {
            painter.rect_filled(area, 6.0, theme::tint(18));
        }
        let place = Rect::from_min_size(area.min + Vec2::splat(PAD), SMALL);
        if let Some(picture) = &entry.picture {
            let size = picture.size_vec2();
            let size = size * (SMALL / size).min_elem();
            let place = Rect::from_center_size(place.center(), size);
            egui::Image::new((picture.id(), size)).paint_at(ui, place);
            let edge = Stroke::new(1.0, theme::edge());
            painter.rect_stroke(place, 0.0, edge, StrokeKind::Outside);
        } else {
            painter.rect_filled(place, 2.0, theme::tint(12));
            let middle = Rect::from_center_size(place.center(), Vec2::splat(26.0));
            icons::draw(Icon::Pdfs, &painter, middle, theme::faint());
        }

        let left = place.right() + 10.0;
        let room = (area.right() - left - PAD).max(20.0);
        let words = |text: String, size: f32, color, rows: usize| {
            let mut job =
                egui::text::LayoutJob::simple(text, FontId::proportional(size), color, room);
            job.wrap.max_rows = rows;

            painter.layout_job(job)
        };
        let name = words(entry.file.name.clone(), 13.0, theme::strong(), 2);
        let mut top = place.top();
        let mut write = |galley: Arc<egui::Galley>| {
            let height = galley.size().y;
            painter.galley(pos2(left, top), galley, theme::ink());
            top += height + 2.0;
        };
        write(name);
        if let Some(pages) = entry.pages {
            let words_of = fill("Pages: {count}", &[("count", &pages.to_string())]);
            write(words(words_of, 12.0, theme::faint(), 1));
        }
        let on = pages_with(board, &entry.file.places);
        write(words(on.clone(), 12.0, theme::faint(), 1));

        let side = button_side(ui).min(26.0);
        let corner = Rect::from_min_size(
            pos2(area.right() - PAD - side, area.bottom() - PAD - side),
            Vec2::splat(side),
        );
        let mut buttons = ui.new_child(egui::UiBuilder::new().max_rect(corner));
        let see = tl("See It on the Board");
        if crate::widgets::sized_icon_button(&mut buttons, side, Icon::Eye, false, see).clicked() {
            wish = Some(Wish::See);
        }
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &entry.file.name));
        response.context_menu(|ui| {
            for (name, done) in [
                (tl("Look Inside"), Wish::LookInside),
                (see, Wish::See),
                (tl("Save the Original File…"), Wish::Save),
            ] {
                if ui.button(name).clicked() {
                    wish = Some(done);
                    ui.close();
                }
            }
        });
        let response = response.on_hover_text(format!("{}\n{on}", entry.file.name));
        if response.clicked() {
            wish = Some(Wish::LookInside);
        }
        wish
    }

    /// Goes to an element that shows the PDF; asked again, to the next one.
    fn see_one_of(&mut self, ctx: &Context, places: &[i64]) {
        let chosen = self.doc.editor.selection();
        let now = places.iter().position(|id| chosen == [*id]);
        let next = now.map_or(0, |at| (at + 1) % places.len().max(1));
        let Some(&id) = places.get(next) else {
            return;
        };
        let board = self.doc.editor.board();
        let Some(item) = board.item(id) else {
            return;
        };
        let is_pinned = item.is_pinned();
        let page = board.pages.iter().position(|page| page.id == item.page);
        self.finish_writing(ctx);
        self.show_page(ctx, page.unwrap_or_default());
        self.doc.editor.select(vec![id]);
        if is_pinned {
            self.show_pin(id);
        } else {
            self.see_element(ctx, id);
        }
    }

    /// The window with one page of a PDF.
    pub fn pdf_window(&mut self, ctx: &Context) {
        self.library.take_drawn(ctx);
        let Some(view) = &mut self.library.view else {
            return;
        };
        let mut is_open = true;
        let mut wish = None;
        let mut wanted = None;
        let room = self.canvas_area.size() - vec2(40.0, 70.0);
        egui::Window::new(&view.name)
            .id(Id::unique("PDF"))
            .open(&mut is_open)
            .collapsible(false)
            .default_size(vec2(560.0, 720.0).min(room))
            .min_size(vec2(260.0, 260.0))
            .max_size(room)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                let bar = button_side(ui) + 8.0;
                let size = (ui.available_size() - vec2(0.0, bar)).max(Vec2::splat(100.0));
                let (area, response) = ui.allocate_exact_size(size, Sense::hover());
                let wide = size.x * ui.pixels_per_point();
                wanted = Some((wide.max(256.0) as u32).next_power_of_two().min(4096));
                view.show(ui, area);
                if response.contains_pointer() {
                    view.scroll(ui);
                }
                ui.horizontal(|ui| {
                    let last = view.pages.saturating_sub(1);
                    ui.add_enabled_ui(view.page > 0, |ui| {
                        let hint = tl("Previous Page");
                        if icon_button(ui, Icon::Previous, false, hint).clicked() {
                            view.page -= 1;
                        }
                    });
                    ui.label(format!("{} / {}", view.page + 1, view.pages));
                    ui.add_enabled_ui(view.page < last, |ui| {
                        if icon_button(ui, Icon::Next, false, tl("Next Page")).clicked() {
                            view.page += 1;
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tl("Save the Original File…")).clicked() {
                            wish = Some(Wish::Save);
                        }
                        if ui.button(tl("See It on the Board")).clicked() {
                            wish = Some(Wish::See);
                        }
                    });
                });
            });
        // Drawn again when the window gets larger, not smaller.
        let page = view.page;
        let is_new = |wide: &u32| match view.asked {
            Some((asked, before)) => asked != page || before < *wide,
            None => true,
        };
        let wanted = wanted.filter(is_new);
        if let Some(wide) = wanted {
            view.asked = Some((page, wide));
            let job = Job {
                bytes: view.bytes.clone(),
                page,
                wide,
                is_view: true,
            };
            self.library.draw(ctx, job);
        }
        let Some(view) = &self.library.view else {
            return;
        };
        match wish {
            Some(Wish::Save) => {
                let (name, bytes) = (view.name.clone(), view.bytes.clone());
                self.save_file(&name, &bytes);
            }
            Some(_) => {
                let places = view.places.clone();
                self.library.view = None;
                self.see_one_of(ctx, &places);
            }
            None if !is_open => self.library.view = None,
            None => {}
        }
    }
}

impl View {
    /// The page, as large as it fits. The one before stays until the next
    /// one is there.
    fn show(&self, ui: &Ui, area: Rect) {
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 4.0, theme::deep());
        if let Some(picture) = &self.picture {
            let size = picture.size_vec2();
            let size = size * (area.size() / size).min_elem();
            let place = Rect::from_center_size(area.center(), size);
            egui::Image::new((picture.id(), size)).paint_at(ui, place);
        } else if self.is_drawn {
            let words = tl("This PDF cannot be shown.");
            let font = FontId::proportional(14.0);
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                words,
                font,
                theme::faint(),
            );
        }
    }

    /// The wheel turns the pages.
    fn scroll(&mut self, ui: &Ui) {
        ui.input(|input| {
            for event in &input.events {
                if let Event::MouseWheel { unit, delta, .. } = event {
                    self.scrolled += match unit {
                        MouseWheelUnit::Point => delta.y,
                        _ => delta.y * FAR_ENOUGH,
                    };
                }
            }
        });
        if self.scrolled.abs() >= FAR_ENOUGH {
            self.page = if self.scrolled < 0.0 {
                (self.page + 1).min(self.pages.saturating_sub(1))
            } else {
                self.page.saturating_sub(1)
            };
            self.scrolled = 0.0;
        }
    }
}

/// The names of the pages that these elements are on, each once.
fn pages_with(board: &board_core::board::Board, ids: &[i64]) -> String {
    let pages: Vec<i64> = ids
        .iter()
        .filter_map(|id| board.item(*id))
        .map(|item: &Item| item.page)
        .collect();
    let on = board.pages.iter().filter(|page| pages.contains(&page.id));
    let names: Vec<String> = on.map(|page| crate::bars::page_name(&page.name)).collect();
    names.join(", ")
}
