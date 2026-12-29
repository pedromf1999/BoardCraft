//! Letting an agent change boards, when the person allowed it.

use std::path::Path;

use board_core::blk::{FileState, local_time};
use board_core::connect::KEPT;
use serde_json::{Value, json};

use super::{INSTRUCTIONS, Server, tools};
use crate::commands::{Done, Failure, change, usage, work};

/// How many copies of one board are kept, the last ones.
const MOST_KEPT: usize = 5;

const CANNOT: &str = "It cannot change boards. If the user wants that, they switch it on in \
BoardCraft, in Help > Connect to AI.";

const CAN: &str = "edit_board changes a board, only when the user asked for that. Read the board \
first, and use the numbers of its elements. Say beforehand what you are going to change when it \
is more than was asked for. The user sees it after saving their own changes and reloading the \
board. It cannot delete anything: when something should go, say so to the user.";

impl Server {
    pub(super) fn instructions(&self) -> String {
        let editing = if self.can_edit { CAN } else { CANNOT };
        format!("{INSTRUCTIONS} {editing}")
    }

    pub(super) fn tools(&self) -> Value {
        let mut tools = tools();
        if let Some(tools) = tools.as_array_mut().filter(|_| self.can_edit) {
            tools.push(tool());
        }
        tools
    }

    pub(super) fn edit(&self, arguments: &Value) -> Result<String, Failure> {
        if !self.can_edit {
            return Err(work(CANNOT));
        }
        let name = arguments.get("board").and_then(Value::as_str).unwrap_or("");
        if name.trim().is_empty() {
            return Err(usage("edit_board needs the name of the board"));
        }
        // Some send a list as text.
        let wanted = match arguments.get("changes") {
            Some(Value::String(text)) => serde_json::from_str(text).unwrap_or_default(),
            other => other.cloned().unwrap_or_default(),
        };
        let wanted = wanted.as_array();
        let wanted = wanted.ok_or_else(|| usage("edit_board needs a list of changes"))?;
        let path = self.path_of(name)?;
        let is_copy = path.parent().is_some_and(|folder| folder.ends_with(KEPT));
        if !path.starts_with(&self.write_root) || is_copy {
            return Err(work(format!("{} may not be changed.", self.name(&path))));
        }
        let (state, done) = change(&path, wanted, |state| self.keep(&path, state))?;
        let name = self.name(&path);
        self.changed.borrow_mut().insert(path, state);
        Ok(format!(
            "Changed and saved {name}. If it is open in BoardCraft, the user has to press Reload \
             there.\n{}",
            done.join("\n")
        ))
    }

    /// Copies a board before its first change here, and again when somebody
    /// else saved it since the last one.
    fn keep(&self, path: &Path, state: &FileState) -> Done {
        let changed = self.changed.borrow();
        if changed
            .get(path)
            .is_some_and(|last| last.is_same_save(state))
        {
            return Ok(());
        }
        let folder = self.folder_beside(path, KEPT)?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let start = format!("{stem} (before AI ");
        let now = local_time().replace('T', " ").replace(':', ".");
        let mut copy = folder.join(format!("{start}{now}).{ending}"));
        // Two in one second: neither takes the place of the other.
        let mut number = 2;
        while copy.exists() {
            copy = folder.join(format!("{start}{now} {number}).{ending}"));
            number += 1;
        }
        std::fs::copy(path, &copy).map_err(|error| {
            work(format!(
                "Nothing was changed: no copy could be kept: {error}"
            ))
        })?;
        // By name they are also by time.
        let mut copies: Vec<_> = std::fs::read_dir(&folder)
            .map_err(work)?
            .flatten()
            .map(|file| file.path())
            .filter(|file| {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with(&start) && name.ends_with(&format!(").{ending}"))
            })
            .collect();
        copies.sort();
        for old in copies.iter().rev().skip(MOST_KEPT) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }
}

fn tool() -> Value {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let element = |about: &str| {
        json!({
            "type": ["integer", "string"],
            "description": format!("{about}: its number, or the name that \"as\" gave it earlier in this list."),
        })
    };
    let elements = |about: &str| {
        json!({
            "type": "array",
            "items": { "type": ["integer", "string"] },
            "description": about,
        })
    };
    json!({
        "name": "edit_board",
        "title": "Change a board",
        "description": "Changes a board and saves it, all of the changes or none. A copy of the board as it was is kept beside it. Each change is an object with \"do\":\n\
            - add_note: title and/or text; near (an element) and side say where, or group; without them it goes where there is room, and several in a row. Also color, page, as.\n\
            - add_group: items (elements of one page), title; also color, as.\n\
            - add_arrow: from, to; also color, line (true for one without a head), as.\n\
            - set_title: id, title. For the title of a note or group, or the caption of a picture.\n\
            - append_text: id, text. More words at the end of a note; new tasks go after those still to do.\n\
            - replace_text: id, find, with. Words of one line of a note, that are there only once.\n\
            - set_task: id, task (its words), done (true or false).\n\
            - move: ids, near, side. They go beside that element, and into its group.\n\
            - put_in_group: ids, group. null takes them out.\n\
            - arrange: ids (of one group or of the board), how.\n\
            Elements are never put on top of others. In a text, \"- \" starts an entry of a list, \"1. \" a numbered one, \"[ ] \" a task, \"[x] \" one that is done, two spaces before those one level more, and ** stands around bold words; other markup is written as it is.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "board": text("The board's name or its place in list_boards."),
                "changes": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "do": {
                                "type": "string",
                                "enum": [
                                    "add_note", "add_group", "add_arrow", "set_title", "append_text",
                                    "replace_text", "set_task", "move", "put_in_group", "arrange"
                                ],
                            },
                            "id": element("The element to change"),
                            "ids": elements("The elements, by number or by the name that \"as\" gave them."),
                            "items": elements("What the group is made of."),
                            "title": text("A title, in one line."),
                            "text": text("The words of a note, with \\n between lines."),
                            "color": text("A colour such as #2d9cdb."),
                            "near": element("The element to be beside"),
                            "side": { "type": "string", "enum": ["right", "below", "left", "above"], "description": "Which side of near. Right without it." },
                            "group": { "type": ["integer", "string", "null"], "description": "A group, or null for none." },
                            "page": text("The name of a page. The one that is open without it."),
                            "from": element("Where the arrow comes from"),
                            "to": element("Where it leads"),
                            "line": { "type": "boolean" },
                            "find": text("The words that are there now, as they are written."),
                            "with": text("The words to put there instead."),
                            "task": text("The words of the task, or some of them."),
                            "done": { "type": "boolean" },
                            "how": { "type": "string", "enum": ["row", "column", "grid"] },
                            "as": text("A name for the new element, for the changes after it in this list."),
                        },
                        "required": ["do"],
                    },
                },
            },
            "required": ["board", "changes"],
        },
        "annotations": {
            "readOnlyHint": false,
            "destructiveHint": true,
            "idempotentHint": false,
            "openWorldHint": false,
        },
    })
}
