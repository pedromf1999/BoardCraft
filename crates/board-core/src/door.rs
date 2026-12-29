//! How other programs on this computer reach a board that is open in a
//! window: they see it as it is there, saved or not, and what they change
//! shows there and is not in the file until the person saves.
//!
//! The window listens on this computer only. Where, and the word that has to
//! be said first, are in the name of a file among the settings, which only
//! the person who is logged in can see. The window keeps that file locked:
//! the system lets go of it when the window ends, however that happens, so
//! one that is left behind does not count.

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{Map, Value, json};

use crate::blk::random_word;
use crate::board::{Board, Color, Item, LegendEntry, Page};
use crate::changes::Pictures;
use crate::geom::Point;

/// In the data of a picture that shows a whole sketch.
pub const OF_SKETCH: &str = "of_sketch";

/// How long the window may take for an answer. It waits a while itself, for
/// the person to finish what they are doing.
const PATIENCE: Duration = Duration::from_secs(30);
/// The most that the pictures of a list of changes may weigh together.
const MOST_PICTURES: usize = 80_000_000;
/// No list of changes is as long as this: as text its pictures are a third
/// larger.
const MOST_BYTES: u64 = 112 << 20;

/// Where the settings of whoever uses this computer are kept: the usual
/// folder of each system.
pub fn settings_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("BOARDCRAFT_SETTINGS") {
        return Some(PathBuf::from(folder));
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".config")))
    };
    base.map(|base| base.join("BoardCraft"))
}

/// What another program wants of a window.
#[derive(Debug)]
pub enum Wanted {
    /// Whether something is not saved.
    State,
    /// The board as it is.
    Board,
    Changes(Vec<Value>, Pictures),
}

pub enum Answer {
    IsUnsaved(bool),
    Board(Box<Board>),
    Done(Vec<String>),
    /// Why it cannot be done.
    No(String),
}

pub struct Request {
    pub wanted: Wanted,
    pub since: Instant,
    reply: Sender<Answer>,
}

impl Request {
    pub fn answer(self, answer: Answer) {
        // Nobody may be waiting any more.
        let _ = self.reply.send(answer);
    }
}

/// The side of the window.
pub struct Door {
    port: u16,
    word: String,
    folder: PathBuf,
    requests: Receiver<Request>,
    /// The board that is open, and the file that tells of it.
    sign: Option<(PathBuf, Option<Sign>)>,
}

struct Sign {
    /// Closed before the file is removed.
    file: Option<File>,
    path: PathBuf,
}

impl Drop for Sign {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

impl Door {
    /// `wake` is called from another thread when somebody asks something.
    ///
    /// # Errors
    ///
    /// When the system does not let it listen.
    pub fn new(folder: &Path, wake: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let word = random_word().map_err(io::Error::other)?;
        let (sender, requests) = channel();
        let (expected, wake) = (word.clone(), Arc::new(wake));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (sender, wake) = (sender.clone(), wake.clone());
                let expected = expected.clone();
                // One that says nothing keeps nobody else waiting.
                thread::spawn(move || hear(stream, &expected, &sender, &*wake));
            }
        });
        let folder = folder.join("open");
        clean(&folder);
        Ok(Self {
            port,
            word,
            folder,
            requests,
            sign: None,
        })
    }

    /// Tells which board is open here.
    pub fn show(&mut self, board: Option<&Path>) {
        if board == self.sign.as_ref().map(|(path, _)| path.as_path()) {
            return;
        }
        self.sign = board.map(|board| (board.to_owned(), self.put_sign(board)));
    }

    fn put_sign(&self, board: &Path) -> Option<Sign> {
        make_private(&self.folder).ok()?;
        let name = format!("{}-{}-{}", number_of(board)?, self.port, self.word);
        let path = self.folder.join(name);
        let file = File::create(&path).ok()?;
        file.try_lock().ok()?;
        Some(Sign {
            file: Some(file),
            path,
        })
    }

    pub fn next(&self) -> Option<Request> {
        self.requests.try_recv().ok()
    }
}

/// A folder that nobody else on this computer can look into.
fn make_private(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Whether the window that made this file is still there.
fn is_held(sign: &Path) -> bool {
    // Only to read: an AI app that Windows keeps apart would get a copy of
    // its own to write in, which nobody holds.
    File::open(sign).is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

/// Takes away what windows left behind that ended without closing.
fn clean(folder: &Path) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        if !is_held(&file.path()) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Reads one request, lets the window answer it and passes that on.
fn hear(stream: TcpStream, word: &str, sender: &Sender<Request>, wake: &dyn Fn()) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(PATIENCE));
    let mut line = String::new();
    let read = BufReader::new((&stream).take(MOST_BYTES)).read_line(&mut line);
    let Ok(asked) = serde_json::from_str::<Value>(&line) else {
        return;
    };
    if read.is_err() || asked["word"].as_str() != Some(word) {
        return;
    }
    let wanted = match asked["do"].as_str() {
        Some("state") => Wanted::State,
        Some("board") => Wanted::Board,
        Some("change") => Wanted::Changes(
            asked["changes"].as_array().cloned().unwrap_or_default(),
            pictures_from(&asked["pictures"]),
        ),
        _ => return,
    };
    let (reply, answers) = channel();
    let request = Request {
        wanted,
        since: Instant::now(),
        reply,
    };
    if sender.send(request).is_err() {
        return;
    }
    wake();
    let answer = match answers.recv_timeout(PATIENCE) {
        Ok(Answer::IsUnsaved(is_unsaved)) => json!({ "is_unsaved": is_unsaved }),
        Ok(Answer::Board(board)) => json!({ "board": to_json(&board) }),
        Ok(Answer::Done(done)) => json!({ "done": done }),
        Ok(Answer::No(problem)) => json!({ "no": problem }),
        Err(_) => return,
    };
    let _ = writeln!(&stream, "{answer}");
}

fn pictures_from(value: &Value) -> Pictures {
    let named = value.as_object().into_iter().flatten();
    let read = named.filter_map(|(name, file)| {
        let bytes = base64::engine::general_purpose::STANDARD.decode(file.as_str()?);
        Some((name.clone(), Arc::from(bytes.ok()?)))
    });
    read.collect()
}

/// The same for every way to write the path of a board.
fn number_of(board: &Path) -> Option<String> {
    let whole = fs::canonicalize(board).ok()?;
    let whole = whole.to_string_lossy();
    let whole = if cfg!(windows) {
        whole.to_lowercase()
    } else {
        whole.into_owned()
    };
    // FNV-1a: the window and the command line may be of different versions,
    // and have to come to the same number.
    let number = whole
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |number, byte| {
            (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    Some(format!("{number:016x}"))
}

/// A window that has a board open, seen from another program.
pub struct Window {
    port: u16,
    word: String,
}

/// The windows that have this board open.
pub fn windows_with(settings: &Path, board: &Path) -> Vec<Window> {
    let Some(number) = number_of(board) else {
        return Vec::new();
    };
    let signs = fs::read_dir(settings.join("open")).into_iter().flatten();
    signs
        .flatten()
        .filter_map(|sign| {
            let name = sign.file_name().into_string().ok()?;
            let (port, word) = name.strip_prefix(&number)?[1..].split_once('-')?;
            let window = Window {
                port: port.parse().ok()?,
                word: word.to_owned(),
            };
            is_held(&sign.path()).then_some(window)
        })
        .collect()
}

impl Window {
    fn ask(&self, what: &str, more: Value) -> io::Result<Value> {
        let place = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut stream = TcpStream::connect_timeout(&place, Duration::from_secs(5))?;
        stream.set_read_timeout(Some(PATIENCE + Duration::from_secs(5)))?;
        let mut asked = json!({ "word": self.word, "do": what });
        if let (Value::Object(asked), Value::Object(more)) = (&mut asked, more) {
            asked.extend(more);
        }
        writeln!(stream, "{asked}")?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line)?;
        serde_json::from_str(&line)
            .map_err(|_| io::Error::other("the window of the board does not answer"))
    }

    /// # Errors
    ///
    /// When the window does not answer.
    pub fn is_unsaved(&self) -> io::Result<bool> {
        Ok(self.ask("state", Value::Null)?["is_unsaved"] == true)
    }

    /// The board as it is in the window. `saved` is what is in its file,
    /// where the pictures are taken from: one that is not there yet has
    /// none.
    ///
    /// # Errors
    ///
    /// When the window does not answer.
    pub fn board(&self, saved: &Board) -> io::Result<Board> {
        let answer = self.ask("board", Value::Null)?;
        from_json(&answer["board"], saved)
            .ok_or_else(|| io::Error::other("the window of the board answers something else"))
    }

    /// Makes the changes in the window and says what was done, or why
    /// nothing was.
    ///
    /// # Errors
    ///
    /// When the window does not answer.
    pub fn change(
        &self,
        changes: &[Value],
        pictures: &Pictures,
    ) -> io::Result<Result<Vec<String>, String>> {
        let weight: usize = pictures.values().map(|bytes| bytes.len()).sum();
        if weight > MOST_PICTURES {
            return Ok(Err(
                "the pictures are too large together: add fewer at once".to_owned(),
            ));
        }
        let pictures: Map<String, Value> = pictures
            .iter()
            .map(|(name, bytes)| {
                let file = base64::engine::general_purpose::STANDARD.encode(bytes);
                (name.clone(), file.into())
            })
            .collect();
        let answer = self.ask(
            "change",
            json!({ "changes": changes, "pictures": pictures }),
        )?;
        if let Some(problem) = answer["no"].as_str() {
            return Ok(Err(problem.to_owned()));
        }
        let done = answer["done"].as_array().into_iter().flatten();
        Ok(Ok(done
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()))
    }
}

/// What has to be known to read a board, without the pictures themselves.
fn to_json(board: &Board) -> Value {
    let pages: Vec<Value> = board
        .pages
        .iter()
        .map(|page| {
            let legend = page.legend.iter();
            let legend: Vec<Value> = legend
                .map(|entry| json!([entry.color.to_json(), entry.text]))
                .collect();
            json!({ "id": page.id, "name": page.name, "legend": legend })
        })
        .collect();
    let items: Vec<Value> = board
        .items
        .values()
        .map(|item| {
            json!({
                "id": item.id,
                "kind": item.kind,
                "place": [item.position.x, item.position.y, item.z, item.scale, item.rotation, item.flip],
                "page": item.page,
                "data": item.data,
                "picture": item.picture.as_ref().map(|bytes| bytes.len()),
                "picture_name": item.picture_name,
                "file": is_made_now(item).then(|| {
                    let bytes = item.picture.as_deref().unwrap_or_default();
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                }),
            })
        })
        .collect();
    json!({
        "pages": pages,
        "current": board.current_page,
        "text_size": board.text_size,
        "items": items,
    })
}

/// A picture that is in no file: that of a whole sketch.
fn is_made_now(item: &Item) -> bool {
    item.data.get(OF_SKETCH) == Some(&Value::Bool(true))
}

fn from_json(value: &Value, saved: &Board) -> Option<Board> {
    let mut pages = Vec::new();
    for page in value["pages"].as_array()? {
        let mut made = Page::new(page["id"].as_i64()?, page["name"].as_str()?);
        for entry in page["legend"].as_array()? {
            made.legend.push(LegendEntry {
                color: Color::from_json(&entry[0])?,
                text: entry[1].as_str()?.to_owned(),
            });
        }
        pages.push(made);
    }
    let mut items = BTreeMap::new();
    for stored in value["items"].as_array()? {
        let place: Option<Vec<f64>> = stored["place"]
            .as_array()?
            .iter()
            .map(Value::as_f64)
            .collect();
        let &[x, y, z, scale, rotation, flip] = &place?[..] else {
            return None;
        };
        let id = stored["id"].as_i64()?;
        let data: &Map<String, Value> = stored["data"].as_object()?;
        let length = stored["picture"].as_u64();
        // One that was changed since it was saved is of another length.
        let picture = saved
            .item(id)
            .and_then(|item| item.picture.clone())
            .filter(|bytes| Some(bytes.len() as u64) == length);
        let own = stored["file"].as_str().and_then(|file| {
            let bytes = base64::engine::general_purpose::STANDARD.decode(file);
            Some(Arc::from(bytes.ok()?))
        });
        let picture = own.or(picture);
        let item = Item {
            id,
            position: Point::new(x, y),
            z,
            scale,
            rotation,
            flip,
            data: data.clone(),
            picture,
            picture_name: stored["picture_name"].as_str()?.to_owned(),
            page: stored["page"].as_i64()?,
            ..Item::new(stored["kind"].as_str()?)
        };
        items.insert(id, Arc::new(item));
    }
    if pages.is_empty() {
        return None;
    }
    let current = value["current"].as_u64()? as usize;
    let mut board = Board::new(items, pages, current);
    board.text_size = value["text_size"].as_f64();
    Some(board)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("boardcraft-door-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_window_is_found_and_answers_while_it_is_there() {
        let folder = folder("found");
        let (one, other) = (folder.join("one.bcraft"), folder.join("other.bcraft"));
        fs::write(&one, "").unwrap();
        fs::write(&other, "").unwrap();
        let (wake, woken) = channel();
        let mut door = Door::new(&folder, move || wake.send(()).unwrap()).unwrap();
        assert!(windows_with(&folder, &one).is_empty());
        door.show(Some(&one));
        assert!(windows_with(&folder, &other).is_empty());

        let mut item = Item::new("text");
        (item.id, item.page, item.scale) = (7, 1, 2.5);
        item.set("text", Some("olá\nmundo".into()));
        let mut picture = Item::new("pixmap");
        (picture.id, picture.page) = (8, 1);
        picture.picture = Some(Arc::from(&b"bytes"[..]));
        let items = [(7, Arc::new(item)), (8, Arc::new(picture))].into();
        let board = Board::new(items, vec![Page::new(1, "Page 1")], 0);

        let asking = thread::spawn({
            let (folder, saved) = (folder.clone(), board.clone());
            let sent = Pictures::from([("a b".to_owned(), Arc::from(&b"\0file"[..]))]);
            move || {
                let window = windows_with(&folder, &folder.join("./one.bcraft")).pop();
                let window = window.unwrap();
                // Who does not know the word hears nothing.
                let stranger = Window {
                    port: window.port,
                    word: "guess".to_owned(),
                };
                assert!(stranger.is_unsaved().is_err());
                let is_unsaved = window.is_unsaved().unwrap();
                let read = window.board(&saved).unwrap();
                (
                    is_unsaved,
                    read,
                    window.change(&[json!({ "do": "x" })], &sent).unwrap(),
                )
            }
        });
        for _ in 0..3 {
            woken.recv_timeout(Duration::from_secs(20)).unwrap();
            let request = door.next().unwrap();
            let answer = match &request.wanted {
                Wanted::State => Answer::IsUnsaved(true),
                Wanted::Board => Answer::Board(Box::new(board.clone())),
                Wanted::Changes(changes, pictures) => {
                    assert_eq!(pictures["a b"].as_ref(), b"\0file");
                    Answer::No(changes[0]["do"].to_string())
                }
            };
            request.answer(answer);
        }
        let (is_unsaved, read, changed) = asking.join().unwrap();
        assert!(is_unsaved);
        assert_eq!(read.items, board.items);
        assert_eq!(changed, Err("\"x\"".to_owned()));

        door.show(None);
        assert!(windows_with(&folder, &one).is_empty());
        // Left behind when the power went.
        let left = folder
            .join("open")
            .join(format!("{}-9-word", number_of(&one).unwrap()));
        fs::write(&left, "").unwrap();
        assert!(windows_with(&folder, &one).is_empty());
        let _next = Door::new(&folder, || ()).unwrap();
        assert!(!left.exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
