//! Every command, once: its name, its place in the menus and its keys.
//! Menus, shortcuts, buttons and the help card all come from this table.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Menu {
    File,
    Edit,
    View,
    Insert,
    Images,
    Text,
    Arrange,
    /// Only on sketch pages, where most of the others are not.
    Sketch,
    Help,
}

impl Menu {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::File, "File"),
        (Self::Edit, "Edit"),
        (Self::View, "View"),
        (Self::Insert, "Insert"),
        (Self::Images, "Images"),
        (Self::Text, "Text"),
        (Self::Arrange, "Arrange"),
        (Self::Sketch, "Sketch Page"),
        (Self::Help, "Help"),
    ];
}

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

pub struct Entry {
    pub command: Command,
    /// Its name in the settings file and on the command line.
    pub id: &'static str,
    pub name: &'static str,
    pub menu: Menu,
    /// Entries of one group stand together; lines go between groups.
    pub group: u8,
    pub keys: &'static [(Modifiers, Key)],
}

macro_rules! commands {
    ($($command:ident, $id:literal, $name:literal, $menu:ident $group:literal,
       [$($modifiers:ident + $key:ident),*];)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Command { $($command),* }

        pub const COMMANDS: &[Entry] = &[$(Entry {
            command: Command::$command,
            id: $id,
            name: $name,
            menu: Menu::$menu,
            group: $group,
            keys: &[$(($modifiers, Key::$key)),*],
        }),*];
    };
}

commands! {
    New, "file.new", "New Board", File 0, [CTRL + N];
    Open, "file.open", "Open…", File 0, [CTRL + O];
    Save, "file.save", "Save", File 1, [CTRL + S];
    SaveAs, "file.save_as", "Save As…", File 1, [CTRL_SHIFT + S];
    Compact, "file.compact", "Compact File…", File 1, [];
    Export, "file.export", "Export Board as Picture…", File 2, [CTRL_SHIFT + E];
    ExportPictures, "file.export_pictures", "Export Pictures to a Folder…", File 2, [];
    Settings, "file.settings", "Settings…", File 3, [CTRL + Comma];
    Quit, "file.quit", "Quit", File 4, [CTRL + Q];

    Undo, "edit.undo", "Undo", Edit 0, [CTRL + Z];
    Redo, "edit.redo", "Redo", Edit 0, [CTRL_SHIFT + Z, CTRL + Y];
    Cut, "edit.cut", "Cut", Edit 1, [CTRL + X];
    Copy, "edit.copy", "Copy", Edit 1, [CTRL + C];
    Paste, "edit.paste", "Paste", Edit 1, [CTRL + V];
    Delete, "edit.delete", "Delete", Edit 1, [NONE + Delete, NONE + Backspace];
    SelectAll, "edit.select_all", "Select All", Edit 2, [CTRL + A];
    SelectNone, "edit.select_none", "Select Nothing", Edit 2, [CTRL_SHIFT + A];
    Find, "edit.find", "Find…", Edit 3, [CTRL + F];
    FindNext, "edit.find_next", "Find Next", Edit 3, [NONE + F3];
    FindPrevious, "edit.find_previous", "Find Previous", Edit 3, [SHIFT + F3];
    LastTool, "edit.last_tool", "Repeat Last Tool", Edit 4, [NONE + Space];

    SeeAll, "view.all", "See Everything", View 0, [NONE + Num1];
    SeeSelection, "view.selection", "See the Selection", View 0, [NONE + Num2];
    ZoomIn, "view.zoom_in", "Zoom In", View 0, [CTRL + Equals, CTRL + Plus];
    ZoomOut, "view.zoom_out", "Zoom Out", View 0, [CTRL + Minus];
    Grid, "view.grid", "Show Grid", View 1, [];
    SnapToGrid, "view.snap_to_grid", "Snap to Grid", View 1, [SHIFT + G];
    Reading, "view.fast_reading", "Fast Reading", View 1, [CTRL_SHIFT + B];
    Layers, "view.layers", "Layers", View 2, [CTRL + J];
    Legend, "view.legend", "Legend", View 2, [CTRL + L];
    Pdfs, "view.pdfs", "PDF Library", View 2, [];
    Music, "view.music", "Music Player", View 2, [CTRL_SHIFT + M];
    Calculator, "view.calculator", "Calculator", View 2, [];
    Clock, "view.clock", "Clock", View 2, [];
    PinsPanel, "view.pins", "Fold the Pins Away", View 2, [CTRL_SHIFT + P];
    FullScreen, "view.full_screen", "Full Screen", View 3, [NONE + F11];
    OnTop, "view.on_top", "Always on Top", View 3, [];
    HideMenu, "view.hide_menu", "Hide the Menu", View 3, [];
    MoveWindow, "view.move_window", "Move the Window", View 3, [CTRL + M];
    NextPage, "view.next_page", "Next Page", View 4, [CTRL + ArrowRight, CTRL + PageDown];
    PreviousPage, "view.previous_page", "Previous Page", View 4, [CTRL + ArrowLeft, CTRL + PageUp];

    InsertPictures, "insert.pictures", "Pictures or PDF…", Insert 0, [CTRL + I];
    InsertNote, "insert.note", "Note", Insert 0, [CTRL + T];
    InsertTasks, "insert.tasks", "Task List", Insert 0, [CTRL_SHIFT + T];
    InsertTable, "insert.table", "Table", Insert 0, [ALT + T];
    Sketch, "insert.sketch", "Sketch", Insert 1, [];
    Line, "insert.line", "Line", Insert 1, [];
    Curve, "insert.curve", "Curve", Insert 1, [];
    Arrow, "insert.arrow", "Arrow", Insert 1, [];
    CurvedArrow, "insert.curved_arrow", "Curved Arrow", Insert 1, [];
    Circle, "insert.circle", "Circle", Insert 2, [];
    Square, "insert.square", "Square", Insert 2, [];
    Triangle, "insert.triangle", "Triangle", Insert 2, [];
    Pentagon, "insert.pentagon", "Pentagon", Insert 2, [];
    Hexagon, "insert.hexagon", "Hexagon", Insert 2, [];
    NewPage, "insert.page", "Page", Insert 3, [CTRL_SHIFT + N];
    NewSketch, "insert.sketch_page", "Sketch Page", Insert 3, [];
    DuplicatePage, "insert.duplicate_page", "Duplicate Page", Insert 3, [];

    Crop, "images.crop", "Crop", Images 0, [SHIFT + C];
    Gray, "images.gray", "Grey", Images 0, [NONE + G];
    Caption, "images.caption", "Caption", Images 0, [];
    ThickerOutline, "images.thicker_outline", "Thicker Outline", Images 1, [];
    ThinnerOutline, "images.thinner_outline", "Thinner Outline", Images 1, [];
    MoreOpaque, "images.more_opaque", "More Opaque", Images 1, [];
    LessOpaque, "images.less_opaque", "More Transparent", Images 1, [];
    LinkCard, "images.link_card", "Show Link as Card", Images 2, [];
    LinkText, "images.link_text", "Show Link as Text", Images 2, [];
    NextPdfPage, "images.next_page", "Next Page of the PDF", Images 3, [];
    PreviousPdfPage, "images.previous_page", "Previous Page of the PDF", Images 3, [];
    SaveOriginal, "images.save_original", "Save the Original File…", Images 4, [];

    EditText, "text.edit", "Edit Text", Text 9, [NONE + T];
    Bold, "text.bold", "Bold", Text 0, [CTRL + B];
    Italic, "text.italic", "Italic", Text 0, [];
    Underline, "text.underline", "Underline", Text 0, [CTRL + U];
    Strike, "text.strike", "Strikethrough", Text 0, [];
    Larger, "text.larger", "Larger", Text 1, [];
    Smaller, "text.smaller", "Smaller", Text 1, [];
    TextSize, "text.one_size", "One Text Size…", Text 1, [];
    AlignLeft, "text.left", "Align Left", Text 2, [];
    AlignCenter, "text.center", "Align to the Middle", Text 2, [];
    AlignRight, "text.right", "Align Right", Text 2, [];
    List, "text.list", "List", Text 3, [];
    NumberedList, "text.numbered_list", "Numbered List", Text 3, [];
    Tasks, "text.tasks", "Tasks", Text 3, [];
    NumberTasks, "text.number_tasks", "Number the Tasks", Text 3, [];
    SpaceOut, "text.space_out", "Space Out Lines", Text 3, [];
    Title, "text.title", "Title", Text 4, [];
    LinkPreview, "text.link_preview", "Show Link Preview", Text 4, [];
    Pin, "text.pin", "Pin to the Window", Text 4, [CTRL + P];

    Group, "arrange.group", "Group", Arrange 0, [CTRL + G];
    Ungroup, "arrange.ungroup", "Ungroup", Arrange 0, [CTRL_SHIFT + G];
    Lock, "arrange.lock", "Lock Group", Arrange 0, [];
    ToTop, "arrange.top", "Bring to the Top", Arrange 1, [NONE + PageUp];
    ToBottom, "arrange.bottom", "Send to the Bottom", Arrange 1, [NONE + PageDown];
    FlipHorizontal, "arrange.flip_horizontal", "Flip Left to Right", Arrange 2, [NONE + H];
    FlipVertical, "arrange.flip_vertical", "Flip Upside Down", Arrange 2, [NONE + V];
    TurnRight, "arrange.turn_right", "Turn Right", Arrange 2, [];
    TurnLeft, "arrange.turn_left", "Turn Left", Arrange 2, [];
    Reset, "arrange.reset", "Reset Size and Turn", Arrange 2, [NONE + R];
    ArrangeOptimal, "arrange.optimal", "Arrange Close Together", Arrange 3, [];
    ArrangeRow, "arrange.row", "Arrange in a Row", Arrange 3, [];
    ArrangeColumn, "arrange.column", "Arrange in a Column", Arrange 3, [];
    ArrangeGrid, "arrange.grid", "Arrange in a Square", Arrange 3, [];
    SameHeight, "arrange.same_height", "Same Height", Arrange 4, [SHIFT + H];
    SameWidth, "arrange.same_width", "Same Width", Arrange 4, [SHIFT + W];
    SameSize, "arrange.same_size", "Same Size", Arrange 4, [SHIFT + S];

    CopySketch, "sketch.copy", "Copy the Sketch", Sketch 0, [];
    CopyLayer, "sketch.copy_layer", "Copy This Layer", Sketch 0, [CTRL_SHIFT + C];
    Pencil, "sketch.pencil", "Pencil", Sketch 1, [NONE + P];
    Pen, "sketch.pen", "Pen", Sketch 1, [NONE + N];
    Marker, "sketch.marker", "Marker", Sketch 1, [NONE + K];
    Paint, "sketch.brush", "Brush", Sketch 1, [NONE + B];
    Airbrush, "sketch.airbrush", "Airbrush", Sketch 1, [NONE + A];
    Smudge, "sketch.smudge", "Smudge", Sketch 1, [NONE + S];
    Eraser, "sketch.eraser", "Eraser", Sketch 1, [NONE + E];
    Fill, "sketch.fill", "Fill", Sketch 2, [NONE + G];
    PickColor, "sketch.pick", "Pick a Colour", Sketch 2, [NONE + I];
    PaintLine, "sketch.line", "Straight Line", Sketch 2, [NONE + L];
    PaintBox, "sketch.rectangle", "Rectangle", Sketch 2, [NONE + U];
    PaintOval, "sketch.ellipse", "Ellipse", Sketch 2, [NONE + O];
    ChooseBox, "sketch.select", "Select a Rectangle", Sketch 3, [NONE + M];
    Lasso, "sketch.lasso", "Lasso", Sketch 3, [NONE + Q];
    TurnChoice, "sketch.invert", "Invert the Selection", Sketch 3, [CTRL_SHIFT + I];
    MoveLayer, "sketch.move", "Move and Resize", Sketch 3, [NONE + V];
    ThinnerBrush, "sketch.smaller", "Smaller Brush", Sketch 4, [NONE + OpenBracket];
    ThickerBrush, "sketch.larger", "Larger Brush", Sketch 4, [NONE + CloseBracket];
    Mirror, "sketch.mirror", "Paint Both Sides", Sketch 4, [NONE + Y];
    NewLayer, "sketch.new_layer", "New Layer", Sketch 5, [CTRL_SHIFT + L];
    DuplicateLayer, "sketch.duplicate_layer", "Duplicate Layer", Sketch 5, [CTRL + D];
    MergeLayer, "sketch.merge_layer", "Merge with the Layer Below", Sketch 5, [CTRL + E];
    DeleteLayer, "sketch.delete_layer", "Delete Layer", Sketch 5, [];
    TurnViewLeft, "sketch.view_left", "Turn the Paper Left", Sketch 6, [NONE + Comma];
    TurnViewRight, "sketch.view_right", "Turn the Paper Right", Sketch 6, [NONE + Period];
    FlipView, "sketch.view_mirrored", "See It Mirrored", Sketch 6, [NONE + F];
    UprightView, "sketch.view_upright", "Paper Upright", Sketch 6, [NONE + Num0];

    Assistant, "help.assistant", "Connect to AI…", Help 0, [];
    Updates, "help.updates", "Look for a New Version", Help 1, [];
    News, "help.news", "What Is New", Help 1, [];
    Tutorial, "help.tutorial", "Tutorial", Help 0, [];
    Hints, "help.hints", "Shortcuts", Help 0, [NONE + F1];
    About, "help.about", "About BoardCraft", Help 0, [];
}

pub fn entry(command: Command) -> &'static Entry {
    COMMANDS
        .iter()
        .find(|entry| entry.command == command)
        .unwrap_or(&COMMANDS[0])
}

/// Whether two commands can be asked for on the same page. Those of sketch
/// pages have their keys there before all others.
pub fn meet(one: Command, other: Command) -> bool {
    let is_sketch = |command| entry(command).menu == Menu::Sketch;
    is_sketch(one) == is_sketch(other)
}

/// Commands that also do something on a sketch page.
pub fn is_on_sketches(command: Command) -> bool {
    use Command as C;
    entry(command).menu == Menu::Sketch
        || matches!(entry(command).menu, Menu::File | Menu::Help)
        || matches!(
            command,
            C::Undo
                | C::Redo
                | C::Cut
                | C::Copy
                | C::Paste
                | C::Delete
                | C::SelectAll
                | C::SelectNone
                | C::LastTool
                | C::SeeAll
                | C::ZoomIn
                | C::ZoomOut
                | C::Layers
                | C::Music
                | C::Calculator
                | C::Clock
                | C::FullScreen
                | C::OnTop
                | C::HideMenu
                | C::InsertPictures
                | C::NewPage
                | C::NewSketch
                | C::DuplicatePage
                | C::NextPage
                | C::PreviousPage
                | C::ToTop
                | C::ToBottom
                | C::FlipHorizontal
                | C::FlipVertical
                | C::TurnLeft
                | C::TurnRight
        )
}

pub fn by_id(id: &str) -> Option<Command> {
    let entry = COMMANDS.iter().find(|entry| entry.id == id)?;
    Some(entry.command)
}

/// The keys of every command, with the changes from the settings.
pub struct Shortcuts {
    keys: Vec<(KeyboardShortcut, Command)>,
}

impl Shortcuts {
    pub fn new(changed: &[(String, String)]) -> Self {
        let mut keys = Vec::new();
        for entry in COMMANDS {
            match changed.iter().find(|(id, _)| id == entry.id) {
                Some((_, text)) => {
                    keys.extend(read_keys(text).map(|keys| (keys, entry.command)));
                }
                None => keys.extend(entry.keys.iter().map(|(modifiers, key)| {
                    (KeyboardShortcut::new(*modifiers, *key), entry.command)
                })),
            }
        }
        // Ctrl+Shift+Z is tried before Ctrl+Z.
        let count = |keys: &KeyboardShortcut| {
            let m = keys.modifiers;
            [m.alt, m.shift, m.command, m.ctrl]
                .iter()
                .filter(|on| **on)
                .count()
        };
        keys.sort_by_key(|(keys, _)| std::cmp::Reverse(count(keys)));
        Self { keys }
    }

    pub fn all(&self) -> &[(KeyboardShortcut, Command)] {
        &self.keys
    }

    pub fn of(&self, command: Command) -> Option<KeyboardShortcut> {
        // The first in the table, whatever the order of trying is.
        let first = entry(command).keys.first();
        let first = first.map(|(modifiers, key)| KeyboardShortcut::new(*modifiers, *key));
        let mut mine = self.keys.iter().filter(|(_, other)| *other == command);
        let any = mine.clone().next().map(|(keys, _)| *keys);
        mine.find(|(keys, _)| Some(*keys) == first)
            .map(|(keys, _)| *keys)
            .or(any)
    }

    pub fn text(&self, command: Command) -> String {
        // The keys that zoom change words while there are some to change, and
        // copying on a sketch page copies the sketch.
        let shared = match command {
            Command::Larger => Some(Command::ZoomIn),
            Command::Smaller => Some(Command::ZoomOut),
            Command::CopySketch => Some(Command::Copy),
            _ => None,
        };
        let keys = self.of(command);
        let keys = keys.or_else(|| self.of(shared?));
        keys.map(write_keys).unwrap_or_default()
    }

    /// The same, or nothing where a command of sketch pages has these keys.
    pub fn text_on_page(&self, command: Command, is_sketch: bool) -> String {
        let mine = self.of(command);
        let is_taken = is_sketch
            && self.keys.iter().any(|(keys, other)| {
                Some(*keys) == mine && *other != command && entry(*other).menu == Menu::Sketch
            });
        if is_taken && entry(command).menu != Menu::Sketch {
            return String::new();
        }
        self.text(command)
    }
}

/// What the key for shortcuts is called on this system.
pub const CTRL_NAME: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// Words that name that key, with the name it has here.
pub fn with_key_names(words: &str) -> String {
    words.replace("Ctrl+", &format!("{CTRL_NAME}+"))
}

/// `Ctrl+Shift+G`
pub fn write_keys(keys: KeyboardShortcut) -> String {
    let mut text = String::new();
    let m = keys.modifiers;
    for (on, name) in [
        (m.command || m.ctrl, CTRL_NAME),
        (m.alt, "Alt"),
        (m.shift, "Shift"),
    ] {
        if on {
            text.push_str(name);
            text.push('+');
        }
    }
    text.push_str(match keys.logical_key {
        Key::Equals => "=",
        Key::Plus => "+",
        Key::Minus => "-",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Delete => "Del",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDown",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        key => key.name(),
    });
    text
}

pub fn read_keys(text: &str) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut rest = text.trim();
    while let Some((name, after)) = rest.split_once('+').filter(|(_, after)| !after.is_empty()) {
        modifiers = modifiers.plus(match name {
            "Ctrl" | "Cmd" => CTRL,
            "Alt" => ALT,
            "Shift" => SHIFT,
            _ => return None,
        });
        rest = after;
    }
    let key = match rest {
        "=" => Key::Equals,
        "+" => Key::Plus,
        "-" => Key::Minus,
        "," => Key::Comma,
        "." => Key::Period,
        "Del" => Key::Delete,
        "PgUp" => Key::PageUp,
        "PgDown" => Key::PageDown,
        "←" => Key::ArrowLeft,
        "→" => Key::ArrowRight,
        "↑" => Key::ArrowUp,
        "↓" => Key::ArrowDown,
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        name => Key::from_name(name)?,
    };
    Some(KeyboardShortcut::new(modifiers, key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_command_has_its_own_name_and_keys() {
        let ids: HashSet<&str> = COMMANDS.iter().map(|entry| entry.id).collect();
        assert_eq!(ids.len(), COMMANDS.len());
        let mut seen = HashSet::new();
        for entry in COMMANDS {
            for (modifiers, key) in entry.keys {
                let text = write_keys(KeyboardShortcut::new(*modifiers, *key));
                let place = (text.clone(), entry.menu == Menu::Sketch);
                assert!(seen.insert(place), "{text} is there twice");
            }
        }
    }

    #[test]
    fn keys_of_sketch_pages_hide_nothing_that_is_needed_there() {
        let keys = |entry: &Entry| -> Vec<String> {
            let keys = entry.keys.iter();
            keys.map(|(modifiers, key)| write_keys(KeyboardShortcut::new(*modifiers, *key)))
                .collect()
        };
        let (own, others): (Vec<_>, Vec<_>) = COMMANDS
            .iter()
            .filter(|entry| is_on_sketches(entry.command))
            .partition(|entry| entry.menu == Menu::Sketch);
        let own: HashSet<String> = own.into_iter().flat_map(keys).collect();
        for entry in others {
            let hidden = keys(entry).into_iter().find(|keys| own.contains(keys));
            // V moves there, as in every painting program. Turning a layer
            // upside down has its button beside it.
            let expected = (entry.command == Command::FlipVertical).then(|| "V".to_owned());
            assert_eq!(hidden, expected, "{}", entry.name);
        }
        let shortcuts = Shortcuts::new(&[]);
        assert_eq!(shortcuts.text_on_page(Command::FlipVertical, true), "");
        assert_eq!(shortcuts.text_on_page(Command::FlipVertical, false), "V");
        assert_eq!(shortcuts.text_on_page(Command::MoveLayer, true), "V");
    }

    #[test]
    fn keys_can_be_written_and_read() {
        for (modifiers, key) in COMMANDS.iter().flat_map(|entry| entry.keys) {
            let keys = KeyboardShortcut::new(*modifiers, *key);
            assert_eq!(read_keys(&write_keys(keys)), Some(keys));
        }
        assert_eq!(read_keys("Ctrl+Nothing"), None);
    }

    #[test]
    fn a_changed_shortcut_replaces_the_usual_one() {
        let changed = [("file.save".to_owned(), "Ctrl+K".to_owned())];
        let shortcuts = Shortcuts::new(&changed);
        assert_eq!(shortcuts.text(Command::Save), format!("{CTRL_NAME}+K"));
        assert_eq!(shortcuts.text(Command::Undo), format!("{CTRL_NAME}+Z"));
        let none = [("file.save".to_owned(), String::new())];
        assert_eq!(Shortcuts::new(&none).text(Command::Save), "");
    }
}
