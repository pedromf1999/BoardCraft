//! A board told in words: what is written on it, where, and when. For the
//! command line, and for an AI to answer questions about it.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

use crate::board::{Board, Color, Item, Page};
use crate::find::folded;
use crate::geom::Point;
use crate::links::{Link, Touch};
use crate::ops::is_group;
use crate::scene::text_of;

/// Something written on a board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub id: i64,
    /// `note`, `picture`, `group`, `stamp`, `drawing`, or what the file says.
    pub kind: String,
    pub title: String,
    pub words: String,
    pub page: String,
    /// The titles of the groups around it, the outermost first.
    pub groups: Vec<String>,
    /// As the file has them, or empty: `2026-12-22T09:30:00`.
    pub created: String,
    pub modified: String,
    /// What the legend of the page says its colour means.
    pub meaning: String,
    pub is_pinned: bool,
}

impl Told {
    fn new(board: &Board, page: &Page, item: &Item) -> Self {
        let mut groups: Vec<String> = board
            .holders(item.id)
            .into_iter()
            .filter_map(|id| Some(name(board.item(id)?)))
            .filter(|name| !name.is_empty())
            .collect();
        groups.reverse();
        Self {
            id: item.id,
            kind: kind(item).to_owned(),
            title: name(item),
            words: words(board, item),
            page: page.name.clone(),
            groups,
            created: item.text("created").to_owned(),
            modified: item.text("modified").to_owned(),
            meaning: meaning(page, item),
            is_pinned: item.is_pinned(),
        }
    }

    /// Where it is: `Page 1 › Radio › Fixação`.
    pub fn place(&self) -> String {
        let mut place = self.page.clone();
        for group in &self.groups {
            let _ = write!(place, " › {group}");
        }
        if self.is_pinned {
            place.push_str(" (pinned)");
        }
        place
    }

    fn has_words(&self) -> bool {
        !self.title.is_empty() || !self.words.is_empty()
    }

    fn write(&self, out: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let _ = write!(out, "{indent}[{} {}]", self.kind, self.id);
        if !self.title.is_empty() {
            let _ = write!(out, " {}", self.title);
        }
        match (self.created.as_str(), self.modified.as_str()) {
            ("", "") => {}
            (created, "") => _ = write!(out, " (created {created})"),
            ("", modified) => _ = write!(out, " (edited {modified})"),
            (created, modified) if created == modified => {
                let _ = write!(out, " (created {created})");
            }
            (created, modified) => {
                let _ = write!(out, " (created {created}, edited {modified})");
            }
        }
        if !self.meaning.is_empty() {
            let _ = write!(out, " (legend: {})", self.meaning);
        }
        if self.is_pinned {
            out.push_str(" (pinned)");
        }
        out.push('\n');
        for line in self.words.lines() {
            let _ = writeln!(out, "{indent}  {line}");
        }
    }
}

fn kind(item: &Item) -> &str {
    match item.kind.as_str() {
        "text" => "note",
        "pixmap" => "picture",
        "draw" => "drawing",
        other => other,
    }
}

fn name(item: &Item) -> String {
    let name = match item.kind.as_str() {
        "pixmap" if !item.text("link_title").is_empty() => item.text("link_title"),
        "pixmap" => item.text("caption"),
        "stamp" if item.text("kind") == "text" => item.text("text"),
        "stamp" => item.text("kind"),
        _ => item.text("title"),
    };
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn meaning(page: &Page, item: &Item) -> String {
    let mut colors = ["header_color", "box_color", "caption_color"]
        .into_iter()
        .filter_map(|key| item.color(key));
    let named = |color: Color| page.legend.iter().find(|entry| entry.color == color);
    let entry = colors.find_map(named);
    entry.map_or_else(String::new, |entry| entry.text.trim().to_owned())
}

/// The words of a note, the address of a link, and the stamps on it.
fn words(board: &Board, item: &Item) -> String {
    let mut words = match item.kind.as_str() {
        "text" => text_of(item).to_readable().replace('\t', " | "),
        "pixmap" if !item.text("link_title").is_empty() => item.text("caption").to_owned(),
        _ => String::new(),
    };
    let stamps: Vec<String> = board
        .held_by(item.id)
        .into_iter()
        .filter_map(|id| board.item(id))
        .filter(|held| held.kind == "stamp")
        .map(name)
        .collect();
    if !stamps.is_empty() {
        if !words.is_empty() {
            words.push('\n');
        }
        let _ = write!(words, "Stamps: {}", stamps.join(", "));
    }
    words
}

/// Everything on a page and how deep in groups it is, as one reads: from
/// the top down, then from the left.
fn in_order<'a>(board: &'a Board, page: &Page) -> Vec<(&'a Item, usize)> {
    fn add<'a>(
        board: &'a Board,
        mut ids: Vec<i64>,
        depth: usize,
        out: &mut Vec<(&'a Item, usize)>,
    ) {
        let place = |id: i64| board.to_board(id).apply(Point::default());
        ids.sort_by(|a, b| {
            let (a, b) = (place(*a), place(*b));
            a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
        });
        for id in ids {
            let Some(item) = board.item(id).filter(|item| item.kind != "stamp") else {
                continue;
            };
            out.push((item, depth));
            if is_group(board, id) {
                add(board, board.held_by(id), depth + 1, out);
            }
        }
    }
    let ids = board
        .items
        .values()
        .filter(|item| item.page == page.id && board.holder(item.id).is_none())
        .map(|item| item.id)
        .collect();
    let mut out = Vec::new();
    add(board, ids, 0, &mut out);
    out
}

/// Every element of the board that has words or a name.
pub fn told(board: &Board) -> Vec<Told> {
    let pages = board.pages.iter();
    pages
        .flat_map(|page| {
            let items = in_order(board, page).into_iter();
            items.map(move |(item, _)| Told::new(board, page, item))
        })
        .filter(Told::has_words)
        .collect()
}

/// The letters of an element that show which one is meant.
const NAME_LETTERS: usize = 60;

/// An element in one line: `[note 4] Battery`.
fn short(board: &Board, id: i64) -> String {
    let Some(item) = board.item(id) else {
        return format!("[element {id}]");
    };
    let mut words = name(item);
    if words.is_empty() {
        let own = self::words(board, item);
        let line = own.lines().find(|line| !line.trim().is_empty());
        words = line.unwrap_or("(no words)").trim().to_owned();
    }
    let mut short: String = words.chars().take(NAME_LETTERS).collect();
    if short.len() < words.len() {
        short.push('…');
    }
    format!("[{} {id}] {short}", kind(item))
}

/// A line as what it says: `[note 4] Battery -> [picture 9] Cells (arrow 12)`.
fn link(board: &Board, link: &Link) -> String {
    let end = |touch: Touch| {
        let id = touch.item();
        id.map_or_else(|| "nothing".to_owned(), |id| short(board, id))
    };
    let (sign, kind) = if link.is_arrow {
        ("->", "arrow")
    } else {
        ("--", "line")
    };
    let guess = if link.is_guess() {
        ", not fastened: a guess from what is near"
    } else {
        ""
    };
    format!(
        "{} {sign} {} ({kind} {}{guess})",
        end(link.start),
        end(link.end),
        link.line
    )
}

fn write_links<'a>(board: &Board, links: impl Iterator<Item = &'a Link>, out: &mut String) {
    let mut links = links.peekable();
    if links.peek().is_none() {
        return;
    }
    out.push_str("Connections:\n");
    for one in links {
        let _ = writeln!(out, "  {}", link(board, one));
    }
}

/// All that is written on the board, by page and group, and what its lines
/// connect. Pictures and drawings without words are named by their numbers,
/// where they are.
pub fn read(board: &Board, links: &[Link]) -> String {
    let mut out = String::new();
    for page in &board.pages {
        let _ = writeln!(out, "# {}", page.name);
        write_legend(page, &mut out);
        let mut items = in_order(board, page);
        leave_out(&mut items, links);
        write_items(board, page, &items, &mut out);
        let on_page = links.iter().filter(|link| link.page == page.id);
        write_links(board, on_page, &mut out);
        out.push('\n');
    }
    out
}

/// Lines are told by what they connect, not once more as drawings.
fn leave_out(items: &mut Vec<(&Item, usize)>, links: &[Link]) {
    let lines: HashSet<i64> = links.iter().map(|link| link.line).collect();
    items.retain(|(item, _)| !lines.contains(&item.id));
}

/// The same for one group and what is in it, and the lines from there to
/// elsewhere.
pub fn read_group(board: &Board, group: i64, links: &[Link]) -> Option<String> {
    let page = board.item(group).filter(|_| is_group(board, group))?.page;
    let page = board.pages.iter().find(|other| other.id == page)?;
    let inside: HashSet<i64> = board.with_contents(&[group]).into_iter().collect();
    let mut items = in_order(board, page);
    items.retain(|(item, _)| inside.contains(&item.id));
    let above = items.first()?.1;
    for (_, depth) in &mut items {
        *depth -= above;
    }
    leave_out(&mut items, links);
    let place = Told::new(board, page, board.item(group)?).place();
    let mut out = format!("In {place}\n");
    write_items(board, page, &items, &mut out);
    let is_inside = |touch: Touch| touch.item().is_some_and(|id| inside.contains(&id));
    let of_group = links
        .iter()
        .filter(|link| is_inside(link.start) || is_inside(link.end));
    write_links(board, of_group, &mut out);
    Some(out)
}

fn write_legend(page: &Page, out: &mut String) {
    let words = page.legend.iter().map(|entry| entry.text.trim());
    let words: Vec<&str> = words.filter(|text| !text.is_empty()).collect();
    if !words.is_empty() {
        let _ = writeln!(out, "Its colours mean: {}", words.join(", "));
    }
}

fn write_items(board: &Board, page: &Page, items: &[(&Item, usize)], out: &mut String) {
    // Those without words that follow each other share a line.
    let mut silent: Vec<i64> = Vec::new();
    for (at, (item, depth)) in items.iter().enumerate() {
        let told = Told::new(board, page, item);
        if told.has_words() || item.kind == "group" || !told.meaning.is_empty() {
            told.write(out, *depth);
            continue;
        }
        silent.push(item.id);
        let goes_on = items.get(at + 1).is_some_and(|(next, next_depth)| {
            let told = Told::new(board, page, next);
            next.kind == item.kind
                && next_depth == depth
                && !told.has_words()
                && told.meaning.is_empty()
        });
        if !goes_on {
            let indent = "  ".repeat(*depth);
            let _ = writeln!(
                out,
                "{indent}[{}] (no words)",
                numbered(&told.kind, &silent)
            );
            silent.clear();
        }
    }
}

/// `picture 4`, or `pictures 4, 7, 9`.
fn numbered(kind: &str, ids: &[i64]) -> String {
    let numbers = ids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let more = if ids.len() == 1 { "" } else { "s" };
    format!("{kind}{more} {numbers}")
}

/// How many there are of each kind: `3 notes, 12 pictures (9 without words)`.
fn counted<'a>(board: &Board, items: impl Iterator<Item = &'a Item>) -> String {
    let mut kinds: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for item in items {
        let count = kinds.entry(kind(item)).or_default();
        count.0 += 1;
        if item.kind == "pixmap" && name(item).is_empty() && words(board, item).is_empty() {
            count.1 += 1;
        }
    }
    let one = |(kind, (count, silent)): (&&str, &(usize, usize))| {
        let more = if *count == 1 { "" } else { "s" };
        let mut text = format!("{count} {kind}{more}");
        if *silent > 0 {
            let _ = write!(text, " ({silent} without words)");
        }
        text
    };
    kinds.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// A map of the board: its pages and groups, how much is in each, when it
/// was worked on, and in which months. Of the lines, those between groups.
pub fn overview(board: &Board, links: &[Link]) -> String {
    let mut out = String::new();
    for page in &board.pages {
        let items = in_order(board, page);
        let _ = writeln!(out, "# {}", page.name);
        write_legend(page, &mut out);
        if items.is_empty() {
            out.push_str("Nothing on it.\n\n");
            continue;
        }
        let all = items.iter().map(|(item, _)| *item);
        let _ = writeln!(out, "In all: {}", counted(board, all.clone()));
        let loose = all.filter(|item| board.holder(item.id).is_none() && item.kind != "group");
        let loose = counted(board, loose);
        if !loose.is_empty() {
            let _ = writeln!(out, "Not in a group: {loose}");
        }
        for (item, depth) in &items {
            if item.kind != "group" {
                continue;
            }
            Told::new(board, page, item).write(&mut out, *depth);
            let held = board.held_by(item.id);
            let held = held.iter().filter_map(|id| board.item(*id));
            let held = counted(board, held.filter(|item| item.kind != "stamp"));
            if !held.is_empty() {
                let _ = writeln!(out, "{}  has {held}", "  ".repeat(*depth));
            }
        }
        let on_page = || links.iter().filter(|link| link.page == page.id);
        let is_of_group = |touch: Touch| touch.item().is_some_and(|id| is_group(board, id));
        let of_groups = |link: &&Link| is_of_group(link.start) || is_of_group(link.end);
        write_links(board, on_page().filter(of_groups), &mut out);
        let rest = on_page().filter(|link| !of_groups(link)).count();
        if rest > 0 {
            let more = if rest == 1 { "" } else { "s" };
            let _ = writeln!(out, "{rest} connection{more} between other elements.");
        }
        out.push('\n');
    }
    let (events, undated) = timeline(board, "", "");
    let mut months: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for event in &events {
        let month = months.entry(event.when.get(..7).unwrap_or(&event.when));
        let count = month.or_default();
        if event.is_new {
            count.0 += 1;
        } else {
            count.1 += 1;
        }
    }
    out.push_str("# When it was worked on\n");
    for (month, (made, edited)) in months {
        let _ = writeln!(out, "{month}: {made} made, {edited} edited");
    }
    if undated > 0 {
        let _ = writeln!(out, "{undated} elements have no dates.");
    }
    out
}

/// What has the words. When nothing has all of them, what has some, and
/// then the second value is false. The names of the groups around count.
pub fn search(board: &Board, words: &str) -> (Vec<Told>, bool) {
    let words = folded(words);
    let words: Vec<&str> = words.split_whitespace().collect();
    if words.is_empty() {
        return (Vec::new(), true);
    }
    let mut found: Vec<(usize, Told)> = told(board)
        .into_iter()
        .filter_map(|told| {
            let own = folded(&format!("{}\n{}", told.title, told.words));
            let around = folded(&told.groups.join("\n"));
            let has = |word: &&&str| own.contains(**word) || around.contains(**word);
            // The groups only complete what is in the element itself.
            let has_own = words.iter().any(|word| own.contains(word));
            let count = words.iter().filter(has).count();
            has_own.then_some((count, told))
        })
        .collect();
    let has_all = found.iter().any(|(count, _)| *count == words.len());
    if has_all {
        found.retain(|(count, _)| *count == words.len());
    } else {
        found.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    }
    let found = found.into_iter().map(|(_, told)| told).collect();
    (found, has_all)
}

/// Something that happened to an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// As the file has it: `2026-12-22T09:30:00`.
    pub when: String,
    /// Made, and not edited.
    pub is_new: bool,
    pub told: Told,
    /// What a group has in it now.
    pub holds: String,
}

/// What was made and edited from one day to another, both included, the
/// latest first; and how many elements have no dates. Pictures without
/// words are there too.
pub fn timeline(board: &Board, from: &str, to: &str) -> (Vec<Event>, usize) {
    let mut events = Vec::new();
    let mut undated = 0;
    // `2026-12-22` comes before every hour of that day.
    let is_between =
        |when: &str| when >= from && (to.is_empty() || when < to || when.starts_with(to));
    for page in &board.pages {
        for (item, _) in in_order(board, page) {
            let told = Told::new(board, page, item);
            let (created, modified) = (told.created.clone(), told.modified.clone());
            if created.is_empty() && modified.is_empty() {
                undated += 1;
                continue;
            }
            let held = board.held_by(item.id);
            let held = held.iter().filter_map(|id| board.item(*id));
            let holds = counted(board, held.filter(|item| item.kind != "stamp"));
            let is_edited = modified != created;
            for (when, is_new) in [(created, true), (modified, false)] {
                if when.is_empty() || !is_between(&when) || !(is_new || is_edited) {
                    continue;
                }
                events.push(Event {
                    when,
                    is_new,
                    told: told.clone(),
                    holds: holds.clone(),
                });
            }
        }
    }
    events.sort_by(|a, b| b.when.cmp(&a.when));
    (events, undated)
}

/// The letters of an element that a timeline shows. The rest is on the
/// board.
const TIMELINE_LETTERS: usize = 300;

/// Events as text, day by day.
pub fn days(events: &[Event]) -> String {
    let mut out = String::new();
    let mut day = "";
    for event in events {
        let (this_day, hour) = event.when.split_once('T').unwrap_or((&event.when, ""));
        if this_day != day {
            day = this_day;
            let _ = writeln!(out, "## {day}");
        }
        let told = &event.told;
        let what = if event.is_new { "made" } else { "edited" };
        let hour = hour.get(..5).unwrap_or(hour);
        let _ = write!(out, "{hour} {what} [{} {}]", told.kind, told.id);
        if !told.title.is_empty() {
            let _ = write!(out, " {}", told.title);
        } else if told.words.is_empty() {
            out.push_str(" (no words)");
        }
        let _ = writeln!(out, " -- in {}", told.place());
        if !event.holds.is_empty() {
            let _ = writeln!(out, "  has {}", event.holds);
        }
        let mut words: String = told.words.chars().take(TIMELINE_LETTERS).collect();
        if words.len() < told.words.len() {
            words.push('…');
        }
        for line in words.lines() {
            let _ = writeln!(out, "  {line}");
        }
    }
    out
}

/// What lines connect an element with, one on each line of the text.
pub fn links_of(board: &Board, id: i64, links: &[Link]) -> String {
    let mut out = String::new();
    write_links(
        board,
        links.iter().filter(|link| link.touches(id)),
        &mut out,
    );
    out
}

/// One element in words, with its place and its dates.
pub fn element(board: &Board, id: i64) -> Option<String> {
    let item = board.item(id)?;
    let page = board.pages.iter().find(|page| page.id == item.page)?;
    let told = Told::new(board, page, item);
    let mut out = String::new();
    told.write(&mut out, 0);
    let _ = write!(out, "In {}", told.place());
    let turned = item.rotation.rem_euclid(360.0).round();
    if turned > 0.0 && turned < 360.0 {
        let _ = write!(out, ". Turned {turned} degrees on the board");
    }
    if item.flip < 0.0 {
        out.push_str(". Mirrored on the board");
    }
    Some(out)
}

/// A list of elements as text, each with its place and its connections.
pub fn list(board: &Board, told: &[Told], links: &[Link]) -> String {
    let mut out = String::new();
    for told in told {
        let _ = writeln!(out, "In {}", told.place());
        told.write(&mut out, 1);
        for line in links_of(board, told.id, links).lines() {
            let _ = writeln!(out, "    {line}");
        }
    }
    out
}
