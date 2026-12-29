//! The paper as the graphics card gets it. Only what changed is mixed and
//! sent again, and a paper that is seen from far away is sent smaller.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use board_core::geom::Point;
use board_sketch::{Area, Sketch};
use eframe::egui::{
    Color32, ColorImage, Mesh, Painter, Shape, TextureHandle, TextureOptions, pos2,
};

use super::Sheet;

/// Each half as large as the one before.
const LEVELS: usize = 4;
/// Up to this many pixels are mixed at once; more of them in parts, so that
/// the window does not stop.
const AT_ONCE: i64 = 900 * 900;
const BUDGET: Duration = Duration::from_millis(22);
/// The squares that show where there is nothing, in pixels.
const SQUARE: i32 = 24;

#[derive(Default)]
pub struct Screen {
    levels: Vec<Level>,
    /// Tiles that are not as they should be.
    waiting: BTreeSet<(i32, i32)>,
    /// The row that is next, so that all of them get their turn while a
    /// slider is dragged.
    row: i32,
}

struct Level {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
    texture: Option<TextureHandle>,
    /// What the graphics card does not have yet.
    stale: Option<Area>,
}

impl Screen {
    pub fn is_sharp(&self) -> bool {
        !self.levels.is_empty() && self.waiting.is_empty()
    }

    pub fn paint(&mut self, painter: &Painter, sketch: &mut Sketch, sheet: &Sheet) {
        let ctx = painter.ctx();
        let changed = sketch.take_changed();
        if self.levels.is_empty() {
            self.make(sketch.area());
            self.mix(sketch, sketch.area());
        } else if let Some(area) = changed {
            if i64::from(area.width()) * i64::from(area.height()) <= AT_ONCE {
                self.mix(sketch, area);
            } else {
                self.waiting.extend(area.tiles());
            }
        }
        self.catch_up(sketch, sheet.visible());
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }

        let scale = sheet.zoom() * ctx.pixels_per_point();
        let most = ctx.input(|input| input.max_texture_side);
        let fits = |level: &Level| level.width.max(level.height) <= most;
        let first = self.levels.iter().position(fits).unwrap_or(LEVELS - 1);
        let wanted = (1.0 / scale.max(1e-6)).log2().floor().max(0.0) as usize;
        let at = wanted.clamp(first, LEVELS - 1);
        let level = &mut self.levels[at];
        level.send(painter, at);
        let Some(texture) = &level.texture else {
            return;
        };
        let area = sketch.area();
        let (width, height) = (f64::from(area.width()), f64::from(area.height()));
        // The last pixel of a small one may be only half full.
        let part = f64::from(1u32 << at);
        let right = (width / part / level.width as f64) as f32;
        let bottom = (height / part / level.height as f64) as f32;
        let mut mesh = Mesh::with_texture(texture.id());
        for (x, y, u, v) in [
            (0.0, 0.0, 0.0, 0.0),
            (width, 0.0, right, 0.0),
            (width, height, right, bottom),
            (0.0, height, 0.0, bottom),
        ] {
            mesh.vertices.push(eframe::egui::epaint::Vertex {
                pos: sheet.screen(Point::new(x, y)),
                uv: pos2(u, v),
                color: Color32::WHITE,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(Shape::mesh(mesh));
    }

    fn make(&mut self, area: Area) {
        let (mut width, mut height) = (area.width() as usize, area.height() as usize);
        for _ in 0..LEVELS {
            self.levels.push(Level {
                width,
                height,
                pixels: vec![Color32::BLACK; width * height],
                texture: None,
                stale: None,
            });
            (width, height) = (width.div_ceil(2), height.div_ceil(2));
        }
    }

    /// Mixes tiles that wait, those in sight first, as long as there is time
    /// in this frame.
    fn catch_up(&mut self, sketch: &Sketch, visible: Area) {
        let start = Instant::now();
        while !self.waiting.is_empty() && start.elapsed() < BUDGET {
            let is_seen = |tile: &(i32, i32)| Area::of_tile(*tile).intersect(visible).is_some();
            let has_seen = self.waiting.iter().any(is_seen);
            let own = self
                .waiting
                .iter()
                .filter(|tile| !has_seen || is_seen(tile));
            // The next row, or the first one again.
            let row = self.row;
            let next = own.min_by_key(|(column, own)| (*own < row, *own, *column));
            let Some(&(first, row)) = next else {
                return;
            };
            let mut last = first;
            while self.waiting.remove(&(last, row)) {
                last += 1;
            }
            self.row = row + 1;
            let area = Area::of_tile((first, row)).union(Area::of_tile((last - 1, row)));
            if let Some(area) = area.intersect(sketch.area()) {
                self.mix(sketch, area);
            }
        }
    }

    /// Mixes a part of the paper from its layers.
    fn mix(&mut self, sketch: &Sketch, area: Area) {
        let seen = sketch.seen(area);
        let level = &mut self.levels[0];
        let across = area.width() as usize;
        for (row, line) in seen.chunks_exact(across).enumerate() {
            let y = area.top + row as i32;
            let from = y as usize * level.width + area.left as usize;
            for (x, (to, pixel)) in level.pixels[from..from + across]
                .iter_mut()
                .zip(line)
                .enumerate()
            {
                *to = shown(*pixel, area.left + x as i32, y);
            }
        }
        level.is_stale(area);
        let mut area = area;
        for at in 1..self.levels.len() {
            let (above, below) = self.levels.split_at_mut(at);
            area = below[0].shrink(&above[at - 1], area);
        }
    }
}

/// A pixel of the paper, on squares where nothing is.
fn shown([r, g, b, a]: [u8; 4], x: i32, y: i32) -> Color32 {
    if a == 255 {
        return Color32::from_rgb(r, g, b);
    }
    let is_dark = (x / SQUARE + y / SQUARE) % 2 == 0;
    let behind = if is_dark { 200 } else { 238 };
    let mix = |own: u8| {
        let (own, part) = (u32::from(own), u32::from(a));
        ((own * part + behind * (255 - part) + 127) / 255) as u8
    };
    Color32::from_rgb(mix(r), mix(g), mix(b))
}

impl Level {
    fn is_stale(&mut self, area: Area) {
        self.stale = Some(self.stale.map_or(area, |stale| stale.union(area)));
    }

    /// Makes a part of this level from the one before, which is twice as
    /// large. Returns the part.
    fn shrink(&mut self, large: &Self, area: Area) -> Area {
        let area = Area::new(
            area.left / 2,
            area.top / 2,
            (area.right + 1) / 2,
            (area.bottom + 1) / 2,
        );
        for y in area.top as usize..area.bottom as usize {
            let two = [2 * y, (2 * y + 1).min(large.height - 1)];
            let [one, other] = two.map(|y| &large.pixels[y * large.width..][..large.width]);
            let line = &mut self.pixels[y * self.width..][..self.width];
            let part = area.left as usize..area.right as usize;
            for (x, pixel) in part.clone().zip(&mut line[part]) {
                let (left, right) = (2 * x, (2 * x + 1).min(large.width - 1));
                let four = [one[left], one[right], other[left], other[right]];
                let mean = |of: fn(&Color32) -> u8| {
                    let sum: u32 = four.iter().map(|pixel| u32::from(of(pixel))).sum();
                    ((sum + 2) / 4) as u8
                };
                *pixel = Color32::from_rgb(mean(Color32::r), mean(Color32::g), mean(Color32::b));
            }
        }
        self.is_stale(area);
        area
    }

    /// Hands over what is new.
    fn send(&mut self, painter: &Painter, at: usize) {
        let Some(area) = self.stale.take() else {
            return;
        };
        let options = TextureOptions::LINEAR;
        let Some(texture) = &mut self.texture else {
            let image = ColorImage::new([self.width, self.height], self.pixels.clone());
            let name = format!("paper {at}");
            self.texture = Some(painter.ctx().load_texture(name, image, options));
            return;
        };
        let size = [area.width() as usize, area.height() as usize];
        let mut pixels = Vec::with_capacity(size[0] * size[1]);
        for y in area.top as usize..area.bottom as usize {
            let from = y * self.width + area.left as usize;
            pixels.extend_from_slice(&self.pixels[from..from + size[0]]);
        }
        let at = [area.left as usize, area.top as usize];
        texture.set_partial(at, ColorImage::new(size, pixels), options);
    }
}
