//! The letters of the board, and how wide words are in them.

use std::path::PathBuf;
use std::sync::Arc;

use board_core::layout::{Font, Measure};
use egui::text::LayoutJob;
use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId};

/// Words are measured at this size, where rounding to whole pixels hardly
/// matters, so lines break in the same places at any zoom.
const MEASURED_EM: f64 = 96.0;

pub(crate) fn family(font: Font) -> FontFamily {
    let name = match (font.bold, font.italic) {
        (false, false) => "board",
        (true, false) => "board-bold",
        (false, true) => "board-italic",
        (true, true) => "board-bold-italic",
    };
    FontFamily::Name(name.into())
}

/// Gives the window the board's letters: Segoe UI, read from Windows and
/// never copied. Elsewhere egui's own letters stand in, until Selawik comes
/// with the notes in phase 3.
///
/// The letters of the languages in `languages` come after them, the first one
/// first: Chinese and Japanese write some of the same signs differently.
pub fn install_fonts(ctx: &Context, languages: &[&str]) {
    let mut fonts = FontDefinitions::default();
    let stand_in = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let files = [
        (false, false, "segoeui.ttf"),
        (true, false, "segoeuib.ttf"),
        (false, true, "segoeuii.ttf"),
        (true, true, "segoeuiz.ttf"),
    ];
    for (bold, italic, file) in files {
        let mut names = stand_in.clone();
        if let Some(bytes) = windows_font(file) {
            let data = Arc::new(FontData::from_owned(bytes));
            fonts.font_data.insert(file.to_owned(), data);
            names.insert(0, file.to_owned());
        }
        let font = Font {
            em: 0.0,
            bold,
            italic,
        };
        fonts.families.insert(family(font), names);
    }
    // egui's own letters have only some of the accents of Vietnamese.
    if languages.first() == Some(&"vi") && fonts.font_data.contains_key("segoeui.ttf") {
        let names = fonts.families.entry(FontFamily::Proportional).or_default();
        names.insert(0, "segoeui.ttf".to_owned());
    }
    // Then signs and small pictures that none of these letters have.
    let last = languages.iter().filter_map(|language| letters_of(language));
    for file in last.chain(["seguisym.ttf", "seguiemj.ttf"]) {
        if fonts.font_data.contains_key(file) {
            continue;
        }
        let Some(bytes) = windows_font(file) else {
            continue;
        };
        let mut data = FontData::from_owned(bytes);
        if file == "YuGothM.ttc" {
            // Its signs stand higher than the letters they are among.
            data.tweak.y_offset_factor = 0.24;
        }
        fonts.font_data.insert(file.to_owned(), Arc::new(data));
        for names in fonts.families.values_mut() {
            names.push(file.to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

/// The file with the letters of a language that the others do not have.
fn letters_of(language: &str) -> Option<&'static str> {
    Some(match language {
        "zh-hans" => "msyh.ttc",
        "zh-hant" => "msjh.ttc",
        "ja" => "YuGothM.ttc",
        "ko" => "malgun.ttf",
        "hi" => "Nirmala.ttc",
        _ => return None,
    })
}

fn windows_font(file: &str) -> Option<Vec<u8>> {
    let windows = PathBuf::from(std::env::var_os("WINDIR")?);
    std::fs::read(windows.join("Fonts").join(file)).ok()
}

/// Measures words in the board's letters.
pub struct FontMeasure<'a>(pub &'a Context);

impl Measure for FontMeasure<'_> {
    fn ends(&mut self, text: &str, font: Font) -> Vec<f64> {
        let id = FontId::new(MEASURED_EM as f32, family(font));
        let mut job = LayoutJob::simple(text.to_owned(), id, Color32::WHITE, f32::INFINITY);
        // Whatever is in it, it is measured as one row.
        job.break_on_newline = false;
        let galley = self.0.fonts_mut(|fonts| fonts.layout_job(job));
        let smaller = font.em / MEASURED_EM;
        galley
            .rows
            .iter()
            .flat_map(|row| &row.glyphs)
            .map(|glyph| f64::from(glyph.pos.x + glyph.advance_width) * smaller)
            .collect()
    }
}
