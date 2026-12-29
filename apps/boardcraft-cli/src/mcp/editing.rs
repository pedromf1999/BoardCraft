//! Letting an agent change boards, when the person allowed it.

use serde_json::{Value, json};

use super::{INSTRUCTIONS, Server, tools};
use crate::commands::{Failure, usage, windows_with, work};

pub(super) const CANNOT: &str = "It cannot change boards. If the user wants that, they switch it on in \
BoardCraft, in Help > Connect to AI.";

const CAN: &str = "edit_board changes a board, only when the user asked for that. The board has \
to be open in BoardCraft: the changes show there at once, and nothing is saved until the user \
saves. They can take them back with Undo in the notice on the board, or close the board without saving. Read the board \
first, and use the numbers of its elements. For pictures, find addresses on the internet, look \
at them with try_pictures, and add those that fit with add_picture: never one that you did not \
look at, unless the user gave it. Say beforehand what you are going to change when it \
is more than was asked for. It cannot delete anything: when something should go, say so to the \
user.";

impl Server {
    pub(super) fn instructions(&self) -> String {
        let editing = if self.can_edit { CAN } else { CANNOT };
        format!("{INSTRUCTIONS} {editing}")
    }

    pub(super) fn tools(&self) -> Value {
        let mut tools = tools();
        if let Some(tools) = tools.as_array_mut().filter(|_| self.can_edit) {
            tools.push(trying());
            tools.push(tool());
        }
        tools
    }

    /// The window makes the changes: the file stays as the person saved it.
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
        let name = self.name(&path);
        if !path.starts_with(&self.write_root) {
            return Err(work(format!("{name} may not be changed.")));
        }
        let windows = windows_with(&path);
        let window = match &windows[..] {
            [window] => window,
            [] => {
                return Err(work(format!(
                    "Nothing was changed: {name} is not open in BoardCraft. Ask the user to open \
                     it there, and try again."
                )));
            }
            _ => {
                return Err(work(format!(
                    "Nothing was changed: {name} is open in more than one window. Ask the user to \
                     close the others."
                )));
            }
        };
        let pictures = self.fetched.all(wanted, |file| self.file_in_folder(file));
        let pictures =
            pictures.map_err(|problem| work(format!("Nothing was changed: {problem}")))?;
        let done = window.change(wanted, &pictures).map_err(|error| {
            work(format!(
                "BoardCraft did not answer ({error}). Read the board to see whether it changed."
            ))
        })?;
        let done = done.map_err(|problem| work(format!("Nothing was changed: {problem}")))?;
        Ok(format!(
            "Changed {name} in its window. It is not saved: the user saves it, or takes it back \
             with Undo in the notice.\n{}",
            done.join("\n")
        ))
    }
}

fn trying() -> Value {
    json!({
        "name": "try_pictures",
        "title": "Look at pictures from the internet",
        "description": "Gets pictures from the internet and shows them to you, to choose which go on a board. Each is the address of a picture, or of a page, which gives its main picture. A small one from a search result will do for a mood or an idea. When a site refuses or the picture is not what its words promised, try another. Files in the folder of the boards can be named too. Nothing goes on a board: that is add_picture of edit_board, with the same address.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "pictures": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Up to 12 addresses that start with https://, or files.",
                },
            },
            "required": ["pictures"],
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": true },
    })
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
        "description": "Changes a board that is open in BoardCraft, all of the changes or none. The user sees them at once and decides whether to save. Each change is an object with \"do\":\n\
            - add_note: title and/or text; near (an element) and side say where, or group; without them it goes where there is room, and several in a row. Also color, page, as.\n\
            - add_picture: picture, its address or file as in try_pictures; title, a few words that become its caption, source, the page it is from; near and side, group, page or as like a note. The site is written under it. Several in one group stand in a row.\n\
            - add_group: items (elements of one page), title; also color, as.\n\
            - add_arrow: from, to; also color, line (true for one without a head), as.\n\
            - set_title: id, title. For the title of a note or group, or the caption of a picture.\n\
            - append_text: id, text. More words at the end of a note; new tasks go after those still to do.\n\
            - replace_text: id, find, with. Words of one line of a note, that are there only once.\n\
            - set_task: id, task (its words), done (true or false).\n\
            - move: ids, near, side. They go beside that element, and into its group.\n\
            - put_in_group: ids, group. null takes them out.\n\
            - arrange: ids (of one group or of the board), how.\n\
            - mind_map: center. Puts all that arrows or lines lead to from that element around it, on both sides, and what follows from those further out. Last, when the arrows are there.\n\
            For a mind map of an idea: a note for the idea, for each theme a group with short notes and pictures (first the notes, then add_group, then the pictures with group), an arrow from the idea to each group, and mind_map. A colour for each theme helps.\n\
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
                                    "add_note", "add_picture", "add_group", "add_arrow", "set_title", "append_text",
                                    "replace_text", "set_task", "move", "put_in_group", "arrange",
                                    "mind_map"
                                ],
                            },
                            "id": element("The element to change"),
                            "ids": elements("The elements, by number or by the name that \"as\" gave them."),
                            "items": elements("What the group is made of."),
                            "title": text("A title, in one line."),
                            "picture": text("The address of a picture or of a page with one, or a file."),
                            "source": text("The address of the page that a picture is from."),
                            "text": text("The words of a note, with \\n between lines."),
                            "color": text("A colour such as #2d9cdb."),
                            "near": element("The element to be beside"),
                            "side": { "type": "string", "enum": ["right", "below", "left", "above"], "description": "Which side of near. Right without it." },
                            "group": { "type": ["integer", "string", "null"], "description": "A group, or null for none." },
                            "page": text("The name of a page. The one that is open without it."),
                            "center": element("The idea that a mind map is about"),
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
            "destructiveHint": false,
            "idempotentHint": false,
            "openWorldHint": true,
        },
    })
}
