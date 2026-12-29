use board_core::board::Color;
use board_core::geom::Point;
use board_core::layout::{Laid, Options, Place, find_links, lay_out};
use board_core::text::{Block, Line, ListEntry, ListKind, Look, Size, Text};

use crate::{EvenLetters, sample};

/// Compares two notes the way they were written, and shows where they part.
fn assert_same_html(id: i64, before: &str, after: &str) {
    let at = before
        .bytes()
        .zip(after.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(before.len().min(after.len()));
    if before != after {
        let from = at.saturating_sub(80);
        let part = |text: &str| -> String {
            let bytes = &text.as_bytes()[from.min(text.len())..(at + 80).min(text.len())];
            String::from_utf8_lossy(bytes).into_owned()
        };
        panic!(
            "note {id} at {at}:\n  was {}\n  now {}",
            part(before),
            part(after)
        );
    }
}

/// Blackboard wrote these, so writing them the same means that it will read
/// ours. `BOARDCRAFT_TEST_BOARD` tries another board.
#[test]
fn html_comes_out_as_it_went_in() {
    let mut boards = vec![sample()];
    if let Some(path) = std::env::var_os("BOARDCRAFT_TEST_BOARD") {
        boards.push(board_core::blk::open(path.as_ref()).unwrap());
    }
    for board in boards {
        for (id, item) in &board.items {
            let html = item.text("html");
            if !html.is_empty() {
                let text = Text::from_html(html);
                assert_same_html(*id, html, &text.to_html());
                // Joined cells of a table once left an empty line more.
                let words = |text: &str| -> Vec<String> {
                    let lines = text.lines().filter(|line| !line.is_empty());
                    lines.map(str::to_owned).collect()
                };
                let (ours, stored) = (words(&text.to_plain()), words(item.text("text")));
                assert_eq!(ours, stored, "words of note {id}");
            }
        }
    }
}

#[test]
fn html_from_a_web_page_is_read() {
    let html = "<div>One <b>bold</b>\n   word</div><ul><li>first</li><li>second\
                <ol><li>inner</li></ol></li></ul><script>if (a < b) run()</script>\
                <p style='color: rgb(255, 0, 0)'>red &amp; <a href=\"https://a.b/c\">link</a></p>";
    let text = Text::from_html(html);
    assert_eq!(
        text.to_readable(),
        "One bold word\n- first\n- second\n  1. inner\nred & link"
    );
    let red = text.lines().last().unwrap();
    assert_eq!(red.runs[0].look.color, Some(Color([255, 0, 0, 255])));
    assert_eq!(red.runs[1].look.link.as_deref(), Some("https://a.b/c"));
}

#[test]
fn any_html_is_read_without_a_crash() {
    let whole = sample().item(6).unwrap().text("html").to_owned();
    let pieces = [
        "<",
        "<p",
        "<p style=\"",
        "</p></p></table>",
        "<td>x",
        "<table><tr><td>a<table><tr><td>b",
        "&#xffffffff;&bogus;&",
        "<li>loose",
        "<!-- never ends",
        "<table></table>",
    ];
    for html in pieces {
        let _ = Text::from_html(html).to_html();
    }
    for end in (0..whole.len())
        .step_by(7)
        .filter(|end| whole.is_char_boundary(*end))
    {
        let _ = Text::from_html(&whole[..end]).to_html();
    }
}

fn lay(text: &Text, wrap: Option<f64>) -> Laid {
    let options = Options {
        wrap,
        behind: Color::BLACK,
        tasks_numbered: true,
        shows_finished: false,
        margin: 0.0,
        whole_units: true,
        exact_letters: false,
    };
    lay_out(text, &options, &mut EvenLetters)
}

fn rows(laid: &Laid) -> Vec<String> {
    let words = |row: &board_core::layout::Row| -> String {
        row.pieces.iter().map(|piece| piece.text.as_str()).collect()
    };
    laid.rows.iter().map(words).collect()
}

#[test]
fn lines_break_between_words_and_inside_only_too_long_ones() {
    // Letters are 6 units wide, so 10 fit.
    let text = Text::plain("one two three\nabcdefghijklm\n\nend", &Look::default());
    let laid = lay(&text, Some(60.0));
    assert_eq!(
        rows(&laid),
        ["one two ", "three", "abcdefghij", "klm", "", "end"]
    );
    assert_eq!(laid.height, 6.0 * 16.0);
}

#[test]
fn the_cursor_finds_its_place_from_a_point_and_back() {
    let text = Text::plain("one two three\nfour", &Look::default());
    let laid = lay(&text, Some(60.0));
    for (line, length) in [(0, 13), (1, 4)] {
        for at in 0..=length {
            let place = Place::new(line, at);
            let caret = laid.caret(place);
            assert_eq!(
                laid.place_at(Point::new(caret.left, caret.center().y)),
                place
            );
        }
    }
    // Under everything is the end.
    assert_eq!(laid.place_at(Point::new(999.0, 999.0)), Place::new(1, 4));
    let boxes = laid.between(Place::new(0, 4), Place::new(1, 2));
    assert_eq!(boxes.len(), 3);
}

#[test]
fn finished_tasks_go_under_a_band_and_are_not_counted() {
    let task = |text: &str, is_done| {
        let mut line = Line::plain(text, Look::default());
        line.set_list(Some(ListEntry::new(ListKind::Task { is_done }, 1)));
        Block::Line(line)
    };
    let text = Text {
        blocks: vec![task("a", false), task("b", true), task("c", false)],
    };
    let laid = lay(&text, None);
    assert_eq!(rows(&laid), ["a", "c"]);
    let numbers: Vec<&str> = laid.markers.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(numbers, ["1.", "2."]);
    for task in &laid.tasks {
        // It is dragged by a place inside the note, whose margin is 4, and
        // clear of its circle, which would tick it off.
        let grip = task.grip();
        assert!(grip.left >= -4.0 && grip.right < task.rect.left, "{grip:?}");
    }
    assert_eq!(laid.finished.unwrap().count, 1);
}

#[test]
fn addresses_are_found_without_what_ends_the_sentence() {
    let found = find_links("See https://a.com/x?y=1, or (www.b.org). Not http:// alone.");
    let addresses: Vec<&str> = found.iter().map(|link| link.address.as_str()).collect();
    assert_eq!(addresses, ["https://a.com/x?y=1", "https://www.b.org"]);
}

#[test]
fn a_line_is_split_and_restyled_by_characters() {
    let mut line = Line::plain("não é só ascii", Look::default());
    line.restyle(4, 5, &mut |look| look.set_bold(true));
    assert_eq!(line.runs.len(), 3);
    assert_eq!(line.runs[1].text, "é");
    line.restyle(4, 5, &mut |look| look.set_bold(false));
    assert_eq!(line.runs.len(), 1);
    let rest = line.split(4);
    assert_eq!(
        (line.text().as_str(), rest.text().as_str()),
        ("não ", "é só ascii")
    );
}

#[test]
fn the_words_of_an_entry_take_the_look_of_the_entry() {
    let html = r##"<html><head><meta name="qrichtext" content="1" /></head><body>
<ul style="-qt-list-indent: 1;">
<li style=" font-size:18pt; font-weight:700; text-decoration: line-through; color:#ff0000;" class="checked" style=" margin-top:0px;">big<span style=" font-size:9pt; font-weight:400;">small</span></li></ul></body></html>"##;
    let text = Text::from_html(html);
    let runs = &text.lines().next().unwrap().runs;
    assert_eq!(
        runs.iter().map(|run| run.look.em()).collect::<Vec<_>>(),
        [24.0, 12.0]
    );
    assert!(runs[0].look.is_bold() && !runs[1].look.is_bold());
    assert!(runs[1].look.strike);
    assert_eq!(runs[1].look.color, Some(Color([255, 0, 0, 255])));
    assert_eq!(Text::from_html(&text.to_html()), text);
}

#[test]
fn plain_words_stay_plain_in_an_entry_with_a_big_marker() {
    let mut line = Line::plain("plain", Look::default());
    line.set_list(Some(ListEntry::new(ListKind::Dash, 1)));
    line.end = Look {
        size: Some(Size::Points(30.0)),
        weight: Some(700),
        italic: true,
        strike: true,
        color: Some(Color::BLACK),
        ..Look::default()
    };
    let text = Text {
        blocks: vec![Block::Line(line)],
    };
    let again = Text::from_html(&text.to_html());
    let look = &again.lines().next().unwrap().runs[0].look;
    assert_eq!((look.em(), look.color), (12.0, None));
    assert!(!look.is_bold() && !look.italic && !look.strike);
}

#[test]
fn letters_have_whole_sizes() {
    let em = |points| {
        let look = Look {
            size: Some(Size::Points(points)),
            ..Look::default()
        };
        look.em()
    };
    assert_eq!(
        [9.0, 10.0, 11.0, 4.0, 0.1].map(em),
        [12.0, 13.0, 15.0, 5.0, 1.0]
    );
}

#[test]
fn addresses_break_where_qt_breaks_them() {
    let text = |words: &str| Text::plain(words, &Look::default());
    let first = |words: &str| rows(&lay(&text(words), Some(60.0)))[0].clone();
    assert_eq!(first("aaaa?bbbbbbbbb"), "aaaa?");
    assert_eq!(first("aaaa-bbbbbbbbb"), "aaaa-");
    assert_eq!(first("aaaa/=bbbbbbbb"), "aaaa/");
    // Not before a number, nor at other signs.
    assert_eq!(first("aaaa-1bbbbbbbb"), "aaaa-1bbbb");
    assert_eq!(first("aaaa.b&c%dbbbb"), "aaaa.b&c%d");
}

/// The table that `rows` make: the width of a cell and its words.
fn table(rows: &[&[(Option<f64>, &str)]]) -> Text {
    let mut html = "<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\">".to_owned();
    for row in rows {
        html.push_str("<tr>");
        for (width, words) in *row {
            let width = width.map_or(String::new(), |width| format!(" width=\"{width}\""));
            html.push_str(&format!("<td{width}>{words}</td>"));
        }
        html.push_str("</tr>");
    }
    Text::from_html(&(html + "</table>"))
}

/// Measured in Qt, with words as wide as these.
#[test]
fn columns_are_as_wide_as_qt_makes_them() {
    let widths = |rows: &[&[(Option<f64>, &str)]], wrap| {
        let laid = lay(&table(rows), wrap);
        let cells = laid.cells.iter().map(|cell| cell.rect.width() - 2.0);
        (cells.collect::<Vec<_>>(), laid.width)
    };
    // 26 letters are 156 wide, and a cell has 4 on each side.
    let long = "abcdefghij abcdefghij abcd";
    // Without a width of the note no line breaks.
    let narrow = [(Some(20.0), long), (Some(90.0), "a")];
    assert_eq!(widths(&[&narrow], None), (vec![164.0, 90.0], 260.0));
    // With it, columns keep theirs, also when the table is then too wide.
    assert_eq!(widths(&[&narrow], Some(100.0)), (vec![20.0, 90.0], 116.0));
    // Those without a width share what is left.
    let free = [(None, long), (None, "abcdefgh")];
    assert_eq!(widths(&[&free], None), (vec![164.0, 56.0], 226.0));
    assert_eq!(widths(&[&free], Some(142.0)), (vec![80.0, 56.0], 142.0));
}

/// Web pages put the names of fonts in quotes.
#[test]
fn a_quoted_font_name_does_not_end_the_style() {
    let copied = r#"<p><span style='font-family: "Open Sans", Arial; font-weight: 700; font-style: italic'>bold</span> plain</p>"#;
    let text = Text::from_html(copied);
    let again = Text::from_html(&text.to_html());
    assert_eq!(again, text);
    let html = text.to_html();
    assert!(html.contains("&quot;Open Sans&quot;") && html.contains("font-weight:700"));
}
