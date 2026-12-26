//! Pages of PDFs, drawn on white paper.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use super::{PDF_DETAIL, PDF_UNITS, halved};

/// `None` for one that is locked or broken.
fn read(bytes: &[u8]) -> Option<Pdf> {
    Pdf::new(bytes.to_vec()).ok()
}

pub(super) fn page_count(bytes: &[u8]) -> u32 {
    read(bytes).map_or(1, |pdf| pdf.pages().len().max(1) as u32)
}

pub(super) fn size_of(bytes: &[u8], page: u32) -> Option<[u32; 2]> {
    let pdf = read(bytes)?;
    let (width, height) = pdf.pages().get(page as usize)?.render_dimensions();
    Some([width, height].map(|side| (side.round() as u32).clamp(1, 20_000) * PDF_UNITS))
}

/// The most pixels that are drawn at once, 256 MB of them. The window never
/// asks for more; a page the size of a wall would take all the memory.
const MOST_PIXELS: u64 = 8192 * 8192;

/// A page with [`PDF_DETAIL`] pixels for each unit, halved `skip` times,
/// or more often when it is huge.
pub(super) fn draw(bytes: &[u8], page: u32, skip: u32) -> Option<([u32; 2], Vec<u8>)> {
    let size = size_of(bytes, page)?;
    let whole = size.map(|side| side.saturating_mul(PDF_DETAIL));
    let size = (skip..)
        .map(|times| halved(whole, times))
        .find(|[width, height]| u64::from(*width) * u64::from(*height) <= MOST_PIXELS)?;
    let pdf = read(bytes)?;
    let page = pdf.pages().get(page as usize)?;
    let (width, height) = page.render_dimensions();
    // A hair more, so that rounding down does not lose a pixel.
    let scale = |pixels: u32, points: f32| (pixels as f32 + 0.01) / points;
    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings {
            // The same words at every size, whatever the zoom.
            hinting: false,
            ..RenderSettings::default()
        },
        &PixmapSettings {
            x_scale: scale(size[0], width),
            y_scale: scale(size[1], height),
            bg_color: WHITE,
        },
    );
    let drawn = [u32::from(pixmap.width()), u32::from(pixmap.height())];
    Some((drawn, pixmap.data_as_u8_slice().to_vec()))
}
