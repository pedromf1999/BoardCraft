//! Finding words on a board, whatever their capitals and accents.

use crate::board::{Board, Item};
use crate::geom::Rect;
use crate::layout::Place as Spot;
use crate::scene::{Look, Node, Scene};
use crate::text::Text;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Everywhere,
    /// Only what is pinned to the window.
    Pinned,
    NotPinned,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stamped {
    /// With or without.
    #[default]
    Any,
    /// Notes made of emails.
    Mail,
    /// With a stamp, whichever it is.
    Stamp,
    Kind(&'static str),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub words: String,
    pub place: Place,
    pub stamped: Stamped,
}

/// Where the words are in an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// In the title or caption.
    Band,
    /// In the words of a note, from one place to another.
    Body(Spot, Spot),
    /// In a stamp on it, or in what does not show; or only the filter fits.
    Whole,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub id: i64,
    pub part: Part,
}

/// Where something found is, on the board.
#[derive(Clone, Debug)]
pub struct FoundPlace {
    pub words: Rect,
    /// The whole element.
    pub bounds: Rect,
    /// The height of a line of its words, when words were found.
    pub line: Option<f64>,
}

/// Everything on a page that has the words, in reading order: from the top
/// down, in rows from the left.
pub fn find(board: &Board, page: i64, query: &Query) -> Vec<Found> {
    let words = folded(query.words.trim());
    if words.is_empty() && query.stamped == Stamped::Any {
        return Vec::new();
    }
    let mut found: Vec<Found> = Vec::new();
    for item in board.items.values() {
        if item.page != page || item.kind == "stamp" {
            continue;
        }
        let fits_place = match query.place {
            Place::Everywhere => true,
            Place::Pinned => item.is_pinned(),
            Place::NotPinned => !item.is_pinned(),
        };
        if !fits_place || !fits_filter(board, item, query.stamped) {
            continue;
        }
        if words.is_empty() {
            found.push(Found {
                id: item.id,
                part: Part::Whole,
            });
        } else {
            found.extend(parts_with(board, item, &words).map(|part| Found { id: item.id, part }));
        }
    }
    // By where they are on the board; a note keeps the order of its lines.
    let key = |found: &Found| {
        let at = board
            .to_board(found.id)
            .apply(crate::geom::Point::default());
        (at.y, at.x)
    };
    found.sort_by(|a, b| {
        let ((ay, ax), (by, bx)) = (key(a), key(b));
        ay.total_cmp(&by).then(ax.total_cmp(&bx))
    });
    found
}

fn stamps_on(board: &Board, id: i64) -> impl Iterator<Item = &Item> {
    board
        .items
        .values()
        .filter(move |item| item.kind == "stamp" && item.parent() == Some(id))
        .map(AsRef::as_ref)
}

fn fits_filter(board: &Board, item: &Item, filter: Stamped) -> bool {
    match filter {
        Stamped::Any => true,
        Stamped::Mail => item.data.contains_key("mail"),
        Stamped::Stamp => stamps_on(board, item.id).next().is_some(),
        Stamped::Kind(kind) => stamps_on(board, item.id).any(|stamp| stamp.text("kind") == kind),
    }
}

fn parts_with<'a>(
    board: &Board,
    item: &Item,
    words: &'a str,
) -> Box<dyn Iterator<Item = Part> + 'a> {
    let has = |text: &str| folded(text).contains(words);
    let mut parts = Vec::new();
    match item.kind.as_str() {
        "text" => {
            if has(item.text("title")) {
                parts.push(Part::Band);
            }
            // The plain words tell quickly whether there is anything.
            if has(item.text("text")) || item.text("text").is_empty() {
                parts.extend(in_lines(&crate::scene::text_of(item), words));
            }
        }
        "group" if has(item.text("title")) => parts.push(Part::Band),
        "pixmap" => {
            if has(item.text("caption")) {
                parts.push(Part::Band);
            } else if has(item.text("link_title")) {
                parts.push(Part::Whole);
            }
        }
        _ => {}
    }
    if parts.is_empty() && stamps_on(board, item.id).any(|stamp| has(stamp.text("text"))) {
        parts.push(Part::Whole);
    }
    Box::new(parts.into_iter())
}

fn in_lines(text: &Text, words: &str) -> Vec<Part> {
    let length = words.chars().count();
    let mut parts = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = folded(&line.text());
        let mut from = 0;
        while let Some(start) = line[from..].find(words) {
            let start = from + start;
            let before = line[..start].chars().count();
            let (first, last) = (Spot::new(at, before), Spot::new(at, before + length));
            parts.push(Part::Body(first, last));
            from = start + words.len();
        }
    }
    parts
}

impl Found {
    pub fn place(&self, scene: &Scene) -> Option<FoundPlace> {
        scene.node(self.id).map(|node| self.place_in(node))
    }

    /// The same in an element that is pinned, as it is seen there.
    pub fn place_in(&self, node: &Node) -> FoundPlace {
        let bounds = node.board_bounds();
        let scale = node.to_board.scale();
        let whole = FoundPlace {
            words: bounds,
            bounds,
            line: None,
        };
        match (&self.part, &*node.look) {
            (Part::Body(from, to), Look::Note { body, .. }) => {
                let boxes = body.between(*from, *to);
                match boxes.into_iter().reduce(Rect::union) {
                    Some(words) => FoundPlace {
                        line: Some(body.caret(*from).height() * scale),
                        words: node.to_board.bounds_of(&words),
                        bounds,
                    },
                    // Among finished tasks that are folded away.
                    None => whole,
                }
            }
            (Part::Band, look) => match look.band() {
                Some(band) => {
                    let to_board = node.caption_turn.then(&node.to_board);
                    FoundPlace {
                        words: to_board.bounds_of(&band.shape.rect),
                        bounds,
                        line: Some(band.em * crate::scene::LINE_HEIGHT * scale),
                    }
                }
                None => whole,
            },
            _ => whole,
        }
    }
}

/// Small letters without accents, one for each letter there was: places in
/// it are places in the text.
pub fn folded(text: &str) -> String {
    text.chars().map(fold).collect()
}

fn fold(letter: char) -> char {
    let small = letter.to_lowercase().next().unwrap_or(letter);
    match small {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì'..='ï' | 'ī' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ś' | 'š' | 'ş' => 's',
        'ź' | 'ż' | 'ž' => 'z',
        'ł' => 'l',
        'ď' => 'd',
        'ř' => 'r',
        'ť' => 't',
        '\u{a0}' => ' ',
        other => other,
    }
}
