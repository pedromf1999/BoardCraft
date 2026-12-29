//! A sketch in a board: each layer is a picture on its page. A program that
//! knows nothing of sketches still shows them, one on the other.

use std::collections::BTreeSet;
use std::sync::Arc;

use board_core::board::{Board, Item};
use board_core::door::OF_SKETCH;
use board_core::geom::{Point, Transform};
use board_core::picture;
use serde_json::{Map, Value, json};

use crate::blend::Blend;
use crate::pixels::{Area, Pixels, as_bytes, from_bytes};
use crate::placed::{Picture, Placed};
use crate::sketch::{Layer, Sketch};

/// What a layer was when its picture was made, and the picture.
#[derive(Debug)]
pub(crate) struct Kept {
    pixels: Pixels,
    file: Arc<[u8]>,
    at: Point,
}

/// The key of an element that is a layer.
const KEY: &str = "layer";

impl Sketch {
    /// The sketch on a page. `None` when it is a page like others.
    pub fn read(board: &Board, page: i64) -> Option<Self> {
        let paper = board
            .pages
            .iter()
            .find(|other| other.id == page)?
            .sketch()?;
        let mut items: Vec<&Arc<Item>> = board
            .items
            .values()
            .filter(|item| item.page == page && item.kind == "pixmap")
            .collect();
        items.sort_by(|a, b| a.z.total_cmp(&b.z).then(a.id.cmp(&b.id)));
        let area = Area::new(0, 0, paper.width as i32, paper.height as i32);
        let layers = crate::share(items.len(), |at| layer_of(items[at], at as u64 + 1, area));
        if layers.is_empty() {
            return Some(Self::new(paper));
        }
        let mut sketch = Self::with_layers(paper, layers);
        let active = items.iter().position(|item| {
            item.data
                .get(KEY)
                .and_then(|layer| layer["active"].as_bool())
                == Some(true)
        });
        if let Some(active) = active {
            sketch.activate(active);
        }
        Some(sketch)
    }

    /// Puts the sketch on its page as it is now. What the layers' elements
    /// have besides is left as it is.
    pub fn write(&mut self, board: &mut Board, page: i64) {
        // What is done from now on is not in the file.
        self.end_step();
        let paper = self.paper();
        if let Some(page) = board.pages.iter_mut().find(|other| other.id == page) {
            page.set_sketch(paper);
        }
        let active = self.active();
        let layers = self.layers_mut();
        for layer in layers.iter_mut() {
            let is_ours = |id: &i64| board.item(*id).is_none_or(|item| item.page == page);
            layer.item = Some(match layer.item.filter(is_ours) {
                Some(id) => id,
                None => board.new_id(),
            });
        }
        let layers: &[Layer] = layers;
        let made = crate::share(layers.len(), |at| {
            let layer = &layers[at];
            let kept = file_of(layer);
            (item_of(layer, &kept, at, at == active, page), kept)
        });
        let ids: BTreeSet<i64> = made.iter().map(|(item, _)| item.id).collect();
        board
            .items
            .retain(|id, item| item.page != page || item.kind != "pixmap" || ids.contains(id));
        for (layer, (item, kept)) in self.layers_mut().iter_mut().zip(made) {
            layer.kept = kept;
            if board.item(item.id) != Some(&item) {
                let mut item = item;
                let now = board_core::blk::local_time();
                if item.data.get("created").is_none() {
                    item.set("created", Some(now.clone().into()));
                }
                item.set("modified", Some(now.into()));
                layer.data = Arc::new(item.data.clone());
                board.items.insert(item.id, Arc::new(item));
            }
        }
    }
}

/// The board with every sketch as one picture, for those who only look.
pub fn flattened(mut board: Board) -> Board {
    let pages: Vec<(i64, String)> = board
        .pages
        .iter()
        .filter(|page| page.sketch().is_some())
        .map(|page| (page.id, page.name.clone()))
        .collect();
    for (page, name) in pages {
        let Some(sketch) = Sketch::read(&board, page) else {
            continue;
        };
        let layers: Vec<&Arc<Item>> = board
            .items
            .values()
            .filter(|item| item.page == page)
            .collect();
        let dates = |key: &str| -> Vec<String> {
            let all = layers.iter().map(|item| item.text(key).to_owned());
            all.filter(|date| !date.is_empty()).collect()
        };
        let created = dates("created").into_iter().min();
        let modified = dates("modified").into_iter().max();
        let first = layers.iter().map(|item| item.id).min();
        board.items.retain(|_, item| item.page != page);
        let (size, pixels) = sketch.picture(false);
        let Some((first, file)) = first.zip(picture::as_png(&pixels, size)) else {
            continue;
        };
        let mut item = Item::new("pixmap");
        item.id = first;
        item.set(OF_SKETCH, Some(true.into()));
        item.set("created", created.map(Value::from));
        item.set("modified", modified.map(Value::from));
        item.page = page;
        item.picture = Some(file.into());
        item.picture_name = format!("{name}.png");
        item.set("crop", Some(json!([0, 0, size[0], size[1]])));
        board.items.insert(item.id, Arc::new(item));
    }
    board
}

fn layer_of(item: &Item, id: u64, paper: Area) -> Layer {
    let own = item.data.get(KEY).cloned().unwrap_or(Value::Null);
    let flag = |key: &str| own[key].as_bool() == Some(true);
    let name = own["name"].as_str().unwrap_or("Layer").to_owned();
    let mut layer = Layer::new(id, name);
    layer.item = Some(item.id);
    layer.data = Arc::new(item.data.clone());
    let opacity = own["opacity"].as_f64().or(item.number("opacity"));
    layer.opacity = opacity.unwrap_or(1.0).clamp(0.0, 1.0) as f32;
    layer.blend = own["blend"]
        .as_str()
        .and_then(Blend::from_id)
        .unwrap_or_default();
    layer.is_hidden = flag("hidden");
    layer.is_locked = flag("locked");
    layer.keeps_alpha = flag("keeps_alpha");
    layer.clips = flag("clips");
    let Some(file) = &item.picture else {
        return layer;
    };
    let place = item.to_parent();
    let is_painted = flag("painted");
    if !is_painted {
        let Some(picture) = Picture::open(file.clone(), &item.picture_name) else {
            return layer;
        };
        let placed = Placed {
            picture: Arc::new(picture),
            place,
            under: Pixels::default(),
        };
        layer.pixels = placed.draw(paper);
        layer.placed = Some(placed);
        return layer;
    }
    if let Some(([width, height], bytes)) = picture::pixels_of(file, 0, 0) {
        let (left, top) = (place.x0.round() as i32, place.y0.round() as i32);
        let area = Area::new(left, top, left + width as i32, top + height as i32);
        layer.pixels = Pixels::from_rows(&from_bytes(&bytes), area);
        layer.kept = Some(Arc::new(Kept {
            pixels: layer.pixels.clone(),
            file: file.clone(),
            at: Point::new(place.x0, place.y0),
        }));
    }
    layer
}

/// The picture of a painted layer: the one it has, when it is the same
/// still. `None` for a placed picture, which has a file of its own.
fn file_of(layer: &Layer) -> Option<Arc<Kept>> {
    if is_whole(layer) {
        return None;
    }
    if let Some(kept) = &layer.kept
        && kept.pixels.is_same(&layer.pixels)
    {
        return Some(kept.clone());
    }
    // An empty layer is one clear pixel: a picture needs one.
    let area = layer.pixels.bounds().unwrap_or(Area::new(0, 0, 1, 1));
    let rows = layer.pixels.to_rows(area);
    let size = [area.width() as u32, area.height() as u32];
    let file = picture::as_png(&as_bytes(&rows), size)?;
    Some(Arc::new(Kept {
        pixels: layer.pixels.clone(),
        file: file.into(),
        at: Point::new(area.left.into(), area.top.into()),
    }))
}

/// Whether a layer is one placed picture and nothing else.
fn is_whole(layer: &Layer) -> bool {
    layer.placed.as_ref().is_some_and(|placed| {
        placed.picture.file.is_some()
            && placed.under.keys().next().is_none()
            && is_kept(&placed.place)
    })
}

fn item_of(layer: &Layer, kept: &Option<Arc<Kept>>, at: usize, is_active: bool, page: i64) -> Item {
    let mut item = Item::new("pixmap");
    item.id = layer.item.unwrap_or_default();
    item.page = page;
    item.z = at as f64;
    item.data = Map::clone(&layer.data);
    let placed = layer.placed.as_ref().filter(|_| kept.is_none());
    let size = if let Some(kept) = kept {
        item.picture = Some(kept.file.clone());
        item.position = kept.at;
        item.set_stretch((1.0, 1.0));
        picture::size_of(&kept.file, 0)
    } else if let Some(Placed { picture, place, .. }) = placed {
        item.picture.clone_from(&picture.file);
        item.picture_name.clone_from(&picture.name);
        item.set_to_parent(place);
        Some([picture.width, picture.height])
    } else {
        None
    };
    let [width, height] = size.unwrap_or([1, 1]);
    item.set("crop", Some(json!([0, 0, width, height])));
    // Other programs know nothing of hidden layers, but do of clear ones.
    let opacity = json!(rounded(layer.opacity));
    let shown = if layer.is_hidden {
        json!(0.0)
    } else {
        opacity.clone()
    };
    item.set("opacity", Some(shown));
    let mut own = match item.data.get(KEY) {
        Some(Value::Object(own)) => own.clone(),
        _ => Map::new(),
    };
    own.insert("name".to_owned(), json!(layer.name));
    own.insert("blend".to_owned(), json!(layer.blend.id()));
    if layer.is_hidden {
        own.insert("opacity".to_owned(), opacity);
    } else {
        own.shift_remove("opacity");
    }
    for (key, is_on) in [
        ("painted", placed.is_none()),
        ("hidden", layer.is_hidden),
        ("locked", layer.is_locked),
        ("keeps_alpha", layer.keeps_alpha),
        ("clips", layer.clips),
        ("active", is_active),
    ] {
        if is_on {
            own.insert(key.to_owned(), json!(true));
        } else {
            own.shift_remove(key);
        }
    }
    item.set(KEY, Some(Value::Object(own)));
    item
}

/// Without the tail that a small number gets as a large one.
fn rounded(part: f32) -> f64 {
    (f64::from(part) * 1000.0).round() / 1000.0
}

/// Whether a place can be written as one of an element and is the same
/// when it is read.
fn is_kept(place: &Transform) -> bool {
    let mut item = Item::new("pixmap");
    item.set_to_parent(place);
    let back = item.to_parent();
    let scale = place.scale().max(1e-9);
    [
        (back.a, place.a),
        (back.b, place.b),
        (back.c, place.c),
        (back.d, place.d),
    ]
    .iter()
    .all(|(a, b)| (a - b).abs() < scale * 1e-6)
}
