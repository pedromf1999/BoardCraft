//! What is copied: elements for this board and others, and words and
//! pictures for other programs.

use std::borrow::Cow;
use std::path::PathBuf;

use board_core::clip::Clip;

/// Where the marks are that tell a copy of ours from anything else.
const MARK: &str = "boardcraft-copy";

#[derive(Default)]
pub struct Clipboard {
    system: Option<arboard::Clipboard>,
    /// Without the system's: tests must not touch what the user copied.
    alone: Option<Contents>,
    /// The elements that were copied last, and how to know that they still
    /// are what was copied last.
    clip: Clip,
    mark: Option<Mark>,
    count: u32,
}

#[derive(Clone, Debug, Default)]
struct Contents {
    text: Option<String>,
    html: Option<String>,
    image: Option<Image>,
    files: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and opacity.
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
enum Mark {
    /// In the formatted words.
    Words(String),
    /// A picture has no room for a mark, but it is known again.
    Image(Image),
}

/// What there is to paste, the best first.
pub enum Pasted {
    Elements(Clip),
    Files(Vec<PathBuf>),
    Image(Image),
    Html { html: String, text: String },
    Text(String),
}

impl Clipboard {
    pub fn new() -> Self {
        Self {
            system: arboard::Clipboard::new().ok(),
            ..Self::default()
        }
    }

    /// One of its own, that no other program sees.
    pub fn alone() -> Self {
        Self {
            alone: Some(Contents::default()),
            ..Self::default()
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.mark = None;
        if let Some(alone) = &mut self.alone {
            *alone = Contents {
                text: Some(text.to_owned()),
                ..Contents::default()
            };
        } else if let Some(system) = &mut self.system {
            let _ = system.set_text(text);
        }
    }

    /// Words with their looks. `text` is for programs that only take plain
    /// ones.
    pub fn set_words(&mut self, html: &str, text: &str) {
        self.mark = None;
        self.set_html(html, text);
    }

    fn set_html(&mut self, html: &str, text: &str) {
        if let Some(alone) = &mut self.alone {
            *alone = Contents {
                text: Some(text.to_owned()),
                html: Some(html.to_owned()),
                ..Contents::default()
            };
        } else if let Some(system) = &mut self.system {
            let _ = system.set_html(html, Some(text));
        }
    }

    /// A picture alone.
    pub fn set_image(&mut self, image: Image) {
        self.set_elements(Clip::default(), Some(image), "", "");
        self.mark = None;
    }

    /// Elements, with what other programs get instead: a picture, or words.
    pub fn set_elements(&mut self, clip: Clip, image: Option<Image>, html: &str, text: &str) {
        self.clip = clip;
        if let Some(image) = image {
            if let Some(alone) = &mut self.alone {
                *alone = Contents {
                    image: Some(image.clone()),
                    ..Contents::default()
                };
            } else if let Some(system) = &mut self.system {
                let _ = system.set_image(arboard::ImageData {
                    width: image.width,
                    height: image.height,
                    bytes: Cow::Borrowed(&image.pixels),
                });
            }
            self.mark = Some(Mark::Image(image));
            return;
        }
        self.count += 1;
        let mark = format!("{MARK}-{}-{}", std::process::id(), self.count);
        // An element without words still needs some, or nothing is copied.
        let text = if text.is_empty() { " " } else { text };
        self.set_html(&format!("<!--{mark}-->{html}"), text);
        self.mark = Some(Mark::Words(mark));
    }

    pub fn get(&mut self) -> Option<Pasted> {
        let Contents {
            text,
            html,
            image,
            files,
        } = self.contents();
        let is_ours = match &self.mark {
            Some(Mark::Words(mark)) => html.as_ref().is_some_and(|html| html.contains(mark)),
            Some(Mark::Image(ours)) => image.as_ref().is_some_and(|image| same(ours, image)),
            None => false,
        };
        if is_ours && !self.clip.is_empty() {
            return Some(Pasted::Elements(self.clip.clone()));
        }
        if !files.is_empty() {
            return Some(Pasted::Files(files));
        }
        let text = text.filter(|text| !text.trim().is_empty());
        // Some programs only copy the formatted words.
        let text = text.or_else(|| {
            let words = board_core::text::Text::from_html(html.as_ref()?).to_plain();
            Some(words).filter(|words| !words.trim().is_empty())
        });
        // A browser copies a picture together with its address; a
        // spreadsheet copies its cells together with a picture of them.
        if let Some(image) = image
            && text.as_ref().is_none_or(|text| is_address(text))
        {
            return Some(Pasted::Image(image));
        }
        let text = text?;
        Some(match html {
            Some(html) => Pasted::Html { html, text },
            None => Pasted::Text(text),
        })
    }

    /// What the window would be told of when Ctrl+V is pressed, in tests.
    pub fn event(&mut self) -> Option<eframe::egui::Event> {
        use eframe::egui::{ColorImage, Event};
        let Contents { text, image, .. } = self.contents();
        match (text, image) {
            (Some(text), _) => (!text.is_empty()).then_some(Event::Paste(text)),
            (None, Some(image)) => {
                let size = [image.width, image.height];
                let image = ColorImage::from_rgba_unmultiplied(size, &image.pixels);
                Some(Event::PasteImage(std::sync::Arc::new(image)))
            }
            _ => None,
        }
    }

    /// Files or a picture that were copied, in tests.
    pub fn pretend(&mut self, files: Vec<PathBuf>, image: Option<Image>) {
        self.mark = None;
        self.alone = Some(Contents {
            files,
            image,
            ..Contents::default()
        });
    }

    fn contents(&mut self) -> Contents {
        if let Some(alone) = &self.alone {
            return alone.clone();
        }
        let Some(system) = &mut self.system else {
            return Contents::default();
        };
        Contents {
            text: system.get_text().ok(),
            html: system.get().html().ok(),
            image: system.get_image().ok().map(|image| Image {
                width: image.width,
                height: image.height,
                pixels: image.bytes.into_owned(),
            }),
            files: system.get().file_list().unwrap_or_default(),
        }
    }
}

/// Whether words are only the address of a web page.
pub fn is_address(text: &str) -> bool {
    let text = text.trim();
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| rest.contains('.') && !rest.contains(char::is_whitespace))
}

/// Some systems change the pixels a little on the way.
fn same(ours: &Image, other: &Image) -> bool {
    (ours.width, ours.height) == (other.width, other.height)
        && ours.pixels.len() == other.pixels.len()
        && ours
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(other.pixels.as_chunks::<4>().0)
            .step_by(97)
            .all(|(a, b)| {
                b[3] == 0
                    || a[3] < 255
                    || a[..3].iter().zip(&b[..3]).all(|(a, b)| a.abs_diff(*b) <= 3)
            })
}
