//! Runs the program itself, on copies of the sample board.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use board_core::unsaved::Sign;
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
        .env("BOARDCRAFT_SETTINGS", folder.join("settings"))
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
    let folder = root.to_str().unwrap();
    let words = [
        "--automation-read-root",
        folder,
        "--automation-write-root",
        folder,
    ];
    ask_with(&words, root, requests)
}

fn ask_with(words: &[&str], folder: &Path, requests: &[Value]) -> Vec<Value> {
    let mut server = Command::new(PROGRAM)
        .current_dir(folder)
        .env("BOARDCRAFT_SETTINGS", folder.join("settings"))
        .arg("mcp")
        .args(words)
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
    assert_eq!(answers[1]["result"]["tools"].as_array().unwrap().len(), 7);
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

/// The size of a picture in an answer.
fn size_of(answer: &Value) -> [u32; 2] {
    use base64::Engine as _;
    let content = answer["result"]["content"].as_array().unwrap();
    let picture = content.iter().find(|part| part["type"] == "image").unwrap();
    let file = base64::engine::general_purpose::STANDARD
        .decode(picture["data"].as_str().unwrap())
        .unwrap();
    board_core::picture::size_of(&file, 0).unwrap()
}

#[test]
fn an_agent_looks_closer_at_an_area_of_a_picture() {
    let folder = folder("closer");
    let see = |arguments: Value| call("see_pictures", arguments);
    let answers = ask(
        &folder,
        &[
            see(json!({ "ids": [2] })),
            see(json!({ "ids": [2], "area": [50, 0, 100, 25] })),
            see(json!({ "ids": [2], "area": [50, 0, 20, 25] })),
            see(json!({ "ids": [2, 3], "area": [0, 0, 50, 50] })),
        ],
    );
    // 1600 x 1000 pixels, made smaller to be seen whole.
    assert_eq!(size_of(&answers[0]), [1536, 960]);
    assert!(
        answers[0]
            .to_string()
            .contains("1600 x 1000 pixels and is shown smaller")
    );
    assert_eq!(size_of(&answers[1]), [800, 250]);
    assert!(!answers[1].to_string().contains("shown smaller"));
    for at in [2, 3] {
        assert_eq!(answers[at]["result"]["isError"], true);
    }
}

#[test]
fn an_agent_gets_pictures_as_files_beside_the_board() {
    let folder = folder("save");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    let save = |ids: Value| call("save_pictures", json!({ "ids": ids }));
    let pictures = folder.join("Sample pictures");
    let answers = ask(&folder, &[save(json!([2, 15])), save(json!([15]))]);
    let text = answers[0].to_string();
    assert!(
        text.contains("0002.jpg") && text.contains("no picture 15"),
        "{text}"
    );
    assert!(!text.contains("?"), "{text}");
    assert_eq!(answers[1]["result"]["isError"], true);
    let names = || -> Vec<String> {
        let files = std::fs::read_dir(&pictures).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    };
    // The same again is the same file; another of that name stays as it is.
    ask(&folder, &[save(json!([2]))]);
    assert_eq!(names(), ["0002.jpg"]);
    std::fs::write(pictures.join("0002.jpg"), "mine").unwrap();
    ask(&folder, &[save(json!([2]))]);
    assert_eq!(names(), ["0002-2.jpg", "0002.jpg"]);
    assert_eq!(std::fs::read(pictures.join("0002.jpg")).unwrap(), b"mine");
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
}

#[test]
fn an_agent_makes_no_files_outside_its_folder() {
    let folder = folder("save-outside");
    let elsewhere = folder.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let answers = ask_with(
        &[
            "--automation-read-root",
            ".",
            "--automation-write-root",
            "elsewhere",
        ],
        &folder,
        &[call("save_pictures", json!({ "ids": [2] }))],
    );
    assert_eq!(answers[0]["result"]["isError"], true);
    assert!(!folder.join("Sample pictures").exists());
}

/// An agent that may change boards.
fn ask_editor(folder: &Path, requests: &[Value]) -> Vec<Value> {
    let words = [
        "--automation-read-root",
        ".",
        "--automation-write-root",
        ".",
        "--allow-editing",
    ];
    ask_with(&words, folder, requests)
}

fn edit(board: &str, changes: Value) -> Value {
    call("edit_board", json!({ "board": board, "changes": changes }))
}

fn copies(folder: &Path) -> Vec<PathBuf> {
    let Ok(files) = std::fs::read_dir(folder.join("BoardCraft backups")) else {
        return Vec::new();
    };
    files.map(|file| file.unwrap().path()).collect()
}

#[test]
fn an_agent_changes_a_board_and_keeps_a_copy_of_it() {
    let folder = folder("edit");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    let add =
        |title: &str| json!([{ "do": "add_note", "title": title, "text": "[ ] by the agent" }]);
    let answers = ask_editor(
        &folder,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            edit("Sample", add("First new")),
            edit("Sample", add("Second new")),
            call("list_boards", json!({})),
            call("read_board", json!({ "board": "Sample" })),
        ],
    );
    let has = |at: usize, words: &str| answers[at].to_string().contains(words);
    assert!(has(0, "edit_board"));
    assert!(
        has(1, "Changed and saved") && has(1, "First new"),
        "{}",
        answers[1]
    );
    assert!(has(4, "First new") && has(4, "Second new") && has(4, "[ ] by the agent"));
    // One copy for both changes, of how it was, and it is no board of theirs.
    let kept = copies(&folder);
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read(&kept[0]).unwrap(), before);
    assert!(!has(3, "before AI"));
    assert_eq!(said(&folder, &["list", "Sample.blk"]).lines().count(), 19);
}

#[test]
fn an_agent_changes_nothing_without_leave_or_when_one_change_is_wrong() {
    let folder = folder("edit-not");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    let good = json!({ "do": "add_note", "title": "New" });
    let bad = json!({ "do": "set_title", "id": 9999, "title": "New" });
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let answers = ask(&folder, &[list, edit("Sample", json!([good]))]);
    assert!(!answers[0].to_string().contains("edit_board"));
    assert!(answers[1].to_string().contains("cannot change boards"));
    let answers = ask_editor(&folder, &[edit("Sample", json!([good, bad]))]);
    assert_eq!(answers[0]["result"]["isError"], true);
    assert!(
        answers[0]
            .to_string()
            .contains("change 2: there is no element")
    );
    // What a window has not saved yet is not to be lost.
    let sign = Sign::put_in(&folder.join("settings"), &folder.join("Sample.blk")).unwrap();
    let answers = ask_editor(&folder, &[edit("Sample", json!([good]))]);
    assert!(
        answers[0].to_string().contains("not saved"),
        "{}",
        answers[0]
    );
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
    assert!(copies(&folder).is_empty());
    drop(sign);
    let answers = ask_editor(&folder, &[edit("Sample", json!([good]))]);
    assert!(answers[0].to_string().contains("Changed and saved"));
}

#[test]
fn an_agent_changes_no_board_outside_its_folder() {
    let folder = folder("edit-outside");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    std::fs::create_dir_all(folder.join("elsewhere")).unwrap();
    let words = [
        "--automation-read-root",
        ".",
        "--automation-write-root",
        "elsewhere",
        "--allow-editing",
    ];
    let add = json!([{ "do": "add_note", "title": "New" }]);
    let answers = ask_with(&words, &folder, &[edit("Sample", add)]);
    assert!(answers[0].to_string().contains("may not be changed"));
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
}

#[test]
fn only_the_last_copies_are_kept() {
    let folder = folder("edit-many");
    let add = || edit("Sample", json!([{ "do": "add_note", "title": "New" }]));
    for _ in 0..7 {
        // Each time an agent of its own, which knows nothing of the others.
        ask_editor(&folder, &[add()]);
    }
    assert_eq!(copies(&folder).len(), 5);
}

#[test]
fn a_list_of_changes_is_made_from_the_command_line() {
    let folder = folder("change");
    std::fs::write(
        folder.join("changes.json"),
        r#"[{"do": "add_note", "title": "Written"}]"#,
    )
    .unwrap();
    assert!(said(&folder, &["change", "Sample.blk", "changes.json"]).contains("Written"));
    assert!(said(&folder, &["read", "Sample.blk"]).contains("Written"));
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
