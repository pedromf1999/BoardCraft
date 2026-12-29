//! Pictures that are placed on a layer: they can be moved, turned and made
//! larger again and again without getting worse, because the layer is always
//! drawn from the picture itself.

use std::sync::{Arc, OnceLock};

use board_core::geom::{Point, Rect, Transform};
use board_core::picture;

use crate::brush::{divided, multiplied};
use crate::pixels::{self, Area, Pixel, Pixels};

#[derive(Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rows: Vec<Pixel>,
    /// The file it came from, which is kept as it is.
    pub file: Option<Arc<[u8]>>,
    pub name: String,
    /// Each half as large as the one before.
    smaller: OnceLock<Vec<Smaller>>,
}

#[derive(Debug)]
struct Smaller {
    width: usize,
    height: usize,
    rows: Vec<Pixel>,
}

impl Picture {
    pub fn new(width: u32, height: u32, rows: Vec<Pixel>) -> Self {
        Self {
            width,
            height,
            rows,
            file: None,
            name: String::new(),
            smaller: OnceLock::new(),
        }
    }

    /// `None` when the file cannot be read as a picture or a PDF.
    pub fn open(file: Arc<[u8]>, name: &str) -> Option<Self> {
        let ([width, height], bytes) = picture::pixels_of(&file, 0, 0)?;
        Some(Self {
            file: Some(file),
            name: name.to_owned(),
            ..Self::new(width, height, pixels::from_bytes(&bytes))
        })
    }

    fn smaller(&self) -> &[Smaller] {
        self.smaller.get_or_init(|| {
            let mut all: Vec<Smaller> = Vec::new();
            loop {
                let (width, height, rows) = match all.last() {
                    Some(last) => (last.width, last.height, &last.rows),
                    None => (self.width as usize, self.height as usize, &self.rows),
                };
                if width < 2 || height < 2 {
                    return all;
                }
                all.push(half(rows, width, height));
            }
        })
    }

    fn rect(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width.into(), self.height.into())
    }
}

fn half(rows: &[Pixel], width: usize, height: usize) -> Smaller {
    let (w, h) = (width / 2, height / 2);
    let lines = crate::share(h, |y| {
        (0..w)
            .map(|x| {
                let mut sum = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let pixel = multiplied(rows[(2 * y + dy) * width + 2 * x + dx]);
                    for i in 0..4 {
                        sum[i] += pixel[i] / 4.0;
                    }
                }
                divided(sum)
            })
            .collect::<Vec<_>>()
    });
    Smaller {
        width: w,
        height: h,
        rows: lines.concat(),
    }
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub picture: Arc<Picture>,
    /// From the picture's pixels to the paper's.
    pub place: Transform,
    /// What the rest of the layer has, when only a part of it was taken up.
    pub under: Pixels,
}

impl Placed {
    /// The corners on the paper, clockwise from the picture's top left.
    pub fn corners(&self) -> [Point; 4] {
        self.picture.rect().corners().map(|at| self.place.apply(at))
    }

    /// The whole layer, with the picture where it is now.
    pub fn draw(&self, paper: Area) -> Pixels {
        let drawn = self.draw_picture(paper);
        if self.under.keys().next().is_none() {
            return drawn;
        }
        let mut all = self.under.clone();
        for key in drawn.keys() {
            let Some(tile) = drawn.tile(key) else {
                continue;
            };
            let to = all.change(key);
            for (to, own) in to.iter_mut().zip(tile.iter()) {
                if own[3] != 0 {
                    let below = to.map(crate::compose::part_of);
                    let [r, g, b, a] = own.map(crate::compose::part_of);
                    let normal = crate::Blend::Normal;
                    let seen = crate::compose::over(below, [r, g, b], a, normal);
                    *to = crate::compose::as_pixel(seen);
                }
            }
        }
        all
    }

    fn draw_picture(&self, paper: Area) -> Pixels {
        let bounds = self.place.bounds_of(&self.picture.rect());
        let bounds = Area::new(
            bounds.left.clamp(-1e8, 1e8).floor() as i32,
            bounds.top.clamp(-1e8, 1e8).floor() as i32,
            bounds.right.clamp(-1e8, 1e8).ceil() as i32,
            bounds.bottom.clamp(-1e8, 1e8).ceil() as i32,
        );
        let (Some(area), Some(back)) = (bounds.intersect(paper), self.place.inverse()) else {
            return Pixels::default();
        };
        if let Some((x, y)) = self.only_moved() {
            // Exactly the same pixels, somewhere else.
            let (width, height) = (self.picture.width as i32, self.picture.height as i32);
            let whole = Area::new(x, y, x + width, y + height);
            if whole.intersect(paper) == Some(whole) {
                return Pixels::from_rows(&self.picture.rows, whole);
            }
        }
        // From the smaller copy that is still large enough.
        let times = (1.0 / self.place.scale().max(1e-6)).log2().floor().max(0.0) as usize;
        let smaller = if times > 0 {
            self.picture.smaller()
        } else {
            &[]
        };
        let times = times.min(smaller.len());
        let (width, height, from) = match times.checked_sub(1).map(|at| &smaller[at]) {
            Some(copy) => (copy.width, copy.height, &copy.rows),
            None => (
                self.picture.width as usize,
                self.picture.height as usize,
                &self.picture.rows,
            ),
        };
        let (across, down) = (
            width as f64 / f64::from(self.picture.width),
            height as f64 / f64::from(self.picture.height),
        );
        let pixel = |x: i64, y: i64| {
            if x < 0 || y < 0 || x >= width as i64 || y >= height as i64 {
                return [0.0; 4];
            }
            multiplied(from[y as usize * width + x as usize])
        };
        let lines = crate::share(area.height() as usize, |row| {
            let y = f64::from(area.top + row as i32) + 0.5;
            (area.left..area.right)
                .map(|x| {
                    let at = back.apply(Point::new(f64::from(x) + 0.5, y));
                    let (x, y) = (at.x * across - 0.5, at.y * down - 0.5);
                    if x <= -1.0 || y <= -1.0 || x >= width as f64 || y >= height as f64 {
                        return [0; 4];
                    }
                    let (left, top) = (x.floor(), y.floor());
                    let (px, py) = ((x - left) as f32, (y - top) as f32);
                    let (left, top) = (left as i64, top as i64);
                    let four = [
                        (pixel(left, top), (1.0 - px) * (1.0 - py)),
                        (pixel(left + 1, top), px * (1.0 - py)),
                        (pixel(left, top + 1), (1.0 - px) * py),
                        (pixel(left + 1, top + 1), px * py),
                    ];
                    let mut sum = [0.0; 4];
                    for (pixel, part) in four {
                        for i in 0..4 {
                            sum[i] += pixel[i] * part;
                        }
                    }
                    divided(sum)
                })
                .collect::<Vec<_>>()
        });
        Pixels::from_rows(&lines.concat(), area)
    }

    /// How far, when it is neither turned nor of another size and on whole
    /// pixels.
    pub fn only_moved(&self) -> Option<(i32, i32)> {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let place = self.place;
        let is_plain =
            near(place.a, 1.0) && near(place.d, 1.0) && near(place.b, 0.0) && near(place.c, 0.0);
        let is_whole = near(place.x0, place.x0.round()) && near(place.y0, place.y0.round());
        (is_plain && is_whole).then_some((place.x0.round() as i32, place.y0.round() as i32))
    }
}
