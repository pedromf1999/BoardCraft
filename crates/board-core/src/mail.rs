//! Emails, saved as `.eml` files or as links to Outlook: what of them goes
//! into a note.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::json;

use crate::board::{Color, Item};
use crate::ops::new_note;
use crate::text::{Look, Text};

/// The most letters of an email that go into its note.
const MOST_LETTERS: usize = 1500;
/// How wide the note is.
const NOTE_WIDTH: f64 = 380.0;

/// An email, as far as a note tells it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Mail {
    pub subject: String,
    pub from: String,
    pub date: String,
    /// Without the earlier emails quoted under it.
    pub words: String,
    pub attachments: Vec<String>,
}

/// A note with the subject as its title. The whole file is kept in it, so
/// that the email can be opened again with its attachments.
pub fn note(bytes: &[u8], name: &str, color: Color) -> Item {
    let mail = read(bytes);
    let mut words = format!("From {}", mail.from);
    if !mail.date.is_empty() {
        words.push_str(" · ");
        words.push_str(&mail.date);
    }
    if !mail.words.is_empty() {
        words.push_str("\n\n");
        words.push_str(&mail.words);
    }
    if !mail.attachments.is_empty() {
        words.push_str("\n\nAttachments: ");
        words.push_str(&mail.attachments.join(", "));
    }
    let text = Text::plain(&words, &Look::default());
    let mut item = new_note(color);
    let title = if mail.subject.is_empty() {
        name
    } else {
        &mail.subject
    };
    item.set("title", Some(title.into()));
    item.set("text", Some(text.to_plain().into()));
    item.set("html", Some(text.to_html().into()));
    item.set("text_width", Some(NOTE_WIDTH.into()));
    let file = json!({ "eml": BASE64.encode(bytes), "name": name });
    item.set("mail", Some(file));
    item
}

/// Where Outlook shows emails on the web. The program opens the same
/// addresses, when Windows is set to give them to it.
const OUTLOOK: [&str; 4] = [
    "outlook.office.com",
    "outlook.office365.com",
    "outlook.live.com",
    "outlook.cloud.microsoft",
];

/// Whether an address is that of one email in Outlook, rather than of the
/// inbox or a meeting.
pub fn is_email_link(address: &str) -> bool {
    let address = address.trim();
    let Some((host, place)) = address
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
    else {
        return false;
    };
    let place = place.to_ascii_lowercase();
    let is_one = ["itemid=", "/id/", "/read/"]
        .iter()
        .any(|part| place.contains(part));
    OUTLOOK.iter().any(|known| host.eq_ignore_ascii_case(known))
        && is_one
        && !place.contains("calendar")
        && !address.contains(|c: char| c.is_whitespace() || c.is_control() || c == '"')
}

/// A note that opens an email in Outlook. The subject is its title, when it
/// is known.
pub fn link_note(link: &str, subject: &str, color: Color) -> Item {
    let mut item = new_note(color);
    // The envelope sits in the title, so there has to be one.
    let title = match subject.trim() {
        "" => "Email",
        subject => subject,
    };
    let text = Text::plain("This email is in Outlook.", &Look::default());
    item.set("title", Some(title.into()));
    item.set("text", Some(text.to_plain().into()));
    item.set("html", Some(text.to_html().into()));
    item.set("text_width", Some(NOTE_WIDTH.into()));
    item.set("mail", Some(json!({ "link": link.trim() })));
    item
}

/// The email kept in a note: its file name and bytes, or a link to it.
pub fn kept(item: &Item) -> Option<Kept> {
    let mail = item.data.get("mail")?;
    let text = |key: &str| mail.get(key).and_then(|value| value.as_str());
    if let Some(link) = text("link") {
        return Some(Kept::Link(link.to_owned()));
    }
    Some(Kept::File {
        name: text("name").unwrap_or("mail.eml").to_owned(),
        bytes: BASE64.decode(text("eml")?).ok()?,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    Link(String),
    File { name: String, bytes: Vec<u8> },
}

pub fn read(bytes: &[u8]) -> Mail {
    let part = Part::read(bytes);
    let mut mail = Mail {
        subject: decoded(part.header("subject")),
        from: sender(&decoded(part.header("from"))),
        date: short_date(part.header("date")),
        ..Mail::default()
    };
    let mut plain = None;
    let mut html = None;
    collect(&part, &mut plain, &mut html, &mut mail.attachments, 0);
    let words = plain
        .or_else(|| html.map(|html| Text::from_html(&html).to_plain()))
        .unwrap_or_default();
    mail.words = own_words(&words);
    mail
}

/// Headers and what follows them.
struct Part {
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Part {
    fn read(bytes: &[u8]) -> Self {
        let mut headers: Vec<(String, String)> = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let end = rest
                .iter()
                .position(|b| *b == b'\n')
                .unwrap_or(rest.len() - 1);
            let line = in_charset(&rest[..=end], "utf-8");
            rest = &rest[end + 1..];
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if line.starts_with([' ', '\t']) {
                // A long header goes on in the next line.
                if let Some((_, value)) = headers.last_mut() {
                    value.push(' ');
                    value.push_str(line.trim_start());
                }
            } else if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_lowercase(), value.trim().to_owned()));
            }
        }
        Self {
            headers,
            body: rest.to_vec(),
        }
    }

    fn header(&self, name: &str) -> &str {
        let found = self.headers.iter().find(|(other, _)| other == name);
        found.map_or("", |(_, value)| value)
    }

    fn kind(&self) -> String {
        let kind = self.header("content-type").split(';').next().unwrap_or("");
        match kind.trim().to_lowercase() {
            kind if kind.is_empty() => "text/plain".to_owned(),
            kind => kind,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let way = self.header("content-transfer-encoding").to_lowercase();
        match way.trim() {
            "base64" => {
                let letters: Vec<u8> = self
                    .body
                    .iter()
                    .copied()
                    .filter(|b| !b.is_ascii_whitespace())
                    .collect();
                BASE64.decode(letters).unwrap_or_default()
            }
            "quoted-printable" => from_quoted(&self.body, false),
            _ => self.body.clone(),
        }
    }

    fn text(&self) -> String {
        let charset = value_of(self.header("content-type"), "charset");
        in_charset(&self.bytes(), charset.as_deref().unwrap_or("utf-8")).replace('\r', "")
    }
}

/// Finds the words and the names of what is attached, in every part.
fn collect(
    part: &Part,
    plain: &mut Option<String>,
    html: &mut Option<String>,
    attachments: &mut Vec<String>,
    depth: usize,
) {
    let kind = part.kind();
    if kind.starts_with("multipart/") && depth < 8 {
        let Some(mark) = value_of(part.header("content-type"), "boundary") else {
            return;
        };
        for inside in split_parts(&part.body, &mark) {
            collect(&Part::read(inside), plain, html, attachments, depth + 1);
        }
        return;
    }
    let place = part.header("content-disposition");
    let name =
        value_of(place, "filename").or_else(|| value_of(part.header("content-type"), "name"));
    let is_attached = place.trim_start().to_lowercase().starts_with("attachment");
    if let Some(name) = name.filter(|_| is_attached) {
        attachments.push(decoded(&name));
    } else if kind == "text/plain" && plain.is_none() {
        *plain = Some(part.text());
    } else if kind == "text/html" && html.is_none() {
        *html = Some(part.text());
    }
}

fn split_parts<'a>(body: &'a [u8], mark: &str) -> Vec<&'a [u8]> {
    let mark = format!("--{mark}").into_bytes();
    let mut starts: Vec<usize> = Vec::new();
    let mut at = 0;
    while at + mark.len() <= body.len() {
        let is_line_start = at == 0 || body[at - 1] == b'\n';
        if is_line_start && body[at..].starts_with(&mark) {
            starts.push(at);
            at += mark.len();
        } else {
            at += 1;
        }
    }
    starts
        .windows(2)
        .filter_map(|pair| {
            let part = &body[pair[0] + mark.len()..pair[1]];
            let line = part.iter().position(|b| *b == b'\n')?;
            Some(&part[line + 1..])
        })
        .collect()
}

/// `boundary` in `multipart/mixed; boundary="abc"`.
fn value_of(header: &str, name: &str) -> Option<String> {
    header.split(';').skip(1).find_map(|part| {
        let (key, value) = part.split_once('=')?;
        let key = key.trim().to_lowercase();
        let value = value.trim().trim_matches('"');
        if key == name {
            return Some(value.to_owned());
        }
        // Names with accents: `filename*=UTF-8''caf%C3%A9.pdf`.
        if key == format!("{name}*") {
            let words = value.splitn(3, '\'').nth(2)?;
            let bytes = from_quoted(words.replace('%', "=").as_bytes(), false);
            return Some(String::from_utf8_lossy(&bytes).into_owned());
        }
        None
    })
}

/// `=C3=A9` as bytes. In headers `_` is a space.
fn from_quoted(text: &[u8], in_header: bool) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut at = 0;
    let digit = |b: u8| char::from(b).to_digit(16);
    while at < text.len() {
        match text[at] {
            b'=' => {
                let pair = text.get(at + 1).zip(text.get(at + 2));
                if let Some((high, low)) = pair.and_then(|(a, b)| digit(*a).zip(digit(*b))) {
                    bytes.push((high * 16 + low) as u8);
                    at += 3;
                } else {
                    // The line goes on in the next one.
                    let line = text[at..].iter().position(|b| *b == b'\n');
                    at += line.map_or(1, |line| line + 1);
                }
            }
            b'_' if in_header => {
                bytes.push(b' ');
                at += 1;
            }
            other => {
                bytes.push(other);
                at += 1;
            }
        }
    }
    bytes
}

/// A header with `=?utf-8?B?...?=` in it, as it is read.
fn decoded(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    let mut was_coded = false;
    while let Some(start) = rest.find("=?") {
        let between = &rest[..start];
        let parts: Vec<&str> = rest[start + 2..].splitn(3, '?').collect();
        let &[charset, way, words] = &parts[..] else {
            break;
        };
        let Some(end) = words.find("?=") else {
            break;
        };
        // The space between two coded words is not part of the text.
        if !(was_coded && between.trim().is_empty()) {
            result.push_str(between);
        }
        let coded = &words[..end];
        let bytes = if way.eq_ignore_ascii_case("b") {
            BASE64.decode(coded).unwrap_or_default()
        } else {
            from_quoted(coded.as_bytes(), true)
        };
        result.push_str(&in_charset(&bytes, charset));
        was_coded = true;
        rest = &words[end + 2..];
    }
    result.push_str(rest);
    result
}

fn in_charset(bytes: &[u8], charset: &str) -> String {
    let charset = charset.to_lowercase();
    if charset.contains("8859") || charset.contains("1252") {
        // The two differ only in quotes and dashes.
        const WINDOWS: [char; 32] = [
            '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ',
            '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
        ];
        bytes
            .iter()
            .map(|b| match b {
                0x80..=0x9f => WINDOWS[usize::from(b - 0x80)],
                b => char::from(*b),
            })
            .collect()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// `"Ana Silva" <ana@example.com>` is Ana Silva.
fn sender(from: &str) -> String {
    let name = from.split('<').next().unwrap_or("");
    let name = name.trim().trim_matches('"').trim();
    if name.is_empty() {
        from.trim().trim_matches(['<', '>']).to_owned()
    } else {
        name.to_owned()
    }
}

/// `Tue, 15 Dec 2026 14:05:09 +0000` is `15 Dec 2026 14:05`.
fn short_date(date: &str) -> String {
    let date = date.split_once(',').map_or(date, |(_, rest)| rest);
    let words: Vec<&str> = date.split_whitespace().take(4).collect();
    let &[day, month, year, time] = &words[..] else {
        return date.trim().to_owned();
    };
    let time = time.get(..5).unwrap_or(time);
    format!("{day} {month} {year} {time}")
}

/// The words of this email, and not of those it answers.
fn own_words(words: &str) -> String {
    let is_answered = |line: &str| {
        let line = line.trim();
        line.starts_with("____")
            || line.starts_with("From:")
            || line.starts_with("De:")
            || line.contains("Original Message")
            || (line.starts_with("On ") && line.ends_with("wrote:"))
            || (line.starts_with("Em ") && line.ends_with("escreveu:"))
    };
    let mut own = String::new();
    let mut empty = 0;
    for line in words.lines().take_while(|line| !is_answered(line)) {
        let line = line.trim_end();
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            own.push_str(line);
            own.push('\n');
        }
    }
    let own = own.trim();
    if own.chars().count() > MOST_LETTERS {
        let mut cut: String = own.chars().take(MOST_LETTERS).collect();
        cut.push('…');
        cut
    } else {
        own.to_owned()
    }
}
