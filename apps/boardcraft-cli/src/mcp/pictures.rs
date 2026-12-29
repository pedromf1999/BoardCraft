//! Showing the pictures of a board to an agent, and giving it their files.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use base64::Engine;
use board_core::board::{Board, Item};
use board_core::{picture, tell};
use serde_json::{Value, json};

use super::{Server, number, words};
use crate::commands::{Failure, open_now, usage, work};

/// How many pictures are shown at once.
const MOST_PICTURES: usize = 8;
/// What they may weigh together. Some AI apps take no answer over a megabyte,
/// and as text a file is a third larger.
const PICTURE_BYTES: usize = 680_000;

/// The longest side of a picture that is made to be saved.
const LONGEST_SAVED: u32 = 8192;

/// How many are got from the internet at once, to look at.
const MOST_TRIED: usize = 12;

/// A part of a picture: left, top, width and height, in its units.
type Crop = [f64; 4];

/// The page of a picture that is on the board, and the part of it.
fn on_board(item: &Item) -> (u32, Option<Crop>) {
    let page = item.number("page").unwrap_or(0.0).max(0.0) as u32;
    let crop = match item.numbers("crop").as_deref() {
        Some(&[x, y, w, h]) if w > 0.0 && h > 0.0 => Some([x, y, w, h]),
        _ => None,
    };
    (page, crop)
}

/// The part of what shows that is asked for in hundredths of it.
fn closer([x, y, w, h]: Crop, area: &[f64]) -> Option<Crop> {
    let &[left, top, right, bottom] = area else {
        return None;
    };
    let is_there = |from: f64, to: f64| (0.0..=100.0).contains(&from) && from < to && to <= 100.0;
    (is_there(left, right) && is_there(top, bottom)).then(|| {
        [
            x + w * left / 100.0,
            y + h * top / 100.0,
            w * (right - left) / 100.0,
            h * (bottom - top) / 100.0,
        ]
    })
}

/// The numbers of pictures that were asked for, once each, those in groups
/// too; and those where there is none.
fn asked_for(board: &Board, arguments: &Value) -> Result<(Vec<i64>, Vec<i64>), Failure> {
    let asked = arguments.get("ids").and_then(Value::as_array);
    let asked: Vec<i64> = asked.into_iter().flatten().filter_map(number).collect();
    if asked.is_empty() {
        return Err(usage("ids are needed, such as [12, 15]"));
    }
    let (mut found, mut missing) = (Vec::new(), Vec::new());
    for id in asked {
        let inside = board.with_contents(&[id]);
        let before = found.len();
        found.extend(
            inside
                .into_iter()
                .filter(|id| board.item(*id).is_some_and(|item| item.picture.is_some())),
        );
        if found.len() == before {
            missing.push(id);
        }
    }
    let mut seen = HashSet::new();
    found.retain(|id| seen.insert(*id));
    Ok((found, missing))
}

fn no_picture(id: i64) -> String {
    format!("There is no picture {id}, or in a group {id}.")
}

impl Server {
    /// The pictures with these numbers, and those in the groups with these
    /// numbers, as far as they fit in one answer.
    pub(super) fn see(&self, arguments: &Value) -> Result<Vec<Value>, Failure> {
        let pdf_page = arguments.get("pdf_page").and_then(number);
        let area = arguments.get("area").filter(|area| !area.is_null());
        let name = arguments.get("board").and_then(Value::as_str).unwrap_or("");
        let (name, board) = self.board(name)?;
        let (mut found, missing) = asked_for(&board, arguments)?;
        if area.is_some() && found.len() != 1 {
            return Err(usage("an area is of one picture: give one id"));
        }
        let mut content = vec![words(&name)];
        content.extend(missing.into_iter().map(|id| words(&no_picture(id))));
        let rest = found.split_off(found.len().min(MOST_PICTURES));
        let longest = match found.len() {
            0 | 1 => 1536,
            2..=4 => 1024,
            _ => 768,
        };
        for id in &found {
            let Some(item) = board.item(*id) else {
                continue;
            };
            let Some(file) = &item.picture else { continue };
            let mut about = tell::element(&board, *id).unwrap_or_default();
            let pages = picture::page_count(file);
            let (on_board, mut crop) = on_board(item);
            let mut page = on_board;
            if pages > 1 {
                if let Some(other) = pdf_page {
                    page = u32::try_from(other - 1).unwrap_or(0).min(pages - 1);
                    crop = crop.filter(|_| page == on_board);
                }
                about.push_str(&format!(". Page {} of the {pages} of a PDF", page + 1));
            }
            let original = Path::new(item.text("filename")).file_name();
            if let Some(original) = original {
                about.push_str(&format!(". Its file was {}", original.to_string_lossy()));
            }
            let whole = picture::size_of(file, page).map(|[w, h]| [0.0, 0.0, w.into(), h.into()]);
            let mut shown = crop.or(whole);
            if let (Some(area), Some(all)) = (area, shown) {
                let area = area.as_array().into_iter().flatten();
                let area: Vec<f64> = area.filter_map(Value::as_f64).collect();
                let part = closer(all, &area).ok_or_else(|| {
                    usage("area is [left, top, right, bottom], each from 0 to 100")
                })?;
                about.push_str(&format!(". This is only its area {area:?}"));
                (crop, shown) = (Some(part), Some(part));
            }
            let detail = f64::from(picture::detail(file));
            if let Some([_, _, across, down]) = shown.map(|side| side.map(|side| side * detail))
                && across.max(down) > f64::from(longest)
            {
                about.push_str(&format!(
                    ". It has {across:.0} x {down:.0} pixels and is shown smaller: look closer \
                     with area"
                ));
            }
            content.push(words(&about));
            content.push(match looked_at(file, page, crop, longest, found.len()) {
                Some(file) => as_answer(&file),
                None => words("This picture cannot be opened."),
            });
        }
        if !rest.is_empty() {
            let rest = rest.iter().map(i64::to_string).collect::<Vec<_>>();
            content.push(words(&format!(
                "Only {MOST_PICTURES} pictures fit in one answer. Still to see: {}",
                rest.join(", ")
            )));
        }
        Ok(content)
    }

    /// Gets pictures that may go on a board, for the agent to look at.
    pub(super) fn try_pictures(&self, arguments: &Value) -> Result<Vec<Value>, Failure> {
        if !self.can_edit {
            return Err(work(super::editing::CANNOT));
        }
        let asked = arguments.get("pictures").and_then(Value::as_array);
        let mut names: Vec<String> = Vec::new();
        for name in asked.into_iter().flatten().filter_map(Value::as_str) {
            let name = name.trim();
            if !name.is_empty() && !names.iter().any(|other| other == name) {
                names.push(name.to_owned());
            }
        }
        if names.is_empty() || names.len() > MOST_TRIED {
            return Err(usage(format!(
                "pictures has to be a list of 1 to {MOST_TRIED} addresses"
            )));
        }
        let found = self.fetched.get(&names, |file| self.file_in_folder(file));
        let count = found.iter().filter(|(_, result)| result.is_ok()).count();
        let longest = if count > 4 { 512 } else { 768 };
        let mut content = Vec::new();
        for (name, result) in found {
            let file = match result {
                Ok(file) => file,
                Err(problem) => {
                    content.push(words(&format!("{name}: {problem}.")));
                    continue;
                }
            };
            let [width, height] = picture::size_of(&file, 0).unwrap_or_default();
            content.push(words(&format!("{name}: {width} x {height}")));
            content.push(match looked_at(&file, 0, None, longest, count) {
                Some(file) => as_answer(&file),
                None => words("This picture cannot be opened."),
            });
        }
        Ok(content)
    }

    /// Where a file is that may be read.
    pub(super) fn file_in_folder(&self, name: &str) -> Result<PathBuf, String> {
        let refused = "there is no such file in the folder that may be read".to_owned();
        // `join` takes a whole path as it is; what counts is where it ends.
        match std::fs::canonicalize(self.root.join(name)) {
            Ok(path) if path.is_file() && path.starts_with(&self.root) => Ok(path),
            _ => Err(refused),
        }
    }

    /// Puts pictures in a folder beside their board, as files.
    pub(super) fn save_pictures(&self, arguments: &Value) -> Result<String, Failure> {
        let name = arguments.get("board").and_then(Value::as_str).unwrap_or("");
        let path = self.path_of(name)?;
        let board = open_now(&path)?;
        let (found, missing) = asked_for(&board, arguments)?;
        let mut out: String = missing
            .into_iter()
            .map(|id| no_picture(id) + "\n")
            .collect();
        if found.is_empty() {
            return Err(work(out.trim_end()));
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let folder = self.folder_beside(&path, &format!("{stem} pictures"))?;
        for id in found {
            let Some(item) = board.item(id) else { continue };
            let Some(file) = &item.picture else { continue };
            let Some(seen) = as_seen(item, file) else {
                out.push_str(&format!("[picture {id}] cannot be opened.\n"));
                continue;
            };
            let [width, height] = picture::size_of(&seen, 0).unwrap_or_default();
            let saved = save_new(&folder, id, &seen)?;
            let about = tell::element(&board, id).unwrap_or_default();
            out.push_str(&format!(
                "{}\n  {width} x {height} pixels. {}\n",
                saved.display(),
                about.replace('\n', " ")
            ));
        }
        Ok(out)
    }

    /// A folder beside a board, made if it is missing, and never outside
    /// the one that may be written in.
    pub(super) fn folder_beside(&self, board: &Path, name: &str) -> Result<PathBuf, Failure> {
        let refused = || work("The folder of this board may not be written in.");
        let around = board.parent().ok_or_else(refused)?;
        if !around.starts_with(&self.write_root) {
            return Err(refused());
        }
        let folder = around.join(name);
        std::fs::create_dir_all(&folder).map_err(work)?;
        // A link there could lead anywhere.
        let folder = std::fs::canonicalize(folder).map_err(work)?;
        if folder.starts_with(&self.write_root) {
            Ok(folder)
        } else {
            Err(refused())
        }
    }
}

/// As an agent gets a picture.
fn as_answer(file: &[u8]) -> Value {
    json!({
        "type": "image",
        "data": base64::engine::general_purpose::STANDARD.encode(file),
        "mimeType": "image/jpeg",
    })
}

/// One of `count` pictures, small enough for all of them to fit.
fn looked_at(
    file: &[u8],
    page: u32,
    crop: Option<[f64; 4]>,
    mut longest: u32,
    count: usize,
) -> Option<Vec<u8>> {
    loop {
        let small = picture::to_look_at(file, page, crop, longest)?;
        if small.len() <= PICTURE_BYTES / count.max(1) || longest < 200 {
            return Some(small);
        }
        longest = longest * 7 / 10;
    }
}

/// A picture as it shows on the board, as a file that other programs can
/// use: the very one that came in, when nothing of it is cut off.
fn as_seen(item: &Item, file: &[u8]) -> Option<Vec<u8>> {
    let (page, crop) = on_board(item);
    let size = picture::size_of(file, page)?.map(f64::from);
    let is_whole = crop.is_none_or(|[x, y, w, h]| {
        x < 0.5 && y < 0.5 && x + w > size[0] - 0.5 && y + h > size[1] - 0.5
    });
    if is_whole && ["png", "jpg", "gif"].contains(&picture::file_ending(file)) {
        return Some(file.to_vec());
    }
    picture::to_look_at(file, page, crop, LONGEST_SAVED)
}

/// Writes a file that was not there before, or finds the same one there.
fn save_new(folder: &Path, id: i64, bytes: &[u8]) -> Result<PathBuf, Failure> {
    use std::io::Write as _;
    let ending = picture::file_ending(bytes);
    for copy in 1..1000 {
        let name = match copy {
            1 => format!("{id:04}.{ending}"),
            _ => format!("{id:04}-{copy}.{ending}"),
        };
        let path = folder.join(name);
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(work(error));
                }
                return Ok(shown_path(&path));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&path).is_ok_and(|there| there == bytes) {
                    return Ok(shown_path(&path));
                }
            }
            Err(error) => return Err(work(error)),
        }
    }
    Err(work("There are too many files in the folder of pictures."))
}

/// A path as people and other programs write it: Windows gives resolved
/// ones a beginning that not all of them take.
fn shown_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_owned(),
    }
}
