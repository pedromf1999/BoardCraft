//! Runs the program itself, on copies of the sample board.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use board_core::blk::open;
use board_core::changes::make;
use board_core::door::{Answer, Door, Wanted};
use board_core::edit::Editor;
use board_core::layout::{Font, Measure};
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

/// Every letter is as wide as the others.
struct EvenLetters;

impl Measure for EvenLetters {
    fn ends(&mut self, text: &str, font: Font) -> Vec<f64> {
        let ends = (1..=text.chars().count()).map(|at| at as f64);
        ends.map(|at| at * font.em / 2.0).collect()
    }
}

/// What the window does, without one: it has the sample open and makes the
/// changes, until it is dropped.
struct Window {
    is_over: Arc<AtomicBool>,
    works: Option<JoinHandle<Editor>>,
}

impl Window {
    fn open(folder: &Path) -> Self {
        let is_over = Arc::new(AtomicBool::new(false));
        let (over, folder) = (is_over.clone(), folder.to_owned());
        let path = folder.join("Sample.blk");
        let mut door = Door::new(&folder.join("settings"), || ()).unwrap();
        door.show(Some(&path));
        let mut editor = Editor::new(open(&path).unwrap());
        let works = std::thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                let Some(request) = door.next() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let board = editor.board().clone();
                let answer = match &request.wanted {
                    Wanted::State => Answer::IsUnsaved(editor.has_unsaved_changes()),
                    Wanted::Board => Answer::Board(Box::new(board)),
                    Wanted::Changes(wanted, pictures) => {
                        match make(board, wanted, pictures, &mut EvenLetters) {
                            Ok((board, done)) => {
                                editor.take_over("AI", board);
                                Answer::Done(done)
                            }
                            Err(problem) => Answer::No(problem),
                        }
                    }
                };
                request.answer(answer);
            }
            editor
        });
        Self {
            is_over,
            works: Some(works),
        }
    }

    fn close(mut self) -> Editor {
        self.is_over.store(true, Ordering::Relaxed);
        self.works.take().unwrap().join().unwrap()
    }
}

#[test]
fn an_agent_changes_the_open_board_and_not_its_file() {
    let folder = folder("edit");
    let file = folder.join("Sample.blk");
    let before = std::fs::read(&file).unwrap();
    let window = Window::open(&folder);
    let add =
        |title: &str| json!([{ "do": "add_note", "title": title, "text": "[ ] by the agent" }]);
    let answers = ask_editor(
        &folder,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            edit("Sample", add("First new")),
            edit("Sample", add("Second new")),
            call("read_board", json!({ "board": "Sample" })),
            call("see_pictures", json!({ "board": "Sample", "ids": [2] })),
        ],
    );
    let has = |at: usize, words: &str| answers[at].to_string().contains(words);
    assert!(has(0, "edit_board"));
    assert!(has(1, "not saved") && has(1, "First new"), "{}", answers[1]);
    // It reads what is in the window, with the pictures of the file.
    assert!(has(3, "First new") && has(3, "Second new") && has(3, "[ ] by the agent"));
    assert!(has(4, "image/"));
    // The file is as it was, and nothing was put beside it.
    assert_eq!(std::fs::read(&file).unwrap(), before);
    let beside = std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(beside, 2, "the board and the settings of the test");
    // Other commands do not get in between.
    let output = run(&folder, &["add-note", "Sample.blk", "words"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("not saved"));
    // Each request is taken back by itself, and exactly.
    let mut editor = window.close();
    assert!(!editor.pages_with_unsaved("AI").is_empty());
    editor.undo();
    assert!(!editor.pages_with_unsaved("AI").is_empty());
    editor.undo();
    assert!(editor.pages_with_unsaved("AI").is_empty() && !editor.has_unsaved_changes());
    assert_eq!(editor.board().items, open(&file).unwrap().items);
}

#[test]
fn an_agent_changes_nothing_without_leave_or_an_open_window() {
    let folder = folder("edit-not");
    let before = std::fs::read(folder.join("Sample.blk")).unwrap();
    let good = json!({ "do": "add_note", "title": "New" });
    let bad = json!({ "do": "set_title", "id": 9999, "title": "New" });
    let answers = ask_editor(&folder, &[edit("Sample", json!([good]))]);
    assert_eq!(answers[0]["result"]["isError"], true);
    assert!(answers[0].to_string().contains("not open in BoardCraft"));

    let window = Window::open(&folder);
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let answers = ask(&folder, &[list, edit("Sample", json!([good]))]);
    assert!(!answers[0].to_string().contains("edit_board"));
    assert!(answers[1].to_string().contains("cannot change boards"));
    let answers = ask_editor(&folder, &[edit("Sample", json!([good, bad]))]);
    assert_eq!(answers[0]["result"]["isError"], true);
    let said = answers[0].to_string();
    assert!(said.contains("change 2: there is no element"), "{said}");
    assert!(!window.close().has_unsaved_changes());
    assert_eq!(std::fs::read(folder.join("Sample.blk")).unwrap(), before);
}

#[test]
fn an_agent_looks_at_pictures_and_puts_them_on_the_board() {
    let folder = folder("edit-pictures");
    image_file(&folder);
    let inside = folder.join("inside");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::rename(folder.join("Sample.blk"), inside.join("Sample.blk")).unwrap();
    std::fs::copy(folder.join("red.png"), inside.join("sword.png")).unwrap();
    let window = Window::open(&inside);
    let look = |names: Value| call("try_pictures", json!({ "pictures": names }));
    let add = |name: &str| json!({ "do": "add_picture", "picture": name, "title": "By the agent" });
    let house = "http://127.0.0.1:1/a.png";
    let asked = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        look(json!(["sword.png", "../red.png", house])),
        edit(
            "Sample",
            json!([add("sword.png"), add("../red.png"), add(house)]),
        ),
        edit("Sample", json!([add("sword.png")])),
        look(json!([])),
    ];
    let answers = ask_editor(&inside, &asked);
    let has = |at: usize, words: &str| answers[at].to_string().contains(words);
    assert!(has(0, "try_pictures"));
    assert_eq!(answers[1].to_string().matches("image/jpeg").count(), 1);
    assert!(has(1, "../red.png: there is no such file") && has(1, "could not be reached"));
    // All that is wrong is said at once, and nothing is changed.
    assert!(has(2, "Nothing was changed") && has(2, "../red.png") && has(2, house));
    assert!(has(3, "By the agent"), "{}", answers[3]);
    assert_eq!(answers[4]["result"]["isError"], true);
    // Without leave to change boards nothing is got either.
    let answers = ask(&inside, &asked[..2]);
    assert!(!answers[0].to_string().contains("try_pictures"));
    assert!(answers[1].to_string().contains("cannot change boards"));

    let editor = window.close();
    let mut items = editor.board().items.values();
    let item = items.find(|item| item.text("caption") == "By the agent");
    let file = std::fs::read(inside.join("sword.png")).unwrap();
    assert_eq!(item.unwrap().picture.as_deref(), Some(&file[..]));
}

#[test]
fn an_agent_changes_no_board_outside_its_folder() {
    let folder = folder("edit-outside");
    std::fs::create_dir_all(folder.join("elsewhere")).unwrap();
    let window = Window::open(&folder);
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
    assert!(!window.close().has_unsaved_changes());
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

#[test]
fn it_reckons() {
    let folder = folder("reckons");
    for (words, answer) in [
        (vec!["calculate", "2 + 3 * 4"], "20"),
        (vec!["calculate", "200", "+", "10%"], "220"),
        (vec!["percent", "15", "of", "200"], "30"),
        (vec!["percent", "30", "in", "200"], "15"),
        (vec!["percent", "80", "to", "100"], "25"),
        (vec!["rule-of-three", "3", "12,5", "6"], "25"),
        (vec!["rule-of-three", "4", "6", "8", "inverse"], "3"),
    ] {
        assert_eq!(said(&folder, &words).trim(), answer, "{words:?}");
    }
    for words in [
        vec!["calculate", "5 / 0"],
        vec!["calculate", "two"],
        vec!["percent", "1", "by", "2"],
        vec!["rule-of-three", "1", "2"],
    ] {
        assert!(!run(&folder, &words).status.success(), "{words:?}");
    }
}

#[test]
fn a_pdf_comes_out_as_it_went_in_without_its_first_place() {
    let folder = folder("pdf");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 50] >>",
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut places = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        places.push(pdf.len());
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", at + 1);
    }
    let start = pdf.len();
    pdf += "xref\n0 4\n0000000000 65535 f \n";
    for place in places {
        pdf += &format!("{place:010} 00000 n \n");
    }
    pdf += &format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");

    let original = folder.join("plan.pdf");
    std::fs::write(&original, &pdf).unwrap();
    let id = said(&folder, &["add-picture", "Sample.blk", "plan.pdf"]);
    let id = id.trim();
    // The board needs nothing from where it was.
    std::fs::remove_file(&original).unwrap();
    let one = ["export-pictures", "Sample.blk", "out", "--only", id];
    assert_eq!(said(&folder, &one).trim(), "1 pictures");
    let files: Vec<PathBuf> = std::fs::read_dir(folder.join("out"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].extension().unwrap(), "pdf");
    assert_eq!(std::fs::read(&files[0]).unwrap(), pdf.as_bytes());
    let note = ["export-pictures", "Sample.blk", "none", "--only", "5"];
    assert!(!run(&folder, &note).status.success());
}

#[test]
fn a_sketch_is_a_page_of_its_own() {
    let folder = folder("sketch");
    let png = image_file(&folder);
    said(
        &folder,
        &["add-sketch", "Sample.blk", "Idea", "--size", "300,200"],
    );
    let on_it = ["--page", "Idea"];
    let picture = ["add-picture", "Sample.blk", &png, "--at", "150,100"];
    said(&folder, &[&picture[..], &on_it].concat());
    said(&folder, &[&picture[..], &on_it].concat());
    // Two layers, which are one picture for whoever reads.
    let board = open(&folder.join("Sample.blk")).unwrap();
    let page = board.pages.iter().find(|page| page.name == "Idea").unwrap();
    assert!(page.sketch().is_some());
    let own = board.items.values().filter(|item| item.page == page.id);
    assert!(own.count() >= 2);
    let list = said(&folder, &[&["list", "Sample.blk"][..], &on_it].concat());
    assert_eq!(list.lines().count(), 1);

    said(
        &folder,
        &[&["export", "Sample.blk", "idea.png"][..], &on_it].concat(),
    );
    let bytes = std::fs::read(folder.join("idea.png")).unwrap();
    assert_eq!(&bytes[16..24], [0, 0, 1, 44, 0, 0, 0, 200]);

    let note = run(
        &folder,
        &[&["add-note", "Sample.blk", "Words"][..], &on_it].concat(),
    );
    assert!(!note.status.success());
    let changes = json!([{ "do": "add_note", "text": "Words", "page": "Idea" }]);
    std::fs::write(folder.join("changes.json"), changes.to_string()).unwrap();
    let changed = run(&folder, &["change", "Sample.blk", "changes.json"]);
    let error = String::from_utf8_lossy(&changed.stderr).into_owned();
    assert!(error.contains("sketch page"), "{error}");
}

/// A small picture beside the board.
fn image_file(folder: &Path) -> String {
    let pixels = [200, 40, 40, 255].repeat(40 * 30);
    let file = board_core::picture::as_png(&pixels, [40, 30]).unwrap();
    std::fs::write(folder.join("red.png"), file).unwrap();
    "red.png".to_owned()
}
