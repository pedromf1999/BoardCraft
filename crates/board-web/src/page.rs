//! What a web page says about itself: its title, pictures and icons.

/// The most useful first.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    pub pictures: Vec<String>,
    pub icons: Vec<String>,
}

/// Words in the address of a picture that is not about the page.
const NOT_ABOUT: [&str; 10] = [
    "logo",
    "icon",
    "flag",
    "payment",
    "badge",
    "sprite",
    "banner",
    "placeholder",
    ".svg",
    ".gif",
];

struct Tag {
    name: String,
    attributes: Vec<(String, String)>,
    /// Where it ends in the page.
    end: usize,
}

impl Tag {
    fn get(&self, name: &str) -> &str {
        let found = self.attributes.iter().find(|(other, _)| other == name);
        found.map_or("", |(_, value)| value.as_str())
    }
}

impl Page {
    /// `address` is where the page came from; what it names may be written
    /// relative to it.
    pub fn read(html: &str, address: &str) -> Self {
        let mut declared = Vec::new();
        let mut in_data = Vec::new();
        let mut main = Vec::new();
        let mut others = Vec::new();
        let mut logos = Vec::new();
        let mut icons: Vec<(u32, String)> = Vec::new();
        let (mut shared_title, mut title) = (String::new(), String::new());
        let mut at = 0;
        while let Some(tag) = next_tag(html, at) {
            at = tag.end;
            match tag.name.as_str() {
                "meta" => {
                    let property = tag.get("property");
                    let name = if property.is_empty() {
                        tag.get("name")
                    } else {
                        property
                    };
                    let content = tag.get("content");
                    match name.to_ascii_lowercase().as_str() {
                        "og:image"
                        | "og:image:url"
                        | "og:image:secure_url"
                        | "twitter:image"
                        | "twitter:image:src" => {
                            let list = if is_about(content) {
                                &mut declared
                            } else {
                                &mut logos
                            };
                            list.push(content.to_owned());
                        }
                        "og:title" => content.clone_into(&mut shared_title),
                        "twitter:title" if shared_title.is_empty() => {
                            content.clone_into(&mut shared_title);
                        }
                        _ => {}
                    }
                }
                "link" => {
                    let kind = tag.get("rel").to_ascii_lowercase();
                    let href = tag.get("href").to_owned();
                    if kind == "image_src" {
                        declared.push(href);
                    } else if kind.contains("icon") && !kind.contains("mask") {
                        icons.push((icon_worth(&tag, &kind), href));
                    }
                }
                "title" if title.is_empty() => {
                    let end = html[at..].find('<').map_or(html.len(), |end| at + end);
                    title = unescaped(&html[at..end]);
                }
                "script" => {
                    let end = html[at..]
                        .find("</script")
                        .map_or(html.len(), |end| at + end);
                    if tag.get("type").contains("json") {
                        let data = serde_json::from_str(&html[at..end]);
                        if let Ok(data) = data {
                            product_pictures(&data, false, &mut in_data);
                        }
                    }
                    at = end;
                }
                "style" => {
                    at = html[at..]
                        .find("</style")
                        .map_or(html.len(), |end| at + end);
                }
                "img" => {
                    let source = best_source(&tag);
                    if source.is_empty() || !is_about(&source) || source.starts_with("data:") {
                        continue;
                    }
                    let marks = [tag.get("class"), tag.get("id"), &source].join(" ");
                    let marks = marks.to_ascii_lowercase();
                    let is_main = marks.contains("wp-post-image")
                        || marks.contains("product")
                        || marks.contains("produto")
                        || tag.get("itemprop") == "image"
                        || tag.get("fetchpriority") == "high";
                    if is_main {
                        main.push(source);
                    } else if tag
                        .get("width")
                        .parse()
                        .is_ok_and(|width: u32| width >= 300)
                    {
                        others.push(source);
                    }
                }
                _ => {}
            }
        }
        icons.sort_by_key(|(worth, _)| std::cmp::Reverse(*worth));
        icons.push((0, "/favicon.ico".to_owned()));
        let mut pictures = Vec::new();
        for list in [declared, in_data, main, others, logos] {
            for picture in list {
                if let Some(whole) = joined(address, &picture)
                    && !pictures.contains(&whole)
                {
                    pictures.push(whole);
                }
            }
        }
        let words = if shared_title.is_empty() {
            title
        } else {
            shared_title
        };
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            title: if words.is_empty() {
                site(address)
            } else {
                words
            },
            pictures,
            icons: icons
                .into_iter()
                .filter_map(|(_, icon)| joined(address, &icon))
                .collect(),
        }
    }
}

fn is_about(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    !NOT_ABOUT.iter().any(|word| address.contains(word))
}

/// The sharpest first, but nothing that is drawn with lines, which cannot
/// be read here.
fn icon_worth(tag: &Tag, kind: &str) -> u32 {
    let href = tag.get("href").to_ascii_lowercase();
    if href.contains(".svg") || href.starts_with("data:") {
        return 0;
    }
    let size = tag.get("sizes").split(['x', 'X']).next().unwrap_or("");
    let size: u32 = size.trim().parse().unwrap_or(0);
    let is_touch = kind.contains("apple");
    match size {
        64.. if !is_touch => 1000,
        _ if is_touch => 900,
        size => 1 + size,
    }
}

/// The largest of the sizes a picture is offered in.
fn best_source(tag: &Tag) -> String {
    let sets = [tag.get("srcset"), tag.get("data-srcset")];
    let largest = sets
        .iter()
        .flat_map(|set| set.split(", "))
        .filter_map(|entry| {
            let (address, size) = entry.trim().rsplit_once(' ')?;
            let size: f32 = size.trim_end_matches(['w', 'x']).parse().ok()?;
            Some((size, address.trim()))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, address)) = largest {
        return address.to_owned();
    }
    ["data-zoom-image", "data-large_image", "data-src", "src"]
        .into_iter()
        .map(|name| tag.get(name))
        .find(|source| !source.is_empty())
        .unwrap_or("")
        .to_owned()
}

/// Pictures of a product, in what the page tells search engines.
fn product_pictures(data: &serde_json::Value, is_product: bool, found: &mut Vec<String>) {
    use serde_json::Value;
    match data {
        Value::Array(list) => {
            for value in list {
                product_pictures(value, is_product, found);
            }
        }
        Value::Object(map) => {
            let kind = map
                .get("@type")
                .map(ToString::to_string)
                .unwrap_or_default();
            let is_product = is_product || kind.contains("Product");
            for (key, value) in map {
                let key = key.to_ascii_lowercase();
                let is_picture = key == "image" && is_product
                    || key.contains("product") && key.contains("image");
                if is_picture {
                    addresses(value, found);
                } else {
                    product_pictures(value, is_product && key == "@graph", found);
                }
            }
        }
        _ => {}
    }
}

fn addresses(value: &serde_json::Value, found: &mut Vec<String>) {
    use serde_json::Value;
    match value {
        Value::String(address) if is_about(address) && address.contains('/') => {
            found.push(address.clone());
        }
        Value::Array(list) => list.iter().for_each(|value| addresses(value, found)),
        Value::Object(map) => {
            for key in ["url", "contentUrl", "src"] {
                if let Some(value) = map.get(key) {
                    addresses(value, found);
                }
            }
        }
        _ => {}
    }
}

fn next_tag(html: &str, from: usize) -> Option<Tag> {
    let mut at = from;
    loop {
        at += html.get(at..)?.find('<')? + 1;
        let rest = &html[at..];
        if rest.starts_with("!--") {
            at += rest.find("-->").map_or(rest.len(), |end| end + 3);
            continue;
        }
        if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Some(read_tag(html, at));
        }
    }
}

fn read_tag(html: &str, start: usize) -> Tag {
    let bytes = html.as_bytes();
    let mut at = start;
    let is_end = |at: usize| at >= bytes.len() || bytes[at] == b'>';
    let word = |at: &mut usize, stops: &[u8]| {
        let from = *at;
        while !is_end(*at) && !bytes[*at].is_ascii_whitespace() && !stops.contains(&bytes[*at]) {
            *at += 1;
        }
        from..*at
    };
    let name = html[word(&mut at, b"/")].to_ascii_lowercase();
    let mut attributes = Vec::new();
    while !is_end(at) {
        if bytes[at].is_ascii_whitespace() || matches!(bytes[at], b'/' | b'=') {
            at += 1;
            continue;
        }
        let key = html[word(&mut at, b"=")].to_ascii_lowercase();
        while !is_end(at) && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = String::new();
        if !is_end(at) && bytes[at] == b'=' {
            at += 1;
            while !is_end(at) && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            let quote = bytes.get(at).copied().filter(|c| matches!(c, b'"' | b'\''));
            if let Some(quote) = quote {
                let from = at + 1;
                let length = bytes[from..].iter().position(|c| *c == quote);
                let to = length.map_or(bytes.len(), |length| from + length);
                value = unescaped(&html[from..to]);
                at = (to + 1).min(bytes.len());
            } else {
                value = unescaped(&html[word(&mut at, b"")]);
            }
        }
        attributes.push((key, value));
    }
    Tag {
        name,
        attributes,
        end: (at + 1).min(html.len()),
    }
}

fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';');
        let letter = end.and_then(|(end, _)| {
            let name = &rest[1..end];
            let letter = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "ndash" => '–',
                "mdash" => '—',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((letter, end + 1))
        });
        match letter {
            Some((letter, length)) => {
                out.push(letter);
                rest = &rest[length..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A whole address of what a page calls `link`. Only of the web.
fn joined(page: &str, link: &str) -> Option<String> {
    let link = link.trim();
    let (scheme, rest) = page.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let whole = if link.is_empty() || link.starts_with("data:") {
        return None;
    } else if link.contains("://") {
        link.to_owned()
    } else if let Some(rest) = link.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if link.starts_with('/') {
        format!("{scheme}://{host}{link}")
    } else {
        let path = rest[host.len()..].split(['?', '#']).next().unwrap_or("");
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let link = link.strip_prefix("./").unwrap_or(link);
        format!("{scheme}://{host}{folder}/{link}")
    };
    let is_web = whole.starts_with("http://") || whole.starts_with("https://");
    is_web.then(|| whole.replace(' ', "%20"))
}

/// `example.com`
pub fn site(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// `a%20b` is `a b`.
pub fn without_codes(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        if let Some(code) = code {
            out.push(code);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The code of a YouTube video, from any of the forms its links have.
pub fn video(link: &str) -> Option<String> {
    let (_, rest) = link.split_once("://")?;
    let (host, path) = rest.split_once('/')?;
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    let code = match host {
        "youtu.be" => path,
        "youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            let parts = ["shorts/", "live/", "embed/"];
            if let Some(code) = parts.iter().find_map(|part| path.strip_prefix(part)) {
                code
            } else {
                let (_, query) = path.split_once('?')?;
                query.split('&').find_map(|pair| pair.strip_prefix("v="))?
            }
        }
        _ => return None,
    };
    let code = code.split(['?', '&', '/', '#']).next()?;
    let is_code = code.len() == 11
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    is_code.then(|| code.to_owned())
}

/// The largest picture inside an `.ico` file, if it is a PNG or can be read
/// as a plain bitmap.
pub fn picture_in_icon(bytes: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize, length: usize| -> Option<usize> {
        let part = bytes.get(at..at + length)?;
        Some(
            part.iter()
                .rev()
                .fold(0, |sum, byte| sum << 8 | usize::from(*byte)),
        )
    };
    if number(0, 4)? != 0x1_0000 {
        return None;
    }
    let count = number(4, 2)?.min(64);
    let side = |entry: usize| match number(6 + entry * 16, 1) {
        Some(0) => 256,
        side => side.unwrap_or(0),
    };
    let best = (0..count).max_by_key(|entry| side(*entry))?;
    let entry = 6 + best * 16;
    let (length, start) = (number(entry + 8, 4)?, number(entry + 12, 4)?);
    let file = bytes.get(start..start.checked_add(length)?)?;
    if file.starts_with(b"\x89PNG") {
        return Some(file.to_vec());
    }
    // A bitmap without its first header, and twice as high: the colours,
    // and then a mask that 32-bit icons do not need.
    let (width, height) = (number(start + 4, 4)?, number(start + 8, 4)? / 2);
    if number(start + 14, 2)? != 32 || width > 256 || height > 256 {
        return None;
    }
    let pixels = file.get(number(start, 4)?..)?.get(..width * height * 4)?;
    let mut image = vec![0; width * height * 4];
    for (row, line) in pixels.chunks_exact(width * 4).rev().enumerate() {
        for (at, pixel) in line.as_chunks::<4>().0.iter().enumerate() {
            let to = (row * width + at) * 4;
            image[to..to + 4].copy_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    board_core::picture::as_png(&image, [width as u32, height as u32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_tells_its_title_picture_and_icon() {
        let html = r#"<html><head><title>Plain &amp; simple</title>
            <!-- <meta property="og:image" content="/no.jpg"> -->
            <meta property='og:title' content="A chair &#8211; oak">
            <meta content="/pictures/chair.jpg" property=og:image>
            <link rel="icon" sizes="32x32" href="i32.png">
            <link rel="apple-touch-icon" href="//cdn.example.com/touch.png">
            </head><img class="product" src="big one.jpg"></html>"#;
        let page = Page::read(html, "https://www.example.com/shop/chair?x=1");
        assert_eq!(page.title, "A chair – oak");
        assert_eq!(
            page.pictures,
            [
                "https://www.example.com/pictures/chair.jpg",
                "https://www.example.com/shop/big%20one.jpg",
            ]
        );
        assert_eq!(
            page.icons,
            [
                "https://cdn.example.com/touch.png",
                "https://www.example.com/shop/i32.png",
                "https://www.example.com/favicon.ico",
            ]
        );
    }

    #[test]
    fn a_shop_tells_search_engines_about_its_product() {
        let html = r#"<script type="application/ld+json">
            {"@graph":[{"@type":"Organization","image":"https://a.com/x.jpg"},
            {"@type":"Product","image":["https://a.com/p.jpg"]}]}</script>
            <meta property="og:image" content="https://a.com/logo.png">"#;
        let page = Page::read(html, "https://a.com/");
        assert_eq!(
            page.pictures,
            ["https://a.com/p.jpg", "https://a.com/logo.png"]
        );
        assert_eq!(page.title, "a.com");
    }

    #[test]
    fn broken_pages_do_no_harm() {
        for html in [
            "<",
            "<meta",
            "<meta a='",
            "<img src=é",
            "<script>",
            "&#x110000;<title>&é",
        ] {
            Page::read(html, "https://a.com");
            Page::read(html, "nothing");
        }
    }

    #[test]
    fn videos_are_known_by_their_links() {
        for link in [
            "https://www.youtube.com/watch?list=1&v=dQw4w9WgXcQ&t=3",
            "https://youtu.be/dQw4w9WgXcQ?si=1",
            "https://m.youtube.com/shorts/dQw4w9WgXcQ",
        ] {
            assert_eq!(video(link).as_deref(), Some("dQw4w9WgXcQ"), "{link}");
        }
        assert_eq!(video("https://www.youtube.com/@someone"), None);
        assert_eq!(video("https://example.com/watch?v=dQw4w9WgXcQ"), None);
    }

    #[test]
    fn only_addresses_of_the_web_are_followed() {
        assert_eq!(joined("https://a.com/b", "file:///c:/x.png"), None);
        assert_eq!(joined("https://a.com/b", "data:image/png;base64,"), None);
    }
}
