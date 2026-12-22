//! A picture of the window, for comparing: `--picture file.png`.

use std::path::PathBuf;

use eframe::egui::{ColorImage, Context, Vec2, ViewportCommand};

/// Frames without anything new before the picture is taken: opened pictures
/// and letters need a frame to show.
const STILL_FRAMES: u32 = 10;

pub struct WindowPicture {
    file: PathBuf,
    size: Option<[f32; 2]>,
    still: u32,
}

impl WindowPicture {
    pub fn new(file: PathBuf, size: Option<[f32; 2]>) -> Self {
        Self {
            file,
            size,
            still: 0,
        }
    }

    /// Call it once a frame.
    pub fn frame(&mut self, ctx: &Context, sharp: bool) {
        if let Some(size) = self.size.take() {
            let size = Vec2::from(size) / ctx.pixels_per_point();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        self.still = if sharp { self.still + 1 } else { 0 };
        if self.still == STILL_FRAMES {
            take(ctx, self.file.clone(), true);
        }
        // Works with the screen locked or the window covered too.
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
    }
}

/// Saves what is in the window as a file, and maybe closes the window then.
pub fn take(ctx: &Context, file: PathBuf, closes: bool) {
    let window = ctx.clone();
    ctx.request_screenshot(move |image| {
        if let Err(error) = save(&file, &image) {
            eprintln!("boardcraft: {error}");
        }
        if closes {
            window.send_viewport_cmd(ViewportCommand::Close);
        }
        window.request_repaint();
    });
}

fn save(file: &PathBuf, image: &ColorImage) -> image::ImageResult<()> {
    let [width, height] = image.size.map(|side| side as u32);
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    image::save_buffer(file, &bytes, width, height, image::ExtendedColorType::Rgba8)
}
