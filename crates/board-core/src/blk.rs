//! Reading and writing board files: `docs/FILE-FORMAT.md`.
//!
//! BoardCraft's `.bcraft`, Blackboard's `.blk` and BeeRef's `.bee` are the
//! same inside. Only the name tells which program a double click opens.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use std::{fmt, fs, io};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde_json::{Value, json};

use crate::board::{Board, Color, Item, LegendEntry, Page, PinsPlace};
use crate::geom::Point;

/// How the names of BoardCraft's own files end.
pub const OURS: &str = "bcraft";
/// How those of Blackboard end.
pub const BLACKBOARD: &str = "blk";
/// Every ending that a board can have.
pub const ENDINGS: [&str; 3] = [OURS, BLACKBOARD, "bee"];

pub fn has_ending(path: &Path, ending: &str) -> bool {
    path.extension()
        .is_some_and(|other| other.eq_ignore_ascii_case(ending))
}

/// Whether a file is named like a board.
pub fn is_named_board(path: &Path) -> bool {
    ENDINGS.iter().any(|ending| has_ending(path, ending))
}

/// The name a board is saved under. One without the ending of a board gets
/// ours, after whatever dots it has: "tampa v1.2" is "tampa v1.2.bcraft".
pub fn named_as_board(path: &Path) -> PathBuf {
    if is_named_board(path) {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(OURS);
    name.into()
}

/// The same board for the other program: ours for Blackboard, and any other
/// for BoardCraft.
pub fn converted_name(path: &Path) -> PathBuf {
    path.with_extension(if has_ending(path, OURS) {
        BLACKBOARD
    } else {
        OURS
    })
}

/// Makes the same board under another name. The files are the same inside,
/// so every byte is kept, also what this version does not know.
///
/// # Errors
///
/// When a file is there already, or cannot be read or written.
pub fn convert(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut target = fs::File::create_new(to)?;
    let made = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    drop(target);
    if made.is_err() {
        let _ = fs::remove_file(to);
    }
    made
}

#[derive(Debug)]
pub enum OpenError {
    /// It could be read, but it is not a board.
    NotABoard,
    /// From before pictures and settings were stored the way they are now.
    TooOld,
    /// A save was cut short, by a power cut for example. [`recover`] helps.
    CutShort,
    File(rusqlite::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotABoard => write!(f, "This file is not a board."),
            Self::TooOld => write!(
                f,
                "This board was saved by a very old version. Open it in Blackboard and save it again first."
            ),
            Self::CutShort => write!(
                f,
                "The last save of this board was cut short. Open it once in BoardCraft, which puts it right."
            ),
            Self::File(error) => write!(f, "The board could not be read: {error}"),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => Self::NotABoard,
            _ if was_cut_short(&error) => Self::CutShort,
            _ => Self::File(error),
        }
    }
}

/// A picture's name in the file, and its bytes.
type StoredPicture = (String, Arc<[u8]>);

/// What a board file looked like when it was read or saved. It tells whether
/// another program has saved over it since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileState {
    size: u64,
    modified: Option<SystemTime>,
    /// A random text, new with every save. A synchronising program that only
    /// touches the file changes the time, not this.
    mark: Option<String>,
}

impl FileState {
    pub fn read(path: &Path) -> Option<Self> {
        let details = fs::metadata(path).ok()?;
        let file = open_to_read(path).ok()?;
        Some(Self {
            size: details.len(),
            modified: details.modified().ok(),
            mark: read_meta(&file).ok()?.remove("save_mark"),
        })
    }

    /// Whether the file still has the size and time it had. This does not
    /// open it.
    pub fn looks_unchanged(&self, path: &Path) -> bool {
        fs::metadata(path)
            .is_ok_and(|now| now.len() == self.size && now.modified().ok() == self.modified)
    }

    /// Whether the file holds the same save, whatever its time says.
    pub fn is_same_save(&self, other: &Self) -> bool {
        if self.mark.is_some() || other.mark.is_some() {
            self.mark == other.mark
        } else {
            self == other
        }
    }
}

/// The small picture in a board file, of what was in view when it was saved:
/// a PNG. Nothing else of the board is read.
pub fn thumbnail(path: &Path) -> Option<Vec<u8>> {
    use base64::Engine;
    if is_only_online(&fs::metadata(path).ok()?) {
        return None;
    }
    let file = open_to_read(path).ok()?;
    let letters: String = file
        .query_row(
            "SELECT value FROM blackboard_meta WHERE key = 'thumbnail'",
            [],
            |row| row.get(0),
        )
        .ok()?;
    base64::engine::general_purpose::STANDARD
        .decode(letters)
        .ok()
}

/// Whether reading the file would first bring all of it from the internet,
/// as with OneDrive.
fn is_only_online(details: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
        details.file_attributes() & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const DATALESS: u32 = 0x4000_0000;
        details.st_flags() & DATALESS != 0
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = details;
        false
    }
}

/// What SQLite says when it may only read a file whose last change was cut
/// short: it would have to be taken back first.
fn was_cut_short(error: &rusqlite::Error) -> bool {
    const READONLY_ROLLBACK: i32 = 776;
    error
        .sqlite_error()
        .is_some_and(|error| error.extended_code.get() == READONLY_ROLLBACK)
}

/// The file beside a board that holds what a save is replacing.
fn journal_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-journal");
    name.into()
}

/// Takes back a save that was cut short, so that the board is again what it
/// was before it. Returns whether there was one.
///
/// It is tried on a copy first: a program that synchronises files can leave
/// an old journal beside a newer board, and the two do not go together.
///
/// # Errors
///
/// When the board cannot be copied or put right. It is then as it was.
pub fn recover(path: &Path) -> Result<bool, SaveError> {
    let journal = journal_of(path);
    let is_cut_short = |path: &Path| {
        let tried = open_to_read(path).and_then(|file| has_table(&file, "items"));
        tried.is_err_and(|error| was_cut_short(&error))
    };
    if !journal.exists() || !is_cut_short(path) {
        return Ok(false);
    }
    let take_back = |path: &Path| -> rusqlite::Result<bool> {
        let file = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        file.busy_timeout(std::time::Duration::from_secs(5))?;
        // Reading anything takes the save back.
        let found: String = file.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        Ok(found == "ok" && has_table(&file, "items")?)
    };
    let folder = std::env::temp_dir().join(format!(
        "boardcraft-recover-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir_all(&folder)?;
    let tried: Result<bool, SaveError> = (|| {
        let copy = folder.join("board");
        fs::copy(path, &copy)?;
        fs::copy(&journal, journal_of(&copy))?;
        Ok(take_back(&copy)?)
    })();
    let _ = fs::remove_dir_all(&folder);
    if !tried? {
        return Err(io::Error::other("what is left of the last save does not fit it").into());
    }
    take_back(path)?;
    Ok(true)
}

/// Reads a whole board into memory. The file is opened read-only and closed
/// again at once, so another program can save over it at any time.
pub fn open(path: &Path) -> Result<Board, OpenError> {
    let file = open_to_read(path)?;
    if !has_table(&file, "items")? || !has_table(&file, "sqlar")? {
        return Err(OpenError::NotABoard);
    }
    let version: i64 = file.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 2 {
        return Err(OpenError::TooOld);
    }

    let meta = read_meta(&file)?;
    let (pages, current_page) = pages_from(&meta);
    let first_page = pages[0].id;
    let page_of = read_page_of(&file)?;
    let mut pictures = read_pictures(&file)?;
    let mut items = read_items(&file)?;
    for (id, item) in &mut items {
        // A page the file does not list would hide its elements for good.
        item.page = page_of
            .get(id)
            .copied()
            .filter(|id| pages.iter().any(|page| page.id == *id))
            .unwrap_or(first_page);
        if let Some((name, bytes)) = pictures.remove(id) {
            item.picture = Some(bytes);
            item.picture_name = name;
        }
    }
    let items = items.into_iter().map(|(id, item)| (id, Arc::new(item)));
    let mut board = Board::new(items.collect(), pages, current_page);
    board.stamp_words = meta
        .get("stamp_words")
        .and_then(|text| serde_json::from_str::<Vec<Value>>(text).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .filter(|words| !words.is_empty())
        .map(str::to_owned)
        .collect();
    board.text_size = meta
        .get("text_size")
        .and_then(|size| crate::letters::valid(size.parse().ok()?));
    Ok(board)
}

fn open_to_read(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

fn has_table(file: &Connection, name: &str) -> rusqlite::Result<bool> {
    file.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| Ok(row.get::<_, i64>(0)? > 0),
    )
}

fn read_page_of(file: &Connection) -> rusqlite::Result<HashMap<i64, i64>> {
    let mut page_of = HashMap::new();
    if has_table(file, "blackboard_item_sheets")? {
        let mut rows = file.prepare("SELECT item_id, sheet_id FROM blackboard_item_sheets")?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            page_of.insert(row.get(0)?, row.get(1)?);
        }
    }
    Ok(page_of)
}

/// Each picture, by the id of its element. They are read on their own:
/// joining them with the other rows would copy them all.
fn read_pictures(file: &Connection) -> rusqlite::Result<HashMap<i64, StoredPicture>> {
    let mut rows = file.prepare("SELECT item_id, data, sz, name FROM sqlar ORDER BY rowid")?;
    let mut rows = rows.query([])?;
    let mut pictures = HashMap::new();
    while let Some(row) = rows.next()? {
        if let Some(bytes) = readable(row.get_ref(1)?, row.get(2)?) {
            pictures.insert(row.get(0)?, (row.get(3)?, Arc::from(bytes)));
        }
    }
    Ok(pictures)
}

/// The bytes of a picture. A length that differs means compressed bytes,
/// which Blackboard never writes. Such a picture shows as one that cannot be
/// read, and its row is never touched.
fn readable(data: ValueRef<'_>, length: Option<i64>) -> Option<&[u8]> {
    match data {
        ValueRef::Blob(bytes) if length.is_none_or(|length| length == bytes.len() as i64) => {
            Some(bytes)
        }
        _ => None,
    }
}

/// Every row is read, whatever its type. Asking for known types only once
/// lost the owner's groups and drawings.
fn read_items(file: &Connection) -> rusqlite::Result<BTreeMap<i64, Item>> {
    let mut rows =
        file.prepare("SELECT id, type, x, y, z, scale, rotation, flip, data FROM items")?;
    let mut rows = rows.query([])?;
    let mut items = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let item = read_item(row)?;
        items.insert(item.id, item);
    }
    Ok(items)
}

fn read_item(row: &Row<'_>) -> rusqlite::Result<Item> {
    let number = |column: usize, missing: f64| -> rusqlite::Result<f64> {
        Ok(match row.get_ref(column)? {
            ValueRef::Integer(v) => v as f64,
            ValueRef::Real(v) => v,
            _ => missing,
        })
    };
    let data = match row.get_ref(8)? {
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => serde_json::from_slice(bytes).ok(),
        _ => None,
    };
    let mut item = Item::new(&row.get::<_, String>(1)?);
    item.id = row.get(0)?;
    item.position = Point::new(number(2, 0.0)?, number(3, 0.0)?);
    item.z = number(4, 0.0)?;
    item.scale = number(5, 1.0)?;
    item.rotation = number(6, 0.0)?;
    item.flip = if number(7, 1.0)? < 0.0 { -1.0 } else { 1.0 };
    if let Some(Value::Object(map)) = data {
        item.data = map;
    }
    Ok(item)
}

fn read_meta(file: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut meta = HashMap::new();
    if has_table(file, "blackboard_meta")? {
        let mut rows = file.prepare("SELECT key, value FROM blackboard_meta")?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            if let Ok(value) = row.get_ref(1)?.as_str() {
                meta.insert(row.get(0)?, value.to_owned());
            }
        }
    }
    Ok(meta)
}

/// The keys of a page that `Page` has a place for.
const PAGE_KEYS: [&str; 5] = ["id", "name", "color", "legend", "pins_tab"];

/// The pages, first one first, and which was open. A file without any has
/// one page.
fn pages_from(meta: &HashMap<String, String>) -> (Vec<Page>, usize) {
    let parsed = |key: &str| {
        meta.get(key)
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    };
    let stored = parsed("sheets");
    let mut pages: Vec<Page> = Vec::new();
    for page in stored["sheets"].as_array().into_iter().flatten() {
        let Some(id) = page["id"].as_i64() else {
            continue;
        };
        let name = page["name"].as_str().filter(|name| !name.is_empty());
        let made_up = format!("Page {}", pages.len() + 1);
        pages.push(Page {
            color: Color::from_json(&page["color"]),
            legend: legend_from(&page["legend"]),
            pins: pins_from(&page["pins_tab"]),
            extra: page
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| !PAGE_KEYS.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            ..Page::new(id, name.unwrap_or(&made_up))
        });
    }
    if pages.is_empty() {
        pages.push(Page::new(1, "Page 1"));
    }
    // The first page's own are where they were before there were pages.
    pages[0].legend = legend_from(&parsed("legend"));
    pages[0].pins = pins_from(&parsed("pins_tab"));
    let current = stored["current"]
        .as_i64()
        .and_then(|id| pages.iter().position(|page| page.id == id))
        .unwrap_or(0);
    (pages, current)
}

fn legend_from(value: &Value) -> Vec<LegendEntry> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some(LegendEntry {
                color: Color::from_json(&entry["color"])?,
                text: entry["text"].as_str().unwrap_or("").to_owned(),
            })
        })
        .collect()
}

fn legend_json(legend: &[LegendEntry]) -> Value {
    legend
        .iter()
        .map(|entry| json!({"color": entry.color.to_json(), "text": entry.text}))
        .collect()
}

fn pins_from(value: &Value) -> PinsPlace {
    let pair = |key: &str| Some([value[key][0].as_f64()?, value[key][1].as_f64()?]);
    let usual = PinsPlace::default();
    PinsPlace {
        corner: pair("corner").unwrap_or(usual.corner),
        offset: pair("offset").unwrap_or(usual.offset),
        minimized: value["minimized"].as_bool().unwrap_or(false),
    }
}

fn pins_json(pins: &PinsPlace) -> Value {
    json!({
        "corner": pins.corner.map(|side| side as i64),
        "offset": pins.offset,
        "minimized": pins.minimized,
    })
}

#[derive(Debug)]
pub enum SaveError {
    File(rusqlite::Error),
    Disk(io::Error),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(f, "The board could not be saved: {error}"),
            Self::Disk(error) => write!(f, "The board could not be saved: {error}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl SaveError {
    fn is_broken_file(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match self {
            Self::File(error) => matches!(
                error.sqlite_error_code(),
                Some(NotADatabase | DatabaseCorrupt)
            ),
            Self::Disk(_) => false,
        }
    }
}

impl From<rusqlite::Error> for SaveError {
    fn from(error: rusqlite::Error) -> Self {
        Self::File(error)
    }
}

impl From<io::Error> for SaveError {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

/// How to save, apart from where.
#[derive(Clone, Debug, Default)]
pub struct SaveOptions {
    /// The file the board was opened from or last saved to. What it holds
    /// that this version does not know goes along to a new place.
    pub source: Option<PathBuf>,
    /// The file has someone else's changes in it, which go: every element is
    /// written anew.
    pub replace: bool,
    /// The board as it is seen, as a PNG in base64.
    pub thumbnail: Option<String>,
    /// Gives back the room of what is no longer in the file, which takes
    /// writing all of it anew.
    pub compact: bool,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS items (
    id INTEGER PRIMARY KEY,
    type TEXT NOT NULL,
    x REAL DEFAULT 0, y REAL DEFAULT 0, z REAL DEFAULT 0,
    scale REAL DEFAULT 1, rotation REAL DEFAULT 0, flip INTEGER DEFAULT 1,
    data JSON
);
CREATE TABLE IF NOT EXISTS sqlar (
    name TEXT PRIMARY KEY,
    item_id INTEGER NOT NULL UNIQUE,
    mode INT, mtime INT default current_timestamp, sz INT, data BLOB,
    FOREIGN KEY (item_id) REFERENCES items (id)
        ON DELETE CASCADE ON UPDATE NO ACTION
);
CREATE TABLE IF NOT EXISTS blackboard_meta (
    key TEXT PRIMARY KEY, value TEXT NOT NULL
);
PRAGMA application_id = 2060242126;
PRAGMA user_version = 2;
";

/// Saves a board. Only what differs from the file is written, in one
/// transaction: a power cut leaves the old board or the new one, never a
/// mixture.
pub fn save(path: &Path, board: &Board, options: &SaveOptions) -> Result<FileState, SaveError> {
    let same_file = |other: &Path| match (fs::canonicalize(path), fs::canonicalize(other)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    let source = options.source.as_deref().filter(|source| source.exists());
    let is_same = source.is_some_and(same_file);
    let saved = if is_same {
        write(path, board, options)
    } else {
        write_new(path, board, options, source)
    };
    match saved {
        // Nothing can be taken along from a file that is broken, and the
        // board in memory is whole.
        Err(error)
            if source.is_some() && error.is_broken_file() && (!is_same || options.replace) =>
        {
            write_new(path, board, options, None)?;
        }
        saved => saved?,
    }
    FileState::read(path).ok_or_else(|| io::Error::other("it cannot be read back").into())
}

/// Makes a file beside its place, starting from `source`, and then puts it
/// there whole.
fn write_new(
    path: &Path,
    board: &Board,
    options: &SaveOptions,
    source: Option<&Path>,
) -> Result<(), SaveError> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".saving");
    let beside = path.with_file_name(name);
    let made: Result<(), SaveError> = (|| {
        match source {
            Some(source) => {
                fs::copy(source, &beside)?;
                let mut permissions = fs::metadata(&beside)?.permissions();
                if permissions.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    permissions.set_readonly(false);
                    fs::set_permissions(&beside, permissions)?;
                }
            }
            None if beside.exists() => fs::remove_file(&beside)?,
            None => {}
        }
        write(&beside, board, options)?;
        Ok(fs::rename(&beside, path)?)
    })();
    if made.is_err() {
        let _ = fs::remove_file(&beside);
    }
    made
}

fn write(path: &Path, board: &Board, options: &SaveOptions) -> Result<(), SaveError> {
    let mut file = Connection::open(path)?;
    file.busy_timeout(std::time::Duration::from_secs(5))?;
    // Otherwise writing an element anew would take its picture along.
    file.pragma_update(None, "foreign_keys", false)?;
    file.execute_batch(SCHEMA)?;
    let change = file.transaction()?;
    if options.replace {
        // Pictures this version could not read stay: their bytes are nowhere
        // else.
        change.execute_batch("DELETE FROM items")?;
        let unread = |id: &i64| board.item(*id).is_some_and(|item| item.picture.is_none());
        let pictures: Vec<i64> = change
            .prepare("SELECT item_id FROM sqlar")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in pictures.iter().filter(|id| !unread(id)) {
            change.execute("DELETE FROM sqlar WHERE item_id = ?1", [id])?;
        }
    }
    write_items(&change, board)?;
    write_pictures(&change, board)?;
    write_page_of(&change, board)?;
    write_meta(&change, board, options)?;
    change.commit()?;
    if options.compact {
        // The board is saved already: a full disk only leaves it larger.
        let _ = file.execute_batch("VACUUM");
    }
    file.close().map_err(|(_, error)| error)?;
    Ok(())
}

fn write_items(file: &Connection, board: &Board) -> rusqlite::Result<()> {
    let stored = read_items(file)?;
    for id in stored.keys().filter(|id| !board.items.contains_key(id)) {
        file.execute("DELETE FROM sqlar WHERE item_id = ?1", [id])?;
        file.execute("DELETE FROM items WHERE id = ?1", [id])?;
    }
    let mut insert = file.prepare(
        "INSERT INTO items (id, type, x, y, z, scale, rotation, flip, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    let mut update = file.prepare(
        "UPDATE items SET type = ?2, x = ?3, y = ?4, z = ?5, scale = ?6, rotation = ?7,
         flip = ?8, data = ?9 WHERE id = ?1",
    )?;
    for (id, item) in &board.items {
        let statement = match stored.get(id) {
            Some(before) if same_row(before, item) => continue,
            Some(_) => &mut update,
            None => &mut insert,
        };
        statement.execute(params![
            id,
            item.kind,
            item.position.x,
            item.position.y,
            item.z,
            item.scale,
            item.rotation,
            item.flip as i64,
            serde_json::to_string(&item.data).unwrap_or_default(),
        ])?;
    }
    Ok(())
}

fn same_row(a: &Item, b: &Item) -> bool {
    a.kind == b.kind
        && a.position == b.position
        && a.z == b.z
        && a.scale == b.scale
        && a.rotation == b.rotation
        && a.flip == b.flip
        && a.data == b.data
}

/// Writes the pictures that differ from those in the file. An id says little:
/// two computers that each add a picture to the same board give both the
/// same one.
fn write_pictures(file: &Connection, board: &Board) -> rusqlite::Result<()> {
    let mut stored = HashSet::new();
    let mut others = Vec::new();
    {
        let mut rows = file.prepare("SELECT item_id, sz, data FROM sqlar")?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            // What `read_pictures` cannot read is nowhere else: it stays.
            let bytes = readable(row.get_ref(2)?, row.get(1)?);
            let is_other = bytes.is_some()
                && board
                    .item(id)
                    .is_some_and(|item| item.picture.as_deref() != bytes);
            if is_other {
                others.push(id);
            } else {
                stored.insert(id);
            }
        }
    }
    for id in others {
        file.execute("DELETE FROM sqlar WHERE item_id = ?1", [id])?;
    }
    let mut insert = file.prepare(
        "INSERT INTO sqlar (name, item_id, mode, sz, data) VALUES (?1, ?2, 420, ?3, ?4)",
    )?;
    for (id, item) in &board.items {
        let Some(bytes) = item.picture.as_ref().filter(|_| !stored.contains(id)) else {
            continue;
        };
        let name = picture_name(*id, &item.picture_name, bytes);
        insert.execute(params![name, id, bytes.len() as i64, &bytes[..]])?;
    }
    Ok(())
}

/// `0012-original.png`, or `0012.png` when it came from nowhere.
fn picture_name(id: i64, original: &str, bytes: &[u8]) -> String {
    let start = format!("{id:04}");
    if original.starts_with(&format!("{start}.")) || original.starts_with(&format!("{start}-")) {
        return original.to_owned();
    }
    let ending = crate::picture::file_ending(bytes);
    let stem = Path::new(original)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem.is_empty() {
        format!("{start}.{ending}")
    } else {
        format!("{start}-{stem}.{ending}")
    }
}

fn write_page_of(file: &Connection, board: &Board) -> rusqlite::Result<()> {
    let first = board.pages[0].id;
    let wanted: HashMap<i64, i64> = board
        .items
        .iter()
        .filter(|(_, item)| item.page != first)
        .map(|(id, item)| (*id, item.page))
        .collect();
    let stored = read_page_of(file)?;
    if wanted == stored {
        return Ok(());
    }
    file.execute_batch(
        "CREATE TABLE IF NOT EXISTS blackboard_item_sheets (
             item_id INTEGER PRIMARY KEY, sheet_id INTEGER NOT NULL
         );",
    )?;
    for id in stored.keys().filter(|id| !wanted.contains_key(id)) {
        file.execute(
            "DELETE FROM blackboard_item_sheets WHERE item_id = ?1",
            [id],
        )?;
    }
    for (id, page) in wanted
        .iter()
        .filter(|(id, page)| stored.get(id) != Some(page))
    {
        file.execute(
            "INSERT OR REPLACE INTO blackboard_item_sheets VALUES (?1, ?2)",
            [id, page],
        )?;
    }
    Ok(())
}

/// Whether two texts are the same, or the same JSON written another way.
fn says_the_same(a: &str, b: &str) -> bool {
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            // 48 and 48.0 are different to `serde_json`.
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
            }
            _ => a == b,
        }
    }
    let parsed = |text: &str| serde_json::from_str::<Value>(text).ok();
    a == b
        || match (parsed(a), parsed(b)) {
            (Some(a), Some(b)) => same(&a, &b),
            _ => false,
        }
}

fn write_meta(file: &Connection, board: &Board, options: &SaveOptions) -> rusqlite::Result<()> {
    let stored = read_meta(file)?;
    let store = |key: &str, value: Option<String>| -> rusqlite::Result<()> {
        match value {
            Some(value)
                if stored
                    .get(key)
                    .is_some_and(|old| says_the_same(old, &value)) => {}
            Some(value) => {
                file.execute(
                    "INSERT OR REPLACE INTO blackboard_meta (key, value) VALUES (?1, ?2)",
                    [key, &value],
                )?;
            }
            None => {
                file.execute("DELETE FROM blackboard_meta WHERE key = ?1", [key])?;
            }
        }
        Ok(())
    };
    let first = &board.pages[0];
    // What says the same as the file is left as it is there.
    let (stored_pages, _) = pages_from(&stored);
    if stored_pages[0].legend != first.legend || !stored.contains_key("legend") {
        store("legend", Some(legend_json(&first.legend).to_string()))?;
    }
    if stored_pages[0].pins != first.pins || !stored.contains_key("pins_tab") {
        store("pins_tab", Some(pins_json(&first.pins).to_string()))?;
    }
    let plain = board.pages.len() == 1
        && first.name == "Page 1"
        && first.color.is_none()
        && first.extra.is_empty();
    let pages = (!plain).then(|| {
        let pages: Vec<Value> = board
            .pages
            .iter()
            .enumerate()
            .map(|(at, page)| {
                let mut entry = json!({
                    "id": page.id,
                    "name": page.name,
                    "color": page.color.map(Color::to_json),
                });
                if at > 0 {
                    entry["legend"] = legend_json(&page.legend);
                    entry["pins_tab"] = pins_json(&page.pins);
                }
                for (key, value) in &page.extra {
                    entry[key] = value.clone();
                }
                entry
            })
            .collect();
        json!({"current": board.pages[board.current_page].id, "sheets": pages}).to_string()
    });
    store("sheets", pages)?;
    let words = &board.stamp_words;
    store(
        "stamp_words",
        (!words.is_empty()).then(|| json!(words).to_string()),
    )?;
    store("text_size", board.text_size.map(|size| size.to_string()))?;
    if options.thumbnail.is_some() {
        store("thumbnail", options.thumbnail.clone())?;
    }
    let mark: String = file.query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))?;
    store("save_mark", Some(mark))?;
    // `saved_by_version` is Blackboard's own: it compares it with its version.
    let app = format!("{} {}", crate::APP_NAME, crate::VERSION);
    store("saved_by_app", Some(app))
}

/// Letters that nobody can guess.
pub(crate) fn random_word() -> rusqlite::Result<String> {
    Connection::open_in_memory()?
        .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
}

/// The time here and now, the way boards keep it: `2026-12-04T09:30:00`.
pub fn local_time() -> String {
    // SQLite knows the time zone, which Rust's own library does not.
    Connection::open_in_memory()
        .and_then(|file| {
            file.query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')",
                [],
                |row| row.get(0),
            )
            .optional()
        })
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Rewrites the file without the room that deleted pictures left behind.
pub fn compact(path: &Path) -> Result<FileState, SaveError> {
    let file = Connection::open(path)?;
    file.execute_batch("VACUUM")?;
    file.close().map_err(|(_, error)| error)?;
    FileState::read(path).ok_or_else(|| io::Error::other("it cannot be read back").into())
}
