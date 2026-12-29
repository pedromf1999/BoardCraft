//! All layers together, as they are seen.

use crate::blend::Blend;
use crate::pixels::{Area, Pixel, Pixels, TILE, index};
use crate::sketch::Layer;

/// Colour and opacity, from 0 to 1.
pub(crate) type Seen = [f32; 4];

/// One layer as it takes part.
pub(crate) struct Part<'a> {
    pub pixels: &'a Pixels,
    pub opacity: f32,
    pub blend: Blend,
    /// It is only seen where this one is.
    pub inside: Option<&'a Pixels>,
}

/// What is seen of the layers, the lowest first.
pub(crate) fn parts(layers: &[Layer]) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut base: Option<&Layer> = None;
    for layer in layers {
        if !layer.clips {
            base = Some(layer);
        }
        let under = base.filter(|_| layer.clips);
        if layer.is_hidden || layer.opacity <= 0.0 || under.is_some_and(|under| under.is_hidden) {
            continue;
        }
        parts.push(Part {
            pixels: &layer.pixels,
            opacity: layer.opacity,
            blend: layer.blend,
            inside: under.map(|under| &under.pixels),
        });
    }
    parts
}

/// The pixels of `area`, row after row. `paper` is what is behind it all.
pub(crate) fn compose(parts: &[Part<'_>], paper: Option<[u8; 3]>, area: Area) -> Vec<Pixel> {
    if area.is_empty() {
        return Vec::new();
    }
    // In lines of tiles, or thinner ones when it is wide and low.
    let lines = ((area.height() + TILE - 1) / TILE) as usize;
    let each = crate::share(lines, |at| {
        let top = area.top + at as i32 * TILE;
        let line = Area::new(area.left, top, area.right, (top + TILE).min(area.bottom));
        compose_line(parts, paper, line)
    });
    each.concat()
}

fn compose_line(parts: &[Part<'_>], paper: Option<[u8; 3]>, area: Area) -> Vec<Pixel> {
    let width = area.width() as usize;
    let empty: Seen = match paper {
        Some([r, g, b]) => [part_of(r), part_of(g), part_of(b), 1.0],
        None => [0.0; 4],
    };
    let mut seen = vec![empty; width * area.height() as usize];
    for part in parts {
        for key in area.tiles() {
            let (Some(tile), Some((lines, columns))) = (part.pixels.tile(key), area.in_tile(key))
            else {
                continue;
            };
            let inside = match part.inside {
                Some(pixels) => match pixels.tile(key) {
                    Some(tile) => Some(tile),
                    None => continue,
                },
                None => None,
            };
            let from = Area::of_tile(key);
            for y in lines {
                let start = (from.top + y - area.top) as usize * width
                    + (from.left + columns.start - area.left) as usize;
                let row = index(columns.start, y)..index(columns.end, y);
                let to = &mut seen[start..start + row.len()];
                for ((to, own), at) in to.iter_mut().zip(&tile[row.clone()]).zip(row) {
                    if own[3] == 0 {
                        continue;
                    }
                    let mut opacity = part_of(own[3]) * part.opacity;
                    if let Some(inside) = inside {
                        opacity *= part_of(inside[at][3]);
                    }
                    let color = [part_of(own[0]), part_of(own[1]), part_of(own[2])];
                    *to = over(*to, color, opacity, part.blend);
                }
            }
        }
    }
    seen.into_iter().map(as_pixel).collect()
}

/// A colour on top of what is there.
pub(crate) fn over(back: Seen, color: [f32; 3], opacity: f32, blend: Blend) -> Seen {
    let [r, g, b, behind] = back;
    let below = [r, g, b];
    let mixed = if blend == Blend::Normal || behind <= 0.0 {
        color
    } else {
        let mixed = blend.mix(below, color);
        // Where nothing is behind there is nothing to mix with.
        std::array::from_fn(|i| color[i] + (mixed[i] - color[i]) * behind)
    };
    let all = opacity + behind * (1.0 - opacity);
    if all <= 0.0 {
        return [0.0; 4];
    }
    let part = opacity / all;
    let [r, g, b] = std::array::from_fn(|i| below[i] + (mixed[i] - below[i]) * part);
    [r, g, b, all]
}

pub(crate) fn part_of(value: u8) -> f32 {
    f32::from(value) / 255.0
}

pub(crate) fn as_pixel(seen: Seen) -> Pixel {
    seen.map(|part| (part * 255.0 + 0.5) as u8)
}
