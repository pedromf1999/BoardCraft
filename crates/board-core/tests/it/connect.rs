use std::path::PathBuf;

use board_core::connect::{Connection, command, settings};
use serde_json::{Value, json};

#[test]
fn an_app_is_told_which_program_reads_which_folder() {
    let mut to = Connection {
        program: PathBuf::from(r"C:\Apps\cli.exe"),
        folder: PathBuf::from(r"C:\My Boards"),
        can_edit: false,
    };
    let told: Value = serde_json::from_str(&settings(&to)).unwrap();
    let ours = &told["mcpServers"]["boardcraft"];
    assert_eq!(ours["command"], r"C:\Apps\cli.exe");
    assert_eq!(
        ours["args"],
        json!([
            "mcp",
            "--automation-read-root",
            r"C:\My Boards",
            "--automation-write-root",
            r"C:\My Boards"
        ])
    );
    assert_eq!(
        command(&to),
        r#"C:\Apps\cli.exe mcp --automation-read-root "C:\My Boards" --automation-write-root "C:\My Boards""#
    );
    to.can_edit = true;
    assert!(command(&to).ends_with(" --allow-editing"));
}
