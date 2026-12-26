//! Spelling in the window: the dictionaries on this computer, the wavy
//! lines under words that are not known, and better words for them.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use aws_lc_rs::digest::{SHA256, digest};
use board_core::geom::Point;
use board_core::scene::{Look, Node};
use board_core::spelling::{self, Dictionary, File, Language, Source, Speller, language};
use board_core::text::Text;
use board_core::typing::Typing;
use eframe::egui::{self, Color32, Painter, Popup, Pos2, RichText, Shape, Stroke, Ui, pos2, vec2};

use crate::app::App;
use crate::commands::Command;
use crate::language::{fill, tl};
use crate::sight::Sight;
use crate::theme;

/// The rules and words of English, British and American.
const ENGLISH: [(&[u8], &[u8]); 2] = [
    (
        include_bytes!("../../../assets/spelling/en-gb/spelling.aff"),
        include_bytes!("../../../assets/spelling/en-gb/spelling.dic"),
    ),
    (
        include_bytes!("../../../assets/spelling/en-us/spelling.aff"),
        include_bytes!("../../../assets/spelling/en-us/spelling.dic"),
    ),
];
const WAVE: Color32 = Color32::from_rgb(255, 82, 82);
/// Half the length of a wave and its height, on the screen at any zoom.
const WAVE_STEP: f32 = 2.0;
const WAVE_HEIGHT: f32 = 1.3;
/// Words smaller than this on the screen cannot be read anyway.
const SMALLEST: f32 = 5.0;
/// Characters that end a word, and have a slip in it corrected.
const ENDS: &str = " .,;:!?)]}\"»…";

/// A word that is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    line: usize,
    start: usize,
    end: usize,
    text: String,
}

/// The menu of an underlined word.
struct Menu {
    mark: Mark,
    suggestions: Vec<String>,
}

struct Loaded {
    languages: Vec<&'static Language>,
    result: Result<Speller, String>,
}

struct Fetching {
    language: &'static Language,
    done: Receiver<Result<(), String>>,
}

#[derive(Default)]
pub struct Spelling {
    /// For the languages next to it.
    speller: Option<(Vec<&'static Language>, Speller)>,
    loading: Option<Receiver<Loaded>>,
    /// These could not be read, and are not tried again.
    failed: Option<Vec<&'static Language>>,
    fetching: Vec<Fetching>,
    menu: Option<Menu>,
    /// The user does not want to fetch a language now.
    is_put_off: bool,
    /// Without dictionaries of this computer: in tests.
    is_off: bool,
}

/// Where the dictionaries that were fetched are kept.
fn folder_of(language: &Language) -> Option<PathBuf> {
    let folder = crate::settings::folder()?;
    Some(folder.join("dictionaries").join(language.id))
}

/// The user's own words, one on each line.
fn own_words() -> Option<PathBuf> {
    Some(crate::settings::folder()?.join("words.txt"))
}

fn is_here(language: &Language) -> bool {
    language.source == Source::Included
        || folder_of(language).is_some_and(|folder| folder.join("spelling.dic").is_file())
}

fn read(language: &Language) -> Result<Dictionary, String> {
    if language.source == Source::Included {
        return Dictionary::read(&ENGLISH);
    }
    let folder = folder_of(language).ok_or(tl("there is no folder for it"))?;
    let file = |name| std::fs::read(folder.join(name)).map_err(|error| error.to_string());
    Dictionary::read(&[(&file("spelling.aff")?, &file("spelling.dic")?)])
}

fn load(languages: &[&'static Language]) -> Result<Speller, String> {
    let read = |language: &&'static Language| match read(language) {
        Ok(dictionary) => Ok((*language, Arc::new(dictionary))),
        Err(error) => Err(format!("{}: {error}", language.name)),
    };
    let dictionaries = languages.iter().map(read).collect::<Result<_, _>>()?;
    let own = own_words().and_then(|file| std::fs::read_to_string(file).ok());
    let own = own.unwrap_or_default();
    let own = own.lines().map(str::trim).filter(|word| !word.is_empty());
    Ok(Speller::new(dictionaries, own.map(str::to_owned)))
}

/// Fetches a language. It is put in its place only once all of it is here
/// and is what it should be.
fn fetch(language: &Language) -> Result<(), String> {
    let Source::Internet(files) = language.source else {
        return Ok(());
    };
    let folder = folder_of(language).ok_or(tl("There is no folder for the dictionary."))?;
    let new = folder.with_extension("new");
    let failed = |error: std::io::Error| {
        fill(
            "The dictionary could not be saved: {error}",
            &[("error", &error.to_string())],
        )
    };
    if new.exists() {
        // Left behind when the program was closed half way.
        std::fs::remove_dir_all(&new).map_err(failed)?;
    }
    for file in files {
        let bytes = fetch_file(file)?;
        let path = new.join(file.name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        std::fs::write(path, bytes).map_err(failed)?;
    }
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(failed)?;
    }
    std::fs::rename(new, folder).map_err(failed)
}

fn fetch_file(file: &File) -> Result<Vec<u8>, String> {
    let most = file.size as u64 + 1;
    let bytes = crate::links::get(&file.address(), most)?.bytes;
    if is_the_one(file, &bytes) {
        Ok(bytes)
    } else {
        Err(tl("What came is not the dictionary, so it was not kept.").to_owned())
    }
}

fn is_the_one(file: &File, bytes: &[u8]) -> bool {
    bytes.len() == file.size && sha256(bytes) == file.sha256
}

/// The SHA-256 of what came, in hexadecimal.
pub fn sha256(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hash = String::new();
    for byte in digest(&SHA256, bytes).as_ref() {
        let _ = write!(hash, "{byte:02x}");
    }
    hash
}

fn megabytes(language: &Language) -> String {
    format!("{:.1} MB", language.size() as f64 / 1e6)
}

/// Every word of a note that is not known.
fn marks_in(text: &Text, speller: &Speller) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (at, line) in text.lines().enumerate() {
        for word in spelling::words(&line.text()) {
            let is_link = line.look_before(word.start + 1).link.is_some();
            if !is_link && !speller.knows(&word.text) {
                marks.push(Mark {
                    line: at,
                    start: word.start,
                    end: word.end,
                    text: word.text,
                });
            }
        }
    }
    marks
}

impl Spelling {
    pub fn new(is_alone: bool) -> Self {
        Self {
            // Tests that are about spelling say where its files are.
            is_off: is_alone && std::env::var_os("BOARDCRAFT_SETTINGS").is_none(),
            ..Self::default()
        }
    }

    fn speller(&self) -> Option<&Speller> {
        self.speller.as_ref().map(|(_, speller)| speller)
    }
}

impl App {
    fn languages(&self) -> Vec<&'static Language> {
        let mut languages: Vec<&'static Language> = Vec::new();
        for id in &self.settings.languages {
            if let Some(language) = language(id).filter(|new| !languages.contains(new)) {
                languages.push(language);
            }
        }
        languages
    }

    /// Gets the dictionaries ready once a note is written, and others when
    /// the settings change.
    pub fn keep_spelling(&mut self, ctx: &egui::Context) {
        self.take_fetched();
        self.take_loaded();
        let is_wanted = self.settings.spelling || self.settings.corrects_slips;
        if self.writing.is_none() || !is_wanted || self.spelling.is_off {
            return;
        }
        let languages = self.languages();
        let has = |ready: &Vec<&'static Language>| *ready == languages;
        let spelling = &self.spelling;
        if spelling.loading.is_some()
            || spelling.failed.as_ref().is_some_and(has)
            || spelling
                .speller
                .as_ref()
                .is_some_and(|(ready, _)| has(ready))
        {
            return;
        }
        if self.spelling.speller.take().is_some() {
            self.forget_marks();
        }
        // With half of the languages, every word of the other half would
        // be underlined.
        if !languages.iter().all(|language| is_here(language)) {
            return;
        }
        let (sender, loading) = channel();
        self.spelling.loading = Some(loading);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = load(&languages);
            let _ = sender.send(Loaded { languages, result });
            ctx.request_repaint();
        });
    }

    fn take_loaded(&mut self) {
        let Some(loaded) = self.spelling.loading.as_ref().map(Receiver::try_recv) else {
            return;
        };
        match loaded {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.spelling.failed = Some(self.languages());
                self.say(tl("The dictionaries could not be read."));
            }
            Ok(Loaded { languages, result }) => match result {
                Ok(speller) => {
                    self.spelling.speller = Some((languages, speller));
                    self.forget_marks();
                }
                Err(error) => {
                    self.spelling.failed = Some(languages);
                    self.say(&error);
                }
            },
        }
        self.spelling.loading = None;
    }

    fn take_fetched(&mut self) {
        let mut results = Vec::new();
        self.spelling.fetching.retain(|fetching| {
            let result = match fetching.done.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err(tl("It could not be fetched.").to_owned()),
                Ok(result) => result,
            };
            results.push((fetching.language, result));
            false
        });
        for (language, result) in results {
            match result {
                Ok(()) => {
                    self.spelling.failed = None;
                    self.say(&fill("{name} is ready.", &[("name", language.name)]));
                }
                Err(error) => self.say(&format!("{}: {error}", language.name)),
            }
        }
    }

    fn start_fetching(&mut self, ctx: &egui::Context, language: &'static Language) {
        if self.is_fetching(language) {
            return;
        }
        let (sender, done) = channel();
        self.spelling.fetching.push(Fetching { language, done });
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(fetch(language));
            ctx.request_repaint();
        });
    }

    fn is_fetching(&self, language: &Language) -> bool {
        let mut fetching = self.spelling.fetching.iter();
        fetching.any(|fetching| fetching.language == language)
    }

    fn forget_marks(&mut self) {
        self.spelling.menu = None;
        if let Some(writing) = &mut self.writing {
            writing.marks = None;
        }
    }

    /// Offers to fetch a language that the notes need.
    pub fn dictionary_bar(&mut self, ctx: &egui::Context) {
        let is_wanted = self.settings.spelling || self.settings.corrects_slips;
        if self.writing.is_none() || !is_wanted || self.spelling.is_put_off || self.spelling.is_off
        {
            return;
        }
        if self.panels.settings {
            // They have a button for it, which this would cover.
            return;
        }
        let missing = self.languages().into_iter().find(|l| !is_here(l));
        let Some(missing) = missing else {
            return;
        };
        let mut install = false;
        egui::Area::new(egui::Id::unique("dictionary"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(self.canvas_area.center_top() + vec2(0.0, 64.0))
            .show(ctx, |ui| {
                crate::theme::floating().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        if self.is_fetching(missing) {
                            ui.spinner();
                            ui.label(fill("Getting {name}…", &[("name", missing.name)]));
                            return;
                        }
                        ui.label(fill(
                            "Spelling in {name} is not installed.",
                            &[("name", missing.name)],
                        ));
                        let button = fill("Install ({size})", &[("size", &megabytes(missing))]);
                        install = ui.button(button).clicked();
                        if ui.button(tl("Not Now")).clicked() {
                            self.spelling.is_put_off = true;
                        }
                    });
                });
            });
        if install {
            self.start_fetching(ctx, missing);
        }
    }

    /// The slip in the word that the next character ends: its line, where
    /// it is, and what was meant.
    fn slip_before(&self, typing: &Typing) -> Option<(usize, usize, usize, String)> {
        let speller = self.spelling.speller()?;
        if !self.settings.corrects_slips || typing.has_selection() {
            return None;
        }
        let cursor = typing.cursor();
        let line = typing.text().lines().nth(cursor.line)?;
        let words = spelling::words(&line.text());
        let word = words.into_iter().find(|word| word.end == cursor.at)?;
        if line.look_before(word.start + 1).link.is_some() {
            return None;
        }
        let meant = speller.correction(&word.text)?;
        Some((cursor.line, word.start, word.end, meant))
    }

    /// Writes in the note, and corrects a common slip in the word that this
    /// ends. Ctrl+Z right after brings the slip back.
    pub fn write_and_correct(
        &mut self,
        ctx: &egui::Context,
        ends: bool,
        write: impl FnOnce(&mut Typing),
    ) {
        let typing = self.writing.as_ref().map(|writing| &writing.typing);
        let slip = typing.filter(|_| ends).and_then(|t| self.slip_before(t));
        self.with_writing(ctx, |typing| {
            write(typing);
            if let Some((line, start, end, meant)) = slip {
                typing.replace_word(line, start, end, &meant);
            }
        });
    }

    /// Finds the words that are not known, when the note has changed.
    fn find_marks(&mut self) {
        if !self.settings.spelling {
            return;
        }
        if let Some(speller) = self.spelling.speller()
            && let Some(writing) = &mut self.writing
            && writing.marks.is_none()
        {
            writing.marks = Some(marks_in(writing.typing.text(), speller));
        }
    }

    /// The wavy lines, while the note is written.
    pub fn paint_marks(&mut self, painter: &Painter, node: &Node, sight: &Sight) {
        self.find_marks();
        let Some(writing) = self.writing.as_ref().filter(|_| self.settings.spelling) else {
            return;
        };
        let Look::Note { body, .. } = &*node.look else {
            return;
        };
        let cursor = writing.typing.cursor();
        for mark in writing.marks.iter().flatten() {
            // A word is judged once it is finished.
            let has_cursor =
                mark.line == cursor.line && (mark.start..=mark.end).contains(&cursor.at);
            if has_cursor && writing.typing.is_typing() {
                continue;
            }
            for (ends, em) in body.under(mark.line, mark.start, mark.end) {
                let [from, to] = ends.map(|end| sight.screen(node.to_board.apply(end)));
                let size = em * node.to_board.scale() * sight.camera.zoom;
                if size as f32 >= SMALLEST && sight.area.intersects(around(from, to)) {
                    painter.add(wave(from, to, sight.area));
                }
            }
        }
    }

    /// The right button in the note being written, perhaps in a table or on
    /// an underlined word.
    pub fn press_right_in_writing(&mut self, ctx: &egui::Context, at: Point) {
        self.spelling.menu = None;
        self.panels.table_menu = false;
        self.find_marks();
        let Some(id) = self.writing.as_ref().map(|writing| writing.id) else {
            return;
        };
        let Some(at) = self.in_element(ctx, id, at) else {
            return;
        };
        let scene = self.doc.scene(ctx);
        let Some(look) = self.node_now(&scene, id).map(|node| node.look) else {
            return;
        };
        let Look::Note { body, .. } = &*look else {
            return;
        };
        self.panels.table_menu = self.choose_cell_at(body, at);
        let Some(writing) = &mut self.writing else {
            return;
        };
        crate::writing::put_cursor_for_menu(&mut writing.typing, body, at);
        let marks = writing.marks.iter().flatten();
        let is_under = |mark: &&Mark| {
            let place = |at| board_core::layout::Place::new(mark.line, at);
            let boxes = body.between(place(mark.start), place(mark.end));
            boxes.iter().any(|rect| crate::canvas::holds(rect, at))
        };
        let Some(mark) = marks.filter(|_| self.settings.spelling).find(is_under) else {
            return;
        };
        let line = writing.typing.text().lines().nth(mark.line);
        let line = line.map(board_core::text::Line::text).unwrap_or_default();
        if let Some(speller) = self.spelling.speller() {
            self.spelling.menu = Some(Menu {
                mark: mark.clone(),
                suggestions: speller.suggest(&mark.text, &line),
            });
        }
    }

    /// The menu of the right button in words being written: better words for
    /// the one that was clicked, copying and pasting, and the table.
    pub fn writing_menu(&mut self, response: &egui::Response) {
        let ctx = &response.ctx;
        let (mut word, mut add, mut run, mut in_table) = (None, false, None, None);
        let shown = Popup::context_menu(response).show(|ui| {
            ui.set_min_width(200.0);
            if let Some(menu) = &self.spelling.menu {
                for better in &menu.suggestions {
                    if ui.button(RichText::new(better).strong()).clicked() {
                        word = Some(better.clone());
                    }
                }
                if menu.suggestions.is_empty() {
                    ui.label(RichText::new(tl("No suggestions")).color(theme::faint()));
                }
                add = ui.button(tl("Add to Dictionary")).clicked();
                ui.separator();
            }
            for command in [
                Command::Cut,
                Command::Copy,
                Command::Paste,
                Command::SelectAll,
            ] {
                if self.menu_entry(ui, command) {
                    run = Some(command);
                }
            }
            if self.panels.table_menu {
                ui.separator();
                in_table = self.written_table_menu(ui);
            }
        });
        let mark = self.spelling.menu.as_ref().map(|menu| menu.mark.clone());
        if let (Some(mark), Some(word)) = (&mark, &word) {
            self.with_writing(ctx, |typing| {
                typing.replace_word(mark.line, mark.start, mark.end, word);
            });
        } else if let Some(mark) = mark.filter(|_| add) {
            self.add_word(&mark.text);
        } else if let Some(command) = run {
            self.run(ctx, command);
        } else if let Some(chosen) = in_table {
            self.change_the_table(ctx, chosen);
            return;
        } else if shown.is_some() || response.secondary_clicked() {
            return;
        }
        self.spelling.menu = None;
        self.panels.table_menu = false;
        self.panels.name_menu = false;
    }

    fn add_word(&mut self, word: &str) {
        if let Some((_, speller)) = &mut self.spelling.speller {
            speller.add(word);
        }
        self.forget_marks();
        let added = own_words().map(|file| {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut file = std::fs::File::options()
                .create(true)
                .append(true)
                .open(file)?;
            writeln!(file, "{word}")
        });
        if let Some(Err(error)) = added {
            self.say(&fill(
                "The word could not be saved: {error}",
                &[("error", &error.to_string())],
            ));
        }
    }

    pub fn spelling_fields(&mut self, ui: &mut Ui) {
        for (at, name) in [tl("First language"), tl("Second language")]
            .into_iter()
            .enumerate()
        {
            ui.label(name);
            ui.horizontal(|ui| self.language_field(ui, at));
            ui.end_row();
        }
        let settings = &mut self.settings;
        ui.label(tl("While writing a note"));
        ui.checkbox(
            &mut settings.spelling,
            tl("Underline words that are not known"),
        );
        ui.end_row();
        ui.label("");
        ui.checkbox(&mut settings.corrects_slips, tl("Correct common slips"));
        ui.end_row();
    }

    fn language_field(&mut self, ui: &mut Ui, at: usize) {
        let other = self.settings.languages[1 - at].clone();
        let chosen = &mut self.settings.languages[at];
        let name = language(chosen).map_or(tl("None"), |language| language.name);
        egui::ComboBox::from_id_salt(("language", at))
            .selected_text(name)
            .width(200.0)
            .show_ui(ui, |ui| {
                if at == 1 {
                    ui.selectable_value(chosen, String::new(), tl("None"));
                }
                for language in spelling::LANGUAGES {
                    if language.id != other {
                        ui.selectable_value(chosen, language.id.to_owned(), language.name);
                    }
                }
            });
        let Some(language) = language(chosen).filter(|language| !is_here(language)) else {
            return;
        };
        if self.is_fetching(language) {
            ui.spinner();
        } else if ui
            .button(fill("Install ({size})", &[("size", &megabytes(language))]))
            .clicked()
        {
            self.start_fetching(ui.ctx(), language);
        }
    }
}

fn around(from: Pos2, to: Pos2) -> egui::Rect {
    egui::Rect::from_two_pos(from, to).expand(WAVE_HEIGHT * 2.0)
}

/// A wavy line from one place to another, as far as it is seen.
fn wave(from: Pos2, to: Pos2, seen: egui::Rect) -> Shape {
    let along = to - from;
    let length = along.length();
    let along = along / length.max(f32::EPSILON);
    let aside = vec2(-along.y, along.x) * WAVE_HEIGHT;
    let point = |far: f32, side: f32| {
        let at = from + along * far + aside * side;
        pos2(at.x, at.y)
    };
    // Very close by, a word can be many windows long.
    let reach = seen.width() + seen.height();
    let middle = (seen.center() - from).dot(along);
    let first = ((middle - reach) / WAVE_STEP).floor().max(0.0) as u32;
    let last = ((middle + reach).min(length) / WAVE_STEP).ceil().max(0.0) as u32;
    let points = (first..=last).map(|step| {
        let side = if step % 2 == 0 { 1.0 } else { -1.0 };
        point((step as f32 * WAVE_STEP).min(length), side)
    });
    Shape::line(points.collect(), Stroke::new(1.2, WAVE))
}

/// Whether what was typed ends a word.
pub fn ends_word(typed: &str) -> bool {
    let mut letters = typed.chars();
    letters.next().is_some_and(|c| ENDS.contains(c)) && letters.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_part_of_the_program() {
        let english = language("en").expect("English");
        let dictionary = read(english).expect("it can be read");
        let speller = Speller::new(vec![(english, Arc::new(dictionary))], Vec::new());
        assert!(speller.knows("colour") && speller.knows("color"));
        assert!(!speller.knows("colouur"));
        assert_eq!(speller.correction("recieve").as_deref(), Some("receive"));
    }

    #[test]
    fn only_the_right_file_is_kept() {
        let portuguese = language("pt-pt").expect("Portuguese");
        let Source::Internet(files) = portuguese.source else {
            panic!("it is fetched");
        };
        assert!(!is_the_one(&files[0], b"something else"));
        assert!(!is_the_one(&files[0], &vec![0; files[0].size]));
    }
}
