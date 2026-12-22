//! Draws a board on the graphics card: `egui` for shapes and words, and
//! wgpu textures of our own for the pictures.

mod camera;
mod fonts;
mod painter;
mod pictures;

pub use camera::Camera;
pub use fonts::{FontMeasure, install_fonts};
pub use painter::BoardPainter;
