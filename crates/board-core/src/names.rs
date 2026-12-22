//! The title of a note or group, and the caption of a picture.
//!
//! The file has their words without any looks, as Blackboard reads them.
//! Words that do not all look the usual way are also kept as HTML beside
//! those, and that only counts while it says the same words.

use crate::board::Item;
use crate::ops;
use crate::text::{Align, Block, LINE_BREAK, Line, Look, Text};

/// How much one press of "larger" does.
const STEP: f64 = 1.1;
/// The size of a note's title when it does not say, in points.
pub const USUAL_TITLE: f64 = 9.0;

/// Where the words of a name are kept.
pub fn key_of(kind: &str) -> &'static str {
    if kind == "pixmap" { "caption" } else { "title" }
}

/// Where its words are kept with their looks.
fn styled_key_of(kind: &str) -> &'static str {
    if kind == "pixmap" {
        "caption_html"
    } else {
        "title_html"
    }
}

/// Where it is kept which side the words are at.
pub fn side_key_of(kind: &str) -> &'static str {
    if kind == "pixmap" {
        "caption_align"
    } else {
        "title_align"
    }
}

/// Where the colour behind the words is kept.
pub fn color_key_of(kind: &str) -> &'static str {
    if kind == "pixmap" {
        "caption_color"
    } else {
        "header_color"
    }
}

/// How the letters are without a look of their own: titles are bold.
pub fn usual_look(kind: &str) -> Look {
    Look {
        weight: (kind != "pixmap").then_some(700),
        ..Look::default()
    }
}

/// Everything about an element that can change while its name is written.
pub fn keys_of(kind: &str) -> [&'static str; 7] {
    [
        key_of(kind),
        styled_key_of(kind),
        side_key_of(kind),
        color_key_of(kind),
        size_key_of(kind),
        "box_color",
        // Letters can change with the colour of their box.
        "html",
    ]
}

fn size_key_of(kind: &str) -> &'static str {
    if kind == "text" {
        "title_size"
    } else {
        "band_scale"
    }
}

/// The name of an element, as one line with its looks.
pub fn name_of(item: &Item) -> Text {
    let words = item.text(key_of(&item.kind));
    let html = item.text(styled_key_of(&item.kind));
    if !html.is_empty() {
        let text = Text::from_html(html);
        if is_one_line(&text) && text.to_plain() == words {
            return text;
        }
    }
    let words = words.replace('\n', &LINE_BREAK.to_string());
    Text::plain(&words, &usual_look(&item.kind))
}

fn is_one_line(text: &Text) -> bool {
    matches!(&text.blocks[..], [Block::Line(line)] if line.list.is_none())
}

/// Whether all letters look the usual way.
pub fn is_usual(text: &Text, kind: &str) -> bool {
    let usual = usual_look(kind);
    text.lines()
        .flat_map(|line| &line.runs)
        .all(|run| run.look == usual)
}

/// Gives an element its name.
pub fn set_name(item: &mut Item, text: &Text) {
    if name_of(item) == *text {
        return;
    }
    let kind = item.kind.clone();
    let words = text.to_plain();
    let html = (!is_usual(text, &kind)).then(|| text.to_html().into());
    let (key, styled_key) = (key_of(&kind), styled_key_of(&kind));
    if item.text(key) == words && item.data.get(styled_key) == html.as_ref() {
        return;
    }
    item.set(key, Some(words.into()));
    item.set(styled_key, html);
    ops::note_edited(item);
}

/// The same words without room before and after them.
pub fn trimmed(text: &Text) -> Text {
    let mut text = text.clone();
    if let [Block::Line(line)] = &mut text.blocks[..] {
        let words = line.text();
        let before = words.chars().take_while(|c| c.is_whitespace()).count();
        let mut kept: Line = line.split(before);
        kept.split(words.trim().chars().count());
        *line = kept;
    }
    text
}

/// Which side the words are at.
pub fn side_of(item: &Item) -> Align {
    match item.text(side_key_of(&item.kind)) {
        "left" => Align::Left,
        "right" => Align::Right,
        _ => Align::Center,
    }
}

/// The size a name gets one step larger or smaller, and where it is kept.
pub fn resized(item: &Item, larger: bool) -> (&'static str, f64) {
    let factor = if larger { STEP } else { 1.0 / STEP };
    let key = size_key_of(&item.kind);
    let (usual, range) = if key == "title_size" {
        (USUAL_TITLE, 1.0..=2000.0)
    } else {
        (1.0, 0.05..=50.0)
    };
    let now = item.number(key).filter(|size| *size > 0.0);
    let size = now.unwrap_or(usual) * factor;
    let size = size.clamp(*range.start(), *range.end());
    // As many steps back lead to where it was.
    let rounded = (size * 1000.0).round() / 1000.0;
    let is_back = (rounded - usual).abs() < 0.004 * usual;
    (key, if is_back { usual } else { rounded })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Color;

    fn element(kind: &str, words: &str) -> Item {
        let mut item = Item::new(kind);
        item.set(key_of(kind), Some(words.into()));
        item
    }

    fn restyled(item: &Item, from: usize, to: usize, change: fn(&mut Look)) -> Text {
        let mut text = name_of(item);
        text.lines_mut()[0].restyle(from, to, &mut |look| change(look));
        text
    }

    #[test]
    fn looks_are_kept_beside_the_plain_words() {
        for kind in ["text", "group", "pixmap"] {
            for words in ["Tampa nova", "a  b & <c>\n\nd", "\u{1f600} ção", " x "] {
                let mut item = element(kind, words);
                let text = restyled(&item, 1, 3, |look| {
                    look.italic = true;
                    look.strike = true;
                    look.color = Some(Color([200, 10, 10, 255]));
                    look.background = Some(Color([1, 200, 10, 255]));
                });
                set_name(&mut item, &text);
                assert_eq!(item.text(key_of(kind)), words);
                let read = name_of(&item);
                assert!(!is_usual(&read, kind), "{kind} {words:?}");
                assert_eq!(read.looks(), text.looks());
            }
        }
    }

    impl Text {
        fn looks(&self) -> Vec<(String, Look)> {
            let runs = self.lines().flat_map(|line| &line.runs);
            runs.map(|run| (run.text.clone(), run.look.clone()))
                .collect()
        }
    }

    #[test]
    fn a_title_can_lose_its_bold() {
        let mut item = element("group", "Tampa");
        assert!(name_of(&item).looks()[0].1.is_bold());
        let text = restyled(&item, 0, 5, |look| look.set_bold(false));
        set_name(&mut item, &text);
        assert!(!name_of(&item).looks()[0].1.is_bold());
    }

    #[test]
    fn a_usual_name_has_only_words_in_the_file() {
        let mut item = element("pixmap", "Tampa");
        let before = item.data.clone();
        let same = name_of(&item);
        set_name(&mut item, &same);
        assert_eq!(item.data, before);

        let bold = restyled(&item, 0, 2, |look| look.set_bold(true));
        set_name(&mut item, &bold);
        assert!(item.data.contains_key("caption_html"));
        set_name(&mut item, &same);
        assert!(!item.data.contains_key("caption_html"));
    }

    #[test]
    fn words_changed_by_another_program_count() {
        let mut item = element("group", "Tampa");
        let text = restyled(&item, 0, 2, |look| look.italic = true);
        set_name(&mut item, &text);
        item.set("title", Some("Fundo".into()));
        assert_eq!(name_of(&item).to_plain(), "Fundo");
        assert!(is_usual(&name_of(&item), "group"));
        // Nonsense there is no harm either.
        item.set("title_html", Some("<ul><li>Fundo</li></ul>".into()));
        assert!(is_usual(&name_of(&item), "group"));
    }

    #[test]
    fn room_around_the_words_goes_and_looks_stay() {
        let item = element("group", "  Tampa nova ");
        let text = restyled(&item, 8, 12, |look| look.italic = true);
        let text = trimmed(&text);
        assert_eq!(text.to_plain(), "Tampa nova");
        let looks = text.looks();
        assert_eq!(looks[1].0, "nova");
        assert!(looks[1].1.italic && !looks[0].1.italic);
        assert_eq!(trimmed(&name_of(&element("group", "  "))).to_plain(), "");
    }

    #[test]
    fn sizes_go_up_and_back() {
        for (kind, usual) in [("text", USUAL_TITLE), ("group", 1.0), ("pixmap", 1.0)] {
            let mut item = element(kind, "Tampa");
            for larger in [true, true, true, false, false, false] {
                let (key, size) = resized(&item, larger);
                assert!(size >= usual);
                item.set(key, Some(size.into()));
            }
            assert_eq!(resized(&item, true).1, (usual * 1100.0).round() / 1000.0);
        }
    }
}
