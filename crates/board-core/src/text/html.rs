//! Notes as HTML, in the shape Qt gives them.

use super::{
    Align, Block, Cell, LINE_BREAK, Line, ListEntry, ListKind, Look, Run, Size, Table, Text,
    USUAL_POINTS,
};
use crate::board::Color;

const HEAD: &str = concat!(
    "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.0//EN\" \"http://www.w3.org/TR/REC-html40/strict.dtd\">\n",
    "<html><head><meta name=\"qrichtext\" content=\"1\" /><meta charset=\"utf-8\" /><style type=\"text/css\">\n",
    "p, li { white-space: pre-wrap; }\n",
    "hr { height: 1px; border-width: 0; }\n",
    "li.unchecked::marker { content: \"\\2610\"; }\n",
    "li.checked::marker { content: \"\\2612\"; }\n",
    "</style></head><body style=\" font-family:'Segoe UI'; font-size:9pt; font-weight:400; font-style:normal;\">",
);

/// Pasted from a web page: says that there is no colour, which is not the
/// same as saying nothing.
const CLEAR: Color = Color([0; 4]);

pub(super) fn write(text: &Text) -> String {
    let mut html = HEAD.to_owned();
    let mut lists = Vec::new();
    for block in &text.blocks {
        match block {
            Block::Line(line) => write_line(&mut html, line, &mut lists),
            Block::Table(table) => {
                close_lists(&mut html, &mut lists, 0);
                write_table(&mut html, table);
            }
        }
    }
    close_lists(&mut html, &mut lists, 0);
    html.push_str("</body></html>");
    html
}

fn tag_of(kind: ListKind) -> &'static str {
    match kind {
        ListKind::Number => "ol",
        ListKind::Dash | ListKind::Task { .. } => "ul",
    }
}

fn close_lists(html: &mut String, lists: &mut Vec<(ListKind, u32)>, depth: usize) {
    while lists.len() > depth {
        if let Some((kind, _)) = lists.pop() {
            html.push_str(&format!("</{}>", tag_of(kind)));
        }
    }
}

fn write_line(html: &mut String, line: &Line, lists: &mut Vec<(ListKind, u32)>) {
    let depth = line.nest.max(u32::from(line.list.is_some())) as usize;
    close_lists(html, lists, depth);
    if let Some(list) = line.list {
        let differs =
            |open: &(ListKind, u32)| tag_of(open.0) != tag_of(list.kind) || open.1 != list.level;
        if lists.len() == depth && (list.starts_anew || lists.last().is_some_and(differs)) {
            close_lists(html, lists, depth - 1);
        }
        while lists.len() < depth {
            let level = lists.len() as u32 + 1;
            let is_innermost = lists.len() + 1 == depth;
            lists.push((list.kind, if is_innermost { list.level } else { level }));
            html.push_str(&format!(
                "\n<{} style=\"margin-top: 0px; margin-bottom: 0px; margin-left: 0px; \
                 margin-right: 0px; -qt-list-indent: {};\">",
                tag_of(list.kind),
                lists[lists.len() - 1].1
            ));
        }
    }

    let empty = line.is_empty();
    // The words of an entry take the look of its marker, and say only what
    // is different. They cannot say that they have no colour of their own,
    // so then the marker has none either.
    let mut marker = Look::default();
    if line.list.is_some() {
        marker = line.end.clone();
        marker.link = None;
        // It would be read as the colour behind the whole paragraph.
        marker.background = None;
        if line.runs.iter().any(|run| run.look.color.is_none()) {
            marker.color = None;
        }
        if line.runs.iter().any(|run| run.look.family.is_none()) {
            marker.family = None;
        }
    }
    let mut style = String::new();
    if empty {
        style.push_str("-qt-paragraph-type:empty;");
    }
    let [top, bottom, left, right] = line.margins.map(number);
    style.push_str(&format!(
        " margin-top:{top}px; margin-bottom:{bottom}px; margin-left:{left}px; \
         margin-right:{right}px; -qt-block-indent:{}; text-indent:0px;",
        line.indent
    ));
    if line.is_spaced {
        style.push_str(" -qt-user-state:1;");
    }
    for (key, value) in &line.other {
        style.push_str(&format!(" {key}:{value};"));
    }
    if let Some(color) = line.background {
        style.push_str(&format!(" background-color:{};", color.to_hex()));
    }
    let align = match line.align {
        Align::Left => "",
        Align::Center => " align=\"center\"",
        Align::Right => " align=\"right\"",
        Align::Justify => " align=\"justify\"",
    };
    html.push('\n');
    if let Some(list) = line.list {
        html.push_str("<li");
        let marker = look_style(&marker, &Look::default());
        if !marker.is_empty() {
            html.push_str(&format!(" style=\"{marker}\""));
        }
        match list.kind {
            ListKind::Task { is_done: false } => html.push_str(" class=\"unchecked\""),
            ListKind::Task { is_done: true } => html.push_str(" class=\"checked\""),
            _ => {}
        }
        html.push_str(&format!("{align} style=\"{style}\">"));
    } else {
        if empty {
            let look = Look {
                background: None,
                ..line.end.clone()
            };
            style.push_str(&look_style(&look, &Look::default()));
        }
        html.push_str(&format!("<p{align} style=\"{style}\">"));
    }
    if empty {
        html.push_str("<br />");
    }
    for run in &line.runs {
        write_run(html, run, &marker);
    }
    html.push_str(if line.list.is_some() { "</li>" } else { "</p>" });
}

fn write_run(html: &mut String, run: &Run, around: &Look) {
    if run.text.is_empty() {
        return;
    }
    if let Some(link) = &run.look.link {
        html.push_str(&format!("<a href=\"{}\">", escape(link)));
    }
    let own = Look {
        link: None,
        ..run.look.clone()
    };
    let style = if own == *around {
        String::new()
    } else {
        look_style(&own, around)
    };
    if !style.is_empty() {
        html.push_str(&format!("<span style=\"{style}\">"));
    }
    html.push_str(&escape(&run.text).replace(LINE_BREAK, "<br />"));
    if !style.is_empty() {
        html.push_str("</span>");
    }
    if run.look.link.is_some() {
        html.push_str("</a>");
    }
}

/// `around` is what the look would be without a style.
fn look_style(look: &Look, around: &Look) -> String {
    let mut style = String::new();
    let mut put = |key: &str, value: &str| style.push_str(&format!(" {key}:{value};"));
    if let Some(family) = &look.family {
        // Web pages put names in quotes, which would end the attribute.
        put("font-family", &escape(family));
    }
    match look.size {
        Some(Size::Points(size)) => put("font-size", &format!("{}pt", number(size))),
        Some(Size::Pixels(size)) => put("font-size", &format!("{}px", number(size))),
        None if around.size.is_some() => put("font-size", &format!("{USUAL_POINTS}pt")),
        None => {}
    }
    if let Some(weight) = look.weight.or(around.weight.map(|_| 400)) {
        put("font-weight", &weight.to_string());
    }
    if look.italic {
        put("font-style", "italic");
    } else if around.italic {
        put("font-style", "normal");
    }
    match (look.underline, look.strike) {
        (true, true) => put("text-decoration", " underline line-through"),
        (true, false) => put("text-decoration", " underline"),
        (false, true) => put("text-decoration", " line-through"),
        (false, false) if around.underline || around.strike => put("text-decoration", " none"),
        (false, false) => {}
    }
    if let Some(color) = look.color {
        put("color", &color.to_hex());
    }
    if let Some(color) = look.background.or(around.background.map(|_| CLEAR)) {
        let name = if color == CLEAR {
            "transparent".to_owned()
        } else {
            color.to_hex()
        };
        put("background-color", &name);
    }
    style
}

fn write_table(html: &mut String, table: &Table) {
    html.push_str("\n<table");
    for (key, value) in &table.attributes {
        html.push_str(&format!(" {key}=\"{}\"", escape(value)));
    }
    html.push('>');
    if table.head_rows > 0 {
        html.push_str("<thead>");
    }
    for row in 0..table.rows {
        html.push_str("\n<tr>");
        for cell in table.cells.iter().filter(|cell| cell.row == row) {
            html.push_str("\n<td");
            if let Some(width) = cell.width {
                html.push_str(&format!(" width=\"{}\"", number(width)));
            }
            if cell.column_span > 1 {
                html.push_str(&format!(" colspan=\"{}\"", cell.column_span));
            }
            if cell.row_span > 1 {
                html.push_str(&format!(" rowspan=\"{}\"", cell.row_span));
            }
            if let Some(color) = cell.background {
                html.push_str(&format!(" bgcolor=\"{}\"", color.to_hex()));
            }
            if let Some(style) = &cell.style {
                html.push_str(&format!(" style=\"{}\"", escape(style)));
            }
            html.push('>');
            let mut lists = Vec::new();
            for line in &cell.lines {
                write_line(html, line, &mut lists);
            }
            close_lists(html, &mut lists, 0);
            html.push_str("</td>");
        }
        html.push_str("</tr>");
        if row + 1 == table.head_rows {
            html.push_str("</thead>");
        }
    }
    html.push_str("</table>");
}

/// Six digits, as Qt writes them: `13.8531`.
fn number(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".to_owned();
    }
    let before_point = value.abs().log10().floor() as i32 + 1;
    let decimals = (6 - before_point).clamp(0, 12) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        result.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| Some((character(&rest[1..end])?, end + 1)));
        if let Some((c, length)) = entity {
            result.push(c);
            rest = &rest[length..];
        } else {
            result.push('&');
            rest = &rest[1..];
        }
    }
    result.push_str(rest);
    result
}

fn character(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let code = name.strip_prefix('#')?;
            let code = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

/// What an HTML text is made of.
enum Token<'a> {
    Open(&'a str, Vec<(String, String)>),
    Close(&'a str),
    Words(String),
}

fn tokens(html: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            tokens.push(Token::Words(unescape(rest)));
            break;
        };
        if at > 0 {
            tokens.push(Token::Words(unescape(&rest[..at])));
        }
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(end) = end_of_tag(rest) else {
            tokens.push(Token::Words(unescape(rest)));
            break;
        };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let (closing, tag) = match tag.strip_prefix('/') {
            Some(tag) => (true, tag),
            None => (false, tag),
        };
        let name_end = tag
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(tag.len());
        let (name, attributes) = tag.split_at(name_end);
        if name.is_empty() {
            continue;
        }
        // What a browser runs or styles with is not words.
        if !closing && (name.eq_ignore_ascii_case("style") || name.eq_ignore_ascii_case("script")) {
            let close = format!("</{}", name.to_ascii_lowercase());
            let end = rest.to_ascii_lowercase().find(&close);
            rest = end.map_or("", |end| &rest[end..]);
        }
        tokens.push(if closing {
            Token::Close(name)
        } else {
            Token::Open(name, read_attributes(attributes))
        });
    }
    tokens
}

/// The `>` that ends a tag, which is not one inside quotes.
fn end_of_tag(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(at),
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if c == open => quote = None,
            _ => {}
        }
    }
    // A quote that never ends: the tag ends at the first `>` after all.
    text.find('>')
}

fn read_attributes(text: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..end].trim_matches('/').to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            if let Some(quote) = quote {
                let inside = &after[1..];
                let end = inside.find(quote).unwrap_or(inside.len());
                value = &inside[..end];
                rest = inside.get(end + 1..).unwrap_or("");
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                value = &after[..end];
                rest = &after[end..];
            }
            rest = rest.trim_start();
        }
        if !name.is_empty() {
            attributes.push((name, unescape(value)));
        }
    }
    attributes
}

/// `key: value` pairs of every `style` attribute there is: Qt writes two on
/// finished tasks.
fn styles(attributes: &[(String, String)]) -> Vec<Vec<(String, String)>> {
    attributes
        .iter()
        .filter(|(key, _)| key == "style")
        .map(|(_, style)| {
            style
                .split(';')
                .filter_map(|part| part.split_once(':'))
                .map(|(key, value)| (key.trim().to_ascii_lowercase(), value.trim().to_owned()))
                .collect()
        })
        .collect()
}

/// Changes a look by what a style says.
fn restyle(look: &mut Look, style: &[(String, String)]) {
    for (key, value) in style {
        match key.as_str() {
            "font-family" => look.family = Some(value.clone()),
            "font-size" => {
                let size = |unit: &str| value.strip_suffix(unit)?.trim().parse::<f64>().ok();
                if let Some(size) = size("pt").filter(|size| *size > 0.0) {
                    look.size = Some(Size::Points(size));
                } else if let Some(size) = size("px").filter(|size| *size > 0.0) {
                    look.size = Some(Size::Pixels(size));
                }
            }
            "font-weight" => {
                look.weight = match value.as_str() {
                    "bold" | "bolder" => Some(700),
                    "normal" => None,
                    other => other.parse().ok(),
                };
            }
            "font-style" => look.italic = value == "italic" || value == "oblique",
            "text-decoration" => {
                look.underline = value.contains("underline");
                look.strike = value.contains("line-through");
            }
            "color" => look.color = read_color(value).or(look.color),
            "background-color" | "background" => look.background = read_color(value),
            _ => {}
        }
    }
}

fn read_color(value: &str) -> Option<Color> {
    let value = value.trim();
    if value == "transparent" {
        return Some(CLEAR);
    }
    if let Some(color) = Color::from_hex(value) {
        return Some(color);
    }
    if let Some(short) = value.strip_prefix('#').filter(|short| short.len() == 3) {
        let long: String = short.chars().flat_map(|c| [c, c]).collect();
        return Color::from_hex(&format!("#{long}"));
    }
    let inside = value.strip_prefix("rgb")?;
    let inside = inside.trim_start_matches('a').trim();
    let inside = inside.strip_prefix('(')?.strip_suffix(')')?;
    let parts: Vec<f64> = inside
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let part = |at: usize| parts.get(at).map(|v| v.clamp(0.0, 255.0).round() as u8);
    if parts.get(3).is_some_and(|alpha| *alpha == 0.0) {
        return None;
    }
    Some(Color([part(0)?, part(1)?, part(2)?, 255]))
}

struct Reader {
    /// What has been read, for the page and for each table being read.
    levels: Vec<Level>,
    /// The look of each tag that is open.
    looks: Vec<(String, Look)>,
    lists: Vec<(ListKind, u32)>,
    /// A list was opened, and has no entry yet.
    opened_list: bool,
    line: Option<Line>,
    /// The next line break only fills an empty paragraph.
    skips_break: bool,
    /// Outside `pre-wrap` text, as pasted from a web page, a line break in
    /// the source is only a space.
    keeps_spaces: bool,
}

#[derive(Default)]
struct Level {
    blocks: Vec<Block>,
    table: Option<Table>,
    row: usize,
    in_head: bool,
}

pub(super) fn read(html: &str) -> Text {
    let mut reader = Reader {
        levels: vec![Level::default()],
        looks: Vec::new(),
        lists: Vec::new(),
        opened_list: false,
        line: None,
        skips_break: false,
        keeps_spaces: html.contains("qrichtext"),
    };
    // Qt's own body only repeats what is usual.
    let start = html.find("<body").unwrap_or(0);
    for token in tokens(&html[start..]) {
        match token {
            Token::Open(name, attributes) => {
                reader.open(&name.to_ascii_lowercase(), &attributes);
            }
            Token::Close(name) => reader.close(&name.to_ascii_lowercase()),
            Token::Words(words) => reader.words(&words),
        }
    }
    reader.end_line();
    while reader.levels.len() > 1 {
        reader.end_table();
    }
    let mut blocks = reader.levels.remove(0).blocks;
    if blocks.is_empty() {
        blocks.push(Block::Line(Line::default()));
    }
    Text { blocks }
}

impl Reader {
    /// The line before the one being read, in the same cell if in a table.
    fn last_line(&self) -> Option<&Line> {
        let level = self.levels.last()?;
        match &level.table {
            Some(table) => table.cells.last()?.lines.last(),
            None => match level.blocks.last()? {
                Block::Line(line) => Some(line),
                Block::Table(_) => None,
            },
        }
    }

    fn look(&self) -> Look {
        self.looks
            .last()
            .map_or_else(Look::default, |(_, look)| look.clone())
    }

    fn open(&mut self, name: &str, attributes: &[(String, String)]) {
        let styles = styles(attributes);
        let get = |key: &str| {
            let found = attributes.iter().find(|(other, _)| other == key);
            found.map(|(_, value)| value.as_str())
        };
        match name {
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "blockquote" | "pre" => {
                self.end_line();
                let mut line = Line::default();
                if name == "li" || self.keeps_spaces {
                    line.nest = self.lists.len() as u32;
                }
                let mut empty = false;
                for style in &styles {
                    empty |= read_line_style(&mut line, style);
                }
                line.align = match get("align") {
                    Some("center") => Align::Center,
                    Some("right") => Align::Right,
                    Some("justify") => Align::Justify,
                    _ => line.align,
                };
                self.skips_break = empty;
                let mut look = self.look();
                // On a paragraph that is not empty, Qt means its background
                // to be behind the paragraph.
                for style in &styles {
                    let letters: Vec<_> = style
                        .iter()
                        .filter(|(key, _)| !key.starts_with("background"))
                        .cloned()
                        .collect();
                    restyle(&mut look, &letters);
                }
                if name.starts_with('h') {
                    look.set_bold(true);
                }
                if name == "li" {
                    let (kind, level) = *self.lists.last().unwrap_or(&(ListKind::Dash, 1));
                    let kind = match get("class") {
                        Some("checked") => ListKind::Task { is_done: true },
                        Some("unchecked") => ListKind::Task { is_done: false },
                        _ => kind,
                    };
                    line.nest = line.nest.max(1);
                    let before = self.last_line().map_or(0, |before| before.nest);
                    line.list = Some(ListEntry {
                        kind,
                        level,
                        starts_anew: std::mem::take(&mut self.opened_list) && before >= line.nest,
                    });
                }
                if name == "li" || empty {
                    line.end = look.clone();
                }
                self.looks.push((name.to_owned(), look));
                self.line = Some(line);
            }
            "ul" | "ol" => {
                self.end_line();
                let kind = if name == "ol" {
                    ListKind::Number
                } else {
                    ListKind::Dash
                };
                let level = styles
                    .iter()
                    .flatten()
                    .find(|(key, _)| key == "-qt-list-indent")
                    .and_then(|(_, value)| value.parse().ok())
                    .unwrap_or(self.lists.len() as u32 + 1);
                self.lists.push((kind, level.clamp(1, 20)));
                self.opened_list = true;
            }
            "br" => {
                if !std::mem::take(&mut self.skips_break) {
                    self.push(&LINE_BREAK.to_string());
                }
            }
            "table" => {
                self.end_line();
                let table = Table {
                    columns: 0,
                    rows: 0,
                    head_rows: 0,
                    cells: Vec::new(),
                    attributes: attributes.to_vec(),
                };
                self.levels.push(Level {
                    table: Some(table),
                    ..Level::default()
                });
            }
            "thead" => {
                if let Some(level) = self.levels.last_mut() {
                    level.in_head = true;
                }
            }
            "tr" => self.end_cell(),
            "td" | "th" => {
                self.end_cell();
                let mut style = String::new();
                for (key, value) in attributes {
                    if key == "style" {
                        style.push_str(value);
                    }
                }
                let count = |key: &str| {
                    get(key)
                        .and_then(|value| value.parse::<usize>().ok())
                        .unwrap_or(1)
                        .clamp(1, 1000)
                };
                let background = get("bgcolor").and_then(read_color).or_else(|| {
                    let mut look = Look::default();
                    styles.iter().for_each(|style| restyle(&mut look, style));
                    look.background
                });
                self.begin_cell(Cell {
                    row: 0,
                    column: 0,
                    row_span: count("rowspan"),
                    column_span: count("colspan"),
                    width: get("width").and_then(|width| width.parse().ok()),
                    background,
                    lines: Vec::new(),
                    style: (!style.is_empty() && self.keeps_spaces).then_some(style),
                });
            }
            "head" | "title" => {}
            _ => {
                let mut look = self.look();
                match name {
                    "b" | "strong" => look.set_bold(true),
                    "i" | "em" => look.italic = true,
                    "u" => look.underline = true,
                    "s" | "strike" | "del" => look.strike = true,
                    "a" => {
                        if let Some(href) = get("href").filter(|href| !href.is_empty()) {
                            look.link = Some(href.to_owned());
                        }
                    }
                    _ => {}
                }
                if name != "body" || !self.keeps_spaces {
                    styles.iter().for_each(|style| restyle(&mut look, style));
                }
                let stands_alone = matches!(name, "img" | "hr" | "meta" | "link" | "input" | "col");
                if !stands_alone {
                    self.looks.push((name.to_owned(), look));
                }
            }
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "ul" | "ol" => {
                self.end_line();
                self.lists.pop();
                return;
            }
            "table" => {
                if self.levels.len() > 1 {
                    self.end_table();
                }
                return;
            }
            "thead" => {
                self.end_cell();
                if let Some(level) = self.levels.last_mut() {
                    level.in_head = false;
                    if let Some(table) = &mut level.table {
                        table.head_rows = level.row;
                    }
                }
                return;
            }
            "tr" => {
                self.end_cell();
                if let Some(level) = self.levels.last_mut() {
                    let row = level.row;
                    level.row += 1;
                    // A row may have no cells of its own, only joined ones
                    // that reach into it.
                    if let Some(table) = &mut level.table
                        && table
                            .cells
                            .iter()
                            .any(|cell| cell.row <= row && cell.row + cell.row_span > row)
                    {
                        table.rows = table.rows.max(row + 1);
                    }
                }
                return;
            }
            "td" | "th" => {
                self.end_cell();
                return;
            }
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "blockquote" | "pre" => {
                self.end_line();
            }
            _ => {}
        }
        if let Some(at) = self.looks.iter().rposition(|(other, _)| other == name) {
            self.looks.truncate(at);
        }
    }

    fn words(&mut self, words: &str) {
        if self.keeps_spaces {
            // Between paragraphs there are only line breaks, for reading.
            if self.line.is_some() || !words.trim().is_empty() {
                self.push(&words.replace('\n', " "));
            }
            return;
        }
        let mut shown = String::new();
        let mut after_space = self
            .line
            .as_ref()
            .is_none_or(|line| line.is_empty() || line.text().ends_with([' ', LINE_BREAK]));
        for c in words.chars() {
            if c.is_ascii_whitespace() {
                if !after_space {
                    shown.push(' ');
                }
                after_space = true;
            } else {
                shown.push(c);
                after_space = false;
            }
        }
        if !shown.is_empty() {
            self.push(&shown);
        }
    }

    fn push(&mut self, words: &str) {
        let look = self.look();
        let line = self.line.get_or_insert_default();
        match line.runs.last_mut() {
            Some(last) if last.look == look => last.text.push_str(words),
            _ => line.runs.push(Run {
                text: words.to_owned(),
                look,
            }),
        }
    }

    fn end_line(&mut self) {
        let Some(mut line) = self.line.take() else {
            return;
        };
        if line.list.is_none()
            && let Some(last) = line.runs.last()
        {
            line.end = Look {
                link: None,
                ..last.look.clone()
            };
        }
        let level = self.levels.last_mut();
        let Some(level) = level else {
            return;
        };
        match &mut level.table {
            Some(table) => {
                if let Some(cell) = table.cells.last_mut() {
                    cell.lines.push(line);
                }
            }
            None => level.blocks.push(Block::Line(line)),
        }
    }

    fn begin_cell(&mut self, mut cell: Cell) {
        let Some(level) = self.levels.last_mut() else {
            return;
        };
        let row = level.row;
        let Some(table) = &mut level.table else {
            return;
        };
        let taken = |column: usize| {
            table.cells.iter().any(|other| {
                (other.row..other.row + other.row_span).contains(&row)
                    && (other.column..other.column + other.column_span).contains(&column)
            })
        };
        let column = (0..).find(|column| !taken(*column)).unwrap_or(0);
        cell.row = row;
        cell.column = column;
        table.columns = table.columns.max(column + cell.column_span);
        table.rows = table.rows.max(row + 1);
        table.cells.push(cell);
    }

    fn end_cell(&mut self) {
        self.end_line();
        let table = self
            .levels
            .last_mut()
            .and_then(|level| level.table.as_mut());
        if let Some(cell) = table.and_then(|table| table.cells.last_mut())
            && cell.lines.is_empty()
        {
            cell.lines.push(Line::default());
        }
    }

    fn end_table(&mut self) {
        self.end_cell();
        let Some(mut table) = self.levels.pop().and_then(|level| level.table) else {
            return;
        };
        table.complete();
        if table.cells.is_empty() {
            return;
        }
        let Some(level) = self.levels.last_mut() else {
            return;
        };
        match &mut level.table {
            // A table inside a cell becomes the lines of that cell.
            Some(outer) => {
                if let Some(cell) = outer.cells.last_mut() {
                    cell.lines
                        .extend(table.cells.into_iter().flat_map(|cell| cell.lines));
                }
            }
            None => level.blocks.push(Block::Table(table)),
        }
    }
}

impl Table {
    /// Adds the cells that rows shorter than the others leave out, and keeps
    /// spans inside the table.
    pub(crate) fn complete(&mut self) {
        let mut covered = vec![false; self.rows * self.columns];
        for cell in &mut self.cells {
            cell.row_span = cell.row_span.min(self.rows - cell.row);
            for row in cell.row..cell.row + cell.row_span {
                for column in cell.column..cell.column + cell.column_span {
                    covered[row * self.columns + column] = true;
                }
            }
        }
        for (at, covered) in covered.into_iter().enumerate() {
            if !covered {
                self.cells
                    .push(Cell::empty(at / self.columns, at % self.columns));
            }
        }
        self.cells.sort_by_key(|cell| (cell.row, cell.column));
    }
}

impl Cell {
    pub fn empty(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            row_span: 1,
            column_span: 1,
            width: None,
            background: None,
            lines: vec![Line::default()],
            style: None,
        }
    }
}

/// Reads what a paragraph's style says about the paragraph itself. Returns
/// whether it is an empty one.
fn read_line_style(line: &mut Line, style: &[(String, String)]) -> bool {
    let pixels = |value: &str| {
        let value = value.trim_end_matches("px").trim_end_matches("pt");
        value.parse::<f64>().unwrap_or(0.0)
    };
    let mut empty = false;
    for (key, value) in style {
        match key.as_str() {
            "margin-top" => line.margins[0] = pixels(value),
            "margin-bottom" => line.margins[1] = pixels(value),
            "margin-left" => line.margins[2] = pixels(value),
            "margin-right" => line.margins[3] = pixels(value),
            "-qt-block-indent" => line.indent = value.parse().unwrap_or(0),
            "-qt-user-state" => line.is_spaced = value == "1",
            "-qt-paragraph-type" => empty = value == "empty",
            "background-color" => line.background = read_color(value),
            "text-align" => {
                line.align = match value.as_str() {
                    "center" => Align::Center,
                    "right" => Align::Right,
                    "justify" => Align::Justify,
                    _ => Align::Left,
                };
            }
            "line-height" | "-qt-line-height-type" => {
                line.other.push((key.clone(), value.clone()));
            }
            _ => {}
        }
    }
    empty
}
