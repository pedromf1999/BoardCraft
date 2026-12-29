//! Brushes, and the strokes they make.

use std::collections::BTreeMap;

use crate::choose::Choice;
use crate::compose::{as_pixel, part_of};
use crate::pixels::{Area, Key, Pixel, Pixels, TILE, index};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Pencil,
    Pen,
    Marker,
    Paint,
    Airbrush,
    Smudge,
    Eraser,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Pencil,
        Self::Pen,
        Self::Marker,
        Self::Paint,
        Self::Airbrush,
        Self::Smudge,
        Self::Eraser,
    ];

    /// In the settings.
    pub fn id(self) -> &'static str {
        match self {
            Self::Pencil => "pencil",
            Self::Pen => "pen",
            Self::Marker => "marker",
            Self::Paint => "paint",
            Self::Airbrush => "airbrush",
            Self::Smudge => "smudge",
            Self::Eraser => "eraser",
        }
    }

    /// The colour comes out thicker the longer it stays.
    fn builds_up(self) -> bool {
        self == Self::Airbrush
    }
}

pub const SMALLEST: f32 = 1.0;
pub const LARGEST: f32 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub kind: Kind,
    /// Across, in pixels of the paper.
    pub size: f32,
    /// Of the whole stroke, from 0 to 1.
    pub opacity: f32,
    /// How much of it is solid before it fades, from 0 to 1.
    pub hardness: f32,
    /// Pressing harder makes it wider.
    pub size_by_pressure: bool,
    /// Pressing harder makes it stronger.
    pub opacity_by_pressure: bool,
    /// How much it steadies the hand, from 0 to 1.
    pub steady: f32,
}

impl Brush {
    /// As it is before anybody changes it.
    pub fn usual(kind: Kind) -> Self {
        let (size, opacity, hardness, by_size, by_opacity) = match kind {
            Kind::Pencil => (7.0, 0.9, 0.5, true, true),
            Kind::Pen => (10.0, 1.0, 1.0, true, false),
            Kind::Marker => (60.0, 0.5, 0.95, false, false),
            Kind::Paint => (60.0, 1.0, 0.5, true, true),
            Kind::Airbrush => (220.0, 0.6, 0.0, false, true),
            Kind::Smudge => (60.0, 0.8, 0.3, false, true),
            Kind::Eraser => (50.0, 1.0, 0.9, true, false),
        };
        Self {
            kind,
            size,
            opacity,
            hardness,
            size_by_pressure: by_size,
            opacity_by_pressure: by_opacity,
            steady: if kind == Kind::Pen { 0.35 } else { 0.15 },
        }
    }

    fn radius(&self, pressure: f32) -> f32 {
        let part = if self.size_by_pressure {
            0.12 + 0.88 * pressure
        } else {
            1.0
        };
        self.size * part / 2.0
    }

    fn strength(&self, pressure: f32) -> f32 {
        if self.opacity_by_pressure {
            0.05 + 0.95 * pressure
        } else {
            1.0
        }
    }
}

/// Where the pen was, and how hard it pressed: from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
}

impl Sample {
    pub fn new(x: f32, y: f32, pressure: f32) -> Self {
        Self { x, y, pressure }
    }

    fn towards(self, other: Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Self {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            pressure: mix(self.pressure, other.pressure),
        }
    }

    fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// On the other side of a line from top to bottom.
    fn mirrored(self, middle: f32) -> Self {
        Self {
            x: 2.0 * middle - self.x,
            ..self
        }
    }
}

/// How much a stroke covers of each pixel, from 0 to 1.
type Cover = BTreeMap<Key, Vec<f32>>;

/// What a stroke needs to know besides itself.
#[derive(Clone, Copy)]
pub(crate) struct On<'a> {
    pub paper: Area,
    pub choice: Option<&'a Choice>,
    /// Only where something is painted already.
    pub keeps_alpha: bool,
}

pub(crate) struct Stroke {
    brush: Brush,
    color: [u8; 3],
    /// Everything is painted a second time on the other side of this.
    mirror: Option<f32>,
    /// The layer before the stroke.
    base: Pixels,
    cover: Cover,
    /// Where the steadied hand is.
    aim: Option<Sample>,
    /// Halfway between the last two places: a curve ends there.
    middle: Option<Sample>,
    last: Option<Sample>,
    /// The distance to the next dab.
    left: f32,
    /// What a smudging finger has on it, on each side of the mirror.
    carried: [Vec<[f32; 4]>; 2],
}

impl Stroke {
    pub fn new(brush: Brush, color: [u8; 3], mirror: Option<f32>, base: Pixels) -> Self {
        Self {
            brush,
            color,
            mirror,
            base,
            cover: Cover::new(),
            aim: None,
            middle: None,
            last: None,
            left: 0.0,
            carried: [Vec::new(), Vec::new()],
        }
    }

    /// The layer as it was.
    pub fn base(&self) -> &Pixels {
        &self.base
    }

    /// Goes on to a place, along a curve and not in corners. Returns where
    /// the layer changed.
    pub fn go(&mut self, to: Sample, pixels: &mut Pixels, on: On<'_>) -> Option<Area> {
        let Some(aim) = self.aim else {
            (self.aim, self.middle, self.last) = (Some(to), Some(to), Some(to));
            return self.line(to, to, pixels, on);
        };
        let aim = aim.towards(to, 1.0 - 0.94 * self.brush.steady.clamp(0.0, 1.0));
        self.aim = Some(aim);
        self.curve(aim, pixels, on)
    }

    /// The hand is lifted: the rest of the way to where it was.
    pub fn finish(&mut self, pixels: &mut Pixels, on: On<'_>, end: Option<Sample>) -> Option<Area> {
        let mut changed = None;
        if let (Some(mut aim), Some(end)) = (self.aim, end) {
            // Pressing less while lifting does not show on what is left.
            while aim.distance(end) > 1.0 && self.brush.steady > 0.0 {
                aim = aim.towards(end, 0.5);
                changed = joined(changed, self.curve(aim, pixels, on));
            }
        }
        let (Some(middle), Some(last)) = (self.middle, self.last) else {
            return changed;
        };
        if middle.distance(last) > 0.01 {
            changed = joined(changed, self.line(middle, last, pixels, on));
        }
        changed
    }

    fn curve(&mut self, to: Sample, pixels: &mut Pixels, on: On<'_>) -> Option<Area> {
        let (Some(from), Some(last)) = (self.middle, self.last) else {
            return None;
        };
        if last.distance(to) < 0.05 {
            return None;
        }
        let end = last.towards(to, 0.5);
        self.middle = Some(end);
        self.last = Some(to);
        let length = from.distance(last) + last.distance(end);
        let steps = (length / 4.0).ceil().clamp(1.0, 24.0) as usize;
        let mut changed = None;
        let mut before = from;
        for step in 1..=steps {
            let part = step as f32 / steps as f32;
            let next = from
                .towards(last, part)
                .towards(last.towards(end, part), part);
            changed = joined(changed, self.line(before, next, pixels, on));
            before = next;
        }
        changed
    }

    /// Lines through places, for shapes: always all of it anew.
    pub fn redraw(&mut self, places: &[Sample], pixels: &mut Pixels, on: On<'_>) -> Option<Area> {
        let before = self.covered();
        self.cover.clear();
        self.left = 0.0;
        let mut now = None;
        if let [only] = places {
            now = self.cover_line(*only, *only, on);
        }
        for two in places.windows(2) {
            now = joined(now, self.cover_line(two[0], two[1], on));
        }
        let changed = joined(before, now)?.intersect(on.paper)?;
        self.apply(pixels, changed, on);
        Some(changed)
    }

    /// Covers whole pixels, as when filling.
    pub fn cover_where(
        &mut self,
        area: Area,
        is_covered: impl Fn(i32, i32) -> bool,
        pixels: &mut Pixels,
        on: On<'_>,
    ) -> Option<Area> {
        let area = area.intersect(on.paper)?;
        for key in area.tiles() {
            let (lines, columns) = area.in_tile(key)?;
            let from = Area::of_tile(key);
            let mut tile = Vec::new();
            for y in lines {
                for x in columns.clone() {
                    if is_covered(from.left + x, from.top + y) {
                        if tile.is_empty() {
                            tile = vec![0.0; (TILE * TILE) as usize];
                        }
                        tile[index(x, y)] = 1.0;
                    }
                }
            }
            if !tile.is_empty() {
                self.cover.insert(key, tile);
            }
        }
        self.apply(pixels, area, on);
        Some(area)
    }

    fn covered(&self) -> Option<Area> {
        self.cover
            .keys()
            .map(|key| Area::of_tile(*key))
            .reduce(Area::union)
    }

    fn line(&mut self, a: Sample, b: Sample, pixels: &mut Pixels, on: On<'_>) -> Option<Area> {
        if self.brush.kind == Kind::Smudge {
            return self.smudge(a, b, pixels, on);
        }
        // A mirrored line can be far away: each side is painted for itself.
        let mut changed = None;
        let sides = [Some((a, b)), self.across(a, b)];
        let left = self.left;
        for (a, b) in sides.into_iter().flatten() {
            self.left = left;
            if let Some(area) = self.cover_one(a, b, on) {
                self.apply(pixels, area, on);
                changed = joined(changed, Some(area));
            }
        }
        changed
    }

    fn across(&self, a: Sample, b: Sample) -> Option<(Sample, Sample)> {
        let middle = self.mirror?;
        Some((a.mirrored(middle), b.mirrored(middle)))
    }

    fn cover_line(&mut self, a: Sample, b: Sample, on: On<'_>) -> Option<Area> {
        let left = self.left;
        let own = self.cover_one(a, b, on);
        let Some((a, b)) = self.across(a, b) else {
            return own;
        };
        self.left = left;
        joined(own, self.cover_one(a, b, on))
    }

    fn cover_one(&mut self, a: Sample, b: Sample, on: On<'_>) -> Option<Area> {
        if self.brush.kind.builds_up() {
            return self.dabs(a, b, on);
        }
        // In pieces: the box around a long slanted line is mostly empty.
        let widest = self.brush.radius(a.pressure.max(b.pressure));
        let length = a.distance(b);
        let pieces = (length / (2.0 * widest).max(48.0)).ceil().max(1.0) as usize;
        let mut changed = None;
        for piece in 0..pieces {
            let at = |piece: usize| a.towards(b, piece as f32 / pieces as f32);
            let area = self.cover_piece(at(piece), at(piece + 1), on.paper);
            changed = joined(changed, area);
        }
        changed
    }

    /// A line as thick as it was pressed at each place, with round ends.
    fn cover_piece(&mut self, a: Sample, b: Sample, paper: Area) -> Option<Area> {
        let brush = self.brush;
        let (from, to) = (brush.radius(a.pressure), brush.radius(b.pressure));
        let (weak, strong) = (brush.strength(a.pressure), brush.strength(b.pressure));
        let area = around(&[a, b], from.max(to) + 1.0).intersect(paper)?;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let long = dx * dx + dy * dy;
        let is_grainy = brush.kind == Kind::Pencil;
        for key in area.tiles() {
            let Some((lines, columns)) = area.in_tile(key) else {
                continue;
            };
            let tile_at = Area::of_tile(key);
            let empty = || vec![0.0; (TILE * TILE) as usize];
            let tile = self.cover.entry(key).or_insert_with(empty);
            for y in lines {
                for x in columns.clone() {
                    let (on_x, on_y) = (tile_at.left + x, tile_at.top + y);
                    let (px, py) = (on_x as f32 + 0.5 - a.x, on_y as f32 + 0.5 - a.y);
                    let part = if long > 0.0 {
                        ((px * dx + py * dy) / long).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let distance = (px - dx * part).hypot(py - dy * part);
                    let radius = from + (to - from) * part;
                    let shape = shape(distance, radius, brush.hardness);
                    if shape <= 0.0 {
                        continue;
                    }
                    let mut value = shape * (weak + (strong - weak) * part);
                    if is_grainy {
                        value = (value * 1.6 - grain(on_x, on_y) * 0.85).clamp(0.0, 1.0);
                    }
                    let to = &mut tile[index(x, y)];
                    *to = to.max(value);
                }
            }
        }
        Some(area)
    }

    /// The places of dabs along a line, evenly spaced over all lines of the
    /// stroke.
    fn steps(&mut self, a: Sample, b: Sample, part: f32) -> Vec<Sample> {
        let length = a.distance(b);
        if length == 0.0 {
            return vec![a];
        }
        let mut places = Vec::new();
        let mut at = self.left;
        while at <= length {
            let place = a.towards(b, at / length);
            places.push(place);
            at += (self.brush.radius(place.pressure) * part).max(0.7);
        }
        self.left = at - length;
        places
    }

    fn dabs(&mut self, a: Sample, b: Sample, on: On<'_>) -> Option<Area> {
        let mut changed = None;
        for place in self.steps(a, b, 0.15) {
            let radius = self.brush.radius(place.pressure);
            let flow = 0.09 * self.brush.strength(place.pressure);
            let Some(area) = around(&[place], radius + 1.0).intersect(on.paper) else {
                continue;
            };
            for key in area.tiles() {
                let Some((lines, columns)) = area.in_tile(key) else {
                    continue;
                };
                let tile_at = Area::of_tile(key);
                let empty = || vec![0.0; (TILE * TILE) as usize];
                let tile = self.cover.entry(key).or_insert_with(empty);
                for y in lines {
                    let py = (tile_at.top + y) as f32 + 0.5 - place.y;
                    for x in columns.clone() {
                        let px = (tile_at.left + x) as f32 + 0.5 - place.x;
                        let shape = shape(px.hypot(py), radius, self.brush.hardness);
                        let to = &mut tile[index(x, y)];
                        *to += (1.0 - *to) * shape * flow;
                    }
                }
            }
            changed = joined(changed, Some(area));
        }
        changed
    }

    /// Puts the colour on the layer, always from what it was before the
    /// stroke: going over a place again does not make it stronger.
    fn apply(&self, pixels: &mut Pixels, area: Area, on: On<'_>) {
        let color = self.color.map(part_of);
        let erases = self.brush.kind == Kind::Eraser;
        for key in area.tiles() {
            let Some((lines, columns)) = area.in_tile(key) else {
                continue;
            };
            let base = self.base.tile(key);
            let Some(cover) = self.cover.get(&key) else {
                pixels.set(key, base.cloned());
                continue;
            };
            if base.is_none() && (erases || on.keeps_alpha) {
                continue;
            }
            let from = Area::of_tile(key);
            let tile = pixels.change(key);
            for y in lines {
                for x in columns.clone() {
                    let at = index(x, y);
                    let was = base.map_or([0; 4], |base| base[at]);
                    let mut part = cover[at] * self.brush.opacity;
                    if part > 0.0
                        && let Some(choice) = on.choice
                    {
                        part *= choice.at(from.left + x, from.top + y);
                    }
                    tile[at] = if part <= 0.0 {
                        was
                    } else if erases {
                        let [r, g, b, a] = was;
                        [r, g, b, (f32::from(a) * (1.0 - part) + 0.5) as u8]
                    } else {
                        painted(was, color, part, on.keeps_alpha)
                    };
                }
            }
        }
    }

    /// Pulls along what is there, like a finger over wet paint.
    fn smudge(&mut self, a: Sample, b: Sample, pixels: &mut Pixels, on: On<'_>) -> Option<Area> {
        let mut changed = None;
        let is_first = self.carried[0].is_empty();
        let places = if is_first {
            vec![a]
        } else {
            self.steps(a, b, 0.2)
        };
        for place in places {
            changed = joined(changed, self.smudge_at(0, place, pixels, on));
            if let Some(middle) = self.mirror {
                let place = place.mirrored(middle);
                changed = joined(changed, self.smudge_at(1, place, pixels, on));
            }
        }
        changed
    }

    fn smudge_at(
        &mut self,
        side: usize,
        place: Sample,
        pixels: &mut Pixels,
        on: On<'_>,
    ) -> Option<Area> {
        let most = self.brush.radius(1.0);
        let reach = most.ceil() as i32 + 1;
        let across = (2 * reach + 1) as usize;
        let (x0, y0) = (
            place.x.floor() as i32 - reach,
            place.y.floor() as i32 - reach,
        );
        let radius = self.brush.radius(place.pressure);
        let strength = (self.brush.opacity * self.brush.strength(place.pressure)).min(0.97);
        let all = Area::new(x0, y0, x0 + across as i32, y0 + across as i32);
        let rows = pixels.to_rows(all);
        let is_first = self.carried[side].is_empty();
        if is_first {
            self.carried[side] = rows.iter().map(|pixel| multiplied(*pixel)).collect();
            return None;
        }
        let area = all.intersect(on.paper)?;
        for key in area.tiles() {
            let Some((lines, columns)) = area.in_tile(key) else {
                continue;
            };
            let from = Area::of_tile(key);
            let tile = pixels.change(key);
            for y in lines {
                for x in columns.clone() {
                    let (on_x, on_y) = (from.left + x, from.top + y);
                    let (px, py) = (on_x as f32 + 0.5 - place.x, on_y as f32 + 0.5 - place.y);
                    let at = (on_y - y0) as usize * across + (on_x - x0) as usize;
                    let was = multiplied(rows[at]);
                    let mut part = shape(px.hypot(py), radius, self.brush.hardness) * strength;
                    if let Some(choice) = on.choice {
                        part *= choice.at(on_x, on_y);
                    }
                    let carried = &mut self.carried[side][at];
                    if part <= 0.0 {
                        *carried = was;
                        continue;
                    }
                    let new: [f32; 4] =
                        std::array::from_fn(|i| was[i] + (carried[i] - was[i]) * part);
                    *carried = new;
                    let mut pixel = divided(new);
                    if on.keeps_alpha {
                        pixel[3] = rows[at][3];
                    }
                    tile[index(x, y)] = pixel;
                }
            }
        }
        Some(area)
    }
}

fn joined(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (one, other) => one.or(other),
    }
}

fn around(places: &[Sample], by: f32) -> Area {
    let (mut left, mut top) = (f32::MAX, f32::MAX);
    let (mut right, mut bottom) = (f32::MIN, f32::MIN);
    for place in places {
        left = left.min(place.x);
        top = top.min(place.y);
        right = right.max(place.x);
        bottom = bottom.max(place.y);
    }
    Area::new(
        (left - by).floor() as i32,
        (top - by).floor() as i32,
        (right + by).ceil() as i32,
        (bottom + by).ceil() as i32,
    )
}

/// How much a round brush covers at a distance from its middle. The edge is
/// never sharper than a pixel, so it has no steps.
fn shape(distance: f32, radius: f32, hardness: f32) -> f32 {
    // Thinner than a pixel is a pixel, but fainter.
    let faint = (radius * 2.0).min(1.0);
    let radius = radius.max(0.5);
    let soft = (radius * (1.0 - hardness)).max(0.5);
    let end = radius + 0.5;
    if distance >= end {
        return 0.0;
    }
    let part = ((end - distance) / (soft + 0.5)).min(1.0);
    let part = if soft > 1.5 {
        part * part * (3.0 - 2.0 * part)
    } else {
        part
    };
    part * faint
}

/// The tooth of the paper: the same at the same place every time.
fn grain(x: i32, y: i32) -> f32 {
    let one = |x: i32, y: i32| {
        let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
        ((n ^ (n >> 15)) & 0xffff) as f32 / 65535.0
    };
    // Single grains, and larger ones of two pixels.
    0.55 * one(x, y) + 0.45 * one(x.div_euclid(2) + 7919, y.div_euclid(2))
}

fn painted(was: Pixel, color: [f32; 3], part: f32, keeps_alpha: bool) -> Pixel {
    let [r, g, b, opacity] = was.map(part_of);
    let below = [r, g, b];
    let all = if keeps_alpha {
        if was[3] == 0 {
            return was;
        }
        1.0
    } else {
        part + opacity * (1.0 - part)
    };
    let by = part / all;
    let [r, g, b] = std::array::from_fn(|i| below[i] + (color[i] - below[i]) * by);
    as_pixel([r, g, b, if keeps_alpha { opacity } else { all }])
}

pub(crate) fn multiplied(pixel: Pixel) -> [f32; 4] {
    let [r, g, b, a] = pixel.map(part_of);
    [r * a, g * a, b * a, a]
}

pub(crate) fn divided([r, g, b, a]: [f32; 4]) -> Pixel {
    if a <= 0.0 {
        return [0; 4];
    }
    as_pixel([r / a, g / a, b / a, a].map(|part| part.clamp(0.0, 1.0)))
}
