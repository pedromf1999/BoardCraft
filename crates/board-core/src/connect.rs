//! What an AI app has to be told, so that it can read the boards in a folder
//! through `boardcraft-cli mcp`.
//!
//! Every app keeps its connections in its own place and way. `apps` writes
//! them there for the apps it knows. For any other that speaks the Model
//! Context Protocol, the person pastes one of the two texts made here.

pub mod apps;

use std::fs::OpenOptions;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde_json::json;

/// What the connection is called in the app.
const NAME: &str = "boardcraft";

/// The program that an AI app starts to read the boards.
pub const PROGRAM: &str = if cfg!(windows) {
    "boardcraft-cli.exe"
} else {
    "boardcraft-cli"
};

/// The folder beside a board with copies of how it was before an AI app
/// changed it.
pub const KEPT: &str = "BoardCraft backups";

/// Without this word the program changes no board.
pub const ALLOW_EDITING: &str = "--allow-editing";

/// What an app is told about us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub program: PathBuf,
    pub folder: PathBuf,
    /// Whether it may also change the boards.
    pub can_edit: bool,
}

fn arguments(to: &Connection) -> Vec<String> {
    let folder = to.folder.to_string_lossy();
    let mut words = vec![
        "mcp",
        "--automation-read-root",
        &folder,
        "--automation-write-root",
        &folder,
    ];
    words.extend(to.can_edit.then_some(ALLOW_EDITING));
    words.into_iter().map(str::to_owned).collect()
}

/// The connection in the shape that most apps keep in a settings file.
pub fn settings(to: &Connection) -> String {
    let entry = json!({ "command": to.program.to_string_lossy(), "args": arguments(to) });
    format!("{:#}", json!({ "mcpServers": { NAME: entry } }))
}

/// The connection as one command, for the apps that ask for that.
pub fn command(to: &Connection) -> String {
    let program = to.program.to_string_lossy().into_owned();
    let words = std::iter::once(program).chain(arguments(to));
    let quoted = words.map(|word| {
        if word.contains(char::is_whitespace) {
            format!("\"{word}\"")
        } else {
            word
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

fn local(name: &str) -> Option<PathBuf> {
    let base = match apps::Places::pretended() {
        Some(places) => places.local()?.to_owned(),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows))?),
    };
    // One kind of slash all the way.
    Some(base.join(name).components().collect())
}

/// Where BoardCraft keeps programs of its own on Windows, apart from the
/// folder that the installer fills.
pub fn local_folder() -> Option<PathBuf> {
    local("BoardCraft")
}

/// Where the installer puts BoardCraft on Windows.
pub fn installed_folder() -> Option<PathBuf> {
    local("Programs/BoardCraft")
}

/// The program that came with BoardCraft. The installed one before the one
/// next to this, which may be in a folder that goes away.
fn original() -> Option<PathBuf> {
    let installed = installed_folder().map(|folder| folder.join(PROGRAM));
    let beside = std::env::current_exe().ok();
    let beside = beside.map(|this| this.with_file_name(PROGRAM));
    let mut places = [installed, beside].into_iter().flatten();
    let found = places.find(|program| program.is_file())?;
    Some(found.components().collect())
}

/// The program that the app starts to read the boards. On Windows it is a
/// copy: an AI app holds it for as long as it is open, and the installer
/// could not replace the original then. `ready` makes the copy.
pub fn program() -> Option<PathBuf> {
    let original = original()?;
    Some(local_folder().map_or(original, |folder| folder.join(PROGRAM)))
}

/// The same, there and up to date.
pub fn ready() -> std::io::Result<PathBuf> {
    let missing = || std::io::Error::from(std::io::ErrorKind::NotFound);
    let original = original().ok_or_else(missing)?;
    match local_folder() {
        Some(folder) => copy_to(&original, &folder),
        None => Ok(original),
    }
}

/// Brings the copy up to date, if an AI app ever needed one.
pub fn refresh_copy() {
    let is_used = local_folder().is_some_and(|folder| folder.join(PROGRAM).is_file());
    if is_used && let Err(error) = ready() {
        eprintln!("boardcraft: the program for AI apps is still the old one: {error}");
    }
}

fn copy_to(original: &Path, folder: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    remove_old(folder);
    let copy = folder.join(PROGRAM);
    if is_same(original, &copy) {
        return Ok(copy);
    }
    // Whole before it takes the place of the other.
    let new = copy.with_extension("new");
    std::fs::copy(original, &new)?;
    let old = move_aside(&copy);
    if let Err(error) = std::fs::rename(&new, &copy) {
        if let Some(old) = old {
            let _ = std::fs::rename(old, &copy);
        }
        return Err(error);
    }
    Ok(copy)
}

fn is_same(one: &Path, other: &Path) -> bool {
    let read = |path: &Path| std::fs::File::open(path).map(std::io::BufReader::new);
    let size = |path: &Path| std::fs::metadata(path).map(|found| found.len()).ok();
    if size(one).is_none() || size(one) != size(other) {
        return false;
    }
    let (Ok(one), Ok(other)) = (read(one), read(other)) else {
        return false;
    };
    let mut pairs = one.bytes().zip(other.bytes());
    pairs.all(|pair| matches!(pair, (Ok(a), Ok(b)) if a == b))
}

/// Whether a program can be replaced: Windows does not let anyone write in
/// one that is running. Opening it only to append would be let through.
pub fn is_free(program: &Path) -> bool {
    !program.exists() || OpenOptions::new().write(true).open(program).is_ok()
}

/// Moves a program that is running out of the way, which Windows does allow.
/// It goes on running from there. Returns where it went.
pub fn move_aside(program: &Path) -> Option<PathBuf> {
    if is_free(program) {
        return None;
    }
    let mut places = (0..100).map(|at| program.with_extension(format!("old{at}")));
    let place = places.find(|place| !place.exists())?;
    std::fs::rename(program, &place).ok()?;
    Some(place)
}

/// Removes what `move_aside` left, once nothing runs from there.
pub fn remove_old(folder: &Path) {
    let stem = Path::new(PROGRAM).file_stem();
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        let ending = path.extension().and_then(|ending| ending.to_str());
        let number = ending.and_then(|ending| ending.strip_prefix("old"));
        let is_old = number.is_some_and(|number| number.parse::<u32>().is_ok());
        if is_old && path.file_stem() == stem {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn a_running_program_is_not_free() {
        assert!(!is_free(&std::env::current_exe().unwrap()));
    }

    #[test]
    fn the_copy_follows_the_original() {
        let folder = std::env::temp_dir().join("boardcraft-copy");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let original = folder.join("original");
        std::fs::write(&original, "one").unwrap();
        let place = folder.join("copies");
        let copy = copy_to(&original, &place).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"one");

        // As long, and not the same.
        std::fs::write(&original, "two").unwrap();
        std::fs::write(place.join("boardcraft-cli.old0"), "").unwrap();
        std::fs::write(place.join("boardcraft-cli.older"), "").unwrap();
        assert_eq!(copy_to(&original, &place).unwrap(), copy);
        assert_eq!(std::fs::read(&copy).unwrap(), b"two");
        // What an app was running goes, and nothing else.
        assert!(!place.join("boardcraft-cli.old0").exists());
        assert!(place.join("boardcraft-cli.older").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
