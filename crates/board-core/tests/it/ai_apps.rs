//! The connection in the settings of AI apps, in folders made for the test.

use std::fs;
use std::path::{Path, PathBuf};

use board_core::connect::apps::{AiApp, Connection, Places, Problem, found};
use serde_json::{Value, json};

/// Where all known apps seem to be.
fn home(name: &str) -> PathBuf {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ai-{name}"));
    let _ = fs::remove_dir_all(&home);
    for folder in [
        "config/Claude",
        "config/Code/User",
        ".claude",
        ".codex",
        ".cursor",
        ".gemini",
        ".lmstudio",
    ] {
        fs::create_dir_all(home.join(folder)).unwrap();
    }
    home
}

fn app(home: &Path, name: &str) -> AiApp {
    let mut apps = found(&Places::under(home)).into_iter();
    apps.find(|app| app.name == name).unwrap()
}

fn to(folder: &str) -> Connection {
    Connection {
        program: PathBuf::from(r"C:\My Apps\boardcraft-cli.exe"),
        folder: PathBuf::from(folder),
        can_edit: false,
    }
}

fn json_in(file: PathBuf) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn every_app_can_be_connected_moved_and_left() {
    let home = home("all");
    let apps = found(&Places::under(&home));
    assert_eq!(apps.len(), 7);
    for app in apps {
        assert_eq!(app.connection(), None, "{}", app.name);
        for folder in [r"C:\Boards", r#"C:\Outros "ç" quadros"#] {
            app.connect(&to(folder)).unwrap();
            assert_eq!(app.connection(), Some(to(folder)), "{}", app.name);
        }
        app.disconnect().unwrap();
        app.disconnect().unwrap();
        assert_eq!(app.connection(), None, "{}", app.name);
    }
}

#[test]
fn only_apps_that_are_here_are_found() {
    let home = home("few");
    fs::remove_dir_all(home.join(".cursor")).unwrap();
    let names: Vec<_> = found(&Places::under(&home))
        .iter()
        .map(|app| app.name)
        .collect();
    assert_eq!(names.len(), 6);
    assert!(!names.contains(&"Cursor"));
    assert!(found(&Places::under(&home.join("nothing"))).is_empty());
}

#[test]
fn everything_else_in_the_settings_stays() {
    let home = home("rest");
    let file = home.join(".cursor/mcp.json");
    let before = json!({
        "z": 1.1, "big": 1_758_000_000_000_u64,
        "mcpServers": { "other": { "command": "x" } },
        "a": [null, "ç"],
    });
    let text = before.to_string();
    fs::write(&file, &text).unwrap();
    let app = app(&home, "Cursor");
    app.connect(&to("one")).unwrap();
    let kept = home.join(".cursor/mcp.json.before-boardcraft");
    assert_eq!(fs::read_to_string(kept).unwrap(), text);
    // What the person adds to our own entry stays as well.
    let mut changed = json_in(file.clone());
    assert_eq!(changed["mcpServers"]["other"], json!({ "command": "x" }));
    changed["mcpServers"]["boardcraft"]["disabled"] = true.into();
    fs::write(&file, changed.to_string()).unwrap();
    app.connect(&to("two")).unwrap();
    let ours = &json_in(file.clone())["mcpServers"]["boardcraft"];
    assert_eq!(ours["disabled"], true);
    assert_eq!(ours["args"][2], "two");
    app.disconnect().unwrap();
    let after = json_in(file);
    assert_eq!(after, before);
    let names = |value: &Value| {
        value
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&after), names(&before));
    let left = fs::read_dir(home.join(".cursor")).unwrap().count();
    // The settings, the first ones and the last ones before a change.
    assert_eq!(left, 3, "nothing half written is left behind");
}

#[test]
fn what_is_not_understood_is_left_as_it_is() {
    let home = home("strange");
    let foreign = r#"{"mcpServers":{"boardcraft":{"command":"node","args":["mine.js"]}}}"#;
    for (name, file, text) in [
        ("Cursor", ".cursor/mcp.json", "{ // mine\n}"),
        ("Cursor", ".cursor/mcp.json", r#"{"mcpServers":[]}"#),
        ("Cursor", ".cursor/mcp.json", foreign),
        ("Codex", ".codex/config.toml", "mcp_servers = { a = 1 }\n"),
        (
            "Codex",
            ".codex/config.toml",
            "[mcp_servers.boardcraft]\ncommand = \"node\"\n",
        ),
    ] {
        fs::write(home.join(file), text).unwrap();
        let app = app(&home, name);
        assert!(app.connect(&to("one")).is_err(), "{text}");
        assert_eq!(app.connection(), None);
        assert_eq!(fs::read_to_string(home.join(file)).unwrap(), text);
    }
    fs::write(home.join(".cursor/mcp.json"), foreign).unwrap();
    assert!(matches!(
        app(&home, "Cursor").disconnect(),
        Err(Problem::Foreign)
    ));
}

#[test]
fn tables_of_others_stay_in_toml() {
    let home = home("toml");
    let file = home.join(".codex/config.toml");
    let before =
        "# mine\nmodel = \"x\"\n\n[mcp_servers.other]\ncommand = \"y\"\nargs = [\n  \"z\",\n]\n";
    fs::write(&file, before).unwrap();
    let app = app(&home, "Codex");
    app.connect(&to("one")).unwrap();
    // The app adds a table of its own to ours, and one after it.
    let mut text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(before));
    text.push_str("enabled = false\n[mcp_servers.boardcraft.tools.read]\nok = 1\n[last]\nb = 2\n");
    fs::write(&file, text).unwrap();
    app.connect(&to("two")).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(app.connection(), Some(to("two")));
    assert!(text.contains("enabled = false\n") && !text.contains("\"one\""));
    app.disconnect().unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text, format!("{before}\n[last]\nb = 2\n"));
}

#[test]
fn our_own_entry_written_as_a_value_is_left_alone() {
    let home = home("inline");
    let file = home.join(".codex/config.toml");
    let app = app(&home, "Codex");
    for text in [
        "[mcp_servers]\nboardcraft = { command = \"x\", args = [] }\n",
        "[ mcp_servers ]\nother = { command = \"y\" }\n\"boardcraft\".command = \"x\"\n",
    ] {
        fs::write(&file, text).unwrap();
        assert!(matches!(app.connect(&to("one")), Err(Problem::Foreign)));
        assert!(matches!(app.disconnect(), Err(Problem::Foreign)));
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
    // Others there are no obstacle, nor is that name anywhere else.
    let text = "[mcp_servers]\nother = { command = \"y\" }\n[last]\nboardcraft = 1\n";
    fs::write(&file, text).unwrap();
    app.connect(&to("one")).unwrap();
    assert_eq!(app.connection(), Some(to("one")));
    app.disconnect().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn lines_go_on_ending_as_they_did() {
    let home = home("ends");
    let toml = "a = 1\r\n\r\n[last]\r\nb = 2\r\n";
    let json = "{\r\n  \"a\": 1,\r\n  \"mcpServers\": {}\r\n}\r\n";
    for (name, file, text) in [
        ("Codex", ".codex/config.toml", toml),
        ("Cursor", ".cursor/mcp.json", json),
    ] {
        let file = home.join(file);
        fs::write(&file, text).unwrap();
        let app = app(&home, name);
        for folder in ["one", "two"] {
            app.connect(&to(folder)).unwrap();
            assert_eq!(app.connection(), Some(to(folder)));
            let now = fs::read_to_string(&file).unwrap();
            assert_eq!(now.matches('\n').count(), now.matches("\r\n").count());
        }
        app.disconnect().unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}

#[test]
fn the_first_settings_are_kept_for_good() {
    let home = home("kept");
    let file = home.join(".codex/config.toml");
    fs::write(&file, "first = 1\n").unwrap();
    let app = app(&home, "Codex");
    app.connect(&to("one")).unwrap();
    app.connect(&to("two")).unwrap();
    app.disconnect().unwrap();
    let kept = |name: &str| fs::read_to_string(home.join(".codex").join(name)).unwrap();
    assert_eq!(kept("config.toml.before-boardcraft"), "first = 1\n");
    assert!(kept("config.toml.before-boardcraft-2").contains("two"));
}

#[test]
fn an_app_may_change_boards_only_when_it_is_told_so() {
    let home = home("editing");
    for (name, sign) in [("Cursor", ".cursor"), ("Codex", ".codex")] {
        fs::create_dir_all(home.join(sign)).unwrap();
        let app = app(&home, name);
        for can_edit in [false, true, false] {
            let wanted = Connection {
                can_edit,
                ..to(r"C:\Boards")
            };
            app.connect(&wanted).unwrap();
            assert_eq!(app.connection(), Some(wanted));
        }
    }
}
