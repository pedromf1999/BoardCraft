//! Tells Claude on this computer where the boards are, so that it can read
//! them through `boardcraft-cli mcp`.
//!
//! The Claude app keeps such connections in a file, where only ours is
//! touched. Claude Code rewrites its own file all the time, so there its
//! own program is asked to make the change.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Map, Value, json};

/// What the connection is called in Claude.
const NAME: &str = "boardcraft";
const APP_FILE: &str = "claude_desktop_config.json";
const READ: &str = "--automation-read-root";
const WRITE: &str = "--automation-write-root";

/// Claude, as it is on this computer.
#[derive(Clone, Debug, Default)]
pub struct Claude {
    /// The file with the connections of the Claude app. There can be more
    /// than one app.
    app_files: Vec<PathBuf>,
    code_file: PathBuf,
    code_program: Option<PathBuf>,
}

/// Whether one of Claude's programs reads the boards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// It is not on this computer.
    Absent,
    Off,
    /// It reads the boards in this folder.
    On(PathBuf),
}

impl Claude {
    pub fn here() -> Self {
        let home = std::env::home_dir().unwrap_or_default();
        let mut claude = Self::in_home(&home);
        let names: &[&str] = if cfg!(windows) {
            &["claude.exe", "claude.cmd"]
        } else {
            &["claude"]
        };
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut folders = std::env::split_paths(&path);
        let on_path = folders.find_map(|folder| {
            names
                .iter()
                .map(|name| folder.join(name))
                .find(|p| p.is_file())
        });
        claude.code_program = claude.code_program.or(on_path);
        claude
    }

    /// Only what is in the usual places of one home folder.
    pub fn in_home(home: &Path) -> Self {
        let mut folders = Vec::new();
        if cfg!(windows) {
            folders.push(home.join("AppData/Roaming/Claude"));
            // Some versions from the Microsoft Store keep it here.
            let store = std::fs::read_dir(home.join("AppData/Local/Claude-Data"));
            folders.extend(
                store
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path()),
            );
        } else if cfg!(target_os = "macos") {
            folders.push(home.join("Library/Application Support/Claude"));
        } else {
            folders.push(home.join(".config/Claude"));
        }
        folders.retain(|folder| folder.is_dir());
        let program = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        let program = home.join(".local/bin").join(program);
        Self {
            app_files: folders.iter().map(|folder| folder.join(APP_FILE)).collect(),
            code_file: home.join(".claude.json"),
            code_program: program.is_file().then_some(program),
        }
    }

    pub fn app(&self) -> State {
        if self.app_files.is_empty() {
            return State::Absent;
        }
        let mut folders = self.app_files.iter().filter_map(|file| folder_in(file));
        folders.next().map_or(State::Off, State::On)
    }

    pub fn code(&self) -> State {
        if self.code_program.is_none() {
            return State::Absent;
        }
        folder_in(&self.code_file).map_or(State::Off, State::On)
    }

    /// Lets every Claude on this computer read the boards in a folder.
    pub fn connect(&self, program: &Path, folder: &Path) -> Result<(), String> {
        if self.app_files.is_empty() && self.code_program.is_none() {
            return Err("Claude is not on this computer.".to_owned());
        }
        let folder = std::path::absolute(folder).map_err(|error| error.to_string())?;
        let words = |path: &Path| -> Result<String, String> {
            let text = path.to_str().map(str::to_owned);
            text.ok_or_else(|| format!("{} has letters that cannot be used", path.display()))
        };
        let (program, folder) = (words(program)?, words(&folder)?);
        let arguments = ["mcp", READ, &folder, WRITE, &folder];
        let entry = json!({ "command": program, "args": arguments });
        for file in &self.app_files {
            change(file, Some(&entry))?;
        }
        if let Some(claude) = &self.code_program {
            self.forget_in_code(claude)?;
            let mut all = vec!["mcp", "add", "--scope", "user", NAME, "--", &program];
            all.extend(arguments);
            run(claude, &all)?;
        }
        Ok(())
    }

    pub fn disconnect(&self) -> Result<(), String> {
        for file in &self.app_files {
            change(file, None)?;
        }
        match &self.code_program {
            Some(claude) => self.forget_in_code(claude),
            None => Ok(()),
        }
    }

    fn forget_in_code(&self, claude: &Path) -> Result<(), String> {
        if connections(&self.code_file).is_some_and(|all| all.contains_key(NAME)) {
            run(claude, &["mcp", "remove", "--scope", "user", NAME])?;
        }
        Ok(())
    }
}

/// The program that Claude starts to read the boards. The installed one
/// before the one next to this, which may be in a folder that goes away.
pub fn program() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "boardcraft-cli.exe"
    } else {
        "boardcraft-cli"
    };
    let installed = std::env::var_os("LOCALAPPDATA")
        .filter(|_| cfg!(windows))
        .map(|folder| PathBuf::from(folder).join("Programs/BoardCraft").join(name));
    let beside = std::env::current_exe()
        .ok()
        .map(|this| this.with_file_name(name));
    let mut places = [installed, beside].into_iter().flatten();
    let found = places.find(|program| program.is_file())?;
    // One kind of slash all the way.
    Some(found.components().collect())
}

fn read(file: &Path) -> Result<Map<String, Value>, String> {
    let bytes = match std::fs::read(file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        read => read.map_err(|error| format!("{}: {error}", file.display()))?,
    };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    if text.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    serde_json::from_slice(text).map_err(|error| {
        format!(
            "{} cannot be read, so it stays as it is: {error}",
            file.display()
        )
    })
}

fn connections(file: &Path) -> Option<Map<String, Value>> {
    match read(file).ok()?.shift_remove("mcpServers") {
        Some(Value::Object(all)) => Some(all),
        _ => None,
    }
}

/// The folder that our connection in this file gives.
fn folder_in(file: &Path) -> Option<PathBuf> {
    let all = connections(file)?;
    let arguments = all.get(NAME)?.get("args")?.as_array()?;
    let at = arguments.iter().position(|word| word == READ)?;
    Some(PathBuf::from(arguments.get(at + 1)?.as_str()?))
}

/// Puts our connection in the file, or takes it out, and leaves the rest.
fn change(file: &Path, entry: Option<&Value>) -> Result<(), String> {
    let mut all = read(file)?;
    let before = all.clone();
    match entry {
        Some(entry) => {
            let servers = all.entry("mcpServers").or_insert_with(|| json!({}));
            let servers = servers.as_object_mut().ok_or_else(|| {
                format!(
                    "{} is not as expected, so it stays as it is",
                    file.display()
                )
            })?;
            servers.insert(NAME.to_owned(), entry.clone());
        }
        None => {
            if let Some(Value::Object(servers)) = all.get_mut("mcpServers") {
                servers.shift_remove(NAME);
            }
        }
    }
    if all == before {
        return Ok(());
    }
    let text = serde_json::to_vec_pretty(&all).map_err(|error| error.to_string())?;
    // Next to the old one first, so that a power cut leaves one or the other.
    let new = file.with_extension("boardcraft-new");
    std::fs::write(&new, text)
        .and_then(|()| std::fs::rename(&new, file))
        .map_err(|error| format!("{}: {error}", file.display()))
}

fn run(program: &Path, words: &[&str]) -> Result<(), String> {
    let mut command = Command::new(program);
    command.args(words).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// No black window for a moment.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    if output.status.success() {
        return Ok(());
    }
    let said = [output.stderr, output.stdout].map(|text| {
        let text = String::from_utf8_lossy(&text);
        text.trim().to_owned()
    });
    let said = said.into_iter().find(|text| !text.is_empty());
    Err(format!("Claude Code said: {}", said.unwrap_or_default()))
}
