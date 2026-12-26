//! What an AI app has to be told, so that it can read the boards in a folder
//! through `boardcraft-cli mcp`.
//!
//! Every app keeps its connections in its own place and way. `apps` writes
//! them there for the apps it knows. For any other that speaks the Model
//! Context Protocol, the person pastes one of the two texts made here.

pub mod apps;

use std::path::{Path, PathBuf};

use serde_json::json;

/// What the connection is called in the app.
const NAME: &str = "boardcraft";

fn arguments(folder: &str) -> [&str; 5] {
    [
        "mcp",
        "--automation-read-root",
        folder,
        "--automation-write-root",
        folder,
    ]
}

/// The connection in the shape that most apps keep in a settings file.
pub fn settings(program: &Path, folder: &Path) -> String {
    let (program, folder) = (program.to_string_lossy(), folder.to_string_lossy());
    let entry = json!({ "command": program, "args": arguments(&folder) });
    format!("{:#}", json!({ "mcpServers": { NAME: entry } }))
}

/// The connection as one command, for the apps that ask for that.
pub fn command(program: &Path, folder: &Path) -> String {
    let (program, folder) = (program.to_string_lossy(), folder.to_string_lossy());
    let words = std::iter::once(program.as_ref()).chain(arguments(&folder));
    let quoted = words.map(|word| {
        if word.contains(char::is_whitespace) {
            format!("\"{word}\"")
        } else {
            word.to_owned()
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

/// The program that the app starts to read the boards. The installed one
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
