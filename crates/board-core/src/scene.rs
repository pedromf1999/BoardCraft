//! Where everything on a page goes: from the elements in the file to a list
//! of things to draw, bottom one first, each with its place on the board.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

use crate::board::{Board, Color, Item};
use crate::geom::{Point, Rect, Transform};
use crate::layout::{self, Font, Laid, Measure, Options};
use crate::letters::TITLES;
use crate::lines::fastened;
use crate::names;
use crate::picture;
use crate::pins;
use crate::text::{Align, Block, LINE_BREAK, Line, Look as Letters, Run, Size, Text, USUAL_POINTS};

/// The space between a note's edge and its words.
pub const NOTE_MARGIN: f64 = 4.0;
/// The height of a line of a title or caption, in ems. This is Segoe UI's.
pub const LINE_HEIGHT: f64 = layout::LINE_REACH;
/// What a title band adds around its lines, in ems.
const BAND_PADDING: f64 = 0.8;
/// The words of a group's title or a picture's caption, as a part of the
/// width of what they belong to.
const BAND_EM: f64 = 0.0573;
/// The size of the box that stands for an element of an unknown type.
const UNKNOWN_SIZE: (f64, f64) = (260.0, 40.0);
/// The side of a stamp, in its own units. The origin is its middle.
pub const STAMP_SIZE: f64 = 40.0;
/// The words of a link's card, as parts of its height.
const CARD_TITLE_EM: f64 = 0.17;
const CARD_ADDRESS_EM: f64 = 0.125;
/// How wide the words' part of a card is, for its height.
pub const CARD_BAND: f64 = 3.2;
/// The website's icon, as a part of the picture's shorter side.
const ICON_SIZE: f64 = 0.12;

/// The colour of the board, which shows through what is not opaque.
pub const BOARD: Color = Color([38, 38, 38, 255]);
pub const USUAL_BAND: Color = Color([52, 52, 52, 255]);

/// A page, ready to draw.
#[derive(Debug, Default)]
pub struct Scene {
    /// The bottom one first.
    pub nodes: Vec<Node>,
    /// The box around everything, in board coordinates. `None` on an empty
    /// page.
    pub bounds: Option<Rect>,
    /// What is pinned to the window and not on the board. Where it goes is
    /// for the window to say, so their transforms lead nowhere.
    pub pinned: Vec<Node>,
    /// The stamps on what is pinned, placed inside what holds them.
    pub pin_stamps: Vec<Node>,
    by_id: HashMap<i64, usize>,
}

/// One element, in its own coordinates.
#[derive(Clone, Debug)]
pub struct Node {
    pub id: i64,
    /// What holds it.
    pub parent: Option<i64>,
    pub to_board: Transform,
    /// Everything it draws, bands included.
    pub bounds: Rect,
    pub look: Arc<Look>,
    /// Turns a picture's caption so that it can be read however the picture
    /// is turned.
    pub caption_turn: Transform,
}

#[derive(Debug)]
pub enum Look {
    Picture(Box<PictureLook>),
    Note {
        shape: Rounded,
        title: Option<Band>,
        body: Box<Laid>,
        text: Arc<Text>,
        /// The envelope that opens the email it was made from.
        mail: Option<Rect>,
    },
    Group {
        shape: Rounded,
        title: Option<Band>,
        is_locked: bool,
    },
    Stroke {
        points: Vec<Point>,
        width: f64,
        color: Color,
        /// Of a closed shape.
        fill: Option<Color>,
        has_arrow: bool,
    },
    Stamp {
        kind: String,
        /// Only of a word stamp.
        words: Option<Laid>,
    },
    /// Something this version cannot show. It says so instead of hiding it.
    Unknown {
        shape: Rect,
        words: Laid,
    },
}

#[derive(Debug)]
pub struct PictureLook {
    pub file: Arc<[u8]>,
    /// The page of a PDF.
    pub page: u32,
    /// How many pages it has. Other pictures have one.
    pub pages: u32,
    /// The part that shows, in the picture's pixels.
    pub crop: Rect,
    /// Where it shows. The same as `crop`, except on a card.
    pub place: Rect,
    pub grayscale: bool,
    pub opacity: f64,
    pub outline: Option<(f64, Color)>,
    pub caption: Option<Band>,
    /// The words of a link's card, at the right of the picture.
    pub card: Option<Card>,
    /// The icon of the website it came from.
    pub icon: Option<(Arc<[u8]>, Rect)>,
}

#[derive(Debug)]
pub struct Card {
    pub shape: Rounded,
    pub title: Laid,
    pub address: Laid,
}

/// A box with a radius for each corner, clockwise from the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Rounded {
    pub rect: Rect,
    pub radii: [f64; 4],
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct Band {
    pub shape: Rounded,
    pub words: Laid,
    pub em: f64,
}

/// The looks made for the last scene. An element that did not change keeps
/// its look, so moving one does not lay out every note again.
#[derive(Default)]
pub struct Looks {
    kept: HashMap<i64, Kept>,
    /// The element whose title or caption is being written. It has a band
    /// for one even while there are no words in it.
    pub open_band: Option<i64>,
    /// The colour of the board, if it is not the usual one.
    pub board: Option<Color>,
    /// What the panel has for pinned notes. Without it they are as wide as
    /// on the board.
    pub pins: Option<pins::Room>,
}

struct Kept {
    item: Arc<Item>,
    /// What a group is around.
    inside: Option<Rect>,
    behind: Color,
    has_open_band: bool,
    letters: Option<f64>,
    /// Only of what is pinned.
    room: Option<pins::Room>,
    look: Arc<Look>,
    bounds: Rect,
}

impl Scene {
    pub fn new(board: &Board, page: i64, measure: &mut dyn Measure) -> Self {
        Self::build(board, page, measure, &mut Looks::default())
    }

    /// `looks` is what the last call for this board left there.
    pub fn build(board: &Board, page: i64, measure: &mut dyn Measure, looks: &mut Looks) -> Self {
        let mut builder = Builder::new(board, page, measure, looks);
        let roots = std::mem::take(&mut builder.roots);
        let mut scene = Self::default();
        let mut around = Vec::new();
        for root in roots {
            let Some(built) = builder.build(root) else {
                continue;
            };
            let to_board = root.to_parent();
            if let Some(extent) = built.extent {
                around.push((root.id, to_board.bounds_of(&extent)));
            }
            scene.place(built, None, &to_board);
        }
        for item in std::mem::take(&mut builder.pinned) {
            let (look, bounds) = builder.look(item, None);
            let mut node = Node {
                id: item.id,
                parent: None,
                to_board: item.to_parent(),
                bounds,
                look,
                caption_turn: Transform::IDENTITY,
            };
            node.turn_caption();
            scene.pinned.push(node);
            for stamp in builder.children.remove(&item.id).unwrap_or_default() {
                let (look, bounds) = builder.look(stamp, None);
                scene.pin_stamps.push(Node {
                    id: stamp.id,
                    parent: Some(item.id),
                    to_board: stamp.to_parent(),
                    bounds,
                    look,
                    caption_turn: Transform::IDENTITY,
                });
            }
        }
        looks.kept.retain(|id, _| board.items.contains_key(id));
        scene.by_id = scene
            .nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (node.id, at))
            .collect();
        let fastened = scene.fasten_lines(board);
        // Where a line was before what it holds on to moved does not count.
        let boxes = around.into_iter().filter_map(|(id, own)| {
            if fastened.contains(&id) {
                scene.bounds_of(id)
            } else {
                Some(own).filter(Rect::is_finite)
            }
        });
        scene.bounds = boxes.reduce(Rect::union);
        scene
    }

    pub fn node(&self, id: i64) -> Option<&Node> {
        self.nodes.get(*self.by_id.get(&id)?)
    }

    /// The box around an element, in board coordinates.
    pub fn bounds_of(&self, id: i64) -> Option<Rect> {
        self.node(id)
            .map(Node::board_bounds)
            .filter(Rect::is_finite)
    }

    /// The box around several elements.
    pub fn bounds_of_all(&self, ids: &[i64]) -> Option<Rect> {
        ids.iter()
            .filter_map(|id| self.bounds_of(*id))
            .reduce(Rect::union)
    }

    fn place(&mut self, built: Built, parent: Option<i64>, to_board: &Transform) {
        if let Some((look, bounds)) = built.own {
            let mut node = Node {
                id: built.id,
                parent,
                to_board: *to_board,
                bounds,
                look,
                caption_turn: Transform::IDENTITY,
            };
            node.turn_caption();
            if let Look::Stamp { .. } = &*node.look {
                node.to_board = upright(to_board);
            }
            self.nodes.push(node);
        }
        for (to_parent, child) in built.children {
            self.place(child, Some(built.id), &to_parent.then(to_board));
        }
    }

    /// Gives lines that hold on to something the way they take now. Says
    /// which ones do.
    fn fasten_lines(&mut self, board: &Board) -> HashSet<i64> {
        let mut found = HashSet::new();
        for at in 0..self.nodes.len() {
            let node = &self.nodes[at];
            let item = board.item(node.id).filter(|item| item.kind == "draw");
            if let Some((look, bounds)) = item.and_then(|item| fastened(self, node, item)) {
                self.nodes[at].look = Arc::new(look);
                self.nodes[at].bounds = bounds;
                found.insert(self.nodes[at].id);
            }
        }
        found
    }
}

/// Of what holds it, a stamp takes only the place and size.
fn upright(to_board: &Transform) -> Transform {
    let at = to_board.apply(Point::default());
    Transform::of_element(at, to_board.scale(), 0.0, 1.0, (1.0, 1.0))
}

impl Node {
    /// Where a stamp is when what is pinned under it is at `pin`.
    pub fn on_pin(&self, pin: &Transform) -> Transform {
        upright(&self.to_board.then(pin))
    }

    pub fn board_bounds(&self) -> Rect {
        self.to_board.bounds_of(&self.bounds)
    }

    /// Finds the way to turn the caption, which is always under the picture
    /// as it is seen, with its letters from left to right.
    fn turn_caption(&mut self) {
        let Look::Picture(picture) = &*self.look else {
            return;
        };
        let Some(caption) = &picture.caption else {
            return;
        };
        let middle = picture.place.center();
        let turn = |x: f64, y: f64| Transform {
            a: x,
            d: y,
            x0: if x < 0.0 { 2.0 * middle.x } else { 0.0 },
            y0: if y < 0.0 { 2.0 * middle.y } else { 0.0 },
            ..Transform::IDENTITY
        };
        let to_board = &self.to_board;
        let mirrored = to_board.a * to_board.d - to_board.b * to_board.c < 0.0;
        // Of the two ways that do not mirror the letters, the one where they
        // go to the right.
        let ways = if mirrored {
            [turn(-1.0, 1.0), turn(1.0, -1.0)]
        } else {
            [turn(1.0, 1.0), turn(-1.0, -1.0)]
        };
        let to_right = |way: &Transform| way.a * to_board.a > -1e-9 * to_board.scale();
        let way = if to_right(&ways[0]) { ways[0] } else { ways[1] };
        if way == Transform::IDENTITY {
            return;
        }
        let mut bounds = picture.place.union(way.bounds_of(&caption.shape.rect));
        if let Some((width, _)) = picture.outline {
            bounds = bounds.grown(width / 2.0);
        }
        self.caption_turn = way;
        self.bounds = bounds;
    }
}

impl Look {
    /// Its box without title or caption.
    pub fn body(&self) -> Option<Rect> {
        match self {
            Self::Picture(picture) => Some(picture.place),
            Self::Note { shape, .. } | Self::Group { shape, .. } => Some(shape.rect),
            Self::Unknown { shape, .. } => Some(*shape),
            Self::Stamp { .. } | Self::Stroke { .. } => None,
        }
    }

    /// The title of a note or group, or the caption of a picture.
    pub fn band(&self) -> Option<&Band> {
        match self {
            Self::Picture(picture) => picture.caption.as_ref(),
            Self::Note { title, .. } | Self::Group { title, .. } => title.as_ref(),
            _ => None,
        }
    }
}

/// An element and what it holds, not yet placed on the board.
struct Built {
    id: i64,
    /// `None` for a group with nothing to draw a box around.
    own: Option<(Arc<Look>, Rect)>,
    /// What counts for the box of the group around it, and for seeing the
    /// whole board.
    extent: Option<Rect>,
    children: Vec<(Transform, Built)>,
}

struct Builder<'a> {
    measure: &'a mut dyn Measure,
    looks: &'a mut Looks,
    /// What is seen through an element that is clear: the board, or the
    /// group it is in.
    behind: Color,
    /// The scale of notes, if all letters of the board have one size.
    letters: Option<f64>,
    /// How large the element being built is on the board.
    size: f64,
    /// The bottom one first.
    roots: Vec<&'a Arc<Item>>,
    children: HashMap<i64, Vec<&'a Arc<Item>>>,
    pinned: Vec<&'a Arc<Item>>,
}

impl<'a> Builder<'a> {
    fn new(
        board: &'a Board,
        page: i64,
        measure: &'a mut dyn Measure,
        looks: &'a mut Looks,
    ) -> Self {
        let mut order: Vec<&Arc<Item>> = board
            .items
            .values()
            .filter(|item| item.page == page && !item.is_pinned())
            .collect();
        order.sort_by(|a, b| drawing_order(a, b));
        let pinned = board.items.values();
        let pinned = pinned
            .filter(|item| item.page == page && item.is_pinned())
            .collect();
        let mut roots = Vec::new();
        let mut children: HashMap<i64, Vec<&Arc<Item>>> = HashMap::new();
        for item in order {
            // Stamps go with what is pinned. Anything else that it holds is
            // on the board without it.
            let holder = board.holder(item.id).filter(|holder| {
                board.item(*holder).is_some_and(|holder| {
                    holder.page == page && (!holder.is_pinned() || item.kind == "stamp")
                })
            });
            match holder {
                Some(parent) => children.entry(parent).or_default().push(item),
                None => roots.push(item),
            }
        }
        Self {
            measure,
            behind: looks.board.unwrap_or(BOARD),
            letters: board.text_size.map(crate::letters::scale_for),
            size: 1.0,
            looks,
            roots,
            children,
            pinned,
        }
    }

    /// `None` for an element whose place is not a number.
    fn build(&mut self, item: &'a Arc<Item>) -> Option<Built> {
        if !item.to_parent().is_finite() {
            return None;
        }
        let outside = self.size;
        self.size *= item.to_parent().scale();
        let built = self.build_inside(item);
        self.size = outside;
        built
    }

    fn build_inside(&mut self, item: &'a Arc<Item>) -> Option<Built> {
        let held = self.children.remove(&item.id).unwrap_or_default();
        let behind = self.behind;
        self.behind = through(item, behind);
        let children: Vec<(Transform, Built)> = held
            .into_iter()
            .filter_map(|child| Some((child.to_parent(), self.build(child)?)))
            .collect();
        self.behind = behind;
        let mut inside = None;
        if item.kind == "group" {
            inside = children
                .iter()
                .filter_map(|(to_parent, child)| Some(to_parent.bounds_of(&child.extent?)))
                .filter(Rect::is_finite)
                .reduce(Rect::union);
            if inside.is_none() {
                return Some(Built {
                    id: item.id,
                    own: None,
                    extent: None,
                    children,
                });
            }
        }
        let (look, bounds) = self.look(item, inside);
        // How big an unknown element should be is unknown too, so it does
        // not stretch what is around it. Neither does a stamp.
        let counts = !matches!(*look, Look::Unknown { .. } | Look::Stamp { .. });
        Some(Built {
            id: item.id,
            own: Some((look, bounds)),
            extent: counts.then_some(bounds),
            children,
        })
    }

    /// How high the letters of this element are, in its own units, if all of
    /// the board have one size. In the panel, pictures have their own.
    fn letters_of(&self, item: &Item) -> Option<f64> {
        let em = USUAL_POINTS * 96.0 / 72.0;
        match item.kind.as_str() {
            "text" => self.letters.map(|_| em),
            _ if item.is_pinned() => None,
            _ => self
                .letters
                .map(|scale| em * scale / self.size)
                .filter(|em| em.is_finite() && *em > 0.0),
        }
    }

    fn look(&mut self, item: &Arc<Item>, inside: Option<Rect>) -> (Arc<Look>, Rect) {
        if let Some(kept) = self.looks.kept.get(&item.id) {
            let same_picture = match (&kept.item.picture, &item.picture) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            let same = Arc::ptr_eq(&kept.item, item)
                || (same_picture && kept.item.kind == item.kind && kept.item.data == item.data);
            if same
                && kept.inside == inside
                && kept.behind == self.behind
                && kept.has_open_band == self.is_open(item)
                && kept.letters == self.letters_of(item)
                && kept.room == self.room_of(item)
            {
                return (kept.look.clone(), kept.bounds);
            }
        }
        let (look, bounds) = self.make_look(item, inside);
        let look = Arc::new(look);
        self.looks.kept.insert(
            item.id,
            Kept {
                item: item.clone(),
                inside,
                behind: self.behind,
                has_open_band: self.is_open(item),
                letters: self.letters_of(item),
                room: self.room_of(item),
                look: look.clone(),
                bounds,
            },
        );
        (look, bounds)
    }

    fn is_open(&self, item: &Item) -> bool {
        self.looks.open_band == Some(item.id)
    }

    fn room_of(&self, item: &Item) -> Option<pins::Room> {
        self.looks.pins.filter(|_| item.is_pinned())
    }

    fn make_look(&mut self, item: &Item, inside: Option<Rect>) -> (Look, Rect) {
        match item.kind.as_str() {
            "pixmap" => self.picture(item),
            "text" => Some(self.note(item)),
            "draw" => stroke(item),
            "group" => inside.map(|inside| self.group(item, inside)),
            "stamp" => Some(self.stamp(item)),
            _ => None,
        }
        .unwrap_or_else(|| self.unknown(item))
    }

    fn picture(&mut self, item: &Item) -> Option<(Look, Rect)> {
        let file = item.picture.clone()?;
        let page = item.number("page").unwrap_or(0.0).max(0.0) as u32;
        let pages = picture::page_count(&file);
        let crop = match item.numbers("crop").as_deref() {
            Some(&[x, y, width, height]) if width > 0.0 && height > 0.0 => {
                Rect::from_size(x, y, width, height)
            }
            _ => {
                let [width, height] = picture::size_of(&file, page)?.map(f64::from);
                Rect::from_size(0.0, 0.0, width, height)
            }
        };
        let outline = item
            .number("outline_width")
            .filter(|width| *width > 0.0)
            .map(|width| (width, item.color("outline_color").unwrap_or(Color::WHITE)));
        let is_card = item.flag("link_card");
        let (shown, place) = if is_card {
            let side = crop.width().min(crop.height());
            let middle = crop.center();
            (
                Rect::from_size(middle.x - side / 2.0, middle.y - side / 2.0, side, side),
                Rect::from_size(crop.left, crop.top, side, side),
            )
        } else {
            (crop, crop)
        };
        let card = is_card.then(|| self.card(item, &place));
        let caption = if is_card {
            None
        } else {
            self.caption(item, &place)
        };
        let icon = (!is_card).then(|| icon(item, &place)).flatten();
        let mut bounds = place;
        if let Some(band) = &caption {
            bounds = bounds.union(band.shape.rect);
        }
        if let Some(card) = &card {
            bounds = bounds.union(card.shape.rect);
        }
        if let Some((width, _)) = outline {
            bounds = bounds.grown(width / 2.0);
        }
        let look = Look::Picture(Box::new(PictureLook {
            pages,
            file,
            page,
            crop: shown,
            place,
            grayscale: item.flag("grayscale"),
            opacity: item.number("opacity").unwrap_or(1.0).clamp(0.0, 1.0),
            outline,
            caption,
            card,
            icon,
        }));
        Some((look, bounds))
    }

    fn caption(&mut self, item: &Item, crop: &Rect) -> Option<Band> {
        if item.text("caption").is_empty() && !self.is_open(item) {
            return None;
        }
        let color = item.color("caption_color").unwrap_or(USUAL_BAND);
        let em = self
            .letters_of(item)
            .unwrap_or_else(|| crop.width() * BAND_EM * band_scale(item));
        let mut band = self.band(item, em, color, crop);
        let height = band.shape.rect.height();
        let down = crop.bottom - band.shape.rect.top;
        band.shape.rect.top += down;
        band.shape.rect.bottom += down;
        band.words.shift(Point::new(0.0, down));
        let radius = 0.15 * height.min(crop.width());
        band.shape.radii = [0.0, 0.0, radius, radius];
        Some(band)
    }

    fn card(&mut self, item: &Item, place: &Rect) -> Card {
        let height = place.height();
        let width = height * item.number("link_card_band").unwrap_or(CARD_BAND).max(0.5);
        let rect = Rect::from_size(place.right, place.top, width, height);
        let color = item.color("caption_color").unwrap_or(USUAL_BAND);
        let ink = color.over(self.behind).ink();
        let address = item.text("caption").trim();
        let shown = address
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("www.")
            .trim_end_matches('/');
        let title = Some(item.text("link_title"))
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| shown.split('/').next().unwrap_or(shown));
        let margin = 0.12 * height;
        let room = width - 2.0 * margin;
        let title_em = CARD_TITLE_EM * height;
        let address_em = CARD_ADDRESS_EM * height;
        let mut title = self.cut_words(title, title_em, true, ink, room, 2);
        let mut address = self.cut_words(shown, address_em, false, ink, room, 1);
        let gap = 0.05 * height;
        let top = rect.center().y - (title.height + gap + address.height) / 2.0;
        title.shift(Point::new(rect.left + margin, top));
        address.shift(Point::new(rect.left + margin, top + title.height + gap));
        let radius = 0.08 * height;
        Card {
            shape: Rounded {
                rect,
                radii: [0.0, radius, radius, 0.0],
                color,
            },
            title,
            address,
        }
    }

    /// Words on at most `rows` rows, ending in "…" when that is not enough.
    fn cut_words(
        &mut self,
        text: &str,
        em: f64,
        bold: bool,
        color: Color,
        room: f64,
        rows: usize,
    ) -> Laid {
        let mut text = text.replace('\n', " ");
        let mut laid = self.plain(&text, em, bold, color, Some(room), Align::Left);
        while laid.rows.len() > rows {
            let fits = laid.rows[rows - 1].end();
            let kept = fits.min(text.chars().count()).saturating_sub(2);
            text = text.chars().take(kept).collect::<String>();
            text.truncate(text.trim_end().len());
            text.push('…');
            laid = self.plain(&text, em, bold, color, Some(room), Align::Left);
            if kept == 0 {
                break;
            }
        }
        laid
    }

    fn plain(
        &mut self,
        text: &str,
        em: f64,
        bold: bool,
        color: Color,
        wrap: Option<f64>,
        align: Align,
    ) -> Laid {
        plain(self.measure, text, em, bold, color, wrap, align)
    }

    fn note(&mut self, item: &Item) -> (Look, Rect) {
        let mut text = text_of(item);
        if self.letters.is_some() {
            for line in text.lines_mut() {
                for run in &mut line.runs {
                    run.look.size = None;
                }
                line.end.size = None;
            }
        }
        let color = item.color("box_color").unwrap_or(Color::BLACK);
        let behind = color.over(self.behind);
        // Blackboard writes its white letters as if they were chosen. Where
        // something light shows through, they would not be seen.
        if behind.ink() == Color::BLACK && color.over(BOARD).ink() == Color::WHITE {
            crate::ops::free_ink_in(&mut text, Color::WHITE);
        }
        let widest = self.room_of(item).map(|room| room.widest(&text));
        let mut set_width = item.number("text_width").filter(|width| *width > 0.0);
        if let (Some(width), Some(widest)) = (&mut set_width, widest) {
            *width = width.min(widest);
        }
        let inside = |width: f64| (width - 2.0 * NOTE_MARGIN).max(1.0);
        let mut options = Options {
            wrap: set_width.map(inside),
            behind,
            tasks_numbered: item.flag("tasks_numbered"),
            shows_finished: item.data.get("tasks_collapsed") == Some(&false.into()),
            margin: NOTE_MARGIN,
            whole_units: true,
            exact_letters: false,
        };
        let mut body = layout::lay_out(&text, &options, self.measure);

        let title = item.text("title");
        let title_em = self
            .letters_of(item)
            .map_or_else(|| title_em(item), |em| em * TITLES);
        let mut width = set_width.unwrap_or_else(|| {
            let mut widest = body.width;
            if !title.is_empty() {
                let around = title_em * 2.0 * BAND_PADDING - 2.0 * NOTE_MARGIN;
                widest = widest.max(self.title_width(item, title_em) + around);
            }
            widest + 2.0 * NOTE_MARGIN
        });
        if let Some(widest) = widest.filter(|widest| width > *widest) {
            set_width = Some(widest);
            options.wrap = set_width.map(inside);
            body = layout::lay_out(&text, &options, self.measure);
            // The columns of a table do not get narrower.
            width = widest.max(body.width + 2.0 * NOTE_MARGIN);
        }
        // In a note as wide as its title, shorter words are in the middle.
        let spare = if set_width.is_none() {
            (width - 2.0 * NOTE_MARGIN - body.width).max(0.0)
        } else {
            0.0
        };
        body.shift(Point::new(NOTE_MARGIN + spare / 2.0, NOTE_MARGIN));
        if let Some(finished) = &mut body.finished {
            finished.rect.left = 0.0;
            finished.rect.right = width;
        }
        let shape = Rect::from_size(0.0, 0.0, width, body.height + 2.0 * NOTE_MARGIN);
        let title = (!title.is_empty() || self.is_open(item)).then(|| {
            let band_color = item.color("header_color").unwrap_or(color);
            self.band(item, title_em, band_color, &shape)
        });
        let whole = title.as_ref().map_or(shape, |b| shape.union(b.shape.rect));
        let radius = (0.06 * whole.width().min(whole.height())).clamp(8.0, 40.0);
        let (shape, title) = under_title(shape, color, title, radius);
        // At the right of the title, as high as its letters.
        let mail = title.as_ref().filter(|_| item.data.contains_key("mail"));
        let mail = mail.map(|title| {
            let (band, side) = (&title.shape.rect, title.em);
            let right = band.right - 0.5 * side;
            let top = band.center().y - side / 2.0;
            Rect::from_size(right - side, top, side, side)
        });
        let look = Look::Note {
            mail,
            shape,
            title,
            body: Box::new(body),
            text: Arc::new(text),
        };
        (look, whole)
    }

    fn group(&mut self, item: &Item, inside: Rect) -> (Look, Rect) {
        let margin = (0.05 * inside.width().min(inside.height())).max(20.0);
        let body = inside.grown(margin);
        let color = item.color("box_color").unwrap_or(USUAL_BAND);
        let title = item.text("title");
        let title = (!title.is_empty() || self.is_open(item)).then(|| {
            let band_color = item
                .color("header_color")
                .unwrap_or_else(|| color.lighter(0.12));
            let em = self.letters_of(item).map_or_else(
                || body.width() * BAND_EM * band_scale(item),
                |em| em * TITLES,
            );
            self.band(item, em, band_color, &body)
        });
        let whole = title.as_ref().map_or(body, |b| body.union(b.shape.rect));
        let radius = 0.035 * body.width().min(body.height());
        let (shape, title) = under_title(body, color, title, radius);
        let look = Look::Group {
            shape,
            title,
            is_locked: item.flag("locked"),
        };
        (look, whole)
    }

    /// How wide a title is when nothing breaks its line.
    fn title_width(&mut self, item: &Item, em: f64) -> f64 {
        let text = names::name_of(item);
        if names::is_usual(&text, &item.kind) {
            let font = Font {
                em,
                bold: true,
                italic: false,
            };
            let ends = self.measure.ends(item.text("title"), font);
            return ends.last().copied().unwrap_or(0.0);
        }
        name(self.measure, text, em, &BAND, Align::Left).width
    }

    /// The title or caption of an element, in a band as wide as `body` and
    /// right above it.
    fn band(&mut self, item: &Item, em: f64, color: Color, body: &Rect) -> Band {
        let padding = em * BAND_PADDING / 2.0;
        let room = (body.width() - 2.0 * padding).max(em);
        let (text, align) = (names::name_of(item), names::side_of(item));
        let behind = color.over(self.behind);
        let options = Options {
            wrap: Some(room),
            behind,
            exact_letters: self.letters.is_some(),
            ..BAND
        };
        let mut words = name(self.measure, text, em, &options, align);
        let height = words.height + 2.0 * padding;
        let rect = Rect::new(body.left, body.top - height, body.right, body.top);
        words.shift(Point::new(rect.left + padding, rect.top + padding));
        Band {
            shape: Rounded {
                rect,
                radii: [0.0; 4],
                color,
            },
            words,
            em,
        }
    }

    fn stamp(&mut self, item: &Item) -> (Look, Rect) {
        let kind = item.text("kind").to_owned();
        let half = STAMP_SIZE / 2.0;
        let mut bounds = Rect::new(-half, -half, half, half);
        let words = (kind == "text").then(|| {
            let laid = stamp_words(item.text("text"), self.measure);
            let across = laid.width / 2.0 + 0.1 * STAMP_SIZE;
            bounds = Rect::new(-across, -half, across, half);
            laid
        });
        (Look::Stamp { kind, words }, bounds)
    }

    fn unknown(&mut self, item: &Item) -> (Look, Rect) {
        let message = match item.kind.as_str() {
            "pixmap" => "This picture cannot be read".to_owned(),
            "draw" => "This drawing cannot be read".to_owned(),
            "error" if !item.text("text").is_empty() => item.text("text").to_owned(),
            other => format!("Cannot be shown yet: {other}"),
        };
        let shape = match item.numbers("crop").as_deref() {
            Some(&[x, y, width, height]) if width > 0.0 && height > 0.0 => {
                Rect::from_size(x, y, width, height)
            }
            _ => Rect::from_size(0.0, 0.0, UNKNOWN_SIZE.0, UNKNOWN_SIZE.1),
        };
        let em = shape.width() / 16.0;
        let room = shape.width() * 0.96;
        let mut words = self.plain(&message, em, false, Color::WHITE, Some(room), Align::Center);
        words.shift(Point::new(
            shape.left + shape.width() * 0.02,
            shape.center().y - words.height / 2.0,
        ));
        let bounds = shape;
        (Look::Unknown { shape, words }, bounds)
    }
}

/// What is seen behind the elements that this one holds.
fn through(item: &Item, behind: Color) -> Color {
    if item.kind == "group" {
        item.color("box_color").unwrap_or(USUAL_BAND).over(behind)
    } else {
        behind
    }
}

/// What is seen through a clear element, on a board of this colour. It is
/// what its letters were made to be read on.
pub fn behind(board: &Board, id: i64, canvas: Color) -> Color {
    let Some(item) = board.item(id).filter(|item| !item.is_pinned()) else {
        return canvas;
    };
    let holders: Vec<&Arc<Item>> = board
        .holders(id)
        .into_iter()
        .filter_map(|id| board.items.get(&id))
        .take_while(|holder| holder.page == item.page && !holder.is_pinned())
        .collect();
    let outside_in = holders.iter().rev();
    outside_in.fold(canvas, |behind, holder| through(holder, behind))
}

/// The bottom one first. At the same height pictures are under the rest, and
/// then the older one: the order a file is read in.
pub fn drawing_order(a: &Item, b: &Item) -> std::cmp::Ordering {
    a.z.total_cmp(&b.z)
        .then_with(|| b.picture.is_some().cmp(&a.picture.is_some()))
        .then_with(|| a.id.cmp(&b.id))
}

/// The words of a note.
pub fn text_of(item: &Item) -> Text {
    let html = item.text("html");
    if html.is_empty() {
        Text::plain(item.text("text"), &Letters::default())
    } else {
        Text::from_html(html)
    }
}

/// The size of a note's title, in units.
pub fn title_em(item: &Item) -> f64 {
    item.number("title_size")
        .filter(|size| *size > 0.0)
        .unwrap_or(names::USUAL_TITLE)
        * 96.0
        / 72.0
}

fn icon(item: &Item, place: &Rect) -> Option<(Arc<[u8]>, Rect)> {
    let bytes = BASE64.decode(item.text("link_icon")).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let shorter = place.width().min(place.height());
    let side = ICON_SIZE * shorter;
    let margin = 0.03 * shorter;
    let rect = Rect::from_size(place.left + margin, place.top + margin, side, side);
    Some((Arc::from(bytes), rect))
}

/// Rounds the corners of a box together with the title above it, if any.
fn under_title(
    body: Rect,
    color: Color,
    title: Option<Band>,
    radius: f64,
) -> (Rounded, Option<Band>) {
    let radius = radius.min(body.height() / 2.0).min(body.width() / 2.0);
    let top = if title.is_some() { 0.0 } else { radius };
    let title = title.map(|mut band| {
        band.shape.radii = [radius, radius, 0.0, 0.0];
        band
    });
    let shape = Rounded {
        rect: body,
        radii: [top, top, radius, radius],
        color,
    };
    (shape, title)
}

fn band_scale(item: &Item) -> f64 {
    item.number("band_scale")
        .filter(|scale| *scale > 0.0)
        .unwrap_or(1.0)
}

fn stroke(item: &Item) -> Option<(Look, Rect)> {
    let points = points_of(item)?;
    let kind = item.text("kind");
    let points = if let Some(curve) = crate::lines::free_curve(item, &points) {
        curve
    } else if kind.contains("spline") {
        smooth(&points)
    } else {
        points
    };
    let width = item.number("width").unwrap_or(1.0).max(0.0);
    let has_arrow = item.flag("arrow") || kind.contains("arrow");
    let head = if has_arrow { ARROW_HALF } else { 0.5 };
    let bounds = Rect::around(points.iter().copied())?.grown(width * head);
    let color = item.color("color").unwrap_or(Color::WHITE);
    let fill = item.color("fill").filter(|_| is_shape(item));
    let look = Look::Stroke {
        points,
        width,
        color,
        fill,
        has_arrow,
    };
    Some((look, bounds))
}

/// Half the width of an arrow's head, in widths of its line, and its length.
pub const ARROW_HALF: f64 = 2.2;
pub const ARROW_LENGTH: f64 = 5.0;

/// Whether a drawing is a shape that can be filled: a closed line without
/// hollows, such as a circle or a triangle.
pub fn is_shape(item: &Item) -> bool {
    if item.kind != "draw" || item.text("kind") != "line" || item.data.contains_key("ends") {
        return false;
    }
    let Some(points) = points_of(item).filter(|points| points.len() >= 4) else {
        return false;
    };
    let corners = &points[1..];
    let Some(size) = Rect::around(points.iter().copied()) else {
        return false;
    };
    let reach = 1e-6 * size.width().max(size.height());
    let by = |a: Point, b: Point| Point::new(b.x - a.x, b.y - a.y);
    let gap = by(points[0], points[points.len() - 1]);
    if gap.x.hypot(gap.y) > reach {
        return false;
    }
    // Every corner turns the same way, once around in all.
    let count = corners.len();
    let turns: Vec<f64> = (0..count)
        .map(|at| {
            let [a, b, c] = [0, 1, 2].map(|more| corners[(at + more) % count]);
            let (to, on) = (by(a, b), by(b, c));
            (to.x * on.y - to.y * on.x).atan2(to.x * on.x + to.y * on.y)
        })
        .collect();
    let around = turns.iter().sum::<f64>().abs();
    let is_even = turns.iter().all(|turn| *turn >= -1e-9) || turns.iter().all(|turn| *turn <= 1e-9);
    is_even && (around - std::f64::consts::TAU).abs() < 1e-3
}

/// The points a drawing goes through.
pub fn points_of(item: &Item) -> Option<Vec<Point>> {
    item.data
        .get("points")?
        .as_array()?
        .iter()
        .map(|pair| Some(Point::new(pair.get(0)?.as_f64()?, pair.get(1)?.as_f64()?)))
        .collect()
}

/// A smooth curve through every point (a Catmull-Rom spline), as short
/// straight steps.
pub fn smooth(points: &[Point]) -> Vec<Point> {
    const STEPS: usize = 16;
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let mut curve = vec![first];
    for i in 1..points.len() {
        let before = if i >= 2 { points[i - 2] } else { first };
        let (from, to) = (points[i - 1], points[i]);
        let after = points.get(i + 1).copied().unwrap_or(last);
        curve.extend((1..=STEPS).map(|step| {
            let t = step as f64 / STEPS as f64;
            let blend = |a: f64, b: f64, c: f64, d: f64| {
                b + 0.5
                    * t
                    * ((c - a)
                        + t * ((2.0 * a - 5.0 * b + 4.0 * c - d) + t * (3.0 * (b - c) + d - a)))
            };
            Point::new(
                blend(before.x, from.x, to.x, after.x),
                blend(before.y, from.y, to.y, after.y),
            )
        }));
    }
    curve
}

/// A line with a head at its end: what is left of the line, and the head.
/// The line stops inside the head, so that its square end does not stick
/// out of the point.
pub fn arrow(points: &[Point], width: f64) -> Option<(Vec<Point>, [Point; 3])> {
    let (&tip, rest) = points.split_last()?;
    let length = ARROW_LENGTH * width;
    // The head points the way the line had gone for its own length.
    let from = rest
        .iter()
        .rev()
        .find(|p| (tip.x - p.x).hypot(tip.y - p.y) >= length * 0.8)
        .or(rest.first())?;
    let distance = (tip.x - from.x).hypot(tip.y - from.y);
    if distance <= 0.0 {
        return None;
    }
    let (x, y) = ((tip.x - from.x) / distance, (tip.y - from.y) / distance);
    let base = Point::new(tip.x - x * length, tip.y - y * length);
    // What is under the head goes. A curve may have been in front of the
    // tip before that.
    let is_out = |p: &Point| (tip.x - p.x).hypot(tip.y - p.y) > length;
    let kept = rest.iter().rposition(is_out).map_or(1, |last| last + 1);
    let mut line = rest[..kept].to_vec();
    line.push(Point::new(
        base.x + x * width * 0.5,
        base.y + y * width * 0.5,
    ));
    let half = ARROW_HALF * width;
    let head = [
        tip,
        Point::new(base.x - y * half, base.y + x * half),
        Point::new(base.x + y * half, base.y - x * half),
    ];
    Some((line, head))
}

/// A title or caption, with letters of one size.
fn name(
    measure: &mut dyn Measure,
    mut text: Text,
    em: f64,
    options: &Options,
    align: Align,
) -> Laid {
    let size = Some(Size::Points(em * 0.75));
    for line in text.lines_mut() {
        for run in &mut line.runs {
            run.look.size = size;
        }
        line.end.size = size;
        line.margins = [0.0; 4];
        line.align = align;
    }
    layout::lay_out(&text, options, measure)
}

/// Words that all look the same.
fn plain(
    measure: &mut dyn Measure,
    text: &str,
    em: f64,
    bold: bool,
    color: Color,
    wrap: Option<f64>,
    align: Align,
) -> Laid {
    let look = Letters {
        size: Some(Size::Points(em * 0.75)),
        weight: bold.then_some(700),
        color: Some(color),
        ..Letters::default()
    };
    let line = Line {
        runs: vec![Run {
            text: text.replace('\n', &LINE_BREAK.to_string()),
            look: look.clone(),
        }],
        align,
        end: look,
        ..Line::default()
    };
    let text = Text {
        blocks: vec![Block::Line(line)],
    };
    let options = Options {
        wrap,
        behind: color,
        ..BAND
    };
    layout::lay_out(&text, &options, measure)
}

/// How titles, captions and the words of stamps are laid out.
const BAND: Options = Options {
    wrap: None,
    behind: BOARD,
    tasks_numbered: false,
    shows_finished: false,
    margin: 0.0,
    whole_units: false,
    exact_letters: false,
};

/// The words of a word stamp, around the middle of the stamp.
pub fn stamp_words(words: &str, measure: &mut dyn Measure) -> Laid {
    let em = 0.62 * STAMP_SIZE;
    let mut laid = plain(measure, words, em, true, Color::WHITE, None, Align::Left);
    laid.shift(Point::new(-laid.width / 2.0, -laid.height / 2.0));
    laid
}
