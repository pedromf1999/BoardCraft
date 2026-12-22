use std::path::{Path, PathBuf};

use board_core::connect::{Claude, State};
use serde_json::{Value, json};

/// A home folder of this test alone, with the Claude app in it, and the
/// file where that keeps its connections.
fn home(name: &str) -> (PathBuf, PathBuf) {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&home);
    let app = if cfg!(windows) {
        "AppData/Roaming/Claude"
    } else if cfg!(target_os = "macos") {
        "Library/Application Support/Claude"
    } else {
        ".config/Claude"
    };
    let app = home.join(app);
    std::fs::create_dir_all(&app).unwrap();
    (home, app.join("claude_desktop_config.json"))
}

#[test]
fn only_our_own_connection_is_changed() {
    let (home, file) = home("connect");
    let before = json!({
        "mcpServers": { "other": { "command": "other.exe", "args": ["a"] } },
        "preferences": { "z": 1, "a": [1.5, null] },
    });
    std::fs::write(&file, format!("\u{feff}{before}")).unwrap();
    let stored = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
    let claude = Claude::in_home(&home);
    assert_eq!((claude.app(), claude.code()), (State::Off, State::Absent));

    let boards = home.join("My boards");
    claude.connect(Path::new("cli.exe"), &boards).unwrap();
    assert_eq!(claude.app(), State::On(boards.clone()));
    let mut now = stored();
    let ours = now["mcpServers"]["boardcraft"].take();
    let folder = boards.to_str().unwrap();
    let words = [
        "mcp",
        "--automation-read-root",
        folder,
        "--automation-write-root",
        folder,
    ];
    assert_eq!(ours, json!({ "command": "cli.exe", "args": words }));

    claude.disconnect().unwrap();
    assert_eq!(claude.app(), State::Off);
    assert_eq!(stored().to_string(), before.to_string());
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    let (home, file) = home("connect-broken");
    std::fs::write(&file, "{ \"mcpServers\": ").unwrap();
    let claude = Claude::in_home(&home);
    assert!(claude.connect(Path::new("cli.exe"), &home).is_err());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{ \"mcpServers\": "
    );
}

#[test]
fn without_claude_nothing_is_made() {
    let empty = Path::new(env!("CARGO_TARGET_TMPDIR")).join("connect-nobody");
    let claude = Claude::in_home(&empty);
    assert_eq!(
        (claude.app(), claude.code()),
        (State::Absent, State::Absent)
    );
    assert!(claude.connect(Path::new("cli.exe"), &empty).is_err());
    assert!(!empty.exists());
}
