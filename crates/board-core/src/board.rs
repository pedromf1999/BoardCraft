//! A board as it is in the file: elements and pages.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::geom::{Point, Transform};

/// Everything read from a board file.
#[derive(Clone, Debug)]
pub struct Board {
    /// Every element of every page, by id. Shared, so that undo can keep
    /// the earlier ones without copying them.
    pub items: BTreeMap<i64, Arc<Item>>,
    /// At least one.
    pub pages: Vec<Page>,
    /// The page that was open when the file was saved: an index into
    /// `pages`.
    pub current_page: usize,
    /// The words kept for word stamps, the same on every page.
    pub stamp_words: Vec<String>,
    /// All letters have this size, in points. `None`: every element has its
    /// own.
    pub text_size: Option<f64>,
    /// No element has ever had this id, or a higher one.
    next_id: i64,
}

impl Default for Board {
    fn default() -> Self {
        Self::new(BTreeMap::new(), vec![Page::new(1, "Page 1")], 0)
    }
}

impl Board {
    pub fn new(items: BTreeMap<i64, Arc<Item>>, pages: Vec<Page>, current_page: usize) -> Self {
        let next_id = items.keys().last().map_or(1, |last| last + 1);
        Self {
            items,
            pages,
            current_page,
            stamp_words: Vec::new(),
            text_size: None,
            next_id,
        }
    }

    pub fn item(&self, id: i64) -> Option<&Item> {
        self.items.get(&id).map(Arc::as_ref)
    }

    /// An id for a new element. Ids are never used twice, because lines and
    /// groups find elements by them, and undo can bring old ones back.
    pub fn new_id(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Has the elements of another state of this board, and gives none of the
    /// ids that were given there.
    pub(crate) fn take_items(&mut self, other: Self) {
        self.items = other.items;
        self.next_id = self.next_id.max(other.next_id);
    }

    pub fn new_page_id(&self) -> i64 {
        self.pages.iter().map(|page| page.id).max().unwrap_or(0) + 1
    }

    /// The element that holds this one. `None` when it is on the board: also
    /// when its parent is missing, or when it holds itself in a circle.
    pub fn holder(&self, id: i64) -> Option<i64> {
        let parent_of = |id: i64| self.item(id)?.parent();
        let parent = parent_of(id).filter(|id| self.items.contains_key(id))?;
        let mut seen = HashSet::from([id]);
        let mut next = Some(parent);
        while let Some(id) = next {
            if !seen.insert(id) {
                return None;
            }
            next = parent_of(id);
        }
        Some(parent)
    }

    /// What holds this element, the closest first.
    pub fn holders(&self, id: i64) -> Vec<i64> {
        std::iter::successors(self.holder(id), |id| self.holder(*id)).collect()
    }

    /// The elements directly inside this one, in the order of their ids.
    pub fn held_by(&self, id: i64) -> Vec<i64> {
        self.items
            .iter()
            .filter(|(_, item)| item.parent() == Some(id))
            .filter(|(child, _)| self.holder(**child) == Some(id))
            .map(|(child, _)| *child)
            .collect()
    }

    /// These elements and everything inside them.
    pub fn with_contents(&self, ids: &[i64]) -> Vec<i64> {
        let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
        for (id, item) in &self.items {
            if let Some(parent) = item.parent() {
                children.entry(parent).or_default().push(*id);
            }
        }
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut waiting: Vec<i64> = ids.iter().rev().copied().collect();
        while let Some(id) = waiting.pop() {
            if self.items.contains_key(&id) && seen.insert(id) {
                found.push(id);
                waiting.extend(children.get(&id).into_iter().flatten().rev());
            }
        }
        found
    }

    /// From an element's own coordinates to the board's.
    pub fn to_board(&self, id: i64) -> Transform {
        let Some(item) = self.item(id) else {
            return Transform::IDENTITY;
        };
        item.to_parent().then(&self.around(id))
    }

    /// From the coordinates of what holds an element to the board's.
    pub fn around(&self, id: i64) -> Transform {
        self.holder(id)
            .map_or(Transform::IDENTITY, |parent| self.to_board(parent))
    }
}

/// The longest side of the paper of a sketch, in pixels.
pub const LARGEST_PAPER: u32 = 8192;

/// What a sketch is painted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paper {
    /// In pixels.
    pub width: u32,
    pub height: u32,
    pub color: [u8; 3],
    /// It is not seen, and pictures of the sketch are see-through.
    pub is_clear: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: i64,
    pub name: String,
    /// Of its tab.
    pub color: Option<Color>,
    /// What the colours of this page mean.
    pub legend: Vec<LegendEntry>,
    pub pins: PinsPlace,
    /// Keys a newer version wrote.
    pub extra: Map<String, Value>,
}

impl Page {
    pub fn new(id: i64, name: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            color: None,
            legend: Vec::new(),
            pins: PinsPlace::default(),
            extra: Map::new(),
        }
    }

    /// The paper, when this is a page to paint on. Its pictures are the
    /// layers then, and there are no other elements.
    pub fn sketch(&self) -> Option<Paper> {
        let sketch = self.extra.get("sketch")?;
        let side = |at: usize| {
            let side = sketch["size"][at].as_u64()?;
            u32::try_from(side)
                .ok()
                .filter(|side| (1..=LARGEST_PAPER).contains(side))
        };
        let part = |at: usize| {
            let part = sketch["paper"][at]
                .as_u64()
                .and_then(|part| part.try_into().ok());
            part.unwrap_or(255)
        };
        Some(Paper {
            width: side(0)?,
            height: side(1)?,
            color: [part(0), part(1), part(2)],
            is_clear: sketch["clear"].as_bool() == Some(true),
        })
    }

    pub fn set_sketch(&mut self, paper: Paper) {
        let mut sketch = match self.extra.get("sketch") {
            Some(Value::Object(sketch)) => sketch.clone(),
            _ => Map::new(),
        };
        sketch.insert("size".to_owned(), json!([paper.width, paper.height]));
        sketch.insert("paper".to_owned(), json!(paper.color));
        if paper.is_clear {
            sketch.insert("clear".to_owned(), json!(true));
        } else {
            sketch.shift_remove("clear");
        }
        self.extra
            .insert("sketch".to_owned(), Value::Object(sketch));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegendEntry {
    pub color: Color,
    pub text: String,
}

/// Where the Pins panel is: how far it is from a corner of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct PinsPlace {
    /// 0 is left or top, 1 is right or bottom.
    pub corner: [f64; 2],
    pub offset: [f64; 2],
    pub minimized: bool,
}

impl Default for PinsPlace {
    fn default() -> Self {
        Self {
            corner: [1.0, 0.0],
            offset: [16.0, 16.0],
            minimized: false,
        }
    }
}

/// One element, as its row says. `data` keeps every key, known or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    /// `pixmap`, `text`, `group`, `draw`, or anything else.
    pub kind: String,
    pub position: Point,
    pub z: f64,
    pub scale: f64,
    pub rotation: f64,
    pub flip: f64,
    pub data: Map<String, Value>,
    /// The picture's file, still compressed.
    pub picture: Option<Arc<[u8]>>,
    /// What the picture's file is called inside the board.
    pub picture_name: String,
    /// The id of the page it is on.
    pub page: i64,
}

impl Item {
    /// A new element, not yet on any page.
    pub fn new(kind: &str) -> Self {
        Self {
            id: 0,
            kind: kind.to_owned(),
            position: Point::default(),
            z: 0.0,
            scale: 1.0,
            rotation: 0.0,
            flip: 1.0,
            data: Map::new(),
            picture: None,
            picture_name: String::new(),
            page: 0,
        }
    }

    pub fn stretch(&self) -> (f64, f64) {
        match self.numbers("stretch").as_deref() {
            Some(&[sx, sy]) if sx != 0.0 && sy != 0.0 => (sx, sy),
            _ => (1.0, 1.0),
        }
    }

    pub fn set_stretch(&mut self, (sx, sy): (f64, f64)) {
        let plain = (sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9;
        self.set("stretch", (!plain).then(|| json!([sx, sy])));
    }

    /// Places the element so that its coordinates map to its parent's this
    /// way, as closely as a rotation, a flip and a stretch can.
    pub fn set_to_parent(&mut self, to: &Transform) {
        let across = to.a.hypot(to.c);
        let down = to.b.hypot(to.d);
        if !to.is_finite() || across == 0.0 || down == 0.0 {
            return;
        }
        let flip = if to.a * to.d - to.b * to.c < 0.0 {
            -1.0
        } else {
            1.0
        };
        // Both rows of the transform tell the rotation. They agree unless
        // something around the element is stretched along other axes.
        let (cos, sin) = (to.a / across * flip, -to.c / across * flip);
        let (sin, cos) = (sin + to.b / down, cos + to.d / down);
        let degrees = sin.atan2(cos).to_degrees().rem_euclid(360.0);
        // Whole degrees stay whole through a group and back.
        let rounded = (degrees * 1e9).round() / 1e9;
        self.rotation = if rounded >= 360.0 { 0.0 } else { rounded };
        self.flip = flip;
        self.position = Point::new(to.x0, to.y0);
        let before = self.scale;
        let (sx, sy) = self.stretch();
        let (sx, sy) = (sx.abs(), sy.abs());
        self.set_stretch((sx, sy));
        let scale = across / sx;
        if (down / sy - scale).abs() <= scale * 1e-9 {
            self.scale = scale;
        } else {
            self.scale = (across * down).sqrt();
            self.set_stretch((across / self.scale, down / self.scale));
        }
        crate::letters::follow(self, before);
    }

    /// Stores a value, or takes the key away.
    pub fn set(&mut self, key: &str, value: Option<Value>) {
        match value {
            Some(value) => {
                self.data.insert(key.to_owned(), value);
            }
            None => {
                self.data.shift_remove(key);
            }
        }
    }

    pub fn set_parent(&mut self, parent: Option<i64>) {
        self.set("parent_group", parent.map(Value::from));
    }
    /// This element's coordinates to its parent's.
    pub fn to_parent(&self) -> Transform {
        Transform::of_element(
            self.position,
            self.scale,
            self.rotation,
            self.flip,
            self.stretch(),
        )
    }

    /// The id of the element that holds this one.
    pub fn parent(&self) -> Option<i64> {
        self.data.get("parent_group")?.as_i64()
    }

    /// Pinned to the window, and so not on the board.
    pub fn is_pinned(&self) -> bool {
        self.data.get("pin").is_some_and(Value::is_object)
    }

    pub fn text(&self, key: &str) -> &str {
        self.data.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.data.get(key)?.as_f64()
    }

    pub fn flag(&self, key: &str) -> bool {
        self.data.get(key).and_then(Value::as_bool) == Some(true)
    }

    pub fn numbers(&self, key: &str) -> Option<Vec<f64>> {
        self.data
            .get(key)?
            .as_array()?
            .iter()
            .map(Value::as_f64)
            .collect()
    }

    pub fn color(&self, key: &str) -> Option<Color> {
        Color::from_json(self.data.get(key)?)
    }
}

/// Red, green, blue and opacity, each 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const WHITE: Self = Self([255; 4]);
    pub const BLACK: Self = Self([0, 0, 0, 255]);

    pub fn to_json(self) -> Value {
        json!(self.0)
    }

    /// `#rrggbb`, as in a web page.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().strip_prefix('#')?;
        let value = u32::from_str_radix(digits, 16).ok()?;
        let [_, r, g, b] = value.to_be_bytes();
        (digits.len() == 6).then_some(Self([r, g, b, 255]))
    }

    pub fn to_hex(self) -> String {
        let [r, g, b, _] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let parts = value.as_array()?;
        let part = |i: usize| {
            parts
                .get(i)
                .and_then(Value::as_f64)
                .map(|v| v.clamp(0.0, 255.0).round() as u8)
        };
        Some(Self([part(0)?, part(1)?, part(2)?, part(3).unwrap_or(255)]))
    }

    /// Black or white, whichever reads better on this colour.
    pub fn ink(self) -> Self {
        if self.contrast(Self::BLACK) > self.contrast(Self::WHITE) {
            Self::BLACK
        } else {
            Self::WHITE
        }
    }

    /// Black, white, or something between them without a tint.
    pub fn is_grey(self) -> bool {
        let [r, g, b, _] = self.0;
        r.max(g).max(b) - r.min(g).min(b) <= 16
    }

    /// How well one colour is seen on the other, from 1 to 21, as web pages
    /// are judged (WCAG 2).
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.light(), other.light());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// How much light it gives, from 0 to 1.
    fn light(self) -> f64 {
        let [r, g, b, _] = self.0.map(|part| {
            let part = f64::from(part) / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// What is seen when it lies on another colour.
    pub fn over(self, under: Self) -> Self {
        let opacity = f64::from(self.0[3]) / 255.0;
        let mix = |at: usize| {
            let (top, below) = (f64::from(self.0[at]), f64::from(under.0[at]));
            (below + (top - below) * opacity).round() as u8
        };
        Self([mix(0), mix(1), mix(2), under.0[3]])
    }

    /// Part of the way to white.
    pub fn lighter(self, amount: f64) -> Self {
        let [r, g, b, a] = self.0;
        let up = |v: u8| (f64::from(v) + (255.0 - f64::from(v)) * amount).round() as u8;
        Self([up(r), up(g), up(b), a])
    }
}
