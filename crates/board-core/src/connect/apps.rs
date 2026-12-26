//! The AI apps on this computer, and the connection in their own settings.
//!
//! This is the one place that knows other apps by name. Their settings are
//! somebody's work: what cannot be read is never written, everything else in
//! them stays, and the old file is kept beside the new one.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::{NAME, arguments};

/// A larger file than this is not somebody's settings.
const LARGEST: u64 = 64 << 20;

/// The folders where apps keep their settings.
#[derive(Clone, Debug)]
pub struct Places {
    home: PathBuf,
    config: PathBuf,
    /// Windows has one more.
    local: Option<PathBuf>,
}

impl Places {
    /// Those of whoever uses this computer.
    pub fn here() -> Option<Self> {
        if let Some(places) = Self::pretended() {
            return Some(places);
        }
        let home = std::env::home_dir().filter(|home| home.is_absolute())?;
        let folder = |name| std::env::var_os(name).map(PathBuf::from);
        let config = if cfg!(windows) {
            folder("APPDATA")?
        } else if cfg!(target_os = "macos") {
            home.join("Library/Application Support")
        } else {
            folder("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
        };
        let local = folder("LOCALAPPDATA").filter(|_| cfg!(windows));
        Some(Self {
            home,
            config,
            local,
        })
    }

    /// Tests say here where to look, and leave the real ones alone.
    pub fn pretended() -> Option<Self> {
        std::env::var_os("BOARDCRAFT_AI_HOME").map(|folder| Self::under(Path::new(&folder)))
    }

    /// Where programs keep what is only for this computer, on Windows.
    pub fn local(&self) -> Option<&Path> {
        self.local.as_deref()
    }

    pub fn under(folder: &Path) -> Self {
        Self {
            home: folder.to_owned(),
            config: folder.join("config"),
            local: Some(folder.join("local")),
        }
    }
}

/// How an app writes its connections down.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// JSON, with the connections in the object of this name.
    Json(&'static str),
    /// TOML, with a table for each connection.
    Toml,
}

/// One AI app that is on this computer.
#[derive(Clone, Debug)]
pub struct AiApp {
    pub name: &'static str,
    file: PathBuf,
    shape: Shape,
}

/// What an app was told about us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub program: PathBuf,
    pub folder: PathBuf,
}

#[derive(Debug)]
pub enum Problem {
    /// The settings are written in a way that is not understood here.
    Unreadable,
    /// There is a connection of our name that somebody made differently.
    Foreign,
    File(io::Error),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => write!(f, "the settings of the app could not be understood"),
            Self::Foreign => write!(f, "the app has another connection called {NAME}"),
            Self::File(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Problem {}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::File(error)
    }
}

/// The apps that have been used on this computer, by name.
pub fn found(places: &Places) -> Vec<AiApp> {
    let Places { home, config, .. } = places;
    let desktop = desktop_folder(places);
    // Its name, what shows that it is here, its settings, and their shape.
    let known = [
        (
            "Claude Desktop",
            desktop.clone(),
            desktop.join("claude_desktop_config.json"),
            Shape::Json("mcpServers"),
        ),
        (
            "Claude Code",
            home.join(".claude"),
            home.join(".claude.json"),
            Shape::Json("mcpServers"),
        ),
        (
            "Codex",
            home.join(".codex"),
            home.join(".codex/config.toml"),
            Shape::Toml,
        ),
        (
            "Cursor",
            home.join(".cursor"),
            home.join(".cursor/mcp.json"),
            Shape::Json("mcpServers"),
        ),
        (
            "Gemini CLI",
            home.join(".gemini"),
            home.join(".gemini/settings.json"),
            Shape::Json("mcpServers"),
        ),
        (
            "LM Studio",
            home.join(".lmstudio"),
            home.join(".lmstudio/mcp.json"),
            Shape::Json("mcpServers"),
        ),
        (
            "VS Code",
            config.join("Code/User"),
            config.join("Code/User/mcp.json"),
            Shape::Json("servers"),
        ),
    ];
    known
        .into_iter()
        .filter(|(_, sign, ..)| sign.is_dir())
        .map(|(name, _, file, shape)| AiApp { name, file, shape })
        .collect()
}

/// The first one keeps its settings in a folder that depends on how it was
/// installed on Windows: the newest way first.
fn desktop_folder(places: &Places) -> PathBuf {
    let inside = |folder: PathBuf| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
    };
    let usual = places.config.join("Claude");
    let Some(local) = &places.local else {
        return usual;
    };
    let changed = |folder: &PathBuf| {
        fs::metadata(folder)
            .and_then(|folder| folder.modified())
            .ok()
    };
    if let Some(newest) = inside(local.join("Claude-Data")).max_by_key(changed) {
        return newest;
    }
    if usual.is_dir() {
        return usual;
    }
    inside(local.join("Packages"))
        .filter(|package| {
            let name = package.file_name().unwrap_or_default();
            name.to_string_lossy().starts_with("Claude_")
        })
        .map(|package| package.join("LocalCache/Roaming/Claude"))
        .find(|folder| folder.is_dir())
        .unwrap_or(usual)
}

impl AiApp {
    /// What it was told, if it was told by us or in the same words.
    pub fn connection(&self) -> Option<Connection> {
        let text = self.read().ok()??;
        match self.shape {
            Shape::Json(list) => {
                let root = parse(&text).ok()?;
                from_json(root.get(list)?.get(NAME)?)
            }
            Shape::Toml => from_toml(&text),
        }
    }

    /// Tells the app about us, or tells it anew.
    pub fn connect(&self, to: &Connection) -> Result<(), Problem> {
        let old = self.read()?;
        let text = old.as_deref().unwrap_or_default();
        let new = match self.shape {
            Shape::Json(list) => with_ends_of(text, put_json(text, list, to)?),
            Shape::Toml => put_toml(text, to)?,
        };
        self.write(old.as_deref(), &new)
    }

    /// Takes our connection out, and leaves the rest.
    pub fn disconnect(&self) -> Result<(), Problem> {
        let Some(old) = self.read()? else {
            return Ok(());
        };
        let new = match self.shape {
            Shape::Json(list) => take_json(&old, list)?.map(|new| with_ends_of(&old, new)),
            Shape::Toml => take_toml(&old)?,
        };
        match new {
            Some(new) => self.write(Some(&old), &new),
            None => Ok(()),
        }
    }

    fn read(&self) -> Result<Option<String>, Problem> {
        match fs::metadata(&self.file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
            Ok(file) if !file.is_file() || file.len() > LARGEST => return Err(Problem::Unreadable),
            Ok(_) => {}
        }
        let bytes = fs::read(&self.file)?;
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| Problem::Unreadable)
    }

    /// Writes beside the file first, so that a power cut leaves one or the
    /// other, and keeps the old one: the very first for good, and the last.
    fn write(&self, old: Option<&str>, new: &str) -> Result<(), Problem> {
        // Some people keep their settings elsewhere, with a link to them.
        let file = if self.file.is_symlink() {
            fs::canonicalize(&self.file)?
        } else {
            self.file.clone()
        };
        let beside = |end: &str| {
            let mut name = file.file_name().unwrap_or_default().to_owned();
            name.push(end);
            file.with_file_name(name)
        };
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let next = beside(".boardcraft-new");
        if old.is_some() {
            let mut kept = beside(".before-boardcraft");
            if kept.exists() {
                kept = beside(".before-boardcraft-2");
            }
            fs::copy(&file, kept)?;
            // A copy is for the eyes of the same people as the file.
            fs::copy(&file, &next)?;
        }
        let written = fs::write(&next, new).map_err(Problem::from).and_then(|()| {
            // The app itself may have written in the meantime.
            if self.read()?.as_deref() == old {
                Ok(fs::rename(&next, &file)?)
            } else {
                Err(Problem::File(io::ErrorKind::ResourceBusy.into()))
            }
        });
        if written.is_err() {
            let _ = fs::remove_file(&next);
        }
        written
    }
}

/// How the lines of a text end.
fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// A new text with lines that end as those of the old one do.
fn with_ends_of(old: &str, new: String) -> String {
    match line_end(old) {
        "\n" => new,
        end => new.replace('\n', end),
    }
}

/// The connection behind a program and its arguments, if they are ours.
fn ours(program: &str, words: &[&str]) -> Option<Connection> {
    let program = PathBuf::from(program);
    // The path may be one of another system in a test: only the end counts.
    let end = program.to_string_lossy().to_lowercase();
    let is_ours = end.ends_with("boardcraft-cli") || end.ends_with("boardcraft-cli.exe");
    let at = words
        .iter()
        .position(|word| *word == "--automation-read-root")?;
    let folder = PathBuf::from(words.get(at + 1)?);
    is_ours.then_some(Connection { program, folder })
}

fn parse(text: &str) -> Result<Map<String, Value>, Problem> {
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(root)) => Ok(root),
        _ => Err(Problem::Unreadable),
    }
}

fn from_json(entry: &Value) -> Option<Connection> {
    let words: Option<Vec<&str>> = entry
        .get("args")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect();
    ours(entry.get("command")?.as_str()?, &words?)
}

fn write_json(root: Map<String, Value>) -> String {
    format!("{:#}\n", Value::Object(root))
}

fn put_json(text: &str, list: &str, to: &Connection) -> Result<String, Problem> {
    let mut root = parse(text)?;
    let all = root.entry(list).or_insert_with(|| json!({}));
    let all = all.as_object_mut().ok_or(Problem::Unreadable)?;
    if all
        .get(NAME)
        .is_some_and(|entry| from_json(entry).is_none())
    {
        return Err(Problem::Foreign);
    }
    let entry = all.entry(NAME).or_insert_with(|| match list {
        "servers" => json!({ "type": "stdio" }),
        _ => json!({}),
    });
    // What the person added to it, such as being switched off, stays.
    entry["command"] = to.program.to_string_lossy().into();
    entry["args"] = arguments(&to.folder.to_string_lossy()).as_slice().into();
    Ok(write_json(root))
}

fn take_json(text: &str, list: &str) -> Result<Option<String>, Problem> {
    let mut root = parse(text)?;
    let Some(all) = root.get_mut(list).and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    match all.get(NAME) {
        None => return Ok(None),
        Some(entry) if from_json(entry).is_none() => return Err(Problem::Foreign),
        Some(_) => all.shift_remove(NAME),
    };
    Ok(Some(write_json(root)))
}

/// The name in a line such as `[mcp_servers.name]`, or in one for a part of
/// it, such as `[mcp_servers.name.env]`.
fn table(line: &str) -> Option<&str> {
    let line = line.trim_start();
    line.starts_with('[').then(|| {
        let end = line.find(']').unwrap_or(line.len());
        line[1..end].trim()
    })
}

fn is_ours_table(name: &str) -> bool {
    let name = name.replace(['"', '\'', ' '], "");
    name.strip_prefix("mcp_servers.")
        .and_then(|name| name.strip_prefix(NAME))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The lines of our own table: where it starts, and where the next begins.
fn our_table(lines: &[&str]) -> Option<std::ops::Range<usize>> {
    let is_start = |line: &&str| {
        table(line).is_some_and(|name| is_ours_table(name) && name.matches('.').count() == 1)
    };
    let start = lines.iter().position(is_start)?;
    let next = lines[start + 1..]
        .iter()
        .position(|line| table(line).is_some());
    Some(start..next.map_or(lines.len(), |next| start + 1 + next))
}

/// The value of `key = value`. What is written here is JSON as well.
fn value(line: &str, key: &str) -> Option<Value> {
    let rest = line.trim_start().strip_prefix(key)?.trim_start();
    serde_json::from_str(rest.strip_prefix('=')?.trim()).ok()
}

fn from_toml(text: &str) -> Option<Connection> {
    let lines: Vec<&str> = text.lines().collect();
    let body = &lines[our_table(&lines)?];
    let get = |key| body.iter().find_map(|line| value(line, key));
    from_json(&json!({ "command": get("command")?, "args": get("args")? }))
}

/// Our own entry written as a value under `[mcp_servers]`. It cannot be
/// changed here, and a table beside it would make the file invalid.
fn has_ours_as_value(text: &str) -> bool {
    let mut is_inside = false;
    text.lines().any(|line| {
        if let Some(name) = table(line) {
            is_inside = name.trim_matches(['"', '\'']) == "mcp_servers";
            return false;
        }
        let key = line.split(['=', '.']).next().unwrap_or_default();
        is_inside && key.trim().trim_matches(['"', '\'']) == NAME
    })
}

fn put_toml(text: &str, to: &Connection) -> Result<String, Problem> {
    let command = json!(to.program.to_string_lossy());
    let command = format!("command = {command}");
    let args = json!(arguments(&to.folder.to_string_lossy()));
    let args = format!("args = {args}");
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    if let Some(at) = our_table(&lines) {
        if from_toml(text).is_none() {
            return Err(Problem::Foreign);
        }
        let mut new = String::with_capacity(text.len());
        for (number, line) in lines.iter().enumerate() {
            let ours = if !at.contains(&number) {
                None
            } else if value(line, "command").is_some() {
                Some(&command)
            } else if value(line, "args").is_some() {
                Some(&args)
            } else {
                None
            };
            match ours {
                Some(ours) => {
                    new.push_str(ours);
                    new.push_str(&line[line.trim_end_matches(['\r', '\n']).len()..]);
                }
                None => new.push_str(line),
            }
        }
        return Ok(new);
    }
    if has_ours_as_value(text) {
        return Err(Problem::Foreign);
    }
    // All connections in one value: a table cannot be added to that.
    if lines
        .iter()
        .any(|line| line.trim_start().starts_with("mcp_servers"))
    {
        return Err(Problem::Unreadable);
    }
    let before = text.trim_end();
    let end = line_end(text);
    let gap = if before.is_empty() {
        String::new()
    } else {
        end.repeat(2)
    };
    Ok(format!(
        "{before}{gap}[mcp_servers.{NAME}]{end}{command}{end}{args}{end}"
    ))
}

fn take_toml(text: &str) -> Result<Option<String>, Problem> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    if our_table(&lines).is_none() {
        return if has_ours_as_value(text) {
            Err(Problem::Foreign)
        } else {
            Ok(None)
        };
    }
    if from_toml(text).is_none() {
        return Err(Problem::Foreign);
    }
    let mut is_ours = false;
    let kept: String = lines
        .into_iter()
        .filter(|line| {
            if let Some(name) = table(line) {
                is_ours = is_ours_table(name);
            }
            !is_ours
        })
        .collect();
    let kept = kept.trim_end();
    Ok(Some(if kept.is_empty() {
        String::new()
    } else {
        format!("{kept}{}", line_end(text))
    }))
}
