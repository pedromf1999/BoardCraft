//! A page as an SVG drawing, which other design programs open.

use std::fmt::Write;

use base64::Engine;

use crate::board::Color;
use crate::geom::{Point, Rect, Transform};
use crate::layout::{ASCENT, Font, Laid};
use crate::scene::{Band, Look, Node, PictureLook, Rounded, Scene, arrow};
use crate::stamps::{EDGE, Shape, shapes};

/// The longest side of the drawing. Boards can be so large that programs
/// refuse their real numbers.
const LONGEST: f64 = 10_000.0;

/// Writes everything on a page. Pictures go in as the files they are, so
/// they stay as sharp as they were.
pub fn write(scene: &Scene, background: Color) -> String {
    let bounds = scene.bounds.unwrap_or(Rect::new(0.0, 0.0, 100.0, 100.0));
    let longest = bounds.width().max(bounds.height()).max(f64::MIN_POSITIVE);
    let zoom = LONGEST / longest;
    let (width, height) = (bounds.width() * zoom, bounds.height() * zoom);
    let mut svg = Svg {
        out: String::new(),
        clips: 0,
    };
    let _ = write!(
        svg.out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="0 0 {0} {1}">"#,
        Num(width),
        Num(height),
    );
    let _ = write!(
        svg.out,
        r#"<rect width="100%" height="100%"{}/>"#,
        fill(background)
    );
    let to_page = Transform {
        a: zoom,
        b: 0.0,
        c: 0.0,
        d: zoom,
        x0: -bounds.left * zoom,
        y0: -bounds.top * zoom,
    };
    for node in &scene.nodes {
        svg.node(node, &node.to_board.then(&to_page));
    }
    svg.out.push_str("</svg>\n");
    svg.out
}

struct Svg {
    out: String,
    clips: usize,
}

/// A number as short as it can be without being seen to move.
struct Num(f64);

impl std::fmt::Display for Num {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let size = self.0.abs();
        // Small scales need their digits, large places do not.
        if size == 0.0 || (0.01..1e15).contains(&size) {
            let text = format!("{:.4}", self.0);
            let text = text.trim_end_matches('0').trim_end_matches('.');
            f.write_str(if text == "-0" { "0" } else { text })
        } else {
            write!(f, "{:e}", self.0)
        }
    }
}

fn matrix(t: &Transform) -> String {
    let numbers = [t.a, t.b, t.c, t.d, t.x0, t.y0].map(|n| Num(n).to_string());
    format!(r#" transform="matrix({})""#, numbers.join(" "))
}

fn paint(name: &str, color: Color) -> String {
    let [r, g, b, a] = color.0;
    let mut text = format!(r##" {name}="#{r:02x}{g:02x}{b:02x}""##);
    if a < 255 {
        let _ = write!(text, r#" {name}-opacity="{}""#, Num(f64::from(a) / 255.0));
    }
    text
}

fn fill(color: Color) -> String {
    paint("fill", color)
}

fn escaped(text: &str) -> String {
    text.chars()
        // XML has no place for these.
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n'))
        .fold(String::new(), |mut out, c| {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                c => out.push(c),
            }
            out
        })
}

fn encoded(file: &[u8]) -> String {
    let kind = match crate::picture::file_ending(file) {
        "jpg" => "jpeg",
        ending => ending,
    };
    let data = base64::engine::general_purpose::STANDARD.encode(file);
    format!("data:image/{kind};base64,{data}")
}

fn page_as_png(file: &[u8], page: u32) -> Option<Vec<u8>> {
    let pyramid = crate::picture::open(file, page, 0, false)?;
    let level = pyramid.levels.first()?;
    crate::picture::as_png(&level.pixels, level.size)
}

impl Svg {
    fn node(&mut self, node: &Node, to_page: &Transform) {
        let _ = write!(self.out, "<g{}>", matrix(to_page));
        match &*node.look {
            Look::Picture(picture) => self.picture(picture, &node.caption_turn),
            Look::Note {
                body, shape, title, ..
            } => {
                self.rounded(shape);
                self.band(title.as_ref());
                self.words(body);
            }
            Look::Group { shape, title, .. } => {
                self.rounded(shape);
                self.band(title.as_ref());
            }
            Look::Stroke {
                points,
                width,
                color,
                fill,
                has_arrow,
            } => {
                if let Some(fill) = fill {
                    self.polygon(points, *fill);
                }
                self.stroke(points, *width, *color, *has_arrow);
            }
            Look::Stamp { kind, words } => self.stamp(kind, words.as_ref()),
            Look::Unknown { shape, words } => {
                self.rounded(&Rounded {
                    rect: *shape,
                    radii: [0.0; 4],
                    color: Color([150, 32, 32, 255]),
                });
                self.words(words);
            }
        }
        self.out.push_str("</g>\n");
    }

    fn rect(&mut self, rect: &Rect, more: &str) {
        let _ = write!(
            self.out,
            r#"<rect x="{}" y="{}" width="{}" height="{}"{more}/>"#,
            Num(rect.left),
            Num(rect.top),
            Num(rect.width()),
            Num(rect.height()),
        );
    }

    fn rect_of_image(&mut self, place: &Rect, file: &str) {
        let _ = write!(
            self.out,
            r#"<image x="{}" y="{}" width="{}" height="{}" xlink:href="{file}"/>"#,
            Num(place.left),
            Num(place.top),
            Num(place.width()),
            Num(place.height()),
        );
    }

    fn rounded(&mut self, shape: &Rounded) {
        if shape.color.0[3] == 0 {
            return;
        }
        let r = &shape.rect;
        let [tl, tr, br, bl] = shape.radii.map(|radius| radius.max(0.0));
        if tl == tr && tr == br && br == bl {
            let more = format!(r#" rx="{}"{}"#, Num(tl), fill(shape.color));
            self.rect(r, &more);
            return;
        }
        let corner = |radius: f64, x: f64, y: f64| {
            format!("A{0} {0} 0 0 1 {1} {2}", Num(radius), Num(x), Num(y))
        };
        let _ = write!(
            self.out,
            r#"<path d="M{} {}H{}{}V{}{}H{}{}V{}{}Z"{}/>"#,
            Num(r.left + tl),
            Num(r.top),
            Num(r.right - tr),
            corner(tr, r.right, r.top + tr),
            Num(r.bottom - br),
            corner(br, r.right - br, r.bottom),
            Num(r.left + bl),
            corner(bl, r.left, r.bottom - bl),
            Num(r.top + tl),
            corner(tl, r.left + tl, r.top),
            fill(shape.color),
        );
    }

    fn band(&mut self, band: Option<&Band>) {
        if let Some(band) = band {
            self.rounded(&band.shape);
            self.words(&band.words);
        }
    }

    fn words(&mut self, laid: &Laid) {
        for (rect, color) in &laid.boxes {
            self.rect(rect, &fill(*color));
        }
        if let Some(color) = laid.border_color {
            for border in &laid.borders {
                self.rect(border, &fill(color));
            }
        }
        for row in &laid.rows {
            for (rect, color) in &row.highlights {
                self.rect(rect, &fill(*color));
            }
            for piece in &row.pieces {
                let lines = match (piece.underline, piece.strike) {
                    (true, true) => "underline line-through",
                    (true, false) => "underline",
                    (false, true) => "line-through",
                    (false, false) => "",
                };
                self.letters(
                    &piece.text,
                    piece.font,
                    piece.at,
                    piece.width,
                    piece.color,
                    lines,
                );
            }
        }
        for marker in &laid.markers {
            self.letters(
                &marker.text,
                marker.font,
                marker.at,
                marker.width,
                marker.color,
                "",
            );
        }
        for task in &laid.tasks {
            let (c, r) = (task.rect.center(), task.rect.width() * 0.42);
            let width = task.rect.width() * 0.085;
            let line = paint("stroke", task.color);
            let more = format!(r#" fill="none" stroke-width="{}"{line}"#, Num(width));
            self.circle(c, r, &more);
            if task.is_done {
                let check = [(-0.45, 0.05), (-0.1, 0.42), (0.52, -0.38)]
                    .map(|(x, y)| Point::new(c.x + x * r, c.y + y * r));
                self.line(&check, width * 1.4, task.color);
            }
        }
        if let Some(finished) = &laid.finished {
            let ink = laid.tasks.first().map_or(Color::WHITE, |task| task.color);
            let em = finished.em;
            let rect = &finished.rect;
            let Color([r, g, b, _]) = ink;
            self.rect(rect, &fill(Color([r, g, b, 14])));
            let middle = Point::new(rect.left + 0.95 * em, rect.center().y);
            let triangle = if finished.is_open {
                [(-0.3, -0.18), (0.3, -0.18), (0.0, 0.22)]
            } else {
                [(-0.18, -0.3), (0.22, 0.0), (-0.18, 0.3)]
            };
            let triangle = triangle.map(|(x, y)| Point::new(middle.x + x * em, middle.y + y * em));
            self.polygon(&triangle, ink);
            let words = format!("{} completed", finished.count);
            let at = Point::new(
                finished.rect.left + 1.55 * em,
                finished.rect.center().y - ASCENT * em * 0.62,
            );
            let font = Font {
                em,
                ..Font::default()
            };
            let width = 0.52 * em * words.len() as f64;
            self.letters(&words, font, at, width, ink, "");
        }
    }

    fn letters(
        &mut self,
        text: &str,
        font: Font,
        at: Point,
        width: f64,
        color: Color,
        lines: &str,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let mut more = fill(color);
        if font.bold {
            more.push_str(r#" font-weight="700""#);
        }
        if font.italic {
            more.push_str(r#" font-style="italic""#);
        }
        if !lines.is_empty() {
            let _ = write!(more, r#" text-decoration="{lines}""#);
        }
        // The width is set, so that another font does not move what comes
        // after it.
        let _ = write!(
            self.out,
            r#"<text x="{}" y="{}" font-family="'Segoe UI', Selawik, sans-serif" font-size="{}" textLength="{}" lengthAdjust="spacingAndGlyphs" xml:space="preserve"{more}>{}</text>"#,
            Num(at.x),
            Num(at.y + ASCENT * font.em),
            Num(font.em),
            Num(width),
            escaped(text),
        );
    }

    fn circle(&mut self, center: Point, radius: f64, more: &str) {
        let _ = write!(
            self.out,
            r#"<circle cx="{}" cy="{}" r="{}"{more}/>"#,
            Num(center.x),
            Num(center.y),
            Num(radius),
        );
    }

    fn line(&mut self, points: &[Point], width: f64, color: Color) {
        let points: Vec<String> = points
            .iter()
            .map(|p| format!("{},{}", Num(p.x), Num(p.y)))
            .collect();
        let _ = write!(
            self.out,
            r#"<polyline points="{}" fill="none" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"{}/>"#,
            points.join(" "),
            Num(width),
            paint("stroke", color),
        );
    }

    fn polygon(&mut self, points: &[Point], color: Color) {
        let points: Vec<String> = points
            .iter()
            .map(|p| format!("{},{}", Num(p.x), Num(p.y)))
            .collect();
        let points = points.join(" ");
        let _ = write!(self.out, r#"<polygon points="{points}"{}/>"#, fill(color));
    }

    fn stroke(&mut self, points: &[Point], width: f64, color: Color, has_arrow: bool) {
        match arrow(points, width).filter(|_| has_arrow) {
            Some((line, head)) => {
                self.line(&line, width, color);
                self.polygon(&head, color);
            }
            None => self.line(points, width, color),
        }
    }

    fn stamp(&mut self, kind: &str, words: Option<&Laid>) {
        if let Some(words) = words {
            let edge = Num(crate::scene::STAMP_SIZE * 0.09);
            let _ = write!(
                self.out,
                r#"<g{} stroke-width="{edge}" stroke-linejoin="round" paint-order="stroke">"#,
                paint("stroke", EDGE),
            );
            self.words(words);
            self.out.push_str("</g>");
            return;
        }
        for shape in shapes(kind) {
            match shape {
                Shape::Fill(points, color) => self.polygon(&points, color),
                Shape::Line(points, width, color) => self.line(&points, width, color),
            }
        }
    }

    fn picture(&mut self, picture: &PictureLook, caption_turn: &Transform) {
        let place = picture.place;
        let size = crate::picture::size_of(&picture.file, picture.page);
        // Other programs do not show a PDF inside a drawing.
        let file = if crate::picture::is_pdf(&picture.file) {
            page_as_png(&picture.file, picture.page).map(|page| encoded(&page))
        } else {
            Some(encoded(&picture.file))
        };
        if let (Some([width, height]), Some(file)) = (size, file) {
            self.clips += 1;
            let clip = self.clips;
            let _ = write!(self.out, r#"<clipPath id="c{clip}">"#);
            self.rect(&place, "");
            let _ = write!(self.out, r#"</clipPath><g clip-path="url(#c{clip})">"#);
            let across = place.width() / picture.crop.width();
            let down = place.height() / picture.crop.height();
            let mut more = String::new();
            if picture.opacity < 1.0 {
                let _ = write!(more, r#" opacity="{}""#, Num(picture.opacity));
            }
            if picture.grayscale {
                more.push_str(r#" style="filter:grayscale(1)""#);
            }
            let _ = write!(
                self.out,
                r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"{more} xlink:href="{file}"/></g>"#,
                Num(place.left - picture.crop.left * across),
                Num(place.top - picture.crop.top * down),
                Num(f64::from(width) * across),
                Num(f64::from(height) * down),
            );
        } else {
            self.rect(&place, &fill(Color::WHITE));
        }
        if let Some((width, color)) = picture.outline {
            let more = format!(
                r#" fill="none" stroke-width="{}"{}"#,
                Num(width),
                paint("stroke", color)
            );
            self.rect(&place, &more);
        }
        if let Some(caption) = &picture.caption {
            let _ = write!(self.out, "<g{}>", matrix(caption_turn));
            self.band(Some(caption));
            self.out.push_str("</g>");
        }
        if let Some(card) = &picture.card {
            self.rounded(&card.shape);
            self.words(&card.title);
            self.words(&card.address);
        }
        if let Some((icon, place)) = &picture.icon {
            let icon = encoded(icon);
            self.rect_of_image(place, &icon);
        }
    }
}
