//! Runs the program itself, on copies of the sample board.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const PROGRAM: &str = env!("CARGO_BIN_EXE_boardcraft-cli");

/// An empty folder of this test alone, with a copy of the sample in it.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../amostra/sample.blk");
    std::fs::write(folder.join("Sample.blk"), std::fs::read(sample).unwrap()).unwrap();
    folder
}

fn run(folder: &Path, words: &[&str]) -> Output {
    let mut command = Command::new(PROGRAM);
    command
        .current_dir(folder)
        // Never the AI apps of whoever runs the tests.
        .env("BOARDCRAFT_AI_HOME", folder.join("home"))
        .args(words)
        .output()
        .unwrap()
}

fn said(folder: &Path, words: &[&str]) -> String {
    let output = run(folder, words);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{words:?}: {error}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_board_can_be_read_and_searched() {
    let folder = folder("read");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    assert!(said(&folder, &["pages", "Sample.blk"]).starts_with("Page 1\t16 elements\n"));
    assert_eq!(said(&folder, &["list", "Sample.blk"]).lines().count(), 17);
    assert_eq!(
        said(&folder, &["list", "Sample.blk", "--page", "Page 2"])
            .lines()
            .count(),
        1
    );
    assert!(said(&folder, &["read", "Sample.blk"]).contains("# Page 2"));
    assert!(said(&folder, &["find", "Sample.blk", "photograph"]).contains("[picture 2]"));
    said(&folder, &["export", "Sample.blk", "page.svg"]);
    let svg = std::fs::read_to_string(folder.join("page.svg")).unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("Outer group"));
    said(&folder, &["export-pictures", "Sample.blk", "pictures"]);
    assert_eq!(
        std::fs::read_dir(folder.join("pictures")).unwrap().count(),
        5
    );
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
}

#[test]
fn what_is_added_stays_and_the_rest_is_as_it_was() {
    let folder = folder("add");
    let before = said(&folder, &["list", "Sample.blk"]);
    let note = said(
        &folder,
        &[
            "add-note",
            "Sample.blk",
            "olá\\nmundo",
            "--title",
            "Título",
            "--at",
            "10,20",
        ],
    );
    said(&folder, &["export-pictures", "Sample.blk", "pictures"]);
    let picture = said(
        &folder,
        &[
            "add-picture",
            "Sample.blk",
            "pictures/0002.jpg",
            "--page",
            "Page 2",
        ],
    );
    said(&folder, &["compact", "Sample.blk"]);
    let after = said(&folder, &["list", "Sample.blk"]);
    let new: Vec<Value> = after
        .lines()
        .filter(|line| !before.contains(line))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(new[0]["id"].to_string(), note.trim());
    assert_eq!((&new[0]["x"], &new[0]["y"]), (&json!(10.0), &json!(20.0)));
    assert_eq!(new[0]["data"]["text"], "olá\nmundo");
    assert_eq!(new[1]["id"].to_string(), picture.trim());
    assert_eq!(new[1]["page"], "Page 2");
    assert!(before.lines().all(|line| after.contains(line)));
}

#[test]
fn a_board_is_converted_there_and_back_without_losing_a_byte() {
    let folder = folder("convert");
    let bytes = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let before = bytes("Sample.blk");
    assert_eq!(said(&folder, &["convert", "Sample.blk"]), "Sample.bcraft\n");
    assert_eq!(bytes("Sample.bcraft"), before);
    said(&folder, &["add-note", "Sample.bcraft", "new here"]);
    assert_eq!(bytes("Sample.blk"), before);
    said(&folder, &["convert", "Sample.bcraft", "Back.blk"]);
    assert!(said(&folder, &["read", "Back.blk"]).contains("new here"));
    // A board that is there is never written over.
    let output = run(&folder, &["convert", "Sample.bcraft"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(bytes("Sample.blk"), before);
}

#[test]
fn mistakes_are_said_and_change_nothing() {
    let folder = folder("mistakes");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    std::fs::write(folder.join("no.blk"), "not a board").unwrap();
    for (words, code) in [
        (&["fly"][..], 2),
        (&["list"], 2),
        (&["list", "Sample.blk", "--colour", "red"], 2),
        (&["add-note", "Sample.blk", "a", "--at", "here"], 2),
        (&["timeline", "Sample.blk", "--from", "yesterday"], 2),
        (&["add-note", "Sample.blk", "a", "--page", "Page 9"], 1),
        (&["add-picture", "Sample.blk", "no.blk"], 1),
        (&["read", "no.blk"], 1),
        (&["convert", "no.blk"], 1),
        (&["convert", "Sample.blk", "Sample.txt"], 2),
        (&["add-note", "new.blk", "a"], 1),
        (&["overview"], 2),
        (&["connect"], 2),
        (&["connect", "no folder"], 1),
        (&["connect", ".", "--app", "Nobody"], 1),
        (&["disconnect"], 2),
        (&["disconnect", "Nobody"], 1),
        (&["mcp"], 2),
        (&["mcp", "--automation-read-root", "."], 2),
        (&["mcp", "--automation-write-root", "."], 2),
    ] {
        let output = run(&folder, words);
        assert_eq!(output.status.code(), Some(code), "{words:?}");
        assert!(
            !output.stderr.is_empty() && output.stdout.is_empty(),
            "{words:?}"
        );
    }
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
    for made in ["new.blk", "no.bcraft", "Sample.txt"] {
        assert!(!folder.join(made).exists(), "{made}");
    }
}

/// Asks a server for each thing, and gives its answers.
fn ask(root: &Path, requests: &[Value]) -> Vec<Value> {
    let mut server = Command::new(PROGRAM)
        .args(["mcp", "--automation-read-root"])
        .arg(root)
        .arg("--automation-write-root")
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    for request in requests {
        writeln!(stdin, "{request}").unwrap();
    }
    drop(stdin);
    let output = server.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn call(tool: &str, arguments: Value) -> Value {
    let params = json!({ "name": tool, "arguments": arguments });
    json!({ "jsonrpc": "2.0", "id": tool, "method": "tools/call", "params": params })
}

#[test]
fn an_agent_tells_two_boards_of_one_name_apart() {
    let folder = folder("two");
    said(&folder, &["convert", "Sample.blk"]);
    said(
        &folder,
        &["add-note", "Sample.bcraft", "only in the new one"],
    );
    let read = |name: &str| call("read_board", json!({ "board": name }));
    let answers = ask(
        &folder,
        &[
            call("list_boards", json!({})),
            read("sample"),
            read("SAMPLE.BLK"),
        ],
    );
    let has = |at: usize, words: &str| answers[at].to_string().contains(words);
    assert!(has(0, "Sample.blk") && has(0, "Sample.bcraft"));
    assert!(has(1, "only in the new one"));
    assert!(has(2, "Outer group") && !has(2, "only in the new one"));
}

#[test]
fn an_agent_reads_boards_but_nothing_outside_the_folder() {
    let folder = folder("mcp");
    let inside = folder.join("inside");
    std::fs::create_dir_all(inside.join("deep")).unwrap();
    std::fs::copy(folder.join("Sample.blk"), inside.join("deep/Work.blk")).unwrap();
    std::fs::write(inside.join("secret.txt"), "secret").unwrap();
    let outside = folder.join("Sample.blk");
    let outside = outside.to_str().unwrap();
    let answers = ask(
        &inside,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": { "protocolVersion": "2025-03-26" } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            call("list_boards", json!({})),
            call("read_board", json!({})),
            call(
                "search_board",
                json!({ "board": "work", "words": "RENDER" }),
            ),
            call(
                "board_timeline",
                json!({ "board": "deep/Work.blk", "from": "2026-12-04" }),
            ),
            call("read_board", json!({ "board": "../Sample.blk" })),
            call("read_board", json!({ "board": outside })),
            call("read_board", json!({ "board": "secret.txt" })),
            call("write_board", json!({})),
            json!({ "jsonrpc": "2.0", "id": 9, "method": "fly" }),
        ],
    );
    let text = |at: usize| {
        answers[at]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
    };
    assert_eq!(answers.len(), 11);
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(answers[1]["result"]["tools"].as_array().unwrap().len(), 6);
    assert_eq!(text(2), "deep/Work.blk");
    assert!(text(3).contains("on the second page"));
    assert!(text(4).contains("[ ] render"), "{}", text(4));
    assert!(text(5).contains("Outer group"));
    let failed: Vec<&Value> = answers[3..10]
        .iter()
        .map(|answer| &answer["result"]["isError"])
        .collect();
    assert_eq!(failed, [false, false, false, true, true, true, true]);
    for at in 6..10 {
        assert!(!text(at).contains("second page") && !text(at).contains("secret\n"));
    }
    assert_eq!(answers[10]["error"]["code"], -32601);
}

#[test]
fn an_agent_sees_the_pictures_and_the_map() {
    let folder = folder("see");
    let see = |arguments: Value| call("see_pictures", arguments);
    let answers = ask(
        &folder,
        &[
            see(json!({ "ids": [2] })),
            see(json!({ "ids": ["3", 2, 2, 15, 9999] })),
            see(json!({})),
            call("board_overview", json!({})),
            call("read_board", json!({ "group": 13 })),
            call("read_board", json!({ "group": 15 })),
        ],
    );
    let of_kind = |at: usize, kind: &str| -> Vec<Value> {
        let content = answers[at]["result"]["content"].as_array().unwrap();
        let mut found = content.clone();
        found.retain(|part| part["type"] == kind);
        found
    };
    let one = of_kind(0, "image");
    assert_eq!(one.len(), 1);
    assert_eq!(one[0]["mimeType"], "image/jpeg");
    // The first letters of every JPEG file.
    assert!(one[0]["data"].as_str().unwrap().starts_with("/9j/"));
    assert!(of_kind(0, "text")[1].to_string().contains("[picture 2]"));
    assert_eq!(of_kind(1, "image").len(), 2);
    let said = json!(of_kind(1, "text")).to_string();
    assert!(said.contains("no picture 15") && said.contains("no picture 9999"));
    assert_eq!(answers[2]["result"]["isError"], true);
    assert!(answers[3].to_string().contains("[group 13] Inner group"));
    assert!(answers[4].to_string().contains("inside the inner group"));
    assert_eq!(answers[5]["result"]["isError"], true);
    let longest = answers.iter().map(|answer| answer.to_string().len()).max();
    assert!(longest.unwrap() < 1_000_000);
}

#[test]
fn an_ai_app_is_connected_and_left() {
    let folder = folder("ai");
    assert_eq!(said(&folder, &["ai-apps"]), "");
    std::fs::create_dir_all(folder.join("home/.cursor")).unwrap();
    assert_eq!(said(&folder, &["ai-apps"]), "Cursor\t\n");
    said(&folder, &["connect", ".", "--app", "cursor"]);
    let shown = said(&folder, &["ai-apps"]);
    assert_eq!(shown, format!("Cursor\t{}\n", folder.display()));
    // What was written starts the server.
    let settings = std::fs::read(folder.join("home/.cursor/mcp.json")).unwrap();
    let settings: Value = serde_json::from_slice(&settings).unwrap();
    let ours = &settings["mcpServers"]["boardcraft"];
    assert!(Path::new(ours["command"].as_str().unwrap()).is_file());
    assert_eq!(ours["args"][0], "mcp");
    said(&folder, &["disconnect", "Cursor"]);
    assert_eq!(said(&folder, &["ai-apps"]), "Cursor\t\n");
}
