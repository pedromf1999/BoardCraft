//! The letters of the board, and how wide words are in them.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Whether the slanted letters are upright ones that are drawn slanted.
static SLANTS: AtomicBool = AtomicBool::new(false);

pub(crate) fn slants(font: Font) -> bool {
    font.italic && SLANTS.load(Ordering::Relaxed)
}

/// Gives the window the board's letters: Segoe UI, read from Windows and
/// never copied. Other systems do not have it. There it is Selawik, which
/// goes with the program: its letters are as wide, so lines break in the
/// same places.
///
/// The letters of the languages in `languages` come after them, the first one
/// first: Chinese and Japanese write some of the same signs differently.
pub fn install_fonts(ctx: &Context, languages: &[&str]) {
    let (fonts, slants) = letters(&Files::of_the_system(), languages);
    SLANTS.store(slants, Ordering::Relaxed);
    ctx.set_fonts(fonts);
}

/// And whether slanted letters have to be made from upright ones.
fn letters(files: &Files, languages: &[&str]) -> (FontDefinitions, bool) {
    let mut fonts = FontDefinitions::default();
    let stand_in = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let selawik: &[u8] = include_bytes!("../../../assets/fonts/selawk.ttf");
    let selawik_bold: &[u8] = include_bytes!("../../../assets/fonts/selawkb.ttf");
    let styles = [
        (false, false, "segoeui.ttf", selawik),
        (true, false, "segoeuib.ttf", selawik_bold),
        (false, true, "segoeuii.ttf", selawik),
        (true, true, "segoeuiz.ttf", selawik_bold),
    ];
    let has_segoe = styles.iter().all(|(_, _, file, _)| files.has(file));
    for (bold, italic, file, selawik) in styles {
        let mut names = stand_in.clone();
        if has_segoe && let Some(data) = files.read(&[(file, 0)]) {
            fonts.font_data.insert(file.to_owned(), Arc::new(data.1));
            names.insert(0, file.to_owned());
        } else {
            // Greek and Cyrillic, which Selawik does not have.
            let others = if bold { OTHER_BOLD } else { OTHER_UPRIGHT };
            if let Some((name, data)) = files.read(others) {
                fonts.font_data.insert(name.clone(), Arc::new(data));
                names.insert(0, name);
            }
            let name = if bold { "Selawik Bold" } else { "Selawik" };
            let data = Arc::new(FontData::from_static(selawik));
            fonts.font_data.insert(name.to_owned(), data);
            names.insert(0, name.to_owned());
        }
        let font = Font {
            em: 0.0,
            bold,
            italic,
        };
        fonts.families.insert(family(font), names);
    }
    // egui's own letters have only some of the accents of Vietnamese.
    if languages.first() == Some(&"vi") {
        let regular = fonts.families[&family(Font::default())].clone();
        let names = fonts.families.entry(FontFamily::Proportional).or_default();
        // Selawik does not have them either.
        let full = regular.into_iter().find(|name| name != "Selawik");
        names.splice(0..0, full);
    }
    // Then signs and small pictures that none of these letters have.
    let last = languages.iter().filter_map(|language| letters_of(language));
    for choices in last.chain([SIGNS, SMALL_PICTURES]) {
        let Some((name, mut data)) = files.read(choices) else {
            continue;
        };
        if fonts.font_data.contains_key(&name) {
            continue;
        }
        if name == "YuGothM.ttc" {
            // Its signs stand higher than the letters they are among.
            data.tweak.y_offset_factor = 0.24;
        }
        fonts.font_data.insert(name.clone(), Arc::new(data));
        for names in fonts.families.values_mut() {
            names.push(name.clone());
        }
    }
    (fonts, !has_segoe)
}

/// Files that may have some letters, the best first, and which of the fonts
/// in the file it is. Each system has at most a few of them.
type Choices = &'static [(&'static str, u32)];

const OTHER_UPRIGHT: Choices = &[
    ("Arial.ttf", 0),
    ("NotoSans-Regular.ttf", 0),
    ("LiberationSans-Regular.ttf", 0),
    ("DejaVuSans.ttf", 0),
];
const OTHER_BOLD: Choices = &[
    ("Arial Bold.ttf", 0),
    ("NotoSans-Bold.ttf", 0),
    ("LiberationSans-Bold.ttf", 0),
    ("DejaVuSans-Bold.ttf", 0),
];
const SIGNS: Choices = &[
    ("seguisym.ttf", 0),
    ("Apple Symbols.ttf", 0),
    ("NotoSansSymbols2-Regular.ttf", 0),
    ("DejaVuSans.ttf", 0),
];
const SMALL_PICTURES: Choices = &[("seguiemj.ttf", 0)];

/// The files with the letters of a language that the others do not have.
fn letters_of(language: &str) -> Option<Choices> {
    Some(match language {
        "zh-hans" => &[
            ("msyh.ttc", 0),
            ("Hiragino Sans GB.ttc", 0),
            ("STHeiti Light.ttc", 1),
            ("NotoSansCJK-Regular.ttc", 2),
            ("wqy-microhei.ttc", 0),
        ],
        "zh-hant" => &[
            ("msjh.ttc", 0),
            ("STHeiti Light.ttc", 0),
            ("NotoSansCJK-Regular.ttc", 3),
            ("wqy-microhei.ttc", 0),
        ],
        "ja" => &[
            ("YuGothM.ttc", 0),
            (
                "\u{30d2}\u{30e9}\u{30ae}\u{30ce}\u{89d2}\u{30b4}\u{30b7}\u{30c3}\u{30af} W3.ttc",
                0,
            ),
            ("NotoSansCJK-Regular.ttc", 0),
        ],
        "ko" => &[
            ("malgun.ttf", 0),
            ("AppleSDGothicNeo.ttc", 0),
            ("NotoSansCJK-Regular.ttc", 1),
            ("NanumGothic.ttf", 0),
        ],
        "hi" => &[
            ("Nirmala.ttc", 0),
            ("Kohinoor.ttc", 0),
            ("NotoSansDevanagari-Regular.ttf", 0),
            ("Lohit-Devanagari.ttf", 0),
        ],
        _ => return None,
    })
}

/// The font files of the system, by folder.
struct Files {
    folders: Vec<PathBuf>,
}

impl Files {
    fn of_the_system() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let at_home = |folder: &str| home.as_ref().map(|home| home.join(folder));
        let folders = if cfg!(windows) {
            let windows = std::env::var_os("WINDIR").map(PathBuf::from);
            Vec::from_iter(windows.map(|windows| windows.join("Fonts")))
        } else if cfg!(target_os = "macos") {
            let own = [
                "/System/Library/Fonts",
                "/System/Library/Fonts/Supplemental",
                "/Library/Fonts",
            ];
            let own = own.map(PathBuf::from).into_iter();
            own.chain(at_home("Library/Fonts")).collect()
        } else {
            // Every Linux sorts them in its own way.
            let own = ["/usr/share/fonts", "/usr/local/share/fonts"];
            let own = own.map(PathBuf::from).into_iter();
            let mut found = Vec::new();
            for folder in own.chain(at_home(".local/share/fonts")) {
                with_folders_in(folder, 4, &mut found);
            }
            found
        };
        Self { folders }
    }

    fn find(&self, file: &str) -> Option<PathBuf> {
        let mut paths = self.folders.iter().map(|folder| folder.join(file));
        paths.find(|path| path.is_file())
    }

    fn has(&self, file: &str) -> bool {
        self.find(file).is_some()
    }

    /// The first of the choices that is there, with its name.
    fn read(&self, choices: &[(&str, u32)]) -> Option<(String, FontData)> {
        choices.iter().find_map(|(file, index)| {
            let mut data = FontData::from_owned(std::fs::read(self.find(file)?).ok()?);
            data.index = *index;
            let name = match index {
                0 => (*file).to_owned(),
                _ => format!("{file} {index}"),
            };
            Some((name, data))
        })
    }
}

/// A folder and those in it, `depth` levels down.
fn with_folders_in(folder: PathBuf, depth: usize, found: &mut Vec<PathBuf>) {
    let inside = std::fs::read_dir(&folder).into_iter().flatten().flatten();
    let mut inside: Vec<PathBuf> = inside.map(|entry| entry.path()).collect();
    inside.retain(|path| depth > 0 && path.is_dir());
    inside.sort();
    found.push(folder);
    for folder in inside {
        with_folders_in(folder, depth - 1, found);
    }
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use board_core::board::Board;
    use board_core::layout::Laid;
    use board_core::scene::{Look, Scene};

    use super::*;

    /// A note, with where its rows start and its size.
    type Note = (i64, Vec<(usize, usize)>, [f64; 2]);

    /// Every note of a board.
    fn notes(board: &Board, files: &Files) -> Vec<Note> {
        let ctx = Context::default();
        ctx.set_fonts(letters(files, &[]).0);
        let rows = |laid: &Laid| laid.rows.iter().map(|row| (row.line, row.start)).collect();
        let mut found = Vec::new();
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            found.clear();
            for page in &board.pages {
                let scene = Scene::new(board, page.id, &mut FontMeasure(ui.ctx()));
                for node in scene.nodes.iter().chain(&scene.pinned) {
                    if let Look::Note { body, .. } = &*node.look {
                        found.push((node.id, rows(body), [body.width, body.height]));
                    }
                }
            }
        });
        frame.textures_delta.clear();
        found
    }

    fn board(path: &Path) -> Board {
        board_core::blk::open(path).unwrap()
    }

    /// The letters that go with the program break lines in the same places
    /// on every system, and where Windows has always broken them.
    #[test]
    fn notes_have_the_same_rows_on_every_system() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../amostra/sample.blk");
        let sample = board(&sample);
        let own = notes(
            &sample,
            &Files {
                folders: Vec::new(),
            },
        );
        let rows: Vec<usize> = own.iter().map(|(_, rows, _)| rows.len()).collect();
        let width: f64 = own.iter().map(|(_, _, size)| size[0]).sum();
        assert_eq!(rows, ROWS);
        assert!((width - WIDTH).abs() < 0.5, "{width}");
        let system = Files::of_the_system();
        if system.has("segoeui.ttf") {
            for (own, segoe) in own.iter().zip(notes(&sample, &system)) {
                assert_eq!(own.1, segoe.1, "note {}", own.0);
            }
        }
    }

    const ROWS: &[usize] = &[1, 1, 6, 10, 1, 3, 1, 1];
    const WIDTH: f64 = 1221.9;

    /// `BOARD=board.blk cargo test -p board-render --release -- --ignored --nocapture`
    #[test]
    #[ignore = "it compares the letters on a board of your own"]
    fn compare_letters_on_a_board() {
        let board = board(Path::new(&std::env::var_os("BOARD").unwrap()));
        let segoe = notes(&board, &Files::of_the_system());
        let own = notes(
            &board,
            &Files {
                folders: Vec::new(),
            },
        );
        let pairs = || segoe.iter().zip(&own);
        let rows = pairs().filter(|(a, b)| a.1 != b.1).count();
        let differs = |at: usize, by: f64| {
            let is_other = |(a, b): &(&Note, &Note)| (a.2[at] - b.2[at]).abs() > by * a.2[at];
            pairs().filter(is_other).count()
        };
        println!(
            "{} notes: {rows} with other rows, {} another height, {} a width more than 1 % different, {} more than 5 %",
            segoe.len(),
            differs(1, 0.001),
            differs(0, 0.01),
            differs(0, 0.05),
        );
    }
}
