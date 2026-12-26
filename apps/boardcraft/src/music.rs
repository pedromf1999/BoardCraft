//! The music player: a small panel over the board that shows what plays on
//! this computer and steers it. The music itself plays in its own program.

use std::sync::Arc;
use std::time::{Duration, Instant};

use board_music::{Cover, Listener, Now, Order, Song};
use eframe::egui::{
    self, Align, Area, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Ui, Vec2, pos2, vec2,
};

use crate::app::App;
use crate::icons::{self, Icon};
use crate::language::tl;
use crate::theme;
use crate::widgets::icon_button;

const WIDTH: f32 = 300.0;
const COVER: f32 = 44.0;
/// Between the player and the edges of the board.
const GAP: f32 = 12.0;
/// High enough to be caught with the mouse; the line itself is thinner.
const LINE_HEIGHT: f32 = 12.0;
/// How long the line shows where the song was sent, while the player has
/// not said so itself.
const TRUSTED: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Music {
    /// Only while the player is shown: hidden, it asks nothing.
    listener: Option<Listener>,
    /// Stands in for what plays on the computer, in tests.
    pretended: Option<Now>,
    cover: Option<(Arc<Cover>, egui::TextureHandle)>,
    size: Vec2,
    /// From the mouse to the corner of the player, while it is dragged.
    held: Option<Vec2>,
    dragged_to: Pos2,
    /// Where on the song the mouse holds the line, from 0 to 1.
    line_at: Option<f64>,
    sent: Option<Sent>,
}

/// Somewhere in a song that the player was asked to go.
struct Sent {
    title: String,
    seconds: f64,
    when: Instant,
}

impl App {
    pub fn music_player(&mut self, ctx: &egui::Context) {
        if !self.settings.music {
            self.music = Music::default();
            return;
        }
        let now = self.what_plays(ctx);
        let size = if self.music.size == Vec2::ZERO {
            vec2(WIDTH + 24.0, 90.0)
        } else {
            self.music.size
        };
        let at = match self.music.held {
            Some(_) => within(self.canvas_area, size, self.music.dragged_to),
            None => {
                let taken = [self.panels.bars.tools, self.pins.panel];
                let at = self.settings.music_corner;
                if at.iter().all(|part| [0.0, 1.0].contains(part)) {
                    corner_place(self.canvas_area, size, at, taken)
                } else {
                    let room = (self.canvas_area.size() - size).max(Vec2::ZERO);
                    self.canvas_area.min + room * Vec2::from(at)
                }
            }
        };
        let shown = Area::new(Id::unique("music"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .constrain(false)
            .sense(Sense::click_and_drag())
            .show(ctx, |ui| {
                let frame = theme::floating().inner_margin(egui::Margin::same(8));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    match &now {
                        Now::Song(song) => self.song(ui, song),
                        Now::Nothing => self.no_song(ui),
                        Now::Unavailable => {
                            ui.label(
                                RichText::new(tl("Not available on this computer."))
                                    .color(theme::faint()),
                            );
                        }
                        Now::Unknown => {
                            ui.label(RichText::new(tl("Looking for music…")).color(theme::faint()));
                        }
                    }
                });
            });
        let response = shown.response;
        self.music.size = response.rect.size();
        self.drag_player(&response, at);
        response.context_menu(|ui| {
            if ui.button(tl("Open Spotify")).clicked() {
                self.open_music_program();
            }
            if ui.button(tl("Hide Music Player")).clicked() {
                self.switch(|settings| settings.music = false);
            }
        });
        if let Now::Song(song) = &now
            && song.is_playing
        {
            // The line goes on by itself; the rest waits for news.
            ctx.request_repaint_after_secs(1.0);
        }
    }

    fn what_plays(&mut self, ctx: &egui::Context) -> Now {
        if self.is_alone {
            // A test must not see or steer what the user listens to.
            return self.music.pretended.clone().unwrap_or(Now::Nothing);
        }
        let listener = self.music.listener.get_or_insert_with(|| {
            let ctx = ctx.clone();
            Listener::start(move || ctx.request_repaint())
        });
        listener.set_in_use(ctx.input(|input| input.focused));
        listener.now()
    }

    fn order(&mut self, order: Order) {
        if let Some(listener) = &self.music.listener {
            listener.order(order);
        } else {
            self.say(&format!("Would steer the music: {order:?}"));
        }
    }

    fn open_music_program(&mut self) {
        self.start_program_for("spotify:".as_ref());
    }

    fn no_song(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tl("Nothing is playing.")).color(theme::faint()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tl("Open Spotify")).clicked() {
                    self.open_music_program();
                }
            });
        });
    }

    fn song(&mut self, ui: &mut Ui, song: &Song) {
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::splat(COVER), Sense::hover());
            self.paint_cover(ui, area, song.cover.as_ref());
            // The buttons first, so that a long title ends before them.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let play = if song.is_playing {
                    (Icon::Pause, tl("Pause"))
                } else {
                    (Icon::Play, tl("Play"))
                };
                for (icon, hint, can, order) in [
                    (Icon::NextSong, tl("Next song"), song.has_next, Order::Next),
                    (play.0, play.1, true, Order::PlayOrPause),
                    (
                        Icon::PreviousSong,
                        tl("Previous song"),
                        song.has_previous,
                        Order::Previous,
                    ),
                ] {
                    ui.add_enabled_ui(can, |ui| {
                        if icon_button(ui, icon, false, hint).clicked() {
                            self.order(order);
                        }
                    });
                }
                ui.add_space(6.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(4.0);
                    let line =
                        |words: RichText| egui::Label::new(words).truncate().selectable(false);
                    ui.add(line(RichText::new(&song.title).strong()));
                    if !song.artist.is_empty() {
                        ui.add(line(
                            RichText::new(&song.artist).size(12.0).color(theme::faint()),
                        ));
                    }
                });
            });
        });
        self.song_line(ui, song);
    }

    fn paint_cover(&mut self, ui: &Ui, area: Rect, cover: Option<&Arc<Cover>>) {
        let Some(cover) = cover else {
            self.music.cover = None;
            ui.painter().rect_filled(area, 4.0, theme::edge());
            icons::draw(Icon::Music, ui.painter(), area.shrink(10.0), theme::faint());
            return;
        };
        let is_new = !matches!(&self.music.cover, Some((shown, _)) if Arc::ptr_eq(shown, cover));
        if is_new {
            let size = cover.size.map(|side| side as usize);
            let picture = egui::ColorImage::from_rgba_unmultiplied(size, &cover.rgba);
            let options = egui::TextureOptions::LINEAR;
            let texture = ui.ctx().load_texture("cover", picture, options);
            self.music.cover = Some((Arc::clone(cover), texture));
        }
        if let Some((_, texture)) = &self.music.cover {
            let size = texture.size_vec2();
            let size = size * (COVER / size.max_elem());
            egui::Image::new((texture.id(), size))
                .corner_radius(4.0)
                .paint_at(ui, Rect::from_center_size(area.center(), size));
        }
    }

    /// How much of the song has played. It can be dragged where the player
    /// allows it; elsewhere, dragging it moves the whole panel.
    fn song_line(&mut self, ui: &mut Ui, song: &Song) {
        let Some(length) = song.length else {
            return;
        };
        let sense = if song.can_go_to {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (area, response) = ui.allocate_exact_size(vec2(WIDTH, LINE_HEIGHT), sense);
        let seconds = self.shown_seconds(song);
        let mut part = (seconds / length).clamp(0.0, 1.0);
        if let Some(mouse) = response.interact_pointer_pos() {
            part = part_at(area, mouse.x);
            self.music.line_at = Some(part);
        }
        let is_let_go = response.clicked() || response.drag_stopped();
        if is_let_go && let Some(to) = self.music.line_at.take() {
            part = to;
            let seconds = to * length;
            self.music.sent = Some(Sent {
                title: song.title.clone(),
                seconds,
                when: Instant::now(),
            });
            self.order(Order::GoTo(seconds));
        } else if !response.is_pointer_button_down_on() && !response.dragged() {
            self.music.line_at = None;
        }

        let is_held = self.music.line_at.is_some();
        let is_lively = is_held || response.hovered() && song.can_go_to;
        let thickness = if is_lively { 5.0 } else { 3.0 };
        let line = Rect::from_center_size(area.center(), vec2(area.width(), thickness));
        let x = line.left() + line.width() * part as f32;
        ui.painter()
            .rect_filled(line, thickness / 2.0, theme::edge());
        let played = line.with_max_x(x);
        let color = if is_lively {
            theme::accent()
        } else {
            theme::ink()
        };
        ui.painter().rect_filled(played, thickness / 2.0, color);
        if is_lively {
            let at = pos2(x, area.center().y);
            ui.painter().circle_filled(at, 5.5, theme::strong());
        }
        let time = format!("{} / {}", clock(part * length), clock(length));
        if is_held {
            paint_time(ui, pos2(x, area.top() - 6.0), &time);
        }
        response.widget_info(|| {
            egui::WidgetInfo::slider(song.can_go_to, part * length, tl("Place in the song"))
        });
        if !is_held {
            response.on_hover_text(time);
        }
    }

    /// Where the song is. Just after it was sent somewhere, that is where,
    /// because the player only says so a moment later.
    fn shown_seconds(&mut self, song: &Song) -> f64 {
        let now = Instant::now();
        let sent = self.music.sent.as_ref();
        match sent {
            Some(sent)
                if sent.title == song.title
                    && song.place.told < sent.when
                    && now - sent.when < TRUSTED =>
            {
                let since = if song.is_playing {
                    (now - sent.when).as_secs_f64()
                } else {
                    0.0
                };
                sent.seconds + since
            }
            _ => {
                self.music.sent = None;
                song.seconds(now)
            }
        }
    }

    /// It follows the mouse, and stays where it is let go.
    fn drag_player(&mut self, response: &egui::Response, at: Pos2) {
        let Some(mouse) = response
            .interact_pointer_pos()
            .filter(|_| response.dragged_by(egui::PointerButton::Primary))
        else {
            if self.music.held.take().is_some() {
                let place = resting_place(self.canvas_area, response.rect);
                self.switch(|settings| settings.music_corner = place);
                response.ctx.request_repaint();
            }
            return;
        };
        // The drag starts a little after the press, where it was taken.
        let taken = response.ctx.input(|input| input.pointer.press_origin());
        let grab = at - taken.unwrap_or(mouse);
        let held = *self.music.held.get_or_insert(grab);
        self.music.dragged_to = mouse + held;
    }

    /// What a test wants to see: `nothing`, or a song that says what it is.
    pub fn pretend_music(&mut self, what: &str) {
        let (state, words) = what.split_once(' ').unwrap_or((what, ""));
        let (title, artist) = words.split_once(" | ").unwrap_or((words, ""));
        self.music.pretended = Some(if state == "nothing" {
            Now::Nothing
        } else {
            let colors = (0..64 * 64).flat_map(|at| [at as u8, 90, (at / 64 * 4) as u8, 255]);
            Now::Song(Song {
                title: title.to_owned(),
                artist: artist.to_owned(),
                cover: (state != "bare").then(|| {
                    Arc::new(Cover {
                        size: [64, 64],
                        rgba: colors.collect(),
                    })
                }),
                length: Some(225.0),
                place: board_music::Place {
                    seconds: 83.0,
                    told: Instant::now(),
                },
                is_playing: state == "playing",
                has_next: state != "bare",
                has_previous: true,
                can_go_to: state != "bare",
            })
        });
    }
}

/// The left top corner of the player when it rests in a corner of the
/// board: 0 for left and top, 1 for right and bottom. Where a bar is there
/// already, it goes beyond it, if there is room.
fn corner_place(board: Rect, size: Vec2, corner: [f32; 2], taken: [Option<Rect>; 2]) -> Pos2 {
    let along = |corner: f32, low: f32, high: f32, side: f32| {
        let at = if corner < 0.5 {
            low + GAP
        } else {
            high - GAP - side
        };
        at.max(low)
    };
    let at = pos2(
        along(corner[0], board.left(), board.right(), size.x),
        along(corner[1], board.top(), board.bottom(), size.y),
    );
    let mut place = Rect::from_min_size(at, size);
    // One may stand behind the other, so both are looked at twice.
    for bar in taken.into_iter().flatten().cycle().take(4) {
        if place.intersects(bar) {
            let y = if corner[1] < 0.5 {
                bar.bottom() + GAP
            } else {
                bar.top() - GAP - size.y
            };
            place = Rect::from_min_size(pos2(at.x, y), size);
        }
    }
    if board.contains_rect(place) {
        place.min
    } else {
        at
    }
}

/// The closest left top corner with which all of it is on the board.
fn within(board: Rect, size: Vec2, at: Pos2) -> Pos2 {
    let room = (board.size() - size).max(Vec2::ZERO);
    board.min + (at - board.min).clamp(Vec2::ZERO, room)
}

/// Where the player was put, as parts of the way across and down that it can
/// go, so that it stays on the board when the window gets another size.
/// Never exactly 0 or 1: those are the corners it starts from.
fn resting_place(board: Rect, player: Rect) -> [f32; 2] {
    let room = (board.size() - player.size()).max(vec2(1.0, 1.0));
    let part = (player.min - board.min) / room;
    [part.x, part.y].map(|part| part.clamp(0.0001, 0.9999))
}

fn part_at(line: Rect, x: f32) -> f64 {
    f64::from((x - line.left()) / line.width()).clamp(0.0, 1.0)
}

/// `3:45`, or `1:02:03`
fn clock(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn paint_time(ui: &Ui, at: Pos2, time: &str) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::unique("music time"),
    ));
    let words = painter.layout_no_wrap(time.to_owned(), FontId::proportional(12.0), theme::ink());
    let size = words.size();
    let place = pos2(at.x - size.x / 2.0, at.y - size.y);
    let around = Rect::from_min_size(place, size).expand2(vec2(6.0, 3.0));
    painter.rect_filled(around, 5.0, theme::deep());
    painter.galley(place, words, theme::ink());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_as_on_a_clock() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(83.9), "1:23");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(-1.0), "0:00");
    }

    #[test]
    fn the_player_rests_in_a_corner_and_never_starts_outside() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(320.0, 90.0);
        let free = [None, None];
        let place = |corner| corner_place(board, size, corner, free);
        assert_eq!(place([0.0, 0.0]), pos2(12.0, 62.0));
        assert_eq!(place([1.0, 1.0]), pos2(668.0, 748.0));
        let narrow = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 60.0));
        assert_eq!(corner_place(narrow, size, [1.0, 1.0], free), pos2(0.0, 0.0));
    }

    #[test]
    fn the_player_goes_beyond_the_bars_in_its_corner() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(320.0, 90.0);
        let bar = Rect::from_min_size(pos2(12.0, 62.0), vec2(500.0, 40.0));
        let pins = Rect::from_min_size(pos2(12.0, 110.0), vec2(150.0, 200.0));
        let place = |corner, taken| corner_place(board, size, corner, taken);
        assert_eq!(place([0.0, 0.0], [Some(bar), None]), pos2(12.0, 114.0));
        // The pins are where it would have gone next.
        assert_eq!(
            place([0.0, 0.0], [Some(bar), Some(pins)]),
            pos2(12.0, 322.0)
        );
        assert_eq!(place([1.0, 0.0], [Some(bar), None]), pos2(668.0, 62.0));
        let below = Rect::from_min_size(pos2(600.0, 800.0), vec2(388.0, 40.0));
        assert_eq!(place([1.0, 1.0], [Some(below), None]), pos2(668.0, 698.0));
        // Without room anywhere, it stays in the corner.
        let all = Some(board);
        assert_eq!(place([0.0, 0.0], [all, None]), pos2(12.0, 62.0));
    }

    #[test]
    fn the_player_stays_where_it_is_put() {
        let board = Rect::from_min_max(pos2(0.0, 50.0), pos2(1000.0, 850.0));
        let size = vec2(300.0, 100.0);
        let put = |at| {
            let at = within(board, size, at);
            let place = resting_place(board, Rect::from_min_size(at, size));
            (at, board.min + (board.size() - size) * Vec2::from(place))
        };
        for at in [pos2(350.0, 400.0), pos2(3.0, 60.0), pos2(690.0, 749.0)] {
            let (dropped, rests) = put(at);
            assert_eq!(dropped, at);
            assert!(rests.distance(at) < 0.1, "{rests} {at}");
        }
        let (dropped, rests) = put(pos2(-80.0, 2000.0));
        assert_eq!(dropped, pos2(0.0, 750.0));
        assert!(rests.distance(dropped) < 0.2);
        // Larger than the board, it starts at its corner.
        assert_eq!(
            within(board, vec2(2000.0, 900.0), pos2(9.0, 90.0)),
            board.min
        );
    }

    #[test]
    fn a_place_on_the_line_stays_within_the_song() {
        let line = Rect::from_min_size(pos2(10.0, 0.0), vec2(200.0, 12.0));
        assert_eq!(part_at(line, 110.0), 0.5);
        assert_eq!(part_at(line, 900.0), 1.0);
        assert_eq!(part_at(line, 0.0), 0.0);
    }
}
