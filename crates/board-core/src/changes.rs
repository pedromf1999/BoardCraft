//! Changes to a board that are asked for in writing, by a script or an AI
//! app, which does not see it: elements are placed beside others and not at
//! numbers, and nothing goes on top of something else.
//!
//! Nothing here deletes an element or the words of one. All that is asked
//! for at once is done, or nothing.

mod mind_map;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::board::{Board, Color, Item};
use crate::edit::{Edit, Editor};
use crate::find::folded;
use crate::geom::{Point, Rect};
use crate::layout::Measure;
use crate::lines::{self, End};
use crate::names;
use crate::ops::{self, Arrangement, is_group};
use crate::picture;
use crate::scene::{Scene, text_of};
use crate::text::{Block, LINE_BREAK, Line, ListEntry, ListKind, Look, Run, Text};
use crate::typing::{Typing, one_line};

/// How many changes are taken at once.
pub const MOST: usize = 200;
/// A line of a note is as wide as its words, so longer ones are broken.
const LINE_LETTERS: usize = 60;
/// Between elements, in the units of a note.
const GAP: f64 = 40.0;
const NOTE: Color = Color([52, 52, 52, 255]);
const LINE: Color = Color([235, 87, 87, 255]);
const LINE_WIDTH: f64 = 4.0;
/// The longest side of a new picture, in the units of a note.
const PICTURE_SIDE: f64 = 240.0;

/// The files of the pictures that changes name, by the name they give them:
/// an address or a file. Whoever asks for the changes gets them first.
pub type Pictures = HashMap<String, Arc<[u8]>>;

/// The changes that there are, with what each one takes. What starts with
/// `!` has to be there.
const KNOWN: [(&str, &[&str]); 12] = [
    (
        "add_note",
        &[
            "title", "text", "color", "near", "side", "group", "page", "as",
        ],
    ),
    (
        "add_picture",
        &[
            "!picture", "title", "source", "near", "side", "group", "page", "as",
        ],
    ),
    ("add_group", &["!items", "title", "color", "as"]),
    ("add_arrow", &["!from", "!to", "color", "line", "as"]),
    ("set_title", &["!id", "!title"]),
    ("append_text", &["!id", "!text"]),
    ("replace_text", &["!id", "!find", "!with"]),
    ("set_task", &["!id", "!task", "!done"]),
    ("move", &["!ids", "!near", "side"]),
    ("put_in_group", &["!ids", "!group"]),
    ("arrange", &["!ids", "!how"]),
    ("mind_map", &["!center"]),
];

/// Makes the changes, and says what was done about each.
///
/// # Errors
///
/// When one of them cannot be made. The board is lost then: nothing of it
/// is to be saved.
pub fn make(
    board: Board,
    changes: &[Value],
    pictures: &Pictures,
    measure: &mut dyn Measure,
) -> Result<(Board, Vec<String>), String> {
    if changes.is_empty() {
        return Err("there are no changes".to_owned());
    }
    if changes.len() > MOST {
        return Err(format!("at most {MOST} changes are made at once"));
    }
    let before = covered(&board, measure);
    let mut maker = Maker {
        editor: Editor::new(board),
        measure,
        pictures,
        names: HashMap::new(),
        last: None,
        last_pictures: HashMap::new(),
    };
    let mut done = Vec::new();
    for (at, change) in changes.iter().enumerate() {
        let mut made = maker.make(change);
        let page = &maker.board().pages[maker.editor.page()];
        if made.is_ok() && page.sketch().is_some() {
            made = Err(format!(
                "\"{}\" is a sketch page, which only the user paints on. Say another page",
                page.name
            ));
        }
        done.push(made.map_err(|problem| format!("change {}: {problem}", at + 1))?);
    }
    // A group that got more in it can have grown over what is beside it.
    let after = covered(maker.editor.board(), maker.measure);
    for (one, other) in after.difference(&before) {
        done.push(format!(
            "{} and {} are partly in the same place now: move one of them",
            maker.called(*one),
            maker.called(*other)
        ));
    }
    Ok((maker.editor.board().clone(), done))
}

/// Which elements are partly in the same place, of those in one group or on
/// the board itself. Lines and stamps are meant to be on others.
fn covered(board: &Board, measure: &mut dyn Measure) -> BTreeSet<(i64, i64)> {
    // By page and group.
    type Place = (i64, Option<i64>);
    let mut beside: HashMap<Place, Vec<(i64, Rect)>> = HashMap::new();
    for page in &board.pages {
        let scene = Scene::new(board, page.id, measure);
        for node in &scene.nodes {
            if ["text", "pixmap", "group"].contains(&kind_of(board, node.id))
                && let Some(rect) = scene.bounds_of(node.id)
            {
                let place = (page.id, board.holder(node.id));
                beside.entry(place).or_default().push((node.id, rect));
            }
        }
    }
    let mut covered = BTreeSet::new();
    for shown in beside.values() {
        for (at, (one, rect)) in shown.iter().enumerate() {
            for (other, other_rect) in &shown[at + 1..] {
                if rect.intersect(*other_rect).is_some() {
                    covered.insert((*one.min(other), *one.max(other)));
                }
            }
        }
    }
    covered
}

fn kind_of(board: &Board, id: i64) -> &str {
    board.item(id).map_or("", |item| &item.kind)
}

struct Maker<'a> {
    editor: Editor,
    measure: &'a mut dyn Measure,
    pictures: &'a Pictures,
    /// New elements that were given a name, for the changes after them.
    names: HashMap<String, i64>,
    /// The last note that was put where there was room.
    last: Option<i64>,
    /// The last picture that a group got, by the group.
    last_pictures: HashMap<i64, i64>,
}

/// Where something new goes.
struct Place {
    beside: Option<i64>,
    side: Side,
    holder: Option<i64>,
    /// Nobody said where.
    is_free: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Right,
    Below,
    Left,
    Above,
}

struct Asked<'a>(&'a Map<String, Value>);

impl<'a> Asked<'a> {
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.get(key).filter(|value| !value.is_null())
    }

    fn text(&self, key: &str) -> Result<Option<&'a str>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(value) => value
                .as_str()
                .map(Some)
                .ok_or_else(|| format!("{key} has to be a text")),
        }
    }

    fn words(&self, key: &str) -> Result<&'a str, String> {
        self.text(key)?
            .filter(|words| !words.trim().is_empty())
            .ok_or_else(|| format!("{key} has to have words"))
    }

    fn color(&self, key: &str) -> Result<Option<Color>, String> {
        self.text(key)?
            .map(|text| {
                Color::from_hex(text)
                    .ok_or_else(|| format!("{key} has to be a colour such as #2d9cdb"))
            })
            .transpose()
    }

    fn flag(&self, key: &str) -> Result<Option<bool>, String> {
        self.get(key)
            .map(|value| {
                value
                    .as_bool()
                    .ok_or_else(|| format!("{key} has to be true or false"))
            })
            .transpose()
    }
}

fn asked(change: &Value) -> Result<(&str, Asked<'_>), String> {
    let asked = change.as_object().ok_or("it is not an object")?;
    let what = asked.get("do").and_then(Value::as_str).unwrap_or("");
    let known = KNOWN.iter().find(|(name, _)| *name == what);
    let (what, keys) = known.ok_or_else(|| {
        let names: Vec<&str> = KNOWN.iter().map(|(name, _)| *name).collect();
        format!(
            "\"do\" is \"{what}\", and has to be one of {}",
            names.join(", ")
        )
    })?;
    let bare = |key: &&str| key.trim_start_matches('!').to_owned();
    for key in asked.keys().filter(|key| *key != "do") {
        if !keys.iter().any(|known| bare(known) == *key) {
            let keys: Vec<String> = keys.iter().map(bare).collect();
            return Err(format!(
                "{what} does not take \"{key}\", only {}",
                keys.join(", ")
            ));
        }
    }
    for key in keys.iter().filter_map(|key| key.strip_prefix('!')) {
        // Out of a group is said with `null`.
        if !asked.contains_key(key) {
            return Err(format!("{what} needs \"{key}\""));
        }
    }
    Ok((what, Asked(asked)))
}

impl Maker<'_> {
    fn make(&mut self, change: &Value) -> Result<String, String> {
        let (what, asked) = asked(change)?;
        match what {
            "add_note" => self.add_note(&asked),
            "add_picture" => self.add_picture(&asked),
            "add_group" => self.add_group(&asked),
            "add_arrow" => self.add_arrow(&asked),
            "set_title" => self.set_title(&asked),
            "append_text" => {
                let id = self.note(&asked)?;
                let text = asked.words("text")?;
                self.write(id, |old| append(old, text));
                Ok(format!("{} has more words", self.called(id)))
            }
            "replace_text" => self.replace_text(&asked),
            "set_task" => self.set_task(&asked),
            "move" => self.move_beside(&asked),
            "put_in_group" => self.put_in_group(&asked),
            "mind_map" => self.mind_map(&asked),
            _ => self.arrange(&asked),
        }
    }

    fn board(&self) -> &Board {
        self.editor.board()
    }

    fn item(&self, id: i64) -> &Item {
        self.board().item(id).expect("it was found before")
    }

    fn called(&self, id: i64) -> String {
        let item = self.item(id);
        let kind = match item.kind.as_str() {
            "text" => "note",
            "pixmap" => "picture",
            "draw" => "line",
            other => other,
        };
        let name = item.text(names::key_of(&item.kind));
        if name.trim().is_empty() {
            format!("[{kind} {id}]")
        } else {
            format!("[{kind} {id}] {}", one_line(name))
        }
    }

    /// An element that is asked for by its number, or by the name that an
    /// earlier change gave it.
    fn find(&self, value: &Value) -> Result<i64, String> {
        let named = value.as_str().and_then(|name| self.names.get(name.trim()));
        let number = value
            .as_i64()
            .or_else(|| value.as_str()?.trim().parse().ok());
        let id = named.copied().or(number);
        id.filter(|id| self.board().item(*id).is_some())
            .ok_or_else(|| format!("there is no element {value}"))
    }

    fn one(&mut self, asked: &Asked<'_>, key: &str) -> Result<i64, String> {
        let value = asked.get(key).ok_or_else(|| format!("{key} is missing"))?;
        let id = self.find(value)?;
        self.go_to(self.item(id).page);
        Ok(id)
    }

    /// Several that are on one page and can be moved.
    fn several(&mut self, asked: &Asked<'_>, key: &str) -> Result<Vec<i64>, String> {
        let list = asked.get(key).and_then(Value::as_array);
        let list = list.ok_or_else(|| format!("{key} has to be a list of numbers"))?;
        let found: Result<Vec<i64>, String> = list.iter().map(|value| self.find(value)).collect();
        let found = ops::outermost(self.board(), &found?);
        let page = found.first().map(|id| self.item(*id).page);
        let page = page.ok_or_else(|| format!("{key} is empty"))?;
        for id in &found {
            if self.item(*id).page != page {
                return Err("they are not all on the same page".to_owned());
            }
            self.can_move(*id)?;
        }
        self.go_to(page);
        Ok(found)
    }

    /// People lock a group so that nothing in it is moved by mistake.
    fn can_move(&self, id: i64) -> Result<(), String> {
        let board = self.board();
        let over = board.holders(id);
        if over
            .iter()
            .any(|over| board.item(*over).is_some_and(|item| item.flag("locked")))
        {
            return Err(format!("{} is in a locked group", self.called(id)));
        }
        if ops::is_attached(board, id) {
            return Err(format!(
                "{} is on another element and stays there",
                self.called(id)
            ));
        }
        if self.item(id).is_pinned() {
            return Err(format!(
                "{} is pinned, and has no place on the board",
                self.called(id)
            ));
        }
        Ok(())
    }

    fn go_to(&mut self, page: i64) {
        let pages = &self.board().pages;
        if let Some(at) = pages.iter().position(|other| other.id == page) {
            self.editor.show_page(at);
        }
    }

    fn scene(&mut self) -> Scene {
        let page = self.editor.page_id();
        Scene::new(self.editor.board(), page, self.measure)
    }

    fn give_name(&mut self, asked: &Asked<'_>, id: i64) -> Result<(), String> {
        if let Some(name) = asked.text("as")? {
            if name.trim().is_empty() || name.trim().parse::<i64>().is_ok() {
                return Err("\"as\" has to be a word, not a number".to_owned());
            }
            self.names.insert(name.trim().to_owned(), id);
        }
        Ok(())
    }

    fn add_note(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let title = one_line(asked.text("title")?.unwrap_or(""));
        let text = written(
            asked.text("text")?.unwrap_or(""),
            &Look::default(),
            LINE_LETTERS,
        );
        if title.trim().is_empty() && text.to_plain().trim().is_empty() {
            return Err("a note needs a title or a text".to_owned());
        }
        let place = self.place(asked)?;
        let mut item = ops::new_note(asked.color("color")?.unwrap_or(NOTE));
        item.set("title", Some(title.trim().into()));
        item.set("html", Some(text.to_html().into()));
        item.set("text", Some(text.to_plain().into()));

        item.scale = self.scale_of_notes(place.beside, place.holder);
        let id = self.add(item, &place, None);
        self.give_name(asked, id)?;
        Ok(format!("{} is new", self.called(id)))
    }

    fn add_picture(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let name = asked.words("picture")?;
        let bytes = self.pictures.get(name).cloned();
        let bytes = bytes.ok_or_else(|| format!("there is no picture \"{name}\""))?;
        let is_web = |name: &str| name.starts_with("http://") || name.starts_with("https://");
        // Of an address only the site is worth a word, which the caption has.
        let file = Some(name).filter(|name| !is_web(name));
        let size = picture::size_of(&bytes, 0);
        let item = ops::new_picture(bytes, file);
        let (mut item, [width, height]) = item
            .zip(size)
            .ok_or_else(|| format!("\"{name}\" cannot be read as a picture"))?;
        let source = asked.text("source")?.map(str::trim);
        if source.is_some_and(|source| !is_web(source)) {
            return Err("source has to be the address of a page".to_owned());
        }
        let source = source.or(Some(name).filter(|name| is_web(name)));
        let title = one_line(asked.text("title")?.unwrap_or(""));
        let caption = caption(title.trim(), source);
        if !caption.runs.is_empty() {
            let caption = Text {
                blocks: vec![Block::Line(caption)],
            };
            names::set_name(&mut item, &caption);
        }
        let mut place = self.place(asked)?;
        // Several in a group stand in a row.
        if place.is_free
            && let Some(group) = place.holder
        {
            let last = self.last_pictures.get(&group).copied();
            place.beside = last.filter(|last| self.board().holder(*last) == Some(group));
        }
        let unit = self.scale_of_notes(place.beside, place.holder);
        item.scale = unit * PICTURE_SIDE / f64::from(width.max(height)).max(1.0);
        let id = self.add(item, &place, Some(unit * GAP));
        if let Some(group) = place.holder.filter(|_| place.is_free) {
            self.last_pictures.insert(group, id);
        }
        self.give_name(asked, id)?;
        Ok(format!("{} is new", self.called(id)))
    }

    /// Where the change says that something new goes. Shows that page.
    fn place(&mut self, asked: &Asked<'_>) -> Result<Place, String> {
        let near = asked
            .get("near")
            .map(|value| self.find(value))
            .transpose()?;
        let group = asked
            .get("group")
            .map(|value| self.find(value))
            .transpose()?;
        if let Some(near) = near {
            self.go_to(self.item(near).page);
        } else if let Some(group) = group {
            self.go_to(self.item(group).page);
        } else if let Some(name) = asked.text("page")? {
            let pages = &self.board().pages;
            let page = pages.iter().find(|page| page.name == name);
            let page = page.ok_or_else(|| format!("there is no page \"{name}\""))?;
            let page = page.id;
            self.go_to(page);
        }
        if let Some(group) = group {
            self.is_open_group(group)?;
            if near.is_some_and(|near| self.board().holder(near) != Some(group)) {
                return Err("near is not in that group".to_owned());
            }
        }
        if let Some(near) = near {
            self.can_move(near)?;
        }
        let last = self.last.filter(|last| {
            near.is_none() && group.is_none() && self.item(*last).page == self.editor.page_id()
        });
        // Those that are not told where to go stand in a row. One that was put
        // in a group since then does not take the next one along.
        let last = last.map(|last| self.board().holders(last).pop().unwrap_or(last));
        let beside = near.or(last);
        Ok(Place {
            beside,
            side: side(asked)?,
            holder: group.or_else(|| self.board().holder(near?)),
            is_free: near.is_none(),
        })
    }

    fn add(&mut self, mut item: Item, place: &Place, gap: Option<f64>) -> i64 {
        let scene = self.scene();
        let id = self.editor.change("Add", |edit| {
            item.z = ops::above_all(edit.board(), edit.page_id(), None);
            let id = edit.add(item);
            edit.select(vec![id]);
            id
        });
        let by_group = place
            .holder
            .and_then(|group| scene.bounds_of_all(&ops::contents(self.board(), group)))
            .map(|all| (all, Side::Below));
        let by_page = scene.bounds.map(|all| (all, Side::Below));
        let found = match place.beside.and_then(|beside| scene.bounds_of(beside)) {
            Some(rect) => Some((rect, place.side)),
            None => by_group.or(by_page),
        };
        if let Some((rect, side)) = found {
            self.put(&[id], rect, side, place.holder, gap);
        }
        if place.is_free && place.holder.is_none() {
            self.last = Some(id);
        }
        self.join(&[id], place.holder);
        id
    }

    /// As large as the notes around it: boards are worked on at any scale.
    fn scale_of_notes(&mut self, beside: Option<i64>, holder: Option<i64>) -> f64 {
        let page = self.editor.page_id();
        let board = self.board();
        if let Some(size) = board.text_size {
            return crate::letters::scale_for(size);
        }
        let scale = |id: i64| board.to_board(id).scale();
        let is_note = |id: i64| board.item(id).is_some_and(|item| item.kind == "text");
        if let Some(note) = beside.filter(|id| is_note(*id)) {
            return scale(note);
        }
        let middle = |mut scales: Vec<f64>| {
            scales.retain(|scale| scale.is_finite() && *scale > 0.0);
            scales.sort_by(f64::total_cmp);
            scales.get(scales.len() / 2).copied()
        };
        let notes = |holder: Option<i64>| {
            let all = board.items.values().filter(|item| {
                item.page == page && item.kind == "text" && !item.is_pinned() && {
                    holder.is_none() || board.holder(item.id) == holder
                }
            });
            middle(all.map(|item| scale(item.id)).collect())
        };
        let found = holder
            .and_then(|holder| notes(Some(holder)))
            .or_else(|| notes(None));
        found.unwrap_or_else(|| {
            let scene = self.scene();
            // Only pictures: readable beside them.
            let sizes = scene.nodes.iter().map(|node| {
                let rect = node.board_bounds();
                rect.width().max(rect.height()) / 800.0
            });
            middle(sizes.collect()).unwrap_or(1.0)
        })
    }

    /// Moves elements beside a box, as far on as it takes for them to be on
    /// nothing else that is in the same group or on the board.
    fn put(
        &mut self,
        ids: &[i64],
        beside: Rect,
        side: Side,
        holder: Option<i64>,
        gap: Option<f64>,
    ) {
        let scene = self.scene();
        let Some(own) = scene.bounds_of_all(ids) else {
            return;
        };
        let board = self.board();
        let gap = gap.unwrap_or_else(|| {
            ids.iter()
                .map(|id| board.to_board(*id).scale())
                .fold(0.0, f64::max)
                .min(own.width().max(own.height()) / GAP)
                * GAP
        });
        let moving: HashSet<i64> = board.with_contents(ids).into_iter().collect();
        let page = self.editor.page_id();
        let others: Vec<Rect> = board
            .items
            .values()
            .filter(|item| item.page == page && item.kind != "draw" && !moving.contains(&item.id))
            .filter(|item| board.holder(item.id) == holder)
            .filter_map(|item| scene.bounds_of(item.id))
            .collect();
        let (mut left, mut top) = match side {
            Side::Right => (beside.right + gap, beside.top),
            Side::Left => (beside.left - gap - own.width(), beside.top),
            Side::Below => (beside.left, beside.bottom + gap),
            Side::Above => (beside.left, beside.top - gap - own.height()),
        };
        // Each turn gets past one more of them.
        for _ in 0..=others.len() {
            let place = Rect::from_size(left, top, own.width(), own.height());
            let room = place.grown(gap * 0.5);
            let in_the_way = others.iter().filter(|other| {
                room.left < other.right
                    && other.left < room.right
                    && room.top < other.bottom
                    && other.top < room.bottom
            });
            let next = match side {
                Side::Right => in_the_way
                    .map(|other| other.right + gap)
                    .reduce(f64::max)
                    .map(|next| (next, top)),
                Side::Left => in_the_way
                    .map(|other| other.left - gap - own.width())
                    .reduce(f64::min)
                    .map(|next| (next, top)),
                Side::Below => in_the_way
                    .map(|other| other.bottom + gap)
                    .reduce(f64::max)
                    .map(|next| (left, next)),
                Side::Above => in_the_way
                    .map(|other| other.top - gap - own.height())
                    .reduce(f64::min)
                    .map(|next| (left, next)),
            };
            match next {
                Some(next) => (left, top) = next,
                None => break,
            }
        }
        let by = Point::new(left - own.left, top - own.top);
        self.change_places(&scene, |edit| ops::move_by(edit, ids, by));
    }

    fn change_places(&mut self, scene: &Scene, change: impl FnOnce(&mut Edit<'_>)) {
        self.editor.change("Move", |edit| {
            change(edit);
            ops::carry_lines(edit, scene);
        });
    }

    fn join(&mut self, ids: &[i64], holder: Option<i64>) {
        let scene = self.scene();
        self.change_places(&scene, |edit| ops::put_in(edit, ids, holder));
    }

    fn is_open_group(&self, id: i64) -> Result<(), String> {
        if !is_group(self.board(), id) {
            return Err(format!("{} is not a group", self.called(id)));
        }
        if self.item(id).flag("locked") {
            return Err(format!("{} is locked", self.called(id)));
        }
        self.can_move(id)
    }

    fn add_group(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let items = self.several(asked, "items")?;
        // Of different groups all would go along, which nobody asked for.
        let holder = self.board().holder(items[0]);
        if items.iter().any(|id| self.board().holder(*id) != holder) {
            return Err("some of them are in a group, and others are not".to_owned());
        }
        if items.iter().any(|id| self.item(*id).kind == "draw") {
            return Err("a group is made of notes, pictures and groups".to_owned());
        }
        let title = one_line(asked.text("title")?.unwrap_or(""));
        let color = asked.color("color")?;
        let group = self.editor.change("Group", |edit| {
            let group = ops::group(edit, &items)?;
            edit.update(group, |item| {
                item.set("title", Some(title.trim().into()));
                if let Some(color) = color {
                    item.set("box_color", Some(color.to_json()));
                }
            });
            Some(group)
        });
        let group = group.ok_or("they cannot be put in a group")?;
        self.give_name(asked, group)?;
        Ok(format!("{} is new", self.called(group)))
    }

    fn add_arrow(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let from = self.one(asked, "from")?;
        let to = self.one(asked, "to")?;
        if from == to || is_across(self.board(), from, to) {
            return Err("an arrow leads from one element to another, and not into it".to_owned());
        }
        if self.item(from).page != self.item(to).page {
            return Err("they are on different pages".to_owned());
        }
        let scene = self.scene();
        let mut places = [Point::default(); 2];
        for (place, id) in places.iter_mut().zip([from, to]) {
            let contour = scene.node(id).and_then(lines::points_on);
            *place = contour.ok_or_else(|| {
                format!(
                    "arrows hold on to notes, pictures and groups on the board, not to {}",
                    self.called(id)
                )
            })?[4];
        }
        let color = asked.color("color")?.unwrap_or(LINE);
        let is_arrow = !asked.flag("line")?.unwrap_or(false);
        let mut item = ops::new_item("draw");
        item.scale = self.scale_of_notes(Some(from), self.board().holder(from));
        item.position = places[0];
        item.set("kind", Some("line".into()));
        item.set("color", Some(color.to_json()));
        item.set("width", Some(LINE_WIDTH.into()));
        if is_arrow {
            item.set("arrow", Some(true.into()));
        }
        let end = Point::new(
            (places[1].x - places[0].x) / item.scale,
            (places[1].y - places[0].y) / item.scale,
        );
        ops::set_points(&mut item, &[Point::default(), end]);
        lines::set_ends(
            &mut item,
            Some(End::middle_of(from)),
            Some(End::middle_of(to)),
        );
        let id = self.editor.change("Draw", |edit| {
            item.z = ops::above_all(edit.board(), edit.page_id(), None);
            edit.add(item)
        });
        self.give_name(asked, id)?;
        let kind = if is_arrow { "arrow" } else { "line" };
        Ok(format!(
            "{kind} {id} leads from {} to {}",
            self.called(from),
            self.called(to)
        ))
    }

    fn set_title(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let id = self.one(asked, "id")?;
        let item = self.item(id);
        let has_name = ["text", "group", "pixmap"].contains(&item.kind.as_str());
        if !has_name || !item.text("link_title").is_empty() {
            return Err(format!(
                "{} has no title that can be changed",
                self.called(id)
            ));
        }
        let old = names::name_of(item);
        let look = old
            .lines()
            .flat_map(|line| &line.runs)
            .map(|run| run.look.clone())
            .next();
        let look = look.unwrap_or_else(|| names::usual_look(&item.kind));
        let title = Text::plain(one_line(asked.words("title")?).trim(), &look);
        self.editor.change("Title", |edit| {
            edit.update(id, |item| names::set_name(item, &title));
        });
        Ok(format!("{} has this title now", self.called(id)))
    }

    /// The note whose words are to be changed.
    fn note(&mut self, asked: &Asked<'_>) -> Result<i64, String> {
        let id = self.one(asked, "id")?;
        if self.item(id).kind == "text" {
            Ok(id)
        } else {
            Err(format!("{} is not a note", self.called(id)))
        }
    }

    fn write(&mut self, id: i64, change: impl FnOnce(Text) -> Text) {
        let text = change(text_of(self.item(id)));
        self.editor.change("Write", |edit| {
            edit.update(id, |item| {
                item.set("html", Some(text.to_html().into()));
                item.set("text", Some(text.to_plain().into()));
                ops::note_edited(item);
            });
        });
    }

    fn replace_text(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let id = self.note(asked)?;
        let (find, with) = (asked.words("find")?, asked.words("with")?);
        if find.contains('\n') || with.contains('\n') {
            return Err("only words in one line can be replaced".to_owned());
        }
        let mut text = text_of(self.item(id));
        let mut places = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let words = unbroken(line);
            places.extend(words.match_indices(find).map(|(byte, _)| (at, byte)));
        }
        let &[(at, byte)] = &places[..] else {
            return Err(if places.is_empty() {
                format!(
                    "{} does not have the words \"{find}\" in one line",
                    self.called(id)
                )
            } else {
                format!(
                    "{} has \"{find}\" {} times: say more of the words around it",
                    self.called(id),
                    places.len()
                )
            });
        };
        if let Some(line) = text.lines_mut().into_iter().nth(at) {
            let from = unbroken(line)[..byte].chars().count();
            let look = line.look_before(from + 1).clone();
            let mut found = line.split(from);
            let rest = found.split(find.chars().count());
            line.runs.push(Run {
                text: with.to_owned(),
                look,
            });
            line.runs.extend(rest.runs);
            line.tidy();
        }
        self.write(id, |_| text);
        Ok(format!("{} says \"{with}\" now", self.called(id)))
    }

    fn set_task(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let id = self.note(asked)?;
        let wanted = asked.words("task")?;
        let is_done = asked.flag("done")?.ok_or("done has to be true or false")?;
        let text = text_of(self.item(id));
        let clean = |words: &str| {
            let words = folded(words);
            words.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let tasks: Vec<(usize, String, bool)> = text
            .lines()
            .enumerate()
            .filter(|(_, line)| line.is_task())
            .map(|(at, line)| (at, clean(&unbroken(line)), line.is_done_task()))
            .collect();
        let wanted_words = clean(wanted);
        let mut found: Vec<&(usize, String, bool)> = tasks
            .iter()
            .filter(|(_, words, _)| *words == wanted_words)
            .collect();
        if found.is_empty() {
            let has = |(_, words, _): &&(usize, String, bool)| words.contains(&wanted_words);
            found = tasks.iter().filter(has).collect();
        }
        let &[(at, _, was_done)] = &found[..] else {
            return Err(if found.is_empty() {
                format!("{} has no task \"{wanted}\"", self.called(id))
            } else {
                format!(
                    "{} has {} tasks with \"{wanted}\": say more of its words",
                    self.called(id),
                    found.len()
                )
            });
        };
        let state = if is_done { "done" } else { "to do" };
        if *was_done == is_done {
            return Ok(format!(
                "\"{wanted}\" in {} was {state} already",
                self.called(id)
            ));
        }
        let at = *at;
        self.write(id, |text| {
            let mut typing = Typing::new(text);
            typing.toggle_task(at);
            typing.text().clone()
        });
        Ok(format!("\"{wanted}\" in {} is {state}", self.called(id)))
    }

    fn move_beside(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let ids = self.several(asked, "ids")?;
        let near = self.find(asked.get("near").ok_or("near is missing")?)?;
        self.can_move(near)?;
        if self.item(near).page != self.item(ids[0]).page {
            return Err("they are not all on the same page".to_owned());
        }
        if ids
            .iter()
            .any(|id| *id == near || is_across(self.board(), *id, near))
        {
            return Err("nothing goes beside itself or what holds it".to_owned());
        }
        let scene = self.scene();
        let beside = scene
            .bounds_of(near)
            .ok_or("that one has no place on the board")?;
        let holder = self.board().holder(near);
        let is_joining = ids.iter().any(|id| self.board().holder(*id) != holder);
        self.put(&ids, beside, side(asked)?, holder, None);
        if is_joining {
            self.join(&ids, holder);
        }
        let ids: Vec<String> = ids.iter().map(|id| self.called(*id)).collect();
        Ok(format!(
            "{} moved beside {}",
            ids.join(", "),
            self.called(near)
        ))
    }

    fn put_in_group(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let ids = self.several(asked, "ids")?;
        let names: Vec<String> = ids.iter().map(|id| self.called(*id)).collect();
        let names = names.join(", ");
        let scene = self.scene();
        let Some(group) = asked.get("group") else {
            // Out of the outermost group, to its right.
            for id in ids {
                let over = self.board().holders(id).last().copied();
                let Some(rect) = over.and_then(|over| scene.bounds_of(over)) else {
                    continue;
                };
                self.put(&[id], rect, Side::Right, None, None);
                self.join(&[id], None);
            }
            return Ok(format!("{names} in no group"));
        };
        let group = self.find(group)?;
        self.is_open_group(group)?;
        if self.item(group).page != self.editor.page_id() {
            return Err("the group is on another page".to_owned());
        }
        let over = self.board().holders(group);
        if ids.iter().any(|id| *id == group || over.contains(id)) {
            return Err("a group does not go into itself".to_owned());
        }
        for id in ids {
            if self.board().holder(id) == Some(group) {
                continue;
            }
            // What is not there yet goes under what is, or the group would
            // reach across the board.
            let scene = self.scene();
            let held = scene.bounds_of_all(&ops::contents(self.board(), group));
            let is_inside = match (scene.bounds_of(group), scene.bounds_of(id)) {
                (Some(group), Some(own)) => {
                    group.holds(Point::new(own.left, own.top))
                        && group.holds(Point::new(own.right, own.bottom))
                }
                _ => true,
            };
            if let Some(held) = held.filter(|_| !is_inside) {
                self.put(&[id], held, Side::Below, Some(group), None);
            }
            self.join(&[id], Some(group));
        }
        Ok(format!("{names} in {}", self.called(group)))
    }

    fn arrange(&mut self, asked: &Asked<'_>) -> Result<String, String> {
        let ids = self.several(asked, "ids")?;
        let how = match asked.text("how")? {
            Some("row") => Arrangement::Row,
            Some("column") => Arrangement::Column,
            Some("grid") => Arrangement::Grid,
            _ => return Err("how has to be row, column or grid".to_owned()),
        };
        let holder = self.board().holder(ids[0]);
        if ids.iter().any(|id| self.board().holder(*id) != holder) {
            return Err("they are not all in the same group".to_owned());
        }
        let scene = self.scene();
        let gap = self.scale_of_notes(Some(ids[0]), holder) * GAP;
        self.change_places(&scene, |edit| ops::arrange(edit, &scene, &ids, how, gap));
        self.clear_of_others(&ids, holder, gap);
        Ok(format!("{} elements stand in order", ids.len()))
    }

    /// Moves elements that may have come over something that was beside them.
    fn clear_of_others(&mut self, ids: &[i64], holder: Option<i64>, gap: f64) {
        let after = self.scene();
        if let Some(all) = after.bounds_of_all(ids) {
            let moving: HashSet<i64> = self.board().with_contents(ids).into_iter().collect();
            let page = self.editor.page_id();
            let board = self.board();
            let is_on_something = board.items.values().any(|item| {
                item.page == page
                    && item.kind != "draw"
                    && !moving.contains(&item.id)
                    && board.holder(item.id) == holder
                    && after
                        .bounds_of(item.id)
                        .is_some_and(|other| other.intersect(all).is_some())
            });
            if is_on_something {
                let start = Rect::new(all.left, all.top, all.right, all.top - gap);
                self.put(ids, start, Side::Below, holder, None);
            }
        }
    }
}

/// Whether one of them holds the other.
fn is_across(board: &Board, one: i64, other: i64) -> bool {
    board.holders(one).contains(&other) || board.holders(other).contains(&one)
}

/// What a picture shows, and the site that it is from, which a click opens.
fn caption(title: &str, source: Option<&str>) -> Line {
    let usual = names::usual_look("pixmap");
    let mut line = Line::plain(title, usual.clone());
    let Some(source) = source else {
        return line;
    };
    let look = Look {
        link: Some(source.to_owned()),
        ..usual.clone()
    };
    if !title.is_empty() {
        line.runs.push(Run {
            text: " · ".to_owned(),
            look: usual,
        });
    }
    line.runs.push(Run {
        text: site_of(source).to_owned(),
        look,
    });
    line
}

/// `example.com`
fn site_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    // What is before an @ only pretends to be the site.
    let host = host.rsplit('@').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host)
}

fn side(asked: &Asked<'_>) -> Result<Side, String> {
    match asked.text("side")? {
        None | Some("right") => Ok(Side::Right),
        Some("below") => Ok(Side::Below),
        Some("left") => Ok(Side::Left),
        Some("above") => Ok(Side::Above),
        Some(other) => Err(format!(
            "side is \"{other}\", and has to be right, below, left or above"
        )),
    }
}

/// The words of a line, with a space where it was broken.
fn unbroken(line: &Line) -> String {
    line.text().replace(LINE_BREAK, " ")
}

/// Words as they are written in plain text: `- ` starts an entry of a list,
/// `1. ` a numbered one, `[ ] ` and `[x] ` a task, two spaces before those
/// one level more, and `**` stands around bold words.
fn written(text: &str, look: &Look, letters: usize) -> Text {
    let text = text.trim_matches(['\n', '\r']);
    let blocks = text.lines().map(|line| {
        let start = line.trim_start();
        let spaces: usize = line[..line.len() - start.len()]
            .chars()
            .map(|space| if space == '\t' { 2 } else { 1 })
            .sum();
        let (kind, words) = marked(start);
        let mut made = Line {
            end: look.clone(),
            ..Line::default()
        };
        // An odd one out is not a pair: it stays as it is.
        let parts: Vec<&str> = words.split("**").collect();
        let is_paired = parts.len() % 2 == 1;
        let whole = [words];
        let parts = if is_paired { &parts[..] } else { &whole[..] };
        for (at, part) in parts.iter().enumerate() {
            let mut look = look.clone();
            if at % 2 == 1 {
                look.set_bold(true);
            }
            made.runs.push(Run {
                text: (*part).to_owned(),
                look,
            });
        }
        break_long(&mut made, letters);
        if let Some(kind) = kind {
            made.set_list(Some(ListEntry::new(kind, 1 + (spaces / 2).min(8) as u32)));
            if matches!(kind, ListKind::Task { is_done: true }) {
                for run in &mut made.runs {
                    run.look.strike = true;
                }
                made.end.strike = true;
            }
        }
        made.tidy();
        Block::Line(made)
    });
    Text {
        blocks: blocks.collect(),
    }
}

/// What kind of line it is, and its words without the sign for that.
fn marked(line: &str) -> (Option<ListKind>, &str) {
    let bare = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .unwrap_or(line);
    for (sign, is_done) in [
        ("[ ] ", false),
        ("[] ", false),
        ("[x] ", true),
        ("[X] ", true),
    ] {
        if let Some(words) = bare.strip_prefix(sign) {
            return (Some(ListKind::Task { is_done }), words);
        }
    }
    if bare.len() < line.len() {
        return (Some(ListKind::Dash), bare);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits)
        && let Some(words) = line[digits..].strip_prefix(". ")
    {
        return (Some(ListKind::Number), words);
    }
    (None, line)
}

/// Breaks a line between words where it gets longer than this.
fn break_long(line: &mut Line, letters: usize) {
    let all: Vec<char> = line.text().chars().collect();
    let mut breaks = HashSet::new();
    let (mut start, mut last_space) = (0, None);
    for (at, letter) in all.iter().enumerate() {
        if *letter == ' ' {
            last_space = Some(at);
        }
        if at - start >= letters
            && let Some(space) = last_space.take()
        {
            breaks.insert(space);
            start = space + 1;
        }
    }
    let mut at = 0;
    for run in &mut line.runs {
        run.text = run
            .text
            .chars()
            .map(|letter| {
                at += 1;
                if breaks.contains(&(at - 1)) {
                    LINE_BREAK
                } else {
                    letter
                }
            })
            .collect();
    }
}

/// More words for a note, in the look of its last ones. New tasks go after
/// those that are still to do.
fn append(mut old: Text, more: &str) -> Text {
    let is_empty = |block: &Block| matches!(block, Block::Line(line) if line.is_empty());
    while old.blocks.last().is_some_and(is_empty) {
        old.blocks.pop();
    }
    let last = old.lines().filter(|line| !line.is_empty()).last();
    let look = last.map(|line| line.look_before(0)).map(|look| Look {
        family: look.family.clone(),
        size: look.size,
        color: look.color,
        ..Look::default()
    });
    let longest = old.lines().map(|line| {
        let words = line.text();
        let parts = words.split(LINE_BREAK).map(|part| part.chars().count());
        parts.max().unwrap_or(0)
    });
    let letters = longest.max().unwrap_or(0).max(LINE_LETTERS);
    let mut new = written(more, &look.unwrap_or_default(), letters);
    for line in new.lines_mut() {
        // As far apart as the lines of its kind that are there.
        let like = old
            .lines()
            .filter(|old| !old.is_empty() && old.list.is_some() == line.list.is_some())
            .last();
        if let Some(like) = like {
            line.margins = like.margins;
            line.other.clone_from(&like.other);
        }
    }
    let is_to_do = |block: &Block| matches!(block, Block::Line(line) if line.is_task() && !line.is_done_task());
    let is_done = |block: &Block| matches!(block, Block::Line(line) if line.is_done_task());
    let after_tasks = old
        .blocks
        .iter()
        .rposition(is_to_do)
        .map(|at| at + 1)
        .or_else(|| old.blocks.iter().position(is_done))
        .filter(|_| new.blocks.iter().all(is_to_do));
    let at = after_tasks.unwrap_or(old.blocks.len());
    old.blocks.splice(at..at, new.blocks);
    old
}
