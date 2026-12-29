//! The part of the paper that was chosen: only there does anything change.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::pixels::Area;

/// Lines of samples in each pixel, so that slanted edges are smooth.
const FINER: i32 = 4;

#[derive(Clone, Debug)]
pub struct Choice {
    paper: Area,
    mask: Arc<Vec<u8>>,
    /// The lines around it, to show it.
    pub outlines: Vec<Vec<[f32; 2]>>,
}

impl Choice {
    /// What is inside a line that closes itself. `None` when that is
    /// nothing.
    pub fn within(line: &[[f32; 2]], paper: Area) -> Option<Self> {
        if line.len() < 3 {
            return None;
        }
        let width = paper.width();
        let edges: Vec<_> = (0..line.len())
            .map(|at| (line[at], line[(at + 1) % line.len()]))
            .collect();
        let rows = crate::share(paper.height() as usize, |row| {
            let mut covered = vec![0.0f32; width as usize];
            let mut is_empty = true;
            for finer in 0..FINER {
                let y = (paper.top + row as i32) as f32 + (finer as f32 + 0.5) / FINER as f32;
                let mut crossed: Vec<f32> = edges
                    .iter()
                    .filter(|(a, b)| (a[1] <= y) != (b[1] <= y))
                    .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                    .map(|x| (x - paper.left as f32).clamp(0.0, width as f32))
                    .collect();
                crossed.sort_unstable_by(f32::total_cmp);
                for [from, to] in crossed.as_chunks::<2>().0 {
                    if to <= from {
                        continue;
                    }
                    is_empty = false;
                    let last = (to.ceil() as usize).min(covered.len());
                    for (x, part) in covered[..last]
                        .iter_mut()
                        .enumerate()
                        .skip(from.floor() as usize)
                    {
                        let inside = to.min(x as f32 + 1.0) - from.max(x as f32);
                        *part += inside.max(0.0) / FINER as f32;
                    }
                }
            }
            let row: Vec<u8> = covered
                .into_iter()
                .map(|part| (part.min(1.0) * 255.0 + 0.5) as u8)
                .collect();
            (!is_empty, row)
        });
        if rows.iter().all(|(has_some, _)| !has_some) {
            return None;
        }
        let mask = rows.into_iter().flat_map(|(_, row)| row).collect();
        Some(Self {
            paper,
            mask: Arc::new(mask),
            outlines: vec![line.to_vec()],
        })
    }

    pub fn all(paper: Area) -> Self {
        Self {
            paper,
            mask: Arc::new(vec![255; paper.width() as usize * paper.height() as usize]),
            outlines: vec![around(paper)],
        }
    }

    /// Everything else.
    #[must_use]
    pub fn turned(&self) -> Option<Self> {
        let mask: Vec<u8> = self.mask.iter().map(|part| 255 - part).collect();
        if mask.iter().all(|part| *part == 0) {
            return None;
        }
        let mut outlines = self.outlines.clone();
        let edge = around(self.paper);
        if let Some(at) = outlines.iter().position(|line| *line == edge) {
            outlines.remove(at);
        } else {
            outlines.push(edge);
        }
        Some(Self {
            paper: self.paper,
            mask: Arc::new(mask),
            outlines,
        })
    }

    /// Together with another one, or without it.
    #[must_use]
    pub fn joined(&self, other: &Self, adds: bool) -> Option<Self> {
        let pairs = self.mask.iter().zip(other.mask.iter());
        let mask: Vec<u8> = if adds {
            pairs.map(|(one, other)| *one.max(other)).collect()
        } else {
            pairs.map(|(one, other)| *one.min(&(255 - other))).collect()
        };
        if mask.iter().all(|part| *part == 0) {
            return None;
        }
        Some(Self {
            paper: self.paper,
            outlines: edges(&mask, self.paper),
            mask: Arc::new(mask),
        })
    }

    /// How much of a pixel is chosen, from 0 to 1.
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let paper = self.paper;
        if x < paper.left || y < paper.top || x >= paper.right || y >= paper.bottom {
            return 0.0;
        }
        let at = (y - paper.top) as usize * paper.width() as usize + (x - paper.left) as usize;
        f32::from(self.mask[at]) / 255.0
    }

    /// The smallest rectangle around it.
    pub fn bounds(&self) -> Option<Area> {
        let paper = self.paper;
        let rows = self.mask.chunks_exact(paper.width() as usize);
        rows.enumerate()
            .filter_map(|(y, row)| {
                let first = row.iter().position(|part| *part > 0)? as i32;
                let last = row.iter().rposition(|part| *part > 0)? as i32;
                let top = paper.top + y as i32;
                Some(Area::new(
                    paper.left + first,
                    top,
                    paper.left + last + 1,
                    top + 1,
                ))
            })
            .reduce(Area::union)
    }
}

fn around(paper: Area) -> Vec<[f32; 2]> {
    let [left, top, right, bottom] =
        [paper.left, paper.top, paper.right, paper.bottom].map(|side| side as f32);
    vec![[left, top], [right, top], [right, bottom], [left, bottom]]
}

/// The lines around everything that is more than half chosen.
fn edges(mask: &[u8], paper: Area) -> Vec<Vec<[f32; 2]>> {
    let (width, height) = (paper.width(), paper.height());
    let is_in = |x: i32, y: i32| {
        (0..width).contains(&x) && (0..height).contains(&y) && mask[(y * width + x) as usize] >= 128
    };
    // Every side of a pixel between in and out, with what is in on its right.
    let mut sides: BTreeMap<(i32, i32), Vec<(i32, i32)>> = BTreeMap::new();
    let mut side = |from: (i32, i32), to: (i32, i32)| sides.entry(from).or_default().push(to);
    for y in 0..height {
        for x in 0..width {
            if !is_in(x, y) {
                continue;
            }
            if !is_in(x, y - 1) {
                side((x, y), (x + 1, y));
            }
            if !is_in(x + 1, y) {
                side((x + 1, y), (x + 1, y + 1));
            }
            if !is_in(x, y + 1) {
                side((x + 1, y + 1), (x, y + 1));
            }
            if !is_in(x - 1, y) {
                side((x, y + 1), (x, y));
            }
        }
    }
    let mut lines = Vec::new();
    while let Some((&first, _)) = sides.first_key_value() {
        let mut line = vec![first];
        let mut at = first;
        while let Some(next) = sides.get_mut(&at).and_then(Vec::pop) {
            if sides[&at].is_empty() {
                sides.remove(&at);
            }
            // Only where it turns.
            if let [.., before, last] = line[..]
                && (last.0 - before.0) * (next.1 - last.1)
                    == (last.1 - before.1) * (next.0 - last.0)
            {
                line.pop();
            }
            line.push(next);
            at = next;
        }
        line.pop();
        lines.push(
            line.into_iter()
                .map(|(x, y)| [(paper.left + x) as f32, (paper.top + y) as f32])
                .collect(),
        );
    }
    lines
}
