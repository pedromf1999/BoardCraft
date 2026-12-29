//! Draws a scene, as seen by a camera.

use std::sync::Arc;
use std::time::Duration;

use board_core::board::Color;
use board_core::geom::{Point, Rect, Transform};
use board_core::layout::{Font, LINE_REACH, Laid};
use board_core::scene::{Band, Look, Node, PictureLook, Rounded, STAMP_SIZE, Scene};
use board_core::{scene, stamps};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Context, FontId, Galley, Mesh, Painter, Pos2, Shape, Stroke, pos2, vec2};
use egui_wgpu::RenderState;

use crate::camera::Camera;
use crate::fonts::{family, slants};
use crate::pictures::{Part, Pictures, Request, Seen, Shown};

/// Elements smaller than this on the screen are not drawn.
const SMALLEST: f64 = 0.3;
/// Letters smaller than this are drawn as a faint bar, because nobody can
/// read them, and below `SMALLEST_BAR` not at all.
const SMALLEST_LETTERS: f64 = 2.5;
const SMALLEST_BAR: f64 = 0.5;
/// Letters larger than this are stretched from this size, so that a few of
/// them cannot fill the graphics card's memory.
const LARGEST_LETTERS: f64 = 160.0;
/// Shapes are cut this far outside the window. What is drawn has to stay
/// near it, because the graphics card counts in `f32`.
const CUT_MARGIN: f64 = 64.0;

const OPENING: Color32 = Color32::from_rgb(58, 58, 58);
const UNKNOWN: Color32 = Color32::from_rgb(150, 32, 32);

pub struct BoardPainter {
    pictures: Pictures,
    words: Vec<PlacedLine>,
    reading: bool,
}

/// A line of words waiting to be drawn, and where in the list of shapes.
struct PlacedLine {
    shape: usize,
    galley: Arc<Galley>,
    to_screen: Transform,
    /// The beginnings of words are bold.
    reading: bool,
}

impl BoardPainter {
    pub fn new(render: &RenderState, ctx: &Context) -> Self {
        Self {
            pictures: Pictures::new(render, ctx),
            words: Vec::new(),
            reading: false,
        }
    }

    /// Fast Reading: bold beginnings of the words of notes, for the eyes to
    /// hold on to. No line breaks elsewhere because of it.
    pub fn set_reading(&mut self, on: bool) {
        self.reading = on;
    }

    /// Every picture has been opened as large as it is seen.
    pub fn is_sharp(&self) -> bool {
        self.pictures.is_idle()
    }

    /// Call [`Self::finish`] once everything of a frame is painted.
    pub fn paint(&mut self, painter: &Painter, scene: &Scene, camera: &Camera) {
        self.pictures.begin_frame();
        self.with_canvas(painter, |canvas, pictures| {
            for node in &scene.nodes {
                canvas.node(node, &camera.to_screen(&node.to_board), pictures);
            }
        });
    }

    /// Paints one element at a place of its own. `to_screen` leads to points
    /// from the middle of what the painter paints on.
    pub fn paint_node(&mut self, painter: &Painter, node: &Node, to_screen: &Transform) {
        self.with_canvas(painter, |canvas, pictures| {
            canvas.node(node, to_screen, pictures);
        });
    }

    pub fn paint_stamp(
        &mut self,
        painter: &Painter,
        kind: &str,
        words: Option<&Laid>,
        to_screen: &Transform,
    ) {
        self.with_canvas(painter, |canvas, _| canvas.stamp(kind, words, to_screen));
    }

    pub fn paint_line(
        &mut self,
        painter: &Painter,
        points: &[Point],
        (width, color): (f64, Color),
        fill: Option<Color>,
        has_arrow: bool,
        to_screen: &Transform,
    ) {
        self.with_canvas(painter, |canvas, _| {
            if let Some(fill) = fill {
                canvas.polygon(points.iter().copied(), color32(fill), to_screen);
            }
            if has_arrow {
                canvas.arrow(points, width, color, to_screen);
            } else {
                canvas.stroke(points, width, color, to_screen);
            }
        });
    }

    /// Asks for the pictures that were missing in this frame.
    pub fn finish(&mut self, ctx: &Context) {
        self.pictures.end_frame();
        if let Some(wait) = self.pictures.next_release() {
            // A still window would otherwise keep them for ever.
            ctx.request_repaint_after(wait + Duration::from_millis(100));
        }
    }

    fn with_canvas(
        &mut self,
        painter: &Painter,
        paint: impl FnOnce(&mut Canvas<'_>, &mut Pictures),
    ) {
        let window = painter.clip_rect();
        let mut canvas = Canvas {
            painter,
            middle: window.center(),
            visible: Rect::new(
                f64::from(-window.width()) / 2.0,
                f64::from(-window.height()) / 2.0,
                f64::from(window.width()) / 2.0,
                f64::from(window.height()) / 2.0,
            )
            .grown(CUT_MARGIN),
            shapes: Vec::new(),
            words: &mut self.words,
            reading: self.reading,
            in_note: false,
        };
        paint(&mut canvas, &mut self.pictures);
        let mut shapes = canvas.shapes;
        self.fill_in_words(painter, &mut shapes);
        painter.extend(shapes);
    }

    /// Makes the shapes of all words, once every letter has its place in the
    /// texture that holds them: adding letters can change its size.
    fn fill_in_words(&mut self, painter: &Painter, shapes: &mut [Shape]) {
        let size = painter.ctx().fonts(|fonts| fonts.font_image_size());
        let to_texture = vec2(1.0 / size[0] as f32, 1.0 / size[1] as f32);
        let middle = painter.clip_rect().center();
        for line in self.words.drain(..) {
            let mut mesh = Mesh::default();
            for row in &line.galley.rows {
                let first = mesh.vertices.len() as u32;
                let letters = &row.row.visuals.mesh;
                mesh.indices
                    .extend(letters.indices.iter().map(|index| index + first));
                let place = |vertex: &egui::epaint::Vertex, by: f32| {
                    let at = row.pos + vertex.pos.to_vec2() + vec2(by, 0.0);
                    let at = line
                        .to_screen
                        .apply(Point::new(f64::from(at.x), f64::from(at.y)));
                    egui::epaint::Vertex {
                        pos: middle + vec2(at.x as f32, at.y as f32),
                        uv: (vertex.uv.to_vec2() * to_texture).to_pos2(),
                        color: vertex.color,
                    }
                };
                mesh.vertices
                    .extend(letters.vertices.iter().map(|vertex| place(vertex, 0.0)));
                if line.reading {
                    // The same letters again, a little to each side: bolder,
                    // and exactly as wide.
                    let by = 0.028 * row.row.glyphs.first().map_or(0.0, |g| g.font_height);
                    for first in bold_letters(&row.row.glyphs) {
                        let first = first as usize;
                        let Some(corners) = letters.vertices.get(first..first + 4) else {
                            continue;
                        };
                        for by in [-by, by] {
                            let start = mesh.vertices.len() as u32;
                            mesh.vertices.extend(corners.iter().map(|v| place(v, by)));
                            mesh.add_triangle(start, start + 1, start + 2);
                            mesh.add_triangle(start + 2, start + 1, start + 3);
                        }
                    }
                }
            }
            shapes[line.shape] = Shape::mesh(mesh);
        }
    }
}

/// Where the bold letters of Fast Reading start in the list of corners.
fn bold_letters(glyphs: &[egui::epaint::text::Glyph]) -> Vec<u32> {
    let mut found = Vec::new();
    for word in glyphs.split(|glyph| !glyph.chr.is_alphanumeric()) {
        let count = match word.len() {
            0..=3 => 1,
            4 => 2,
            5..=6 => 3,
            7..=8 => 4,
            9..=10 => 5,
            _ => 6,
        };
        let bold = word.iter().take(count);
        found.extend(
            bold.filter(|g| !g.uv_rect.is_nothing())
                .map(|g| g.first_vertex),
        );
    }
    found
}

/// One frame being drawn. Positions are in points from the middle of the
/// window, in `f64`, until the moment they become shapes.
struct Canvas<'a> {
    painter: &'a Painter,
    middle: Pos2,
    visible: Rect,
    shapes: Vec<Shape>,
    words: &'a mut Vec<PlacedLine>,
    reading: bool,
    /// The words are those of a note, and not a title.
    in_note: bool,
}

impl Canvas<'_> {
    fn node(&mut self, node: &Node, to_screen: &Transform, pictures: &mut Pictures) {
        let extent = to_screen.bounds_of(&node.bounds);
        let seen = to_screen.is_finite()
            && extent.width().max(extent.height()) >= SMALLEST
            && extent.intersect(self.visible).is_some();
        match &*node.look {
            Look::Picture(picture) => self.picture(node, picture, to_screen, seen, pictures),
            _ if !seen => {}
            Look::Note {
                shape,
                title,
                body,
                mail,
                ..
            } => {
                self.box_and_title(shape, title.as_ref(), to_screen);
                self.in_note = true;
                self.laid(body, to_screen);
                self.in_note = false;
                if let (Some(place), Some(title)) = (mail, title) {
                    self.envelope(place, title.shape.color.ink(), to_screen);
                }
            }
            Look::Group { shape, title, .. } => {
                self.box_and_title(shape, title.as_ref(), to_screen);
            }
            Look::Stroke {
                points,
                width,
                color,
                fill,
                has_arrow,
            } => {
                if let Some(fill) = fill {
                    self.polygon(points.iter().copied(), color32(*fill), to_screen);
                }
                if *has_arrow {
                    self.arrow(points, *width, *color, to_screen);
                } else {
                    self.stroke(points, *width, *color, to_screen);
                }
            }
            Look::Stamp { kind, words } => self.stamp(kind, words.as_ref(), to_screen),
            Look::Unknown { shape, words } => {
                self.polygon(shape.corners(), UNKNOWN, to_screen);
                self.laid(words, to_screen);
            }
        }
    }

    /// The box goes on under its title, so that no line shows between them.
    fn box_and_title(&mut self, shape: &Rounded, title: Option<&Band>, to_screen: &Transform) {
        match title {
            Some(title) if shape.color.0[3] == 255 => {
                let mut whole = shape.clone();
                whole.rect = whole.rect.union(title.shape.rect);
                whole.radii[0] = title.shape.radii[0];
                whole.radii[1] = title.shape.radii[1];
                self.rounded(&whole, to_screen);
            }
            _ => self.rounded(shape, to_screen),
        }
        if let Some(title) = title {
            self.band(title, to_screen);
        }
    }

    fn picture(
        &mut self,
        node: &Node,
        look: &PictureLook,
        to_screen: &Transform,
        seen: bool,
        pictures: &mut Pictures,
    ) {
        // Pictures out of sight are asked for too, so that their small
        // copies are ready when the board moves.
        let pixels = f64::from(self.painter.pixels_per_point());
        let across = to_screen.a.hypot(to_screen.b);
        let down = to_screen.c.hypot(to_screen.d);
        let place = &look.place;
        let size = (across * place.width()).max(down * place.height());
        let shown = pictures.show(&Request {
            id: (
                node.id,
                Part::Page {
                    page: look.page,
                    grayscale: look.grayscale,
                },
            ),
            file: &look.file,
            seen: seen.then_some(Seen {
                scale: across.max(down) * pixels,
                size,
            }),
        });
        if !seen {
            return;
        }
        match shown {
            Shown::Texture { id, full_size } => {
                let from_crop = Transform {
                    x0: place.left - look.crop.left,
                    y0: place.top - look.crop.top,
                    ..Transform::IDENTITY
                };
                let to_screen = from_crop.then(to_screen);
                self.textured(id, &look.crop, full_size, look.opacity, &to_screen);
            }
            Shown::Opening => self.polygon(place.corners(), OPENING, to_screen),
            Shown::Broken => self.polygon(place.corners(), UNKNOWN, to_screen),
        }
        if let Some((width, color)) = &look.outline {
            let [a, b, c, d] = place.corners();
            self.stroke(&[a, b, c, d, a], *width, *color, to_screen);
        }
        if let Some(caption) = &look.caption {
            self.in_note = true;
            self.band(caption, &node.caption_turn.then(to_screen));
            self.in_note = false;
        }
        if let Some(card) = &look.card {
            self.rounded(&card.shape, to_screen);
            self.laid(&card.title, to_screen);
            self.laid(&card.address, to_screen);
        }
        if let Some((file, rect)) = &look.icon {
            self.icon(node.id, file, rect, to_screen, pictures);
        }
    }

    /// A website's icon, on a white square so that it can be seen on any
    /// picture.
    fn icon(
        &mut self,
        id: i64,
        file: &Arc<[u8]>,
        rect: &Rect,
        to_screen: &Transform,
        pictures: &mut Pictures,
    ) {
        let on_screen = rect.width() * to_screen.scale();
        let scale = on_screen * f64::from(self.painter.pixels_per_point()) / 128.0;
        let shown = pictures.show(&Request {
            id: (id, Part::Icon),
            file,
            seen: Some(Seen {
                scale,
                size: on_screen,
            }),
        });
        let Shown::Texture { id, full_size } = shown else {
            return;
        };
        if on_screen < 3.0 {
            return;
        }
        let radius = 0.2 * rect.width();
        let edge = Rounded {
            rect: rect.grown(0.02 * rect.width()),
            radii: [radius; 4],
            color: Color([0, 0, 0, 60]),
        };
        self.rounded(&edge, to_screen);
        let square = Rounded {
            rect: *rect,
            color: Color::WHITE,
            ..edge
        };
        self.rounded(&square, to_screen);
        let [width, height] = full_size.map(f64::from);
        let inside = rect.grown(-0.14 * rect.width());
        let scale = inside.width() / width.max(height);
        let to_square = Transform {
            a: scale,
            d: scale,
            x0: rect.center().x - width * scale / 2.0,
            y0: rect.center().y - height * scale / 2.0,
            ..Transform::IDENTITY
        };
        let whole = Rect::new(0.0, 0.0, width, height);
        self.textured(id, &whole, full_size, 1.0, &to_square.then(to_screen));
    }

    /// The part of a picture that is in the window, as two triangles.
    fn textured(
        &mut self,
        texture: egui::TextureId,
        crop: &Rect,
        full_size: [u32; 2],
        opacity: f64,
        to_screen: &Transform,
    ) {
        let part = to_screen
            .inverse()
            .and_then(|back| crop.intersect(back.bounds_of(&self.visible)));
        let Some(part) = part else {
            return;
        };
        let mut mesh = Mesh::with_texture(texture);
        let alpha = (opacity * 255.0).round() as u8;
        let [width, height] = full_size.map(f64::from);
        for corner in part.corners() {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: self.on_screen(to_screen.apply(corner)),
                uv: pos2((corner.x / width) as f32, (corner.y / height) as f32),
                color: Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha),
            });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.shapes.push(Shape::mesh(mesh));
    }

    fn band(&mut self, band: &Band, to_screen: &Transform) {
        self.rounded(&band.shape, to_screen);
        self.laid(&band.words, to_screen);
    }

    fn rounded(&mut self, shape: &Rounded, to_screen: &Transform) {
        let largest = shape.radii.into_iter().fold(0.0, f64::max) * to_screen.scale();
        // Enough steps that the corner looks round, and no more.
        let steps = (largest.sqrt() * 2.0).ceil().clamp(1.0, 48.0) as usize;
        let rect = &shape.rect;
        let inward = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        let mut points = Vec::with_capacity(4 * (steps + 1));
        for (quarter, corner) in rect.corners().into_iter().enumerate() {
            let radius = shape.radii[quarter];
            if radius <= 0.0 || largest < 0.5 {
                points.push(corner);
                continue;
            }
            let (right, down) = inward[quarter];
            let center = Point::new(corner.x + right * radius, corner.y + down * radius);
            points.extend((0..=steps).map(|step| {
                let turn = quarter as f64 + 2.0 + step as f64 / steps as f64;
                let (sin, cos) = (turn * std::f64::consts::FRAC_PI_2).sin_cos();
                Point::new(center.x + cos * radius, center.y + sin * radius)
            }));
        }
        self.polygon(points, color32(shape.color), to_screen);
    }

    /// Fills a shape without hollows.
    fn polygon(
        &mut self,
        points: impl IntoIterator<Item = Point>,
        color: Color32,
        to_screen: &Transform,
    ) {
        let points = points.into_iter().map(|p| to_screen.apply(p)).collect();
        let points = cut_polygon(points, &self.visible);
        if points.len() >= 3 {
            let points = points.into_iter().map(|p| self.on_screen(p)).collect();
            self.shapes
                .push(Shape::convex_polygon(points, color, Stroke::NONE));
        }
    }

    fn stroke(&mut self, points: &[Point], width: f64, color: Color, to_screen: &Transform) {
        let width = width * to_screen.scale();
        let room = self.visible.grown(width.min(1e5));
        let stroke = Stroke::new(width.min(1e5) as f32, color32(color));
        let mut line: Vec<Pos2> = Vec::new();
        let mut finish = |line: &mut Vec<Pos2>| {
            if line.len() >= 2 {
                self.shapes.push(Shape::line(std::mem::take(line), stroke));
            }
            line.clear();
        };
        let middle = self.middle;
        let place = |p: Point| middle + vec2(p.x as f32, p.y as f32);
        for pair in points.windows(2) {
            let (from, to) = (to_screen.apply(pair[0]), to_screen.apply(pair[1]));
            let Some((start, end)) = cut_segment(from, to, &room) else {
                finish(&mut line);
                continue;
            };
            if start != from {
                finish(&mut line);
            }
            if line.is_empty() {
                line.push(place(start));
            }
            let end_on_screen = place(end);
            // Far away, hundreds of points fall on one pixel.
            let moved = line
                .last()
                .is_some_and(|last| last.distance(end_on_screen) >= 0.25);
            if moved {
                line.push(end_on_screen);
            }
            if end != to {
                finish(&mut line);
            }
        }
        finish(&mut line);
    }

    fn arrow(&mut self, points: &[Point], width: f64, color: Color, to_screen: &Transform) {
        if let Some((line, head)) = scene::arrow(points, width) {
            self.stroke(&line, width, color, to_screen);
            self.polygon(head, color32(color), to_screen);
        }
    }

    fn envelope(&mut self, place: &Rect, color: Color, to_screen: &Transform) {
        if place.width() * to_screen.scale() < 3.0 {
            return;
        }
        let at = |x: f64, y: f64| {
            let (width, height) = (place.width(), place.height());
            Point::new(place.left + x * width, place.top + y * height)
        };
        let width = place.width() * 0.08;
        let [a, b, c, d] = [at(0.0, 0.16), at(1.0, 0.16), at(1.0, 0.86), at(0.0, 0.86)];
        self.round_stroke(&[a, b, c, d, a], width, color, to_screen);
        self.round_stroke(&[a, at(0.5, 0.58), b], width, color, to_screen);
    }

    fn stamp(&mut self, kind: &str, words: Option<&Laid>, to_screen: &Transform) {
        let size = STAMP_SIZE * to_screen.scale();
        if let Some(words) = words {
            if size >= SMALLEST_LETTERS {
                // The dark edge that makes it readable on any picture.
                let edge = STAMP_SIZE * 0.045;
                for turn in 0..12 {
                    let (sin, cos) = (f64::from(turn) * std::f64::consts::TAU / 12.0).sin_cos();
                    let moved = Transform {
                        x0: edge * cos,
                        y0: edge * sin,
                        ..Transform::IDENTITY
                    };
                    self.laid_in(words, &moved.then(to_screen), Some(stamps::EDGE));
                }
            }
            self.laid(words, to_screen);
            return;
        }
        for shape in stamps::shapes(kind) {
            match shape {
                stamps::Shape::Fill(points, color) => {
                    self.polygon(points, color32(color), to_screen);
                }
                stamps::Shape::Line(points, width, color) => {
                    self.round_stroke(&points, width, color, to_screen);
                }
            }
        }
    }

    /// A line with round ends and corners.
    pub(crate) fn round_stroke(
        &mut self,
        points: &[Point],
        width: f64,
        color: Color,
        to_screen: &Transform,
    ) {
        self.stroke(points, width, color, to_screen);
        if width * to_screen.scale() < 2.0 {
            return;
        }
        for &point in points {
            let half = width / 2.0;
            let dot = Rounded {
                rect: Rect::new(point.x, point.y, point.x, point.y).grown(half),
                radii: [half; 4],
                color,
            };
            self.rounded(&dot, to_screen);
        }
    }

    fn laid(&mut self, laid: &Laid, to_screen: &Transform) {
        self.laid_in(laid, to_screen, None);
    }

    /// Draws words with everything around them: `paint` instead of their
    /// own colours, if given.
    fn laid_in(&mut self, laid: &Laid, to_screen: &Transform, paint: Option<Color>) {
        for (rect, color) in &laid.boxes {
            self.polygon(rect.corners(), color32(*color), to_screen);
        }
        for row in &laid.rows {
            for (rect, color) in &row.highlights {
                self.polygon(rect.corners(), color32(*color), to_screen);
            }
        }
        let border = laid.border_color.unwrap_or(Color::WHITE);
        let is_chosen = ![Color::BLACK, Color::WHITE].contains(&border);
        // Lines nobody gave a colour stay behind the words.
        let border = color32(border).gamma_multiply(if is_chosen { 1.0 } else { 0.55 });
        for rect in &laid.borders {
            self.thin(rect, border, to_screen);
        }
        for marker in &laid.markers {
            let color = paint.unwrap_or(marker.color);
            self.letters(
                &marker.text,
                marker.font,
                marker.at,
                marker.width,
                color,
                to_screen,
            );
        }
        for task in &laid.tasks {
            self.task(task.rect, task.is_done, task.color, to_screen);
        }
        if let Some(finished) = &laid.finished {
            self.finished(finished, laid, to_screen);
        }
        for row in &laid.rows {
            for piece in &row.pieces {
                let color = paint.unwrap_or(piece.color);
                self.letters(
                    &piece.text,
                    piece.font,
                    piece.at,
                    piece.width,
                    color,
                    to_screen,
                );
                let em = piece.font.em;
                let baseline = piece.at.y + board_core::layout::ASCENT * em;
                let mut line = |y: f64| {
                    let rect = Rect::from_size(piece.at.x, y, piece.width, 0.065 * em);
                    self.thin(&rect, color32(color), to_screen);
                };
                if piece.underline {
                    line(baseline + 0.09 * em);
                }
                if piece.strike {
                    line(baseline - 0.3 * em);
                }
            }
        }
    }

    /// A line that is a box too thin to see from far away. It fades instead
    /// of flickering.
    fn thin(&mut self, rect: &Rect, color: Color32, to_screen: &Transform) {
        let thickness = rect.width().min(rect.height()) * to_screen.scale();
        let length = rect.width().max(rect.height()) * to_screen.scale();
        if length < 2.0 || thickness < 0.04 {
            return;
        }
        if thickness >= 1.0 {
            self.polygon(rect.corners(), color, to_screen);
            return;
        }
        let grow = (1.0 - thickness) / to_screen.scale() / 2.0;
        let thicker = if rect.width() < rect.height() {
            Rect::new(rect.left - grow, rect.top, rect.right + grow, rect.bottom)
        } else {
            Rect::new(rect.left, rect.top - grow, rect.right, rect.bottom + grow)
        };
        self.polygon(
            thicker.corners(),
            color.gamma_multiply(thickness as f32),
            to_screen,
        );
    }

    fn task(&mut self, rect: Rect, is_done: bool, color: Color, to_screen: &Transform) {
        let size = rect.width() * to_screen.scale();
        if size < 2.0 {
            return;
        }
        let [r, g, b, _] = color.0;
        let faint = Color([r, g, b, 140]);
        let middle = rect.center();
        let radius = rect.width() * 0.42;
        let around: Vec<Point> = (0..=28)
            .map(|step| {
                let (sin, cos) = (f64::from(step) * std::f64::consts::TAU / 28.0).sin_cos();
                Point::new(middle.x + cos * radius, middle.y + sin * radius)
            })
            .collect();
        let width = rect.width() * 0.085;
        self.stroke(&around, width, faint, to_screen);
        if is_done {
            let at = |x: f64, y: f64| Point::new(middle.x + x * radius, middle.y + y * radius);
            let check = [at(-0.45, 0.05), at(-0.1, 0.42), at(0.52, -0.38)];
            self.round_stroke(&check, width * 1.4, Color([r, g, b, 220]), to_screen);
        }
    }

    /// The band over finished tasks: a small triangle, and how many.
    fn finished(
        &mut self,
        finished: &board_core::layout::Finished,
        laid: &Laid,
        to_screen: &Transform,
    ) {
        let em = finished.em;
        if em * to_screen.scale() < SMALLEST_BAR {
            return;
        }
        let ink = laid
            .tasks
            .first()
            .map(|task| task.color)
            .or_else(|| Some(laid.rows.first()?.pieces.first()?.color))
            .unwrap_or(Color::WHITE);
        let [r, g, b, _] = ink.0;
        let rect = &finished.rect;
        self.polygon(rect.corners(), color32(Color([r, g, b, 14])), to_screen);
        let faint = Color([r, g, b, 170]);
        let middle = Point::new(rect.left + 0.95 * em, rect.center().y);
        let at = |x: f64, y: f64| Point::new(middle.x + x * em, middle.y + y * em);
        let triangle = if finished.is_open {
            [at(-0.28, -0.16), at(0.28, -0.16), at(0.0, 0.2)]
        } else {
            [at(-0.16, -0.28), at(0.2, 0.0), at(-0.16, 0.28)]
        };
        self.polygon(triangle, color32(faint), to_screen);
        let words = format!("{} completed", finished.count);
        let width = 0.52 * em * words.len() as f64;
        let left = Point::new(
            rect.left + 1.55 * em,
            rect.center().y - LINE_REACH * em / 2.0,
        );
        let font = Font {
            em,
            ..Font::default()
        };
        self.letters(&words, font, left, width, faint, to_screen);
    }

    /// Letters of one look. `at` is their top left.
    fn letters(
        &mut self,
        text: &str,
        font: Font,
        at: Point,
        width: f64,
        color: Color,
        to_screen: &Transform,
    ) {
        let em = font.em;
        let size = em * to_screen.scale();
        if size < SMALLEST_BAR || text.trim().is_empty() {
            return;
        }
        let color = color32(color);
        let place = Rect::from_size(at.x, at.y, width, em * LINE_REACH);
        if to_screen
            .bounds_of(&place)
            .intersect(self.visible)
            .is_none()
        {
            return;
        }
        if size < SMALLEST_LETTERS {
            let bar = Rect::from_size(at.x, at.y + 0.55 * em, width, 0.4 * em);
            self.polygon(bar.corners(), color.gamma_multiply(0.45), to_screen);
            return;
        }
        // Letters are kept at a few sizes, each a little larger than the one
        // before, and shrunk to the exact one. Otherwise every step of a
        // zoom would draw all of them anew.
        let kept = (size.log2() * 8.0).ceil() / 8.0;
        let kept = kept.exp2().min(LARGEST_LETTERS);
        let id = FontId::new(kept as f32, family(font));
        let mut look = TextFormat::simple(id, color);
        look.italics = slants(font);
        let mut job = LayoutJob::single_section(text.to_owned(), look);
        job.wrap.max_width = f32::INFINITY;
        let galley = self.painter.layout_job(job);
        let shrink = em / kept;
        let in_place = Transform {
            a: shrink,
            d: shrink,
            x0: at.x,
            y0: at.y,
            ..Transform::IDENTITY
        };
        self.words.push(PlacedLine {
            shape: self.shapes.len(),
            galley,
            to_screen: in_place.then(to_screen),
            reading: self.reading && self.in_note && !font.bold,
        });
        self.shapes.push(Shape::Noop);
    }

    fn on_screen(&self, p: Point) -> Pos2 {
        self.middle + vec2(p.x as f32, p.y as f32)
    }
}

fn color32(color: Color) -> Color32 {
    let [r, g, b, a] = color.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The part of a shape inside `room`, one side at a time.
fn cut_polygon(mut points: Vec<Point>, room: &Rect) -> Vec<Point> {
    let depths: [&dyn Fn(Point) -> f64; 4] = [
        &|p| p.x - room.left,
        &|p| room.right - p.x,
        &|p| p.y - room.top,
        &|p| room.bottom - p.y,
    ];
    for depth in depths {
        if points.iter().all(|p| depth(*p) >= 0.0) {
            continue;
        }
        let mut kept = Vec::with_capacity(points.len() + 1);
        for (at, &to) in points.iter().enumerate() {
            let from = points[(at + points.len() - 1) % points.len()];
            let (a, b) = (depth(from), depth(to));
            if (a >= 0.0) != (b >= 0.0) {
                kept.push(from.towards(to, a / (a - b)));
            }
            if b >= 0.0 {
                kept.push(to);
            }
        }
        points = kept;
    }
    points
}

/// The part of a line inside `room`. An end that is inside comes back
/// exactly as it was.
fn cut_segment(from: Point, to: Point, room: &Rect) -> Option<(Point, Point)> {
    let (mut start, mut end) = (0.0_f64, 1.0_f64);
    let depths = [
        (from.x - room.left, to.x - room.left),
        (room.right - from.x, room.right - to.x),
        (from.y - room.top, to.y - room.top),
        (room.bottom - from.y, room.bottom - to.y),
    ];
    for (a, b) in depths {
        if a < 0.0 && b < 0.0 {
            return None;
        }
        if a < 0.0 {
            start = start.max(a / (a - b));
        } else if b < 0.0 {
            end = end.min(a / (a - b));
        }
    }
    (start <= end).then(|| {
        let at = |t: f64| from.towards(to, t);
        (
            if start == 0.0 { from } else { at(start) },
            if end == 1.0 { to } else { at(end) },
        )
    })
}
