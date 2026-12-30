//! What each version brought, told once after an update.

use eframe::egui::{self, Align2, RichText};

use crate::app::App;
use crate::language::tl;
use crate::theme;
use crate::updates::{RELEASES, Version};

/// A version, and what is new in it.
type News = (&'static str, Vec<&'static str>);

/// The newest first, in a few plain words each. A version cannot be
/// published without its own: a test looks for it.
fn news() -> Vec<News> {
    vec![(
        "0.3.8",
        vec![
            tl("A tutorial on an example board, in the Help menu."),
            tl("Black and white letters change where a highlight would hide them."),
            tl("The pointer shows when a corner turns an element."),
            tl("After an update, this window tells what changed."),
        ],
    )]
}

/// Those that came after a version. When that is not known, or nothing did,
/// the newest.
fn since(mut news: Vec<News>, last: &str) -> Vec<News> {
    let last = Version::read(last);
    let count = news
        .iter()
        .take_while(|(version, _)| last.is_some() && Version::read(version) > last)
        .count();
    news.truncate(count.max(1));
    news
}

/// Not to somebody new, for whom all of it is, nor after going back to an
/// older version.
fn is_told(last: &str, this: &str, is_first: bool) -> bool {
    !is_first && Version::read(last) < Version::read(this)
}

impl App {
    /// Tells what is new when this version runs for the first time, unless
    /// it is the first that this computer has.
    pub fn look_at_news(&mut self) {
        let this = env!("CARGO_PKG_VERSION");
        if self.settings.last_version == this {
            return;
        }
        let last = std::mem::replace(&mut self.settings.last_version, this.to_owned());
        self.settings_changed = true;
        self.panels.news = is_told(&last, this, self.settings.is_first);
        self.panels.news_since = last;
    }

    pub fn news_window(&mut self, ctx: &egui::Context) {
        if !self.panels.news {
            return;
        }
        let mut is_open = true;
        let mut is_read = false;
        let mut page = None;
        egui::Window::new(tl("What Is New"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(self.canvas_area.center())
            .show(ctx, |ui| {
                ui.set_width(400.0_f32.min(self.canvas_area.width() - 60.0));
                let room = (self.canvas_area.height() - 180.0).max(120.0);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .show(ui, |ui| {
                        for (version, lines) in since(news(), &self.panels.news_since) {
                            ui.add_space(4.0);
                            let name = format!("{} {version}", board_core::APP_NAME);
                            ui.label(RichText::new(name).size(17.0).strong());
                            for line in lines {
                                ui.horizontal_top(|ui| {
                                    ui.label(RichText::new("•").color(theme::accent()));
                                    let words = crate::commands::with_key_names(line);
                                    ui.add(egui::Label::new(words).wrap());
                                });
                            }
                        }
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let fill = theme::accent().gamma_multiply(0.6);
                    is_read = ui.add(egui::Button::new(tl("Close")).fill(fill)).clicked();
                    if ui.button(tl("Open Its Page")).clicked() {
                        page = Some(RELEASES);
                    }
                });
            });
        if let Some(page) = page {
            self.open_link(page);
        }
        self.panels.news = is_open && !is_read;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_version_tells_what_it_brought() {
        let news = news();
        // The next one may be there already, before it is published.
        let this = Version::read(env!("CARGO_PKG_VERSION"));
        let newest = Version::read(news[0].0);
        assert!(newest >= this, "nothing is told of this version");
        let versions = news.iter().map(|(version, _)| Version::read(version));
        assert!(versions.clone().all(|version| version.is_some()));
        assert!(versions.is_sorted_by(|newer, older| newer > older));
    }

    #[test]
    fn only_an_update_is_told() {
        assert!(is_told("0.3.8", "0.3.9", false));
        assert!(is_told("", "0.3.8", false));
        assert!(!is_told("", "0.3.8", true));
        assert!(!is_told("0.3.8", "0.3.8", false));
        assert!(!is_told("0.4.0", "0.3.9", false));
    }

    #[test]
    fn an_update_tells_all_that_came_since_the_last_one() {
        let versions = |last: &str| -> Vec<&str> {
            let news = vec![("0.4.10", vec![]), ("0.4.9", vec![]), ("0.3.8", vec![])];
            let since = since(news, last);
            since.iter().map(|(version, _)| *version).collect()
        };
        assert_eq!(versions("0.4.9"), ["0.4.10"]);
        assert_eq!(versions("0.3.8"), ["0.4.10", "0.4.9"]);
        assert_eq!(versions("0.3.2"), ["0.4.10", "0.4.9", "0.3.8"]);
        // Versions before 0.3.8 did not say which they were.
        assert_eq!(versions(""), ["0.4.10"]);
        assert_eq!(versions("0.4.10"), ["0.4.10"]);
    }
}
