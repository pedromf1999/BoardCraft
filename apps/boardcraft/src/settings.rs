//! What is remembered on this computer: how the window looks and works,
//! and nothing of the boards.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use board_core::board::Color;
use board_core::clock::Alarm;
use board_core::spelling::language;
use board_sketch::brush::{Brush, Kind, LARGEST, SMALLEST};
use serde_json::{Map, Value, json};

use crate::settings_window::Tab;

const RECENT_BOARDS: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    /// The language of the program, or `auto` for that of the computer.
    pub language: String,
    pub canvas: Color,
    pub grid: bool,
    pub grid_dots: bool,
    pub grid_size: f64,
    pub grid_color: Color,
    pub snap_to_grid: bool,
    /// The colours of the window. `canvas` and `grid_color` are those of the
    /// theme in use; the other themes keep theirs in `theme_boards`.
    pub theme: Theme,
    pub theme_boards: BTreeMap<String, [Color; 2]>,
    /// Panels, words and highlights of the person's own theme.
    custom_colors: Option<[Color; 3]>,
    /// Turning the wheel towards you comes closer.
    pub wheel_pulls: bool,
    /// How much one notch of the wheel zooms, from 1 to 10.
    pub wheel_speed: f64,
    /// A 3D mouse: whether it is used, and its two speeds, from 1 to 10.
    pub puck: bool,
    pub puck_move_speed: f64,
    pub puck_zoom_speed: f64,
    /// Lifting its cap zooms, and not pulling it.
    pub puck_lift_zooms: bool,
    /// Left and right, up and down, zoom.
    pub puck_inverted: [bool; 3],
    /// One finger moves the board, and does not work like the mouse.
    pub finger_moves: bool,
    pub fingers_zoom: bool,
    pub fingers_draw: bool,
    pub large_buttons: bool,
    /// A pen that presses harder draws thicker lines.
    pub pen_pressure: bool,
    pub pen_button: SideButton,
    pub pen_erases: bool,
    /// Between elements that are arranged, in pixels of their usual size.
    pub gap: f64,
    /// Bold beginnings of words.
    pub reading: bool,
    /// New notes, drawings and words get the last colours used.
    pub note_color: Color,
    pub line_color: Color,
    pub line_width: f64,
    /// What new shapes are filled with.
    pub fill_color: Option<Color>,
    /// The brushes of sketch pages as they were left, and their colour.
    pub sketch_brushes: Vec<Brush>,
    pub sketch_color: Color,
    /// The panel with the layers of a sketch.
    pub sketch_layers: bool,
    pub link_previews: bool,
    /// Underline words that are not known, while a note is written.
    pub spelling: bool,
    /// Correct common slips while writing.
    pub corrects_slips: bool,
    /// The languages of the notes. The second may be empty, for none.
    pub languages: [String; 2],
    /// The size of words in the Pins panel, in points.
    pub pin_points: f64,
    /// The one size of all text on new boards, if they have one.
    pub text_size: Option<f64>,
    /// Where the toolbar is: which corner is closest, and how far it is
    /// from it.
    pub bar_corner: [f32; 2],
    pub bar_offset: [f32; 2],
    pub bar_upright: bool,
    /// The music player, and where on the board it is: how far across and
    /// down, from 0 to 1.
    pub music: bool,
    pub music_corner: [f32; 2],
    /// The same for the calculator.
    pub calculator: bool,
    pub calculator_place: [f32; 2],
    /// 1 is its usual size.
    pub calculator_size: f64,
    /// The same for the clock.
    pub clock: bool,
    pub clock_size: f64,
    /// Whether it shows only the time.
    pub clock_small: bool,
    pub clock_place: [f32; 2],
    /// What the timer was set to last.
    pub timer_seconds: u64,
    pub alarms: Vec<Alarm>,
    /// The panel at the side, and the legend under the layers in it.
    pub side_width: f32,
    pub legend_height: f32,
    pub pdfs_height: f32,
    /// Whether to look for a new version every day, or not asked yet.
    pub update_looks: Option<bool>,
    /// When that was done last, in seconds since 1970.
    pub update_looked: u64,
    /// The version that ran here last, or nothing before that was kept.
    pub last_version: String,
    /// Nothing was kept yet: BoardCraft is new here.
    pub is_first: bool,
    pub show_hints: bool,
    pub hide_menu: bool,
    pub always_on_top: bool,
    /// Save boards that have a file every so many minutes.
    pub autosave: bool,
    pub autosave_minutes: f64,
    /// How large buttons and menus are, or `None` to go with the window.
    pub interface_size: Option<f64>,
    /// Shortcuts that were changed: the command's id and its keys.
    pub shortcuts: Vec<(String, String)>,
    /// Keys of a newer version.
    extra: Map<String, Value>,
    file: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Custom,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::Custom];

    fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Custom => "custom",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.name() == name)
    }

    /// The board and its grid.
    fn board(self) -> [Color; 2] {
        match self {
            Self::Light => [Color([235, 236, 238, 255]), Color([0, 0, 0, 56])],
            _ => [Color([0x27, 0x27, 0x27, 255]), Color([255, 255, 255, 38])],
        }
    }
}

/// What the button on the side of a pen does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideButton {
    #[default]
    Menu,
    Move,
    /// The same as without it.
    Tip,
}

impl SideButton {
    fn name(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Move => "move",
            Self::Tip => "tip",
        }
    }

    fn named(name: &str) -> Option<Self> {
        let mut all = [Self::Menu, Self::Move, Self::Tip].into_iter();
        all.find(|button| button.name() == name)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            language: crate::language::AUTO.to_owned(),
            canvas: Theme::Dark.board()[0],
            grid: true,
            grid_dots: true,
            grid_size: 100.0,
            grid_color: Theme::Dark.board()[1],
            snap_to_grid: false,
            theme: Theme::Dark,
            theme_boards: BTreeMap::new(),
            custom_colors: None,
            wheel_pulls: true,
            wheel_speed: 5.0,
            puck: true,
            puck_move_speed: 5.0,
            puck_zoom_speed: 5.0,
            puck_lift_zooms: false,
            puck_inverted: [false; 3],
            finger_moves: true,
            fingers_zoom: true,
            fingers_draw: true,
            large_buttons: false,
            pen_pressure: true,
            pen_button: SideButton::Menu,
            pen_erases: true,
            gap: 8.0,
            reading: false,
            note_color: Color([52, 52, 52, 255]),
            line_color: Color([235, 87, 87, 255]),
            line_width: 4.0,
            sketch_brushes: Kind::ALL.map(Brush::usual).to_vec(),
            sketch_color: Color::BLACK,
            sketch_layers: true,
            fill_color: None,
            link_previews: true,
            spelling: true,
            corrects_slips: true,
            languages: ["pt-pt".to_owned(), "en".to_owned()],
            pin_points: 14.0,
            text_size: None,
            bar_corner: [0.0, 0.0],
            bar_offset: [12.0, 12.0],
            bar_upright: false,
            music: false,
            music_corner: [1.0, 1.0],
            calculator: false,
            calculator_place: [1.0, 1.0],
            calculator_size: 1.0,
            clock: false,
            clock_size: 1.0,
            clock_small: false,
            clock_place: [0.0, 1.0],
            timer_seconds: 300,
            alarms: Vec::new(),
            side_width: 260.0,
            legend_height: 220.0,
            pdfs_height: 300.0,
            update_looks: None,
            update_looked: 0,
            last_version: String::new(),
            is_first: false,
            show_hints: true,
            hide_menu: false,
            always_on_top: false,
            autosave: true,
            autosave_minutes: 5.0,
            interface_size: None,
            shortcuts: Vec::new(),
            extra: Map::new(),
            file: None,
        }
    }
}

pub use board_core::door::settings_folder as folder;

impl Settings {
    pub fn load() -> Self {
        let Some(file) = folder().map(|folder| folder.join("settings.json")) else {
            return Self::default();
        };
        let is_first = !file.exists();
        let stored = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Map<String, Value>>(&bytes).ok())
            .unwrap_or_default();
        let mut settings = Self::from_map(stored);
        settings.file = Some(file);
        settings.is_first = is_first;
        settings
    }

    fn from_map(mut stored: Map<String, Value>) -> Self {
        let mut settings = Self::default();
        let mut take = |key: &str| stored.shift_remove(key);
        macro_rules! read {
            ($field:ident, $read:expr) => {
                if let Some(value) = take(stringify!($field)).as_ref().and_then($read) {
                    settings.$field = value;
                }
            };
        }
        let pair = |value: &Value| {
            let list = value.as_array()?;
            Some([
                list.first()?.as_f64()? as f32,
                list.get(1)?.as_f64()? as f32,
            ])
        };
        let between =
            |low: f64, high: f64| move |value: &Value| Some(value.as_f64()?.clamp(low, high));
        read!(recent, |value| Some(
            value
                .as_array()?
                .iter()
                .filter_map(|path| Some(PathBuf::from(path.as_str()?)))
                .collect()
        ));
        read!(language, |value| Some(value.as_str()?.to_owned()));
        read!(canvas, Color::from_json);
        read!(grid, Value::as_bool);
        read!(grid_dots, Value::as_bool);
        read!(grid_size, between(4.0, 10_000.0));
        read!(grid_color, Color::from_json);
        read!(snap_to_grid, Value::as_bool);
        read!(theme, |value| Theme::named(value.as_str()?));
        read!(custom_colors, |value| colors(value).map(Some));
        read!(theme_boards, |value| {
            let boards = value.as_object()?.iter();
            Some(
                boards
                    .filter_map(|(name, board)| Some((name.clone(), colors(board)?)))
                    .collect(),
            )
        });
        read!(wheel_pulls, Value::as_bool);
        read!(wheel_speed, between(1.0, 10.0));
        read!(puck, Value::as_bool);
        read!(puck_move_speed, between(1.0, 10.0));
        read!(puck_zoom_speed, between(1.0, 10.0));
        read!(puck_lift_zooms, Value::as_bool);
        read!(puck_inverted, |value| {
            let one = |at: usize| value.get(at)?.as_bool();
            Some([one(0)?, one(1)?, one(2)?])
        });
        read!(finger_moves, Value::as_bool);
        read!(fingers_zoom, Value::as_bool);
        read!(fingers_draw, Value::as_bool);
        read!(large_buttons, Value::as_bool);
        read!(pen_pressure, Value::as_bool);
        read!(pen_button, |value| SideButton::named(value.as_str()?));
        read!(pen_erases, Value::as_bool);
        read!(gap, between(0.0, 1000.0));
        read!(reading, Value::as_bool);
        read!(note_color, Color::from_json);
        read!(line_color, Color::from_json);
        read!(line_width, between(0.5, 100.0));
        read!(fill_color, |value: &Value| Some(Color::from_json(value)));
        read!(sketch_brushes, |value| Some(brushes(value)));
        read!(sketch_color, Color::from_json);
        read!(sketch_layers, Value::as_bool);
        read!(link_previews, Value::as_bool);
        read!(spelling, Value::as_bool);
        read!(corrects_slips, Value::as_bool);
        read!(languages, |value| {
            let id = |at: usize| Some(value.get(at)?.as_str()?.to_owned());
            // The first one has to be there.
            language(&id(0)?).map(|first| [first.id.to_owned(), id(1).unwrap_or_default()])
        });
        read!(pin_points, between(6.0, 48.0));
        read!(text_size, |value| Some(
            value.as_f64().and_then(board_core::letters::valid)
        ));
        read!(bar_corner, pair);
        read!(bar_offset, pair);
        read!(bar_upright, Value::as_bool);
        read!(music, Value::as_bool);
        read!(music_corner, pair);
        read!(calculator, Value::as_bool);
        read!(calculator_place, pair);
        read!(calculator_size, between(0.7, 2.0));
        read!(clock, Value::as_bool);
        read!(clock_size, between(0.7, 2.0));
        read!(clock_small, Value::as_bool);
        read!(clock_place, pair);
        read!(timer_seconds, |value| Some(value.as_u64()?.min(359_999)));
        read!(alarms, |value| Some(
            value.as_array()?.iter().filter_map(alarm).collect()
        ));
        read!(side_width, |value| between(180.0, 600.0)(value)
            .map(|size| size as f32));
        read!(legend_height, |value| between(90.0, 4000.0)(value)
            .map(|size| size as f32));
        read!(pdfs_height, |value| between(100.0, 4000.0)(value)
            .map(|size| size as f32));
        read!(update_looks, |value| value.as_bool().map(Some));
        read!(update_looked, Value::as_u64);
        read!(last_version, |value| Some(value.as_str()?.to_owned()));
        read!(show_hints, Value::as_bool);
        read!(hide_menu, Value::as_bool);
        read!(always_on_top, Value::as_bool);
        read!(autosave, Value::as_bool);
        read!(autosave_minutes, between(1.0, 120.0));
        read!(interface_size, |value| between(0.5, 3.0)(value).map(Some));
        read!(shortcuts, |value| Some(
            value
                .as_object()?
                .iter()
                .filter_map(|(id, keys)| Some((id.clone(), keys.as_str()?.to_owned())))
                .collect()
        ));
        settings.extra = stored;
        settings
    }

    /// An empty board, as they are to be.
    pub fn new_board(&self) -> board_core::board::Board {
        let mut board = board_core::board::Board::default();
        board.set_text_size(self.text_size);
        board
    }

    fn to_map(&self) -> Map<String, Value> {
        let recent: Vec<Value> = self
            .recent
            .iter()
            .map(|path| path.to_string_lossy().into())
            .collect();
        let shortcuts: Map<String, Value> = self
            .shortcuts
            .iter()
            .map(|(id, keys)| (id.clone(), keys.as_str().into()))
            .collect();
        let known = json!({
            "recent": recent,
            "canvas": self.canvas.to_json(),
            "grid": self.grid,
            "grid_dots": self.grid_dots,
            "grid_size": self.grid_size,
            "grid_color": self.grid_color.to_json(),
            "snap_to_grid": self.snap_to_grid,
            "wheel_pulls": self.wheel_pulls,
            "wheel_speed": self.wheel_speed,
            "puck": self.puck,
            "puck_move_speed": self.puck_move_speed,
            "puck_zoom_speed": self.puck_zoom_speed,
            "puck_lift_zooms": self.puck_lift_zooms,
            "puck_inverted": self.puck_inverted,
            "finger_moves": self.finger_moves,
            "fingers_zoom": self.fingers_zoom,
            "fingers_draw": self.fingers_draw,
            "large_buttons": self.large_buttons,
            "pen_pressure": self.pen_pressure,
            "pen_button": self.pen_button.name(),
            "pen_erases": self.pen_erases,
            "gap": self.gap,
            "reading": self.reading,
            "note_color": self.note_color.to_json(),
            "line_color": self.line_color.to_json(),
            "line_width": self.line_width,
            "fill_color": self.fill_color.map(Color::to_json),
            "sketch_brushes": brushes_to_json(&self.sketch_brushes),
            "sketch_color": self.sketch_color.to_json(),
            "sketch_layers": self.sketch_layers,
            "link_previews": self.link_previews,
            "spelling": self.spelling,
            "corrects_slips": self.corrects_slips,
            "languages": self.languages,
            "pin_points": self.pin_points,
            "text_size": self.text_size,
            "bar_corner": self.bar_corner,
            "bar_offset": self.bar_offset,
            "bar_upright": self.bar_upright,
            "music": self.music,
            "music_corner": self.music_corner,
            "calculator": self.calculator,
            "calculator_place": self.calculator_place,
            "show_hints": self.show_hints,
            "hide_menu": self.hide_menu,
            "always_on_top": self.always_on_top,
            "shortcuts": shortcuts,
        });
        let mut map = self.extra.clone();
        if let Value::Object(known) = known {
            map.extend(known);
        }
        map.insert("theme".to_owned(), self.theme.name().into());
        map.insert("autosave".to_owned(), self.autosave.into());
        map.insert("autosave_minutes".to_owned(), self.autosave_minutes.into());
        let boards = self.theme_boards.iter();
        let boards = boards.map(|(name, board)| (name.clone(), to_json(board)));
        map.insert("theme_boards".to_owned(), boards.collect());
        let custom = self.custom_colors.as_ref().map(|colors| to_json(colors));
        map.insert("custom_colors".to_owned(), custom.into());
        map.insert("language".to_owned(), self.language.as_str().into());
        map.insert("interface_size".to_owned(), self.interface_size.into());
        map.insert("update_looks".to_owned(), self.update_looks.into());
        map.insert("update_looked".to_owned(), self.update_looked.into());
        map.insert("last_version".to_owned(), self.last_version.as_str().into());
        map.insert("calculator_size".to_owned(), self.calculator_size.into());
        map.insert("clock".to_owned(), self.clock.into());
        map.insert("clock_size".to_owned(), self.clock_size.into());
        map.insert("clock_small".to_owned(), self.clock_small.into());
        map.insert("clock_place".to_owned(), json!(self.clock_place));
        map.insert("timer_seconds".to_owned(), self.timer_seconds.into());
        let alarms = self.alarms.iter();
        let alarms = alarms.map(|alarm| json!({"time": alarm.time(), "due": alarm.due}));
        map.insert("alarms".to_owned(), alarms.collect());
        map.insert("side_width".to_owned(), self.side_width.into());
        map.insert("legend_height".to_owned(), self.legend_height.into());
        map.insert("pdfs_height".to_owned(), self.pdfs_height.into());
        map
    }

    /// Writes them next to the old ones first, so that a power cut leaves
    /// one or the other.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = file.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(&self.to_map())?)?;
        std::fs::rename(new, file)
    }

    pub fn brush(&self, kind: Kind) -> Brush {
        let brush = self.sketch_brushes.iter().find(|brush| brush.kind == kind);
        brush.copied().unwrap_or_else(|| Brush::usual(kind))
    }

    pub fn set_brush(&mut self, brush: Brush) {
        let mut all = self.sketch_brushes.iter_mut();
        if let Some(kept) = all.find(|kept| kept.kind == brush.kind) {
            *kept = brush;
        }
    }

    /// Every theme has its own board, which comes back with it.
    pub fn use_theme(&mut self, theme: Theme) {
        if theme == self.theme {
            return;
        }
        if theme == Theme::Custom && self.custom_colors.is_none() {
            // It starts as a copy of the one in use.
            self.custom_colors = Some(crate::theme::Theme::main_colors(self.theme));
            self.theme_boards
                .insert(theme.name().to_owned(), [self.canvas, self.grid_color]);
        }
        self.theme_boards
            .insert(self.theme.name().to_owned(), [self.canvas, self.grid_color]);
        let board = self.theme_boards.get(theme.name()).copied();
        [self.canvas, self.grid_color] = board.unwrap_or(theme.board());
        self.theme = theme;
    }

    pub fn custom_colors(&self) -> [Color; 3] {
        let usual = || crate::theme::Theme::main_colors(Theme::Dark);
        self.custom_colors.unwrap_or_else(usual)
    }

    pub fn custom_colors_mut(&mut self) -> &mut [Color; 3] {
        let now = self.custom_colors();
        self.custom_colors.get_or_insert(now)
    }

    /// The board a theme has at first.
    fn usual_board(&self) -> [Color; 2] {
        let is_light = self.theme == Theme::Custom && self.custom_colors()[0].ink() == Color::BLACK;
        if is_light {
            Theme::Light.board()
        } else {
            self.theme.board()
        }
    }

    /// All as in a new installation, or only what is on one page of the
    /// window. Lists that grew with use are not settings, and stay.
    pub fn reset(&mut self, only: Option<Tab>) {
        let mut new = Self::default();
        let Some(tab) = only else {
            new.recent = std::mem::take(&mut self.recent);
            new.alarms = std::mem::take(&mut self.alarms);
            new.extra = std::mem::take(&mut self.extra);
            new.file = self.file.take();
            new.last_version = std::mem::take(&mut self.last_version);
            *self = new;
            return;
        };
        macro_rules! take {
            ($($field:ident),*) => {{ $( self.$field = new.$field; )* }};
        }
        match tab {
            Tab::General => {
                self.use_theme(Theme::default());
                self.theme_boards.remove(Theme::Custom.name());
                take!(
                    custom_colors,
                    interface_size,
                    always_on_top,
                    hide_menu,
                    autosave,
                    autosave_minutes,
                    reading,
                    link_previews,
                    music,
                    calculator,
                    calculator_size,
                    clock,
                    clock_size,
                    clock_small,
                    update_looks
                );
            }
            Tab::Board => {
                take!(grid, snap_to_grid, grid_dots, grid_size);
                [self.canvas, self.grid_color] = self.usual_board();
            }
            Tab::Elements => take!(
                note_color,
                line_color,
                fill_color,
                gap,
                pin_points,
                text_size,
                sketch_brushes,
                sketch_color
            ),
            Tab::Language => take!(language, languages, spelling, corrects_slips),
            Tab::Mouse => take!(wheel_pulls, wheel_speed),
            Tab::Touch => take!(
                finger_moves,
                fingers_zoom,
                fingers_draw,
                large_buttons,
                pen_pressure,
                pen_button,
                pen_erases
            ),
            Tab::Puck => take!(
                puck,
                puck_move_speed,
                puck_zoom_speed,
                puck_lift_zooms,
                puck_inverted
            ),
            Tab::Shortcuts => take!(shortcuts),
        }
    }

    pub fn opened(&mut self, path: &Path) {
        self.recent.retain(|other| other != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(RECENT_BOARDS);
    }
}

/// `{"time": "07:05", "due": "2026-12-30T07:05:00"}`
fn alarm(value: &Value) -> Option<Alarm> {
    let (hour, minute) = value["time"].as_str()?.split_once(':')?;
    let part = |text: &str, most: u8| text.parse().ok().filter(|part| *part <= most);
    Some(Alarm {
        hour: part(hour, 23)?,
        minute: part(minute, 59)?,
        due: value["due"].as_str().map(str::to_owned),
    })
}

fn colors<const N: usize>(value: &Value) -> Option<[Color; N]> {
    let colors: Option<Vec<Color>> = value.as_array()?.iter().map(Color::from_json).collect();
    colors?.try_into().ok()
}

fn to_json(colors: &[Color]) -> Value {
    colors.iter().map(|color| color.to_json()).collect()
}

/// Every brush, as it was left or as it is at first.
fn brushes(value: &Value) -> Vec<Brush> {
    let read = |kind: Kind| {
        let mut brush = Brush::usual(kind);
        let own = &value[kind.id()];
        let number = |key: &str, now: f32, low: f32, high: f32| {
            let number = own[key].as_f64().map(|number| number as f32);
            number.unwrap_or(now).clamp(low, high)
        };
        let is_on = |key: &str, now: bool| own[key].as_bool().unwrap_or(now);
        brush.size = number("size", brush.size, SMALLEST, LARGEST);
        brush.opacity = number("opacity", brush.opacity, 0.01, 1.0);
        brush.hardness = number("hardness", brush.hardness, 0.0, 1.0);
        brush.steady = number("steady", brush.steady, 0.0, 1.0);
        brush.size_by_pressure = is_on("size_by_pressure", brush.size_by_pressure);
        brush.opacity_by_pressure = is_on("opacity_by_pressure", brush.opacity_by_pressure);
        brush
    };
    Kind::ALL.map(read).to_vec()
}

fn brushes_to_json(brushes: &[Brush]) -> Value {
    let one = |brush: &Brush| {
        let own = json!({
            "size": brush.size,
            "opacity": brush.opacity,
            "hardness": brush.hardness,
            "steady": brush.steady,
            "size_by_pressure": brush.size_by_pressure,
            "opacity_by_pressure": brush.opacity_by_pressure,
        });
        (brush.kind.id().to_owned(), own)
    };
    Value::Object(brushes.iter().map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_theme_keeps_its_own_board() {
        let mine = Color([10, 20, 60, 255]);
        let mut settings = Settings {
            canvas: mine,
            ..Settings::default()
        };
        settings.use_theme(Theme::Light);
        assert_eq!(settings.canvas, Theme::Light.board()[0]);
        settings.canvas = Color::WHITE;
        settings.use_theme(Theme::Dark);
        assert_eq!(settings.canvas, mine);
        settings.use_theme(Theme::Light);
        assert_eq!(settings.canvas, Color::WHITE);
        // One's own starts from the one in use, and that one stays as it is.
        settings.use_theme(Theme::Custom);
        assert_eq!(settings.canvas, Color::WHITE);
        assert_eq!(settings.custom_colors()[0].ink(), Color::BLACK);
        settings.canvas = mine;
        settings.custom_colors_mut()[2] = mine;
        assert_eq!(Settings::from_map(settings.to_map()), settings);
        settings.reset(Some(Tab::Board));
        assert_eq!(settings.canvas, Theme::Light.board()[0]);
        settings.reset(Some(Tab::General));
        assert_eq!((settings.theme, settings.canvas), (Theme::Dark, mine));
        settings.use_theme(Theme::Light);
        assert_eq!(settings.canvas, Color::WHITE);
    }

    #[test]
    fn new_boards_have_the_text_size_that_was_chosen() {
        let mut settings = Settings::default();
        assert_eq!(settings.new_board().text_size, None);
        settings.text_size = Some(20.0);
        assert_eq!(settings.new_board().text_size, Some(20.0));
        settings.reset(Some(Tab::Elements));
        assert_eq!(settings.text_size, None);
    }

    #[test]
    fn settings_come_back_as_they_were_written() {
        let mut settings = Settings {
            language: "pt-pt".to_owned(),
            grid: false,
            calculator: true,
            calculator_place: [0.25, 0.75],
            calculator_size: 1.5,
            clock: true,
            clock_size: 0.8,
            clock_small: true,
            timer_seconds: 90,
            alarms: vec![Alarm::new(7, 5, "2026-12-29T12:00:00"), {
                let mut off = Alarm::new(18, 0, "");
                off.switch(false, "");
                off
            }],
            pdfs_height: 410.0,
            autosave: false,
            autosave_minutes: 12.0,
            interface_size: Some(1.25),
            text_size: Some(24.0),
            wheel_pulls: false,
            line_width: 7.5,
            fill_color: Some(Color([1, 2, 3, 200])),
            update_looks: Some(false),
            update_looked: 1_798_000_000,
            last_version: "0.3.7".to_owned(),
            side_width: 300.5,
            legend_height: 140.0,
            puck_inverted: [false, true, false],
            puck_zoom_speed: 3.0,
            finger_moves: false,
            pen_button: SideButton::Move,
            canvas: Color([1, 2, 3, 255]),
            languages: ["en".to_owned(), String::new()],
            shortcuts: vec![("save".to_owned(), "Ctrl+K".to_owned())],
            ..Settings::default()
        };
        settings.opened(Path::new("a.blk"));
        settings.extra.insert("newer".to_owned(), json!([1]));
        assert_eq!(Settings::from_map(settings.to_map()), settings);
    }

    #[test]
    fn a_reset_leaves_what_grew_with_use() {
        let mut settings = Settings {
            language: "en".to_owned(),
            grid: false,
            wheel_speed: 9.0,
            puck_inverted: [true; 3],
            bar_upright: true,
            pen_erases: false,
            shortcuts: vec![("save".to_owned(), "Ctrl+K".to_owned())],
            ..Settings::default()
        };
        settings.opened(Path::new("a.bcraft"));
        settings.extra.insert("newer".to_owned(), json!([1]));

        let mut one = settings.clone();
        one.reset(Some(Tab::Board));
        let with_grid = Settings {
            grid: true,
            ..settings.clone()
        };
        assert_eq!(one, with_grid);

        // Page by page, all that has a page is as it was at first.
        for (tab, _) in Tab::ALL {
            one.reset(Some(tab));
        }
        assert!(one.bar_upright);
        one.bar_upright = false;
        settings.reset(None);
        assert_eq!(one, settings);
        assert_eq!(settings.recent.len(), 1);
        assert_eq!(settings.extra.len(), 1);
    }

    #[test]
    fn nonsense_in_the_file_is_ignored() {
        let stored = json!({ "grid": 3, "gap": -5, "canvas": "red", "recent": {},
            "alarms": [3, { "time": "25:00" }, { "time": "7" }, { "time": "07:05", "due": 1 }] });
        let Value::Object(stored) = stored else {
            panic!()
        };
        let settings = Settings::from_map(stored);
        assert_eq!(settings.gap, 0.0);
        let alarms: Vec<_> = settings.alarms.iter().map(Alarm::time).collect();
        assert_eq!(alarms, ["07:05"]);
        assert_eq!(settings.canvas, Settings::default().canvas);
    }
}
