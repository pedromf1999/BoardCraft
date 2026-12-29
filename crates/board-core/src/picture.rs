//! Opening a picture at the size it is seen.

mod pdf;

use std::io::Cursor;

use image::{ImageDecoder, ImageReader};

/// A picture and its smaller copies, each half the size of the one before,
/// down to a single pixel. A graphics card picks between them, so a big
/// picture seen small neither flickers nor wastes memory.
pub struct Pyramid {
    /// The size of the whole picture, before halving.
    pub full_size: [u32; 2],
    pub levels: Vec<Level>,
}

pub struct Level {
    pub size: [u32; 2],
    /// Red, green, blue and opacity, with the colours already multiplied by
    /// the opacity.
    pub pixels: Vec<u8>,
}

/// The size of a picture halved `times` times.
pub fn halved(size: [u32; 2], times: u32) -> [u32; 2] {
    size.map(|side| side.checked_shr(times).unwrap_or(0).max(1))
}

pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|part| part == b"%PDF-")
}

/// What the file of a picture ends in.
pub fn file_ending(bytes: &[u8]) -> &'static str {
    if is_pdf(bytes) {
        return "pdf";
    }
    match image::guess_format(bytes) {
        Ok(format) => format.extensions_str().first().copied().unwrap_or("img"),
        Err(_) => "img",
    }
}

/// Units of a PDF for each of its points. Crops are stored in these.
const PDF_UNITS: u32 = 2;
/// Pixels for each of these units when it is seen from close by.
const PDF_DETAIL: u32 = 2;

/// The size in pixels, read from the first bytes alone; of a PDF, the
/// size of that page in its units.
pub fn size_of(bytes: &[u8], page: u32) -> Option<[u32; 2]> {
    if is_pdf(bytes) {
        return pdf::size_of(bytes, page);
    }
    let (width, height) = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    Some([width, height])
}

/// How many pages a PDF has. Every other picture is one page.
pub fn page_count(bytes: &[u8]) -> u32 {
    if is_pdf(bytes) {
        pdf::page_count(bytes)
    } else {
        1
    }
}

/// Pixels for each unit of [`size_of`] in the largest copy.
pub fn detail(bytes: &[u8]) -> u32 {
    if is_pdf(bytes) { PDF_DETAIL } else { 1 }
}

/// Opens a picture, starting from the size it has after `skip` halvings.
/// `None` when it cannot be read.
pub fn open(bytes: &[u8], page: u32, skip: u32, grayscale: bool) -> Option<Pyramid> {
    // A PDF is drawn at the size that is wanted, not larger and halved.
    let ([width, height], mut pixels) = pixels_of(bytes, page, skip)?;
    let skip = if is_pdf(bytes) { 0 } else { skip };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        if grayscale {
            let gray =
                (u32::from(pixel[0]) * 77 + u32::from(pixel[1]) * 150 + u32::from(pixel[2]) * 29)
                    >> 8;
            pixel[..3].fill(gray as u8);
        }
        if pixel[3] != 255 {
            let alpha = u16::from(pixel[3]);
            for part in &mut pixel[..3] {
                *part = ((u16::from(*part) * alpha + 127) / 255) as u8;
            }
        }
    }

    let full_size = [width, height];
    let mut level = Level {
        size: full_size,
        pixels,
    };
    let mut levels = Vec::new();
    for done in 0.. {
        let last = level.size == [1, 1];
        let next = (!last).then(|| half(&level));
        if done >= skip || last {
            levels.push(level);
        }
        match next {
            Some(smaller) => level = smaller,
            None => break,
        }
    }
    Some(Pyramid { full_size, levels })
}

/// The size and the pixels of a picture as its file has them: the colours
/// are not multiplied by the opacity. `skip` is only for PDFs.
pub fn pixels_of(bytes: &[u8], page: u32, skip: u32) -> Option<([u32; 2], Vec<u8>)> {
    if is_pdf(bytes) {
        return pdf::draw(bytes, page, skip);
    }
    let decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (width, height) = decoder.dimensions();
    let picture = image::DynamicImage::from_decoder(decoder).ok()?;
    Some(([width, height], picture.into_rgba8().into_raw()))
}

/// Half the size, each pixel the average of the four it replaces.
fn half(from: &Level) -> Level {
    let [width, height] = from.size.map(|side| side as usize);
    let size = halved(from.size, 1);
    let [new_width, new_height] = size.map(|side| side as usize);
    let mut pixels = vec![0; new_width * new_height * 4];
    for (y, row) in pixels.chunks_exact_mut(new_width * 4).enumerate() {
        let row_at = |y: usize| &from.pixels[y * width * 4..][..width * 4];
        let upper = row_at(2 * y);
        let lower = row_at((2 * y + 1).min(height - 1));
        if width >= 2 {
            let pairs = upper
                .as_chunks::<8>()
                .0
                .iter()
                .zip(lower.as_chunks::<8>().0);
            for (to, (a, b)) in row.as_chunks_mut::<4>().0.iter_mut().zip(pairs) {
                for i in 0..4 {
                    let sum = u16::from(a[i])
                        + u16::from(a[i + 4])
                        + u16::from(b[i])
                        + u16::from(b[i + 4]);
                    to[i] = ((sum + 2) / 4) as u8;
                }
            }
        } else {
            for i in 0..4 {
                row[i] = u16::from(upper[i]).midpoint(u16::from(lower[i])) as u8;
            }
        }
    }
    Level { size, pixels }
}

/// The same picture as a JPEG file, when that is clearly smaller. `None`
/// for those that would lose something else: PDFs and see-through ones.
pub fn as_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    if is_pdf(bytes) {
        return None;
    }
    let decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let picture = image::DynamicImage::from_decoder(decoder).ok()?;
    if picture.color().has_alpha() && picture.to_rgba8().pixels().any(|p| p.0[3] < 255) {
        return None;
    }
    let mut file = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, JPEG_QUALITY)
        .encode_image(&picture.into_rgb8())
        .ok()?;
    (file.len() * 10 < bytes.len() * 8).then_some(file)
}

/// The part of a picture that shows, as a JPEG file for someone who only
/// looks at it: no side longer than `longest` pixels, and white where it is
/// see-through. `crop` is left, top, width and height, in the units of
/// [`size_of`].
pub fn to_look_at(
    bytes: &[u8],
    page: u32,
    crop: Option<[f64; 4]>,
    longest: u32,
) -> Option<Vec<u8>> {
    let mut detail = 1.0;
    let whole = if is_pdf(bytes) {
        // Drawn about as large as it is wanted, not larger and made smaller.
        let units = size_of(bytes, page)?.map(f64::from);
        let [across, down] = crop.map_or(units, |[_, _, across, down]| [across, down]);
        let pixels = across.max(down) * f64::from(PDF_DETAIL);
        let skip = (pixels / f64::from(longest.max(1))).log2().max(0.0) as u32;
        let ([width, height], pixels) = pdf::draw(bytes, page, skip)?;
        detail = f64::from(width) / units[0];
        image::RgbaImage::from_raw(width, height, pixels)?
    } else {
        let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format();
        let decoder = reader.ok()?.into_decoder().ok()?;
        image::DynamicImage::from_decoder(decoder)
            .ok()?
            .into_rgba8()
    };
    let (width, height) = whole.dimensions();
    let part = crop.map_or([0, 0, width, height], |crop| {
        let [left, top, across, down] = crop.map(|side| side * detail);
        let within = |at: f64, most: u32| at.round().clamp(0.0, f64::from(most)) as u32;
        let (x, y) = (within(left, width - 1), within(top, height - 1));
        let (right, bottom) = (within(left + across, width), within(top + down, height));
        [
            x,
            y,
            right.saturating_sub(x).max(1),
            bottom.saturating_sub(y).max(1),
        ]
    });
    let [x, y, width, height] = part;
    let mut shown = image::imageops::crop_imm(&whole, x, y, width, height).to_image();
    let smaller = f64::from(longest) / f64::from(width.max(height));
    if smaller < 1.0 {
        let side = |side: u32| ((f64::from(side) * smaller).round() as u32).max(1);
        shown = image::imageops::thumbnail(&shown, side(width), side(height));
    }
    let mut on_white = image::RgbImage::new(shown.width(), shown.height());
    for (to, from) in on_white.pixels_mut().zip(shown.pixels()) {
        let [r, g, b, a] = from.0.map(u16::from);
        to.0 = [r, g, b].map(|part| ((part * a + 255 * (255 - a) + 127) / 255) as u8);
    }
    let mut file = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, LOOK_QUALITY)
        .encode_image(&on_white)
        .ok()?;
    Some(file)
}

/// Pixels as a PNG file. Four numbers each: red, green, blue, opacity.
pub fn as_png(pixels: &[u8], size: [u32; 2]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut file);
    image::ImageEncoder::write_image(
        encoder,
        pixels,
        size[0],
        size[1],
        image::ExtendedColorType::Rgba8,
    )
    .ok()?;
    Some(file)
}

const JPEG_QUALITY: u8 = 90;
const LOOK_QUALITY: u8 = 80;
