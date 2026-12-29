//! A sketch: its layers, what is being done to them, and going back.

use std::sync::Arc;

use board_core::board::Paper;
use board_core::geom::{Point, Transform};
use serde_json::{Map, Value};

use crate::blend::Blend;
use crate::brush::{Brush, On, Sample, Stroke};
use crate::choose::Choice;
use crate::compose::{compose, parts};
use crate::pixels::{Area, Key, Pixel, Pixels, as_bytes};
use crate::placed::{Picture, Placed};
use crate::store::Kept;

/// Undo keeps at most this many steps, and this many tiles of a quarter of
/// a megabyte.
const MOST_STEPS: usize = 200;
const MOST_TILES: usize = 1600;

#[derive(Clone, Debug)]
pub struct Layer {
    /// As long as the sketch is open.
    pub id: u64,
    pub name: String,
    pub pixels: Pixels,
    /// The picture that the pixels were drawn from, until they are painted
    /// on.
    pub placed: Option<Placed>,
    pub opacity: f32,
    pub blend: Blend,
    pub is_hidden: bool,
    pub is_locked: bool,
    /// Paint only goes where there is some already.
    pub keeps_alpha: bool,
    /// It is only seen where the layer below is.
    pub clips: bool,
    /// The element it is in the file, and what it has there.
    pub(crate) item: Option<i64>,
    pub(crate) data: Arc<Map<String, Value>>,
    pub(crate) kept: Option<Arc<Kept>>,
}

impl Layer {
    pub(crate) fn new(id: u64, name: String) -> Self {
        Self {
            id,
            name,
            pixels: Pixels::default(),
            placed: None,
            opacity: 1.0,
            blend: Blend::Normal,
            is_hidden: false,
            is_locked: false,
            keeps_alpha: false,
            clips: false,
            item: None,
            data: Arc::default(),
            kept: None,
        }
    }

    /// A small picture of it, row after row, with the whole paper.
    pub fn small(&self, paper: Paper, [width, height]: [usize; 2]) -> Vec<Pixel> {
        const FINER: usize = 3;
        const COUNT: usize = FINER * FINER;
        let at = |place: usize, sides: usize, whole: u32| {
            ((place as f32 + 0.5) / (sides * FINER) as f32 * whole as f32) as i32
        };
        let mut rows = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0; 4];
                for part in 0..COUNT {
                    let (fx, fy) = (x * FINER + part % FINER, y * FINER + part / FINER);
                    let x = at(fx, width, paper.width);
                    let pixel = self.pixels.at(x, at(fy, height, paper.height));
                    for (sum, own) in sum.iter_mut().zip(crate::brush::multiplied(pixel)) {
                        *sum += own / COUNT as f32;
                    }
                }
                rows.push(crate::brush::divided(sum));
            }
        }
        rows
    }

    /// Whether it looks the same but for its pixels.
    fn looks_like(&self, other: &Self) -> bool {
        self.id == other.id
            && self.opacity == other.opacity
            && self.blend == other.blend
            && self.is_hidden == other.is_hidden
            && self.clips == other.clips
    }
}

#[derive(Clone)]
struct State {
    layers: Vec<Layer>,
    active: usize,
    paper: Paper,
    /// Two states with the same number are the same.
    number: u64,
}

struct Step {
    name: &'static str,
    state: State,
    tiles: usize,
}

/// Why something could not be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Hidden,
    Locked,
    Nothing,
}

pub struct Sketch {
    now: State,
    done: Vec<Step>,
    undone: Vec<Step>,
    last_number: u64,
    last_layer: u64,
    /// The next change of the same kind belongs to the last step.
    is_open: bool,
    choice: Option<Choice>,
    stroke: Option<Stroke>,
    /// What has to be shown anew.
    changed: Option<Area>,
}

impl Sketch {
    pub fn new(paper: Paper) -> Self {
        let mut sketch = Self::with_layers(paper, Vec::new());
        sketch.last_layer = 1;
        sketch.now.layers.push(Layer::new(1, "Layer 1".to_owned()));
        sketch
    }

    pub(crate) fn with_layers(paper: Paper, layers: Vec<Layer>) -> Self {
        let last_layer = layers.iter().map(|layer| layer.id).max().unwrap_or(0);
        let mut sketch = Self {
            now: State {
                active: layers.len().saturating_sub(1),
                layers,
                paper,
                number: 0,
            },
            done: Vec::new(),
            undone: Vec::new(),
            last_number: 0,
            last_layer,
            is_open: false,
            choice: None,
            stroke: None,
            changed: None,
        };
        sketch.show_all();
        sketch
    }

    pub fn paper(&self) -> Paper {
        self.now.paper
    }

    pub fn area(&self) -> Area {
        let Paper { width, height, .. } = self.now.paper;
        Area::new(0, 0, width as i32, height as i32)
    }

    /// The lowest first.
    pub fn layers(&self) -> &[Layer] {
        &self.now.layers
    }

    pub(crate) fn layers_mut(&mut self) -> &mut Vec<Layer> {
        &mut self.now.layers
    }

    pub fn active(&self) -> usize {
        self.now.active
    }

    pub fn active_layer(&self) -> &Layer {
        &self.now.layers[self.now.active]
    }

    pub fn activate(&mut self, layer: usize) {
        if layer < self.now.layers.len() {
            self.now.active = layer;
        }
    }

    /// Changes with everything that is done, and is back when it is undone.
    pub fn number(&self) -> u64 {
        self.now.number
    }

    pub fn is_painting(&self) -> bool {
        self.stroke.is_some()
    }

    /// What has to be shown anew since the last time this was asked.
    pub fn take_changed(&mut self) -> Option<Area> {
        self.changed.take()?.intersect(self.area())
    }

    pub fn show_all(&mut self) {
        self.changed = Some(self.area());
    }

    fn show(&mut self, area: Option<Area>) {
        self.changed = match (self.changed, area) {
            (Some(one), Some(other)) => Some(one.union(other)),
            (one, other) => one.or(other),
        };
    }

    /// What is seen, row after row.
    pub fn seen(&self, area: Area) -> Vec<Pixel> {
        let paper = self.now.paper;
        let behind = (!paper.is_clear).then_some(paper.color);
        compose(&parts(&self.now.layers), behind, area)
    }

    /// The whole sketch as a picture, or only what is chosen of it.
    pub fn picture(&self, only_chosen: bool) -> ([u32; 2], Vec<u8>) {
        let choice = self.choice.as_ref().filter(|_| only_chosen);
        let area = choice.and_then(Choice::bounds).unwrap_or(self.area());
        let mut rows = self.seen(area);
        if let Some(choice) = choice {
            let width = area.width() as usize;
            for (at, pixel) in rows.iter_mut().enumerate() {
                let (x, y) = ((at % width) as i32, (at / width) as i32);
                let part = choice.at(area.left + x, area.top + y);
                pixel[3] = (f32::from(pixel[3]) * part + 0.5) as u8;
            }
        }
        let size = [area.width() as u32, area.height() as u32];
        (size, as_bytes(&rows))
    }

    /// What is chosen of the active layer alone, or all that is on it.
    /// `None` when nothing is there.
    pub fn picture_of_layer(&self) -> Option<([u32; 2], Vec<u8>)> {
        let pixels = &self.active_layer().pixels;
        let pixels = match &self.choice {
            Some(choice) => parted(pixels, choice).0,
            None => pixels.clone(),
        };
        let area = pixels.bounds()?;
        let size = [area.width() as u32, area.height() as u32];
        Some((size, as_bytes(&pixels.to_rows(area))))
    }

    /// Around what would be moved now, clockwise from its top left.
    pub fn frame(&self) -> Option<[Point; 4]> {
        let layer = self.active_layer();
        let bounds = match (&self.choice, &layer.placed) {
            (Some(choice), _) => choice.bounds()?.intersect(layer.pixels.bounds()?)?,
            (None, Some(placed)) => return Some(placed.corners()),
            (None, None) => layer.pixels.bounds()?,
        };
        let (left, top) = (f64::from(bounds.left), f64::from(bounds.top));
        let (right, bottom) = (f64::from(bounds.right), f64::from(bounds.bottom));
        Some([
            Point::new(left, top),
            Point::new(right, top),
            Point::new(right, bottom),
            Point::new(left, bottom),
        ])
    }

    /// The colour that is seen at a place. `None` beside the paper, and
    /// where there is nothing.
    pub fn color_at(&self, x: f32, y: f32) -> Option<[u8; 3]> {
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        let one = Area::new(x, y, x + 1, y + 1).intersect(self.area())?;
        let [r, g, b, a] = *self.seen(one).first()?;
        (a > 0).then_some([r, g, b])
    }

    // Going back.

    /// Everything that is done begins here, so that it can be undone.
    fn step(&mut self, name: &'static str) {
        self.is_open = false;
        self.undone.clear();
        self.done.push(Step {
            name,
            state: self.now.clone(),
            tiles: 0,
        });
        self.last_number += 1;
        self.now.number = self.last_number;
    }

    /// The same for what changes little by little, such as with a slider.
    fn joined_step(&mut self, name: &'static str) {
        let goes_on = self.is_open && self.done.last().is_some_and(|step| step.name == name);
        if !goes_on {
            self.step(name);
            self.is_open = true;
        }
    }

    /// The mouse was let go: the next change is a step of its own.
    pub fn end_step(&mut self) {
        self.is_open = false;
    }

    /// Forgets the first steps when all of them need too much room.
    fn weigh(&mut self) {
        let now = &self.now.layers;
        if let Some(step) = self.done.last_mut() {
            step.tiles = different(&step.state.layers, now)
                .iter()
                .map(|(_, keys)| keys.len())
                .sum();
        }
        let mut tiles: usize = self.done.iter().map(|step| step.tiles).sum();
        let mut gone = 0;
        while self.done.len() - gone > MOST_STEPS
            || (tiles > MOST_TILES && self.done.len() - gone > 1)
        {
            tiles -= self.done[gone].tiles;
            gone += 1;
        }
        self.done.drain(..gone);
    }

    pub fn undo(&mut self) -> Option<&'static str> {
        self.cancel();
        let step = self.done.pop()?;
        let name = step.name;
        let state = self.go_to(step.state);
        let tiles = step.tiles;
        self.undone.push(Step { name, state, tiles });
        Some(name)
    }

    pub fn redo(&mut self) -> Option<&'static str> {
        self.cancel();
        let step = self.undone.pop()?;
        let name = step.name;
        let state = self.go_to(step.state);
        let tiles = step.tiles;
        self.done.push(Step { name, state, tiles });
        Some(name)
    }

    /// What `undo` and `redo` would do.
    pub fn next_steps(&self) -> (Option<&'static str>, Option<&'static str>) {
        let name = |steps: &[Step]| Some(steps.last()?.name);
        (name(&self.done), name(&self.undone))
    }

    fn go_to(&mut self, state: State) -> State {
        self.is_open = false;
        // What was written to the file meanwhile is still known.
        let mut state = state;
        for layer in &mut state.layers {
            let now = self.now.layers.iter().find(|now| now.id == layer.id);
            if let Some(now) = now {
                layer.item = now.item;
                layer.kept = now.kept.clone().or(layer.kept.take());
            }
        }
        let before = std::mem::replace(&mut self.now, state);
        let after = &self.now;
        let looks_same = before.paper == after.paper
            && before.layers.len() == after.layers.len()
            && before
                .layers
                .iter()
                .zip(&after.layers)
                .all(|(a, b)| a.looks_like(b));
        let area = if looks_same {
            different(&before.layers, &after.layers)
                .into_iter()
                .flat_map(|(_, keys)| keys)
                .map(Area::of_tile)
                .reduce(Area::union)
        } else {
            Some(self.area())
        };
        self.show(area);
        before
    }

    // Painting.

    fn may_paint(&self) -> Result<(), Refusal> {
        let layer = self.active_layer();
        if layer.is_hidden {
            Err(Refusal::Hidden)
        } else if layer.is_locked {
            Err(Refusal::Locked)
        } else {
            Ok(())
        }
    }

    /// `mirror`: everything twice, on both sides of the middle.
    fn begin(
        &mut self,
        name: &'static str,
        brush: Brush,
        color: [u8; 3],
        mirror: bool,
    ) -> Result<(), Refusal> {
        self.cancel();
        self.may_paint()?;
        self.step(name);
        let middle = mirror.then(|| self.now.paper.width as f32 / 2.0);
        let layer = &mut self.now.layers[self.now.active];
        // From now on it is paint.
        layer.placed = None;
        self.stroke = Some(Stroke::new(brush, color, middle, layer.pixels.clone()));
        Ok(())
    }

    fn with_stroke(
        &mut self,
        paint: impl FnOnce(&mut Stroke, &mut Pixels, On<'_>) -> Option<Area>,
    ) {
        let paper = self.area();
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        let layer = &mut self.now.layers[self.now.active];
        let on = On {
            paper,
            choice: self.choice.as_ref(),
            keeps_alpha: layer.keeps_alpha,
        };
        let area = paint(stroke, &mut layer.pixels, on);
        self.show(area);
    }

    /// # Errors
    ///
    /// When the layer cannot be painted on now.
    pub fn start_stroke(
        &mut self,
        name: &'static str,
        brush: Brush,
        color: [u8; 3],
        mirror: bool,
        at: Sample,
    ) -> Result<(), Refusal> {
        self.begin(name, brush, color, mirror)?;
        self.stroke_to(at);
        Ok(())
    }

    pub fn stroke_to(&mut self, to: Sample) {
        self.with_stroke(|stroke, pixels, on| stroke.go(to, pixels, on));
    }

    /// `end` is where the pen left the paper.
    pub fn end_stroke(&mut self, end: Option<Sample>) {
        self.with_stroke(|stroke, pixels, on| stroke.finish(pixels, on, end));
        self.keep_stroke();
    }

    /// Draws a line through places instead of what this stroke drew before.
    ///
    /// # Errors
    ///
    /// When the layer cannot be painted on now.
    pub fn start_shape(
        &mut self,
        name: &'static str,
        brush: Brush,
        color: [u8; 3],
        mirror: bool,
    ) -> Result<(), Refusal> {
        self.begin(name, brush, color, mirror)
    }

    pub fn reshape(&mut self, places: &[Sample]) {
        self.with_stroke(|stroke, pixels, on| stroke.redraw(places, pixels, on));
    }

    pub fn end_shape(&mut self) {
        self.keep_stroke();
    }

    fn keep_stroke(&mut self) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        let layer = &mut self.now.layers[self.now.active];
        for key in layer.pixels.different(stroke.base()) {
            let was = stroke.base().tile(key);
            let Some(tile) = layer.pixels.tile(key) else {
                continue;
            };
            // Touched but not painted: the tile it had, or none.
            let is_as_before = match was {
                Some(was) => was == tile,
                None => tile.iter().all(|pixel| pixel[3] == 0),
            };
            if is_as_before {
                layer.pixels.set(key, was.cloned());
            } else if tile.iter().all(|pixel| pixel[3] == 0) {
                layer.pixels.set(key, None);
            }
        }
        if layer.pixels.is_same(stroke.base()) {
            // Beside the paper or the selection: nothing was done.
            self.forget_step();
        } else {
            self.weigh();
        }
    }

    /// Takes back the last step as if it had never been.
    fn forget_step(&mut self) {
        if let Some(step) = self.done.pop() {
            self.go_to(step.state);
        }
    }

    /// Takes back the stroke that is being made.
    pub fn cancel(&mut self) {
        if self.stroke.take().is_some() {
            self.forget_step();
        }
    }

    /// Fills the colour that is seen at a place, and what touches it.
    ///
    /// # Errors
    ///
    /// When the layer cannot be painted on now.
    pub fn fill(
        &mut self,
        at: (f32, f32),
        color: [u8; 3],
        opacity: f32,
        tolerance: f32,
    ) -> Result<(), Refusal> {
        let area = self.area();
        let (x, y) = (at.0.floor() as i32, at.1.floor() as i32);
        if Area::new(x, y, x + 1, y + 1).intersect(area).is_none() {
            return Err(Refusal::Nothing);
        }
        let seen = self.seen(area);
        let choice = self.choice.as_ref();
        let (width, height) = (area.width(), area.height());
        let found = touching(&seen, [width, height], (x, y), tolerance, |x, y| {
            choice.is_none_or(|choice| choice.at(x, y) > 0.0)
        });
        let brush = Brush {
            opacity,
            ..Brush::usual(crate::brush::Kind::Pen)
        };
        self.begin("Fill", brush, color, false)?;
        self.with_stroke(|stroke, pixels, on| {
            let is_covered = |x: i32, y: i32| {
                // One pixel more, under the soft edges of lines.
                (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (x, y) = (x + dx, y + dy);
                        x >= 0
                            && y >= 0
                            && x < width
                            && y < height
                            && found[y as usize * width as usize + x as usize]
                    })
                })
            };
            stroke.cover_where(area, is_covered, pixels, on)
        });
        self.keep_stroke();
        Ok(())
    }

    // What is chosen.

    pub fn choice(&self) -> Option<&Choice> {
        self.choice.as_ref()
    }

    pub fn choose(&mut self, choice: Option<Choice>) {
        self.cancel();
        self.choice = choice;
    }

    /// Chooses what is inside a line. Something too small to be meant
    /// chooses nothing.
    pub fn choose_within(&mut self, line: &[[f32; 2]]) {
        let choice = Choice::within(line, self.area());
        self.choose(choice);
    }

    pub fn choose_all(&mut self) {
        self.choose(Some(Choice::all(self.area())));
    }

    /// Everything but what was chosen.
    pub fn turn_choice(&mut self) {
        let turned = match &self.choice {
            Some(choice) => choice.turned(),
            None => Some(Choice::all(self.area())),
        };
        self.choose(turned);
    }

    /// Takes away what is chosen of the layer, or all of it.
    ///
    /// # Errors
    ///
    /// When the layer cannot be painted on now, or is empty.
    pub fn clear(&mut self, name: &'static str) -> Result<(), Refusal> {
        self.cancel();
        self.may_paint()?;
        if self.active_layer().pixels.is_empty() {
            return Err(Refusal::Nothing);
        }
        let Some(choice) = self.choice.clone() else {
            self.step(name);
            let layer = &mut self.now.layers[self.now.active];
            layer.pixels = Pixels::default();
            layer.placed = None;
            self.show_all();
            self.weigh();
            return Ok(());
        };
        let pixels = &self.active_layer().pixels;
        let (_, rest) = parted(pixels, &choice);
        self.step(name);
        let layer = &mut self.now.layers[self.now.active];
        layer.pixels = rest;
        layer.placed = None;
        self.show_all();
        self.weigh();
        Ok(())
    }

    // Moving, turning and sizing what is on a layer.

    /// Takes up what is chosen of the layer, or all of it, so that it can
    /// be placed. Does nothing when it is taken up already.
    ///
    /// # Errors
    ///
    /// When the layer cannot be painted on now, or nothing is there.
    pub fn take_up(&mut self, name: &'static str) -> Result<(), Refusal> {
        self.cancel();
        self.may_paint()?;
        let layer = self.active_layer();
        if self.choice.is_none() && layer.placed.is_some() {
            return Ok(());
        }
        let (taken, under) = match &self.choice {
            Some(choice) => parted(&layer.pixels, choice),
            None => (layer.pixels.clone(), Pixels::default()),
        };
        let Some(area) = taken.bounds() else {
            return Err(Refusal::Nothing);
        };
        self.step(name);
        let picture = Picture::new(
            area.width() as u32,
            area.height() as u32,
            taken.to_rows(area),
        );
        let place = Transform {
            x0: area.left.into(),
            y0: area.top.into(),
            ..Transform::IDENTITY
        };
        self.choice = None;
        self.now.layers[self.now.active].placed = Some(Placed {
            picture: Arc::new(picture),
            place,
            under,
        });
        // Together with what is done to it next.
        self.is_open = true;
        Ok(())
    }

    /// Puts what was taken up somewhere else.
    pub fn place(&mut self, name: &'static str, place: Transform) {
        if !place.is_finite() || self.may_paint().is_err() {
            return;
        }
        let paper = self.area();
        let Some(placed) = &self.active_layer().placed else {
            return;
        };
        if placed.place == place {
            return;
        }
        let before = area_of(placed.corners());
        self.joined_step(name);
        let layer = &mut self.now.layers[self.now.active];
        if let Some(placed) = &mut layer.placed {
            placed.place = place;
            let after = area_of(placed.corners());
            layer.pixels = placed.draw(paper);
            self.show(Some(before.union(after)));
            self.weigh();
        }
    }

    /// The same around the middle of what is on the layer: mirrored, or
    /// turned by some degrees.
    ///
    /// # Errors
    ///
    /// When the layer cannot be painted on now, or nothing is there.
    pub fn turn(
        &mut self,
        name: &'static str,
        flips: [bool; 2],
        degrees: f64,
    ) -> Result<(), Refusal> {
        self.take_up(name)?;
        let Some(placed) = &self.active_layer().placed else {
            return Err(Refusal::Nothing);
        };
        let [a, _, c, _] = placed.corners();
        let middle = a.towards(c, 0.5);
        let side = |flips: bool| if flips { -1.0 } else { 1.0 };
        let (sin, cos) = degrees.to_radians().sin_cos();
        let around = Transform {
            a: cos * side(flips[0]),
            b: sin * side(flips[0]),
            c: -sin * side(flips[1]),
            d: cos * side(flips[1]),
            x0: 0.0,
            y0: 0.0,
        };
        let at = around.apply(middle);
        let around = Transform {
            x0: middle.x - at.x,
            y0: middle.y - at.y,
            ..around
        };
        let place = placed.place.then(&around);
        self.place(name, place);
        self.is_open = false;
        Ok(())
    }

    // Layers.

    fn new_name(&self) -> String {
        (1..)
            .map(|count| format!("Layer {count}"))
            .find(|name| self.now.layers.iter().all(|layer| layer.name != *name))
            .unwrap_or_default()
    }

    fn insert(&mut self, mut layer: Layer) {
        self.last_layer += 1;
        layer.id = self.last_layer;
        let at = (self.now.active + 1).min(self.now.layers.len());
        self.now.layers.insert(at, layer);
        self.now.active = at;
        self.show_all();
    }

    /// An empty one above the active one.
    pub fn add_layer(&mut self) {
        self.cancel();
        self.step("New Layer");
        let name = self.new_name();
        self.insert(Layer::new(0, name));
    }

    /// A layer with a picture, as large as it is or as the paper has room
    /// for, in the middle of what is seen.
    pub fn add_picture(&mut self, name: &'static str, picture: Picture, middle: Point) {
        self.cancel();
        self.step(name);
        let paper = self.now.paper;
        let (width, height) = (f64::from(picture.width), f64::from(picture.height));
        let room = (f64::from(paper.width) * 0.9 / width)
            .min(f64::from(paper.height) * 0.9 / height)
            .min(1.0);
        let whole = |at: f64| if room == 1.0 { at.round() } else { at };
        let placed = Placed {
            place: Transform {
                a: room,
                d: room,
                x0: whole(middle.x - width * room / 2.0),
                y0: whole(middle.y - height * room / 2.0),
                ..Transform::IDENTITY
            },
            under: Pixels::default(),
            picture: Arc::new(picture),
        };
        let mut layer = Layer::new(0, String::new());
        let file = std::path::Path::new(&placed.picture.name);
        let stem = file.file_stem().map(|stem| stem.to_string_lossy());
        layer.name = match stem {
            Some(stem) if !stem.is_empty() => stem.into_owned(),
            _ => self.new_name(),
        };
        layer.pixels = placed.draw(self.area());
        layer.placed = Some(placed);
        self.insert(layer);
        self.choice = None;
        self.weigh();
    }

    pub fn duplicate_layer(&mut self) {
        self.cancel();
        self.step("Duplicate Layer");
        let mut layer = self.active_layer().clone();
        layer.item = None;
        layer.kept = None;
        layer.is_locked = false;
        layer.name = self.copy_name(&layer.name);
        self.insert(layer);
    }

    fn copy_name(&self, name: &str) -> String {
        let mut words: Vec<&str> = name.split(' ').collect();
        if words.len() > 1 && words.last().is_some_and(|last| last.parse::<u32>().is_ok()) {
            words.pop();
        }
        let stem = words.join(" ");
        (2..)
            .map(|count| format!("{stem} {count}"))
            .find(|name| self.now.layers.iter().all(|layer| layer.name != *name))
            .unwrap_or_default()
    }

    /// The last layer stays.
    pub fn delete_layer(&mut self) -> bool {
        self.cancel();
        if self.now.layers.len() < 2 {
            return false;
        }
        self.step("Delete Layer");
        self.now.layers.remove(self.now.active);
        self.now.active = self.now.active.saturating_sub(1);
        self.show_all();
        self.weigh();
        true
    }

    /// Puts a layer at another place in the list.
    pub fn move_layer(&mut self, from: usize, to: usize) {
        let count = self.now.layers.len();
        if from >= count || to >= count || from == to {
            return;
        }
        self.cancel();
        self.joined_step("Move Layer");
        let active = self.active_layer().id;
        let layer = self.now.layers.remove(from);
        self.now.layers.insert(to, layer);
        let at = self.now.layers.iter().position(|layer| layer.id == active);
        self.now.active = at.unwrap_or(0);
        self.show_all();
    }

    /// Makes one of the active layer and the one below, that looks the
    /// same.
    pub fn merge_down(&mut self) -> bool {
        self.cancel();
        let Some(below) = self.now.active.checked_sub(1) else {
            return false;
        };
        self.step("Merge Layers");
        let area = self.area();
        let mut two = self.now.layers[below..=self.now.active].to_vec();
        // How it mixes with the rest stays with the lower one.
        two[0].blend = Blend::Normal;
        two[0].clips = false;
        let rows = compose(&parts(&two), None, area);
        let lower = &mut self.now.layers[below];
        lower.pixels = Pixels::from_rows(&rows, area);
        lower.placed = None;
        lower.opacity = 1.0;
        lower.is_hidden = false;
        self.now.layers.remove(self.now.active);
        self.now.active = below;
        self.show_all();
        self.weigh();
        true
    }

    /// Changes one thing of a layer that is not its pixels. Sliders change
    /// it many times in one step.
    pub fn set(&mut self, name: &'static str, layer: usize, change: impl FnOnce(&mut Layer)) {
        if layer >= self.now.layers.len() {
            return;
        }
        self.cancel();
        self.joined_step(name);
        let own = &mut self.now.layers[layer];
        let before = own.clone();
        change(own);
        if own.clips != before.clips || own.is_hidden != before.is_hidden {
            // Others may be inside this one, or this one inside another.
            self.show_all();
        } else if !own.looks_like(&before) {
            let area = own.pixels.keys().map(Area::of_tile).reduce(Area::union);
            self.show(area);
        }
    }

    pub fn set_paper(&mut self, color: [u8; 3], is_clear: bool) {
        self.cancel();
        self.joined_step("Paper");
        self.now.paper.color = color;
        self.now.paper.is_clear = is_clear;
        self.show_all();
    }
}

fn area_of(corners: [Point; 4]) -> Area {
    let side = |at: f64| at.clamp(-1e8, 1e8);
    let (xs, ys) = (corners.map(|at| side(at.x)), corners.map(|at| side(at.y)));
    let least = |all: [f64; 4]| all.into_iter().fold(f64::MAX, f64::min).floor() as i32 - 1;
    let most = |all: [f64; 4]| all.into_iter().fold(f64::MIN, f64::max).ceil() as i32 + 1;
    Area::new(least(xs), least(ys), most(xs), most(ys))
}

/// The tiles that differ, by layer.
fn different(one: &[Layer], other: &[Layer]) -> Vec<(u64, Vec<Key>)> {
    let empty = Pixels::default();
    let mut found = Vec::new();
    for layer in one {
        let there = other.iter().find(|there| there.id == layer.id);
        let there = there.map_or(&empty, |there| &there.pixels);
        found.push((layer.id, layer.pixels.different(there)));
    }
    for layer in other {
        if one.iter().all(|there| there.id != layer.id) {
            found.push((layer.id, layer.pixels.keys().collect()));
        }
    }
    found
}

/// What is chosen of some pixels, and the rest.
fn parted(pixels: &Pixels, choice: &Choice) -> (Pixels, Pixels) {
    let (mut taken, mut rest) = (pixels.clone(), pixels.clone());
    let keys: Vec<Key> = pixels.keys().collect();
    for key in keys {
        let from = Area::of_tile(key);
        let part = |at: usize| {
            let (x, y) = (at as i32 % from.width(), at as i32 / from.width());
            choice.at(from.left + x, from.top + y)
        };
        for (at, pixel) in taken.change(key).iter_mut().enumerate() {
            pixel[3] = (f32::from(pixel[3]) * part(at) + 0.5) as u8;
        }
        for (at, pixel) in rest.change(key).iter_mut().enumerate() {
            pixel[3] = (f32::from(pixel[3]) * (1.0 - part(at)) + 0.5) as u8;
        }
    }
    taken.drop_empty();
    rest.drop_empty();
    (taken, rest)
}

/// The pixels of about one colour that hang together with the first.
fn touching(
    seen: &[Pixel],
    [width, height]: [i32; 2],
    first: (i32, i32),
    tolerance: f32,
    may: impl Fn(i32, i32) -> bool,
) -> Vec<bool> {
    let index = |x: i32, y: i32| y as usize * width as usize + x as usize;
    let wanted = seen[index(first.0, first.1)];
    let most = (tolerance.clamp(0.0, 1.0) * 255.0) as i32;
    let is_like = |x: i32, y: i32| {
        let pixel = seen[index(x, y)];
        let is_near = if wanted[3] == 0 || pixel[3] == 0 {
            // The colour of nothing does not matter.
            i32::from(wanted[3].abs_diff(pixel[3])) <= most
        } else {
            (0..4).all(|i| i32::from(wanted[i].abs_diff(pixel[i])) <= most)
        };
        is_near && may(x, y)
    };
    let mut found = vec![false; seen.len()];
    let mut waiting = vec![first];
    while let Some((x, y)) = waiting.pop() {
        if found[index(x, y)] || !is_like(x, y) {
            continue;
        }
        let (mut left, mut right) = (x, x);
        while left > 0 && !found[index(left - 1, y)] && is_like(left - 1, y) {
            left -= 1;
        }
        while right + 1 < width && !found[index(right + 1, y)] && is_like(right + 1, y) {
            right += 1;
        }
        for x in left..=right {
            found[index(x, y)] = true;
        }
        for y in [y - 1, y + 1] {
            if y < 0 || y >= height {
                continue;
            }
            let mut was = false;
            for x in left..=right {
                let is = !found[index(x, y)] && is_like(x, y);
                if is && !was {
                    waiting.push((x, y));
                }
                was = is;
            }
        }
    }
    found
}
