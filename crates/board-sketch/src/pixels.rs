//! Pixels in tiles. Places where nothing was painted take no room, and a
//! copy shares its tiles until one of them changes: that is what undo keeps.

use std::collections::BTreeMap;
use std::sync::Arc;

/// The side of a tile.
pub const TILE: i32 = 256;
const LENGTH: usize = (TILE * TILE) as usize;

/// Red, green, blue and opacity. The colour is not multiplied by the
/// opacity, so that painting softly many times does not change it.
pub type Pixel = [u8; 4];
/// Column and row of a tile.
pub type Key = (i32, i32);
pub type Tile = Vec<Pixel>;

/// A rectangle of whole pixels. The right and the bottom are outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn of_tile((column, row): Key) -> Self {
        let (left, top) = (column * TILE, row * TILE);
        Self::new(left, top, left + TILE, top + TILE)
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn union(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// The part both share, or `None` without one.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let both = Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        );
        (!both.is_empty()).then_some(both)
    }

    /// The tiles it touches.
    pub fn tiles(self) -> impl Iterator<Item = Key> {
        let rows = self.top.div_euclid(TILE)..=(self.bottom - 1).div_euclid(TILE);
        rows.flat_map(move |row| {
            let columns = self.left.div_euclid(TILE)..=(self.right - 1).div_euclid(TILE);
            columns.map(move |column| (column, row))
        })
    }

    /// The part of a tile inside it: rows, and in each the same columns,
    /// counted in the tile.
    pub(crate) fn in_tile(self, key: Key) -> Option<(std::ops::Range<i32>, std::ops::Range<i32>)> {
        let tile = Self::of_tile(key);
        let part = self.intersect(tile)?;
        Some((
            part.top - tile.top..part.bottom - tile.top,
            part.left - tile.left..part.right - tile.left,
        ))
    }
}

pub(crate) fn index(x: i32, y: i32) -> usize {
    (y * TILE + x) as usize
}

#[derive(Clone, Debug, Default)]
pub struct Pixels {
    tiles: BTreeMap<Key, Arc<Tile>>,
}

impl Pixels {
    pub fn tile(&self, key: Key) -> Option<&Arc<Tile>> {
        self.tiles.get(&key)
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> {
        self.tiles.keys().copied()
    }

    /// A tile to change, empty when there was none.
    pub fn change(&mut self, key: Key) -> &mut Tile {
        let empty = || Arc::new(vec![[0; 4]; LENGTH]);
        Arc::make_mut(self.tiles.entry(key).or_insert_with(empty))
    }

    pub fn set(&mut self, key: Key, tile: Option<Arc<Tile>>) {
        match tile {
            Some(tile) => {
                self.tiles.insert(key, tile);
            }
            None => {
                self.tiles.remove(&key);
            }
        }
    }

    pub fn at(&self, x: i32, y: i32) -> Pixel {
        let key = (x.div_euclid(TILE), y.div_euclid(TILE));
        self.tile(key).map_or([0; 4], |tile| {
            tile[index(x.rem_euclid(TILE), y.rem_euclid(TILE))]
        })
    }

    pub fn is_empty(&self) -> bool {
        self.tiles
            .values()
            .all(|tile| tile.iter().all(|pixel| pixel[3] == 0))
    }

    /// Whether it is the same painting, without looking at the pixels.
    pub fn is_same(&self, other: &Self) -> bool {
        self.tiles.len() == other.tiles.len()
            && self
                .tiles
                .iter()
                .zip(&other.tiles)
                .all(|((a, one), (b, two))| a == b && Arc::ptr_eq(one, two))
    }

    /// The tiles that are not shared with another state of it.
    pub fn different(&self, other: &Self) -> Vec<Key> {
        let own = self.tiles.iter().filter(|(key, tile)| {
            let there = other.tiles.get(key);
            there.is_none_or(|there| !Arc::ptr_eq(tile, there))
        });
        let gone = other
            .tiles
            .keys()
            .filter(|key| !self.tiles.contains_key(key));
        own.map(|(key, _)| *key).chain(gone.copied()).collect()
    }

    pub fn drop_empty(&mut self) {
        self.tiles
            .retain(|_, tile| tile.iter().any(|pixel| pixel[3] != 0));
    }

    /// The smallest rectangle around everything that can be seen.
    pub fn bounds(&self) -> Option<Area> {
        let tiles: Vec<_> = self.tiles.iter().collect();
        let parts = crate::share(tiles.len(), |at| {
            let (key, tile) = tiles[at];
            let from = Area::of_tile(*key);
            let mut found: Option<Area> = None;
            for (y, row) in tile.as_chunks::<{ TILE as usize }>().0.iter().enumerate() {
                let Some(first) = row.iter().position(|pixel| pixel[3] != 0) else {
                    continue;
                };
                let last = row.iter().rposition(|pixel| pixel[3] != 0).unwrap_or(first);
                let (top, left) = (from.top + y as i32, from.left);
                let line = Area::new(left + first as i32, top, left + last as i32 + 1, top + 1);
                found = Some(found.map_or(line, |found| found.union(line)));
            }
            found
        });
        parts.into_iter().flatten().reduce(Area::union)
    }

    /// Row after row. `area` has the size of the picture.
    pub fn from_rows(rows: &[Pixel], area: Area) -> Self {
        let width = area.width() as usize;
        let keys: Vec<Key> = if area.is_empty() {
            Vec::new()
        } else {
            area.tiles().collect()
        };
        let tiles = crate::share(keys.len(), |at| {
            let key = keys[at];
            let (lines, columns) = area.in_tile(key)?;
            let from = Area::of_tile(key);
            let mut tile = vec![[0; 4]; LENGTH];
            for y in lines {
                let start = (from.top + y - area.top) as usize * width
                    + (from.left + columns.start - area.left) as usize;
                let to = index(columns.start, y)..index(columns.end, y);
                let length = to.len();
                tile[to].copy_from_slice(&rows[start..start + length]);
            }
            tile.iter()
                .any(|pixel| pixel[3] != 0)
                .then(|| Arc::new(tile))
        });
        let tiles = keys.into_iter().zip(tiles);
        Self {
            tiles: tiles.filter_map(|(key, tile)| Some((key, tile?))).collect(),
        }
    }

    /// Row after row, and nothing where nothing is.
    pub fn to_rows(&self, area: Area) -> Vec<Pixel> {
        if area.is_empty() {
            return Vec::new();
        }
        let width = area.width() as usize;
        let mut rows = vec![[0; 4]; width * area.height() as usize];
        for key in area.tiles() {
            let (Some(tile), Some((lines, columns))) = (self.tile(key), area.in_tile(key)) else {
                continue;
            };
            let from = Area::of_tile(key);
            for y in lines {
                let start = (from.top + y - area.top) as usize * width
                    + (from.left + columns.start - area.left) as usize;
                let own = &tile[index(columns.start, y)..index(columns.end, y)];
                rows[start..start + own.len()].copy_from_slice(own);
            }
        }
        rows
    }
}

/// Pixels as the plain numbers that picture files want.
pub fn as_bytes(rows: &[Pixel]) -> Vec<u8> {
    rows.as_flattened().to_vec()
}

pub fn from_bytes(bytes: &[u8]) -> Vec<Pixel> {
    bytes.as_chunks::<4>().0.to_vec()
}
