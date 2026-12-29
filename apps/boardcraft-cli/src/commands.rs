//! The commands that work on one board.

use std::io::{Read as _, Write};
use std::path::{Path, PathBuf};

use board_core::blk::{self, FileState, SaveOptions};
use board_core::board::{Board, Color, Item, LARGEST_PAPER, Page, Paper};
use board_core::calc::{self, Calculator};
use board_core::connect::{self, Connection, apps};
use board_core::edit::Editor;
use board_core::geom::{Point, Rect};
use board_core::links::{self, Link};
use board_core::scene::Scene;
use board_core::text::{Look, Text};
use board_core::units::Unit;
use board_core::{changes, door, ops, pdfs, picture, svg, tell};
use board_render::{FontMeasure, install_fonts};
use board_sketch::placed::Picture;
use board_sketch::{Sketch, store};
use serde_json::{Value, json};

use crate::fetched::Fetched;

/// The colours of a new board, as in the window.
const CANVAS: Color = Color([38, 38, 38, 255]);
const NOTE: Color = Color([52, 52, 52, 255]);
/// Between new elements, and from them to what is above.
const GAP: f64 = 40.0;

#[derive(Debug)]
pub enum Failure {
    /// It was not asked for properly.
    Usage(String),
    /// It could not be done.
    Work(String),
}

pub type Done = Result<(), Failure>;

pub fn usage(message: impl Into<String>) -> Failure {
    Failure::Usage(message.into())
}

pub fn work(message: impl ToString) -> Failure {
    Failure::Work(message.to_string())
}

/// What stands after a command: plain words, and `--name value`.
pub struct Words {
    plain: Vec<String>,
    named: Vec<(String, String)>,
}

impl Words {
    pub fn read(words: &[String], names: &[&str]) -> Result<Self, Failure> {
        let mut read = Self {
            plain: Vec::new(),
            named: Vec::new(),
        };
        let mut words = words.iter();
        while let Some(word) = words.next() {
            if word == "--" {
                read.plain.extend(words.by_ref().cloned());
            } else if word.starts_with("--") {
                if !names.contains(&word.as_str()) {
                    return Err(usage(format!("unknown option {word}")));
                }
                if word == connect::ALLOW_EDITING {
                    read.named.push((word.clone(), String::new()));
                    continue;
                }
                let value = words.next();
                let value = value.ok_or_else(|| usage(format!("{word} needs a value")))?;
                read.named.push((word.clone(), value.clone()));
            } else {
                read.plain.push(word.clone());
            }
        }
        Ok(read)
    }

    pub fn named(&self, name: &str) -> Option<&str> {
        let mut named = self.named.iter().rev();
        Some(&named.find(|(other, _)| other == name)?.1)
    }

    fn plain<const N: usize>(&self, names: [&str; N]) -> Result<[&str; N], Failure> {
        let words: Vec<&str> = self.plain.iter().map(String::as_str).collect();
        words
            .try_into()
            .map_err(|_| usage(format!("wanted: {}", names.join(" "))))
    }
}

fn number(text: &str) -> Result<f64, Failure> {
    calc::read(text).ok_or_else(|| usage(format!("{text} is not a number")))
}

fn say_number(number: f64) -> Done {
    if !number.is_finite() {
        return Err(work("a division by zero"));
    }
    say(&format!("{}\n", calc::written(number)))
}

fn ai_apps() -> Result<Vec<apps::AiApp>, Failure> {
    let places = apps::Places::here().ok_or_else(|| work("your folder is not found"))?;
    Ok(apps::found(&places))
}

fn ai_app(name: &str) -> Result<apps::AiApp, Failure> {
    let mut apps = ai_apps()?.into_iter();
    apps.find(|app| app.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| work(format!("{name} is not one of the apps that ai-apps shows")))
}

pub fn run(command: &str, words: &[String]) -> Done {
    let read = |names: &[&str]| Words::read(words, names);
    match command {
        "pages" => pages(&read(&[])?),
        "list" => list(&read(&["--page"])?),
        "read" => {
            let [board] = read(&[])?.plain(["BOARD"])?.map(PathBuf::from);
            let board = open_flat(&board)?;
            say(&tell::read(&board, &links_on(&board)))
        }
        "overview" => {
            let [board] = read(&[])?.plain(["BOARD"])?.map(PathBuf::from);
            let board = open_flat(&board)?;
            say(&tell::overview(&board, &links_on(&board)))
        }
        "find" => find(&read(&[])?),
        "timeline" => {
            let words = read(&["--from", "--to"])?;
            let [board] = words.plain(["BOARD"])?;
            say(&timeline(&open_flat(Path::new(board))?, &words)?)
        }
        "pdfs" => {
            let [board] = read(&[])?.plain(["BOARD"])?.map(PathBuf::from);
            let row = |file: pdfs::PdfFile| {
                let places: Vec<String> = file.places.iter().map(i64::to_string).collect();
                let pages = picture::page_count(&file.bytes);
                format!("{}\t{pages}\t{}\n", places.join(","), file.name)
            };
            let board = open_flat(&board)?;
            say(&pdfs::on(&board).into_iter().map(row).collect::<String>())
        }
        "export" => export(&read(&["--page"])?),
        "export-pictures" => export_pictures(&read(&["--page", "--only"])?),
        "add-note" => add_note(&read(&["--title", "--page", "--at"])?),
        "duplicate-page" => duplicate_page(&read(&[])?),
        "add-sketch" => add_sketch(&read(&["--size"])?),
        "add-picture" => add_pictures(&read(&["--page", "--at"])?),
        "change" => {
            let words = read(&[])?;
            let [board, file] = words.plain(["BOARD", "CHANGES.json"])?;
            let mut text = String::new();
            if file == "-" {
                std::io::stdin().read_to_string(&mut text).map_err(work)?;
            } else {
                text = std::fs::read_to_string(file)
                    .map_err(|error| work(format!("{file}: {error}")))?;
            }
            let wanted: Vec<Value> = serde_json::from_str(&text)
                .map_err(|error| usage(format!("the changes are not a JSON list: {error}")))?;
            let done = change(Path::new(board), &wanted)?;
            say(&(done.join("\n") + "\n"))
        }
        "convert" => convert(&read(&[])?),
        "connect" => {
            let words = read(&["--app", connect::ALLOW_EDITING])?;
            let [folder] = words.plain(["FOLDER"])?.map(PathBuf::from);
            if !folder.is_dir() {
                return Err(work(format!("there is no folder {}", folder.display())));
            }
            let program = connect::ready().map_err(work)?;
            let folder = std::path::absolute(folder).map_err(work)?;
            let to = Connection {
                program,
                folder,
                can_edit: words.named(connect::ALLOW_EDITING).is_some(),
            };
            if let Some(name) = words.named("--app") {
                return ai_app(name)?.connect(&to).map_err(work);
            }
            say(&format!(
                "{}\n\nOr as a command:\n{}\n",
                connect::settings(&to),
                connect::command(&to)
            ))
        }
        "calculate" => {
            let mut sums = Calculator::default();
            for letter in read(&[])?.plain.concat().chars() {
                if !letter.is_whitespace() {
                    let key = calc::Key::of_letter(letter);
                    sums.press(key.ok_or_else(|| usage(format!("no key writes {letter}")))?);
                }
            }
            sums.press(calc::Key::Equals);
            say_number(sums.value())
        }
        "percent" => {
            let words = read(&[])?;
            let [a, how, b] = words.plain(["NUMBER", "of|in|to", "NUMBER"])?;
            let (a, b) = (number(a)?, number(b)?);
            say_number(match how {
                "of" => calc::part_of(a, b),
                "in" => calc::share_of(a, b),
                "to" => calc::change(a, b),
                _ => return Err(usage("wanted: of, in or to between the numbers")),
            })
        }
        "rule-of-three" => {
            let mut words = read(&[])?;
            let is_inverse = words.plain.last().is_some_and(|word| word == "inverse");
            if is_inverse {
                words.plain.pop();
            }
            let [a, b, c] = words.plain(["A", "B", "C"])?;
            let (a, b, c) = (number(a)?, number(b)?, number(c)?);
            say_number(calc::rule_of_three(a, b, c, is_inverse))
        }
        "units" => {
            let words = read(&[])?;
            let [amount, from, to] = words.plain(["NUMBER", "UNIT", "UNIT"])?;
            let unit = |name: &str| {
                Unit::named(name).ok_or_else(|| usage(format!("there is no unit {name}")))
            };
            let (amount, from, to) = (number(amount)?, unit(from)?, unit(to)?);
            if from.kind != to.kind {
                return Err(usage(format!("{} cannot be {}", from.sign, to.sign)));
            }
            say_number(from.into(amount, to))
        }
        "ai-apps" => {
            let [] = read(&[])?.plain([])?;
            let rows = ai_apps()?.into_iter().map(|app| {
                let folder = app.connection().map(|connection| connection.folder);
                let folder = folder.unwrap_or_default();
                format!("{}\t{}\n", app.name, folder.display())
            });
            say(&rows.collect::<String>())
        }
        "disconnect" => {
            let words = read(&[])?;
            let [name] = words.plain(["NAME"])?;
            ai_app(name)?.disconnect().map_err(work)
        }
        "compact" => {
            let [board] = read(&[])?.plain(["BOARD"])?.map(PathBuf::from);
            let size = || {
                std::fs::metadata(&board)
                    .map(|file| file.len())
                    .map_err(work)
            };
            let before = size()?;
            // Opening it first makes sure that it is a board.
            open_flat(&board)?;
            blk::compact(&board).map_err(work)?;
            say(&format!("{before} bytes before, {} after\n", size()?))
        }
        other => Err(usage(format!("unknown command \"{other}\""))),
    }
}

fn convert(words: &Words) -> Done {
    let (from, to) = match &words.plain[..] {
        [from] => (PathBuf::from(from), blk::converted_name(Path::new(from))),
        [from, to] => (PathBuf::from(from), PathBuf::from(to)),
        _ => return Err(usage("wanted: BOARD [NEW]")),
    };
    if !blk::is_named_board(&to) {
        return Err(usage(format!(
            "{} has to end in .{} or .{}",
            to.display(),
            blk::OURS,
            blk::BLACKBOARD
        )));
    }
    // Opening it first makes sure that it is a board.
    open(&from)?;
    blk::convert(&from, &to).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => work(format!("{} is there already", to.display())),
        _ => work(error),
    })?;
    say(&format!("{}\n", to.display()))
}

/// Writes to standard output. A reader that went away, such as `head`, is
/// no failure.
fn say(text: &str) -> Done {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => Err(work(error)),
        _ => Ok(()),
    }
}

pub fn open(path: &Path) -> Result<Board, Failure> {
    if !path.is_file() {
        return Err(work(format!("there is no file {}", path.display())));
    }
    blk::open(path).map_err(work)
}

/// For reading: each sketch is one picture, and not its layers.
fn open_flat(path: &Path) -> Result<Board, Failure> {
    open(path).map(store::flattened)
}

/// The page that was asked for, or the first.
fn page<'a>(board: &'a Board, words: &Words) -> Result<&'a Page, Failure> {
    let Some(name) = words.named("--page") else {
        return board
            .pages
            .first()
            .ok_or_else(|| work("the board has no pages"));
    };
    let mut pages = board.pages.iter();
    pages
        .find(|page| page.name == name)
        .ok_or_else(|| work(format!("there is no page \"{name}\"")))
}

fn pages(words: &Words) -> Done {
    let [board] = words.plain(["BOARD"])?;
    let board = open_flat(Path::new(board))?;
    let mut out = String::new();
    for page in &board.pages {
        let count = board
            .items
            .values()
            .filter(|item| item.page == page.id)
            .count();
        out.push_str(&format!("{}\t{count} elements\n", page.name));
    }
    say(&out)
}

fn list(words: &Words) -> Done {
    let [board] = words.plain(["BOARD"])?;
    let board = open_flat(Path::new(board))?;
    let only = match words.named("--page") {
        Some(_) => Some(page(&board, words)?.id),
        None => None,
    };
    let mut out = String::new();
    for item in board.items.values() {
        if only.is_some_and(|page| page != item.page) {
            continue;
        }
        let page = board.pages.iter().find(|page| page.id == item.page);
        let line = json!({
            "id": item.id,
            "type": item.kind,
            "page": page.map(|page| &page.name),
            "group": item.parent(),
            "x": item.position.x,
            "y": item.position.y,
            "scale": item.scale,
            "rotation": item.rotation,
            "data": item.data,
        });
        out.push_str(&format!("{line}\n"));
    }
    say(&out)
}

fn find(words: &Words) -> Done {
    let Some((board, wanted)) = words
        .plain
        .split_first()
        .filter(|(_, rest)| !rest.is_empty())
    else {
        return Err(usage("wanted: BOARD WORDS"));
    };
    say(&found(&open_flat(Path::new(board))?, &wanted.join(" ")))
}

pub fn found(board: &Board, words: &str) -> String {
    let (found, has_all) = tell::search(board, words);
    let links = links_on(board);
    match (found.is_empty(), has_all) {
        (true, _) => format!("Nothing on this board has \"{words}\".\n"),
        (false, true) => tell::list(board, &found, &links),
        (false, false) => format!(
            "Nothing has all of these words. These have some of them:\n{}",
            tell::list(board, &found, &links)
        ),
    }
}

/// What the lines of a board connect, those that hold on to nothing too.
pub fn links_on(board: &Board) -> Vec<Link> {
    with_measure(|measure| links::all(board, measure))
}

fn timeline(board: &Board, words: &Words) -> Result<String, Failure> {
    let day = |name| words.named(name).unwrap_or("");
    timeline_between(board, day("--from"), day("--to"))
}

pub fn timeline_between(board: &Board, from: &str, to: &str) -> Result<String, Failure> {
    for day in [from, to] {
        let is_date = day.chars().all(|c| c.is_ascii_digit() || "-T:".contains(c));
        if !day.is_empty() && (!is_date || day.len() < 4) {
            return Err(usage(format!("\"{day}\" is not a day such as 2026-12-22")));
        }
    }
    let (told, undated) = tell::timeline(board, from, to);
    let mut out = tell::days(&told);
    if told.is_empty() {
        out.push_str("Nothing with a date in this time.\n");
    }
    if undated > 0 {
        out.push_str(&format!(
            "({undated} elements have no dates and are left out.)\n"
        ));
    }
    Ok(out)
}

/// Runs what needs the letters of the board to be measured.
fn with_measure<R>(run: impl FnOnce(&mut FontMeasure<'_>) -> R) -> R {
    let ctx = egui::Context::default();
    install_fonts(&ctx, &[]);
    let mut run = Some(run);
    let mut result = None;
    // Letters can be measured only while a frame is being drawn.
    let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        if let Some(run) = run.take() {
            result = Some(run(&mut FontMeasure(ui.ctx())));
        }
    });
    // Nothing is drawn, so the pictures of the letters are not wanted.
    frame.textures_delta.clear();
    result.expect("the frame was drawn")
}

fn export(words: &Words) -> Done {
    let [board, out] = words.plain(["BOARD", "OUT"])?;
    let is_png = out.to_ascii_lowercase().ends_with(".png");
    let sketch = if is_png {
        let board = open(Path::new(board))?;
        Sketch::read(&board, page(&board, words)?.id)
    } else {
        None
    };
    if let Some(sketch) = sketch {
        let (size, pixels) = sketch.picture(false);
        let file = picture::as_png(&pixels, size);
        let file = file.ok_or_else(|| work("the sketch could not be made a picture"))?;
        return std::fs::write(out, file).map_err(work);
    }
    if !out.to_ascii_lowercase().ends_with(".svg") {
        return Err(usage(
            "without a window, pages are exported only as .svg, and sketch pages also as .png",
        ));
    }
    let board = open_flat(Path::new(board))?;
    let page = page(&board, words)?.id;
    let drawing = with_measure(|measure| {
        let scene = Scene::new(&board, page, measure);
        svg::write(&scene, CANVAS)
    });
    std::fs::write(out, drawing).map_err(work)
}

fn export_pictures(words: &Words) -> Done {
    let [board, folder] = words.plain(["BOARD", "FOLDER"])?;
    let board = open_flat(Path::new(board))?;
    let only = match words.named("--page") {
        Some(_) => Some(page(&board, words)?.id),
        None => None,
    };
    let one = match words.named("--only") {
        Some(id) => {
            let id: i64 = id.parse().map_err(|_| usage("--only needs a number"))?;
            if board.item(id).is_none_or(|item| item.picture.is_none()) {
                return Err(work(format!("{id} is not a picture on this board")));
            }
            Some(id)
        }
        None => None,
    };
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder).map_err(work)?;
    let mut count = 0;
    for item in board.items.values() {
        let Some(bytes) = &item.picture else { continue };
        if only.is_some_and(|page| page != item.page) || one.is_some_and(|one| one != item.id) {
            continue;
        }
        let file = folder.join(format!("{:04}.{}", item.id, picture::file_ending(bytes)));
        if file.exists() {
            return Err(work(format!(
                "{} is already there. {count} pictures were written.",
                file.display()
            )));
        }
        std::fs::write(file, bytes).map_err(work)?;
        count += 1;
    }
    say(&format!("{count} pictures\n"))
}

fn add_note(words: &Words) -> Done {
    let [board, text] = words.plain(["BOARD", "TEXT"])?;
    let mut note = ops::new_note(NOTE);
    if let Some(size) = open(Path::new(board))?.text_size {
        note.scale = board_core::letters::scale_for(size);
    }
    // Windows shells have no simple way to write a new line.
    let text = Text::plain(&text.replace("\\n", "\n"), &Look::default());
    note.set("text", Some(text.to_plain().into()));
    note.set("html", Some(text.to_html().into()));
    if let Some(title) = words.named("--title") {
        note.set("title", Some(title.into()));
    }
    add(Path::new(board), words, vec![note])
}

fn duplicate_page(words: &Words) -> Done {
    let [path, name] = words.plain(["BOARD", "NAME"])?;
    let path = Path::new(path);
    is_free(path)?;
    let mut board = open(path)?;
    let at = board.pages.iter().position(|page| page.name == name);
    let at = at.ok_or_else(|| work(format!("there is no page \"{name}\"")))?;
    board_core::clip::copy_page(&mut board, at);
    save(path, &board)
}

/// A new page to paint on.
fn add_sketch(words: &Words) -> Done {
    let [path, name] = words.plain(["BOARD", "NAME"])?;
    let path = Path::new(path);
    let (width, height) = match words.named("--size") {
        None => (3508, 2480),
        Some(size) => size
            .split_once(',')
            .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))
            .filter(|(x, y)| {
                [x, y]
                    .iter()
                    .all(|side| (1..=LARGEST_PAPER).contains(*side))
            })
            .ok_or_else(|| usage(format!("--size needs W,H, up to {LARGEST_PAPER} each")))?,
    };
    is_free(path)?;
    let mut board = open(path)?;
    if board.pages.iter().any(|page| page.name == name) {
        return Err(work(format!("there is a page \"{name}\" already")));
    }
    let mut page = Page::new(board.new_page_id(), name);
    page.set_sketch(Paper {
        width,
        height,
        color: [255; 3],
        is_clear: false,
    });
    board.pages.push(page);
    save(path, &board)
}

/// Each on a layer of its own, on top of the others.
fn add_layers(path: &Path, words: &Words, files: &[String]) -> Done {
    let at = place(words)?;
    is_free(path)?;
    let mut board = open(path)?;
    let page = page(&board, words)?.id;
    let mut sketch = Sketch::read(&board, page).ok_or_else(|| work("there is no such sketch"))?;
    let paper = sketch.paper();
    let middle = Point::new(f64::from(paper.width) / 2.0, f64::from(paper.height) / 2.0);
    for file in files {
        let bytes = std::fs::read(file).map_err(|error| work(format!("{file}: {error}")))?;
        let name = Path::new(file).file_name().unwrap_or_default();
        let picture = Picture::open(bytes.into(), &name.to_string_lossy())
            .ok_or_else(|| work(format!("{file} cannot be read as a picture")))?;
        sketch.add_picture("Add", picture, at.unwrap_or(middle));
    }
    sketch.write(&mut board, page);
    save(path, &board)
}

fn save(path: &Path, board: &Board) -> Done {
    let options = SaveOptions {
        source: Some(path.to_owned()),
        ..SaveOptions::default()
    };
    blk::save(path, board, &options).map_err(work)?;
    Ok(())
}

fn add_pictures(words: &Words) -> Done {
    let Some((board, files)) = words
        .plain
        .split_first()
        .filter(|(_, rest)| !rest.is_empty())
    else {
        return Err(usage("wanted: BOARD FILE..."));
    };
    let opened = open(Path::new(board))?;
    if page(&opened, words)?.sketch().is_some() {
        return add_layers(Path::new(board), words, files);
    }
    let mut pictures = Vec::new();
    for file in files {
        let path = Path::new(file);
        let bytes = std::fs::read(path).map_err(|error| work(format!("{file}: {error}")))?;
        let name = path.file_name().map(|name| name.to_string_lossy());
        let picture = ops::new_picture(bytes.into(), name.as_deref());
        pictures.push(picture.ok_or_else(|| work(format!("{file} cannot be read as a picture")))?);
    }
    add(Path::new(board), words, pictures)
}

/// The windows of BoardCraft that have a board open.
pub fn windows_with(path: &Path) -> Vec<door::Window> {
    door::settings_folder().map_or_else(Vec::new, |folder| door::windows_with(&folder, path))
}

/// A board as it is now: in its window when it is open, or else in its
/// file.
pub fn open_now(path: &Path) -> Result<Board, Failure> {
    let saved = open(path)?;
    match windows_with(path).first() {
        Some(window) => window.board(&saved).map_err(work),
        None => Ok(store::flattened(saved)),
    }
}

/// Whoever has the board open would have to choose between their work and
/// this.
fn is_free(path: &Path) -> Done {
    if blk::has_ending(path, "bee") {
        return Err(work("a board of BeeRef is not changed: convert it first"));
    }
    // One that does not answer may have some.
    let mut windows = windows_with(path).into_iter();
    if windows.any(|window| window.is_unsaved().unwrap_or(true)) {
        return Err(work(
            "the board is open in BoardCraft with changes that are not saved. It has to be \
             saved there first (Ctrl+S)",
        ));
    }
    Ok(())
}

/// Makes the changes that are asked for and saves the board, or leaves it
/// as it is. Says what was done.
fn change(path: &Path, wanted: &[Value]) -> Result<Vec<String>, Failure> {
    // Whoever writes the command may read what it names.
    let pictures = Fetched::default().all(wanted, |file| Ok(PathBuf::from(file)));
    let pictures = pictures.map_err(|problem| work(format!("Nothing was changed: {problem}")))?;
    is_free(path)?;
    let unreadable = || work("the file of the board cannot be read");
    // The state first: a save in between shows as a change.
    let state = FileState::read(path).ok_or_else(unreadable)?;
    let board = open(path)?;
    let made = with_measure(|measure| changes::make(board, wanted, &pictures, measure));
    let (board, done) = made.map_err(|problem| work(format!("Nothing was changed: {problem}")))?;
    is_free(path)?;
    let now = FileState::read(path).ok_or_else(unreadable)?;
    if !now.is_same_save(&state) {
        return Err(work(
            "Nothing was changed: the board was saved by someone else just now. Read it again",
        ));
    }
    let options = SaveOptions {
        source: Some(path.to_owned()),
        ..SaveOptions::default()
    };
    blk::save(path, &board, &options).map_err(work)?;
    Ok(done)
}

/// Where `--at` says.
fn place(words: &Words) -> Result<Option<Point>, Failure> {
    let at = words.named("--at").map(|at| {
        let numbers = at.split_once(',').and_then(|(x, y)| {
            let (x, y): (f64, f64) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
            (x.is_finite() && y.is_finite()).then_some(Point::new(x, y))
        });
        numbers.ok_or_else(|| usage("--at needs X,Y"))
    });
    at.transpose()
}

/// Puts new elements on a board and saves it.
fn add(path: &Path, words: &Words, items: Vec<Item>) -> Done {
    let at = place(words)?;
    is_free(path)?;
    let board = open(path)?;
    let page = page(&board, words)?;
    if page.sketch().is_some() {
        return Err(work(format!(
            "\"{}\" is a sketch page: only pictures go on it",
            page.name
        )));
    }
    let page = page.id;
    let mut editor = Editor::new(board);
    let ids = with_measure(|measure| {
        let scene = Scene::new(editor.board(), page, measure);
        let under = |all: Rect| Point::new(all.left, all.bottom + GAP);
        let mut at = at.unwrap_or_else(|| scene.bounds.map_or(Point::default(), under));
        let index = editor
            .board()
            .pages
            .iter()
            .position(|other| other.id == page);
        editor.show_page(index.unwrap_or(0));
        editor.change("Add", |edit| {
            let mut ids = Vec::new();
            for mut item in items {
                item.position = at;
                item.z = ops::above_all(edit.board(), page, None);
                let id = edit.add(item);
                let scene = Scene::new(edit.board(), page, measure);
                if let Some(bounds) = scene.bounds_of_all(&[id]) {
                    at.y = bounds.bottom + GAP;
                }
                ids.push(id);
            }
            ids
        })
    });
    save(path, editor.board())?;
    for id in ids {
        say(&format!("{id}\n"))?;
    }
    Ok(())
}
