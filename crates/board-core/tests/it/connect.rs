use std::path::Path;

use board_core::connect::{command, settings};
use serde_json::{Value, json};

#[test]
fn an_app_is_told_which_program_reads_which_folder() {
    let (program, folder) = (Path::new(r"C:\Apps\cli.exe"), Path::new(r"C:\My Boards"));
    let told: Value = serde_json::from_str(&settings(program, folder)).unwrap();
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
        command(program, folder),
        r#"C:\Apps\cli.exe mcp --automation-read-root "C:\My Boards" --automation-write-root "C:\My Boards""#
    );
}
