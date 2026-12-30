//! The BoardCraft window.

// A release build is a plain window; a debug build keeps the console, so
// that errors can be read.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// For the long list of settings, which is written as one `json!`.
#![recursion_limit = "256"]

mod agent;
mod app;
mod assistant;
mod bars;
mod calculator;
mod canvas;
mod clipboard;
mod clock;
mod commands;
mod document;
mod dropped;
mod files;
mod floater;
mod icons;
mod language;
mod library;
mod links;
mod measure;
mod music;
mod naming;
mod news;
mod panels;
mod paste;
mod pictures;
mod pins;
mod play;
mod puck;
mod questions;
mod recent;
mod search;
mod settings;
mod settings_window;
mod sight;
mod sketching;
mod snapshot;
mod spelling;
mod tables;
mod theme;
mod touch;
mod tutorial;
mod updates;
mod widgets;
mod window_picture;
mod writing;

use std::path::PathBuf;
use std::time::Instant;

use board_core::APP_NAME;
use board_core::geom::Point;
use board_render::Camera;
use eframe::{egui, egui_wgpu, wgpu};

use crate::app::App;
use crate::files::Opening;

/// What the command line asks for.
struct Options {
    started: Instant,
    /// The board to open.
    board: Option<PathBuf>,
    /// `--view x,y,zoom`: start by looking there, to compare pictures of
    /// the window.
    view: Option<Camera>,
    /// `--picture file.png`: save a picture of the window once everything
    /// in it is sharp, and close.
    picture: Option<PathBuf>,
    /// `--size width,height`: the size of the window's inside, in pixels.
    size: Option<[f32; 2]>,
    /// `--measure`: move and zoom the board alone, print how long the
    /// frames took, and close.
    measure: bool,
    /// `--play script.txt`: do what the script says, and close.
    play: Option<PathBuf>,
    /// `--after-update version`: said by the copy that installed it.
    after_update: Option<String>,
}

impl Options {
    /// Nobody sits in front of the window: the user's settings and
    /// clipboard are left alone, and it asks nothing.
    fn is_alone(&self) -> bool {
        self.measure || self.picture.is_some() || self.play.is_some()
    }

    fn read(mut words: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, String> {
        let mut options = Self {
            started: Instant::now(),
            board: None,
            view: None,
            picture: None,
            size: None,
            measure: false,
            play: None,
            after_update: None,
        };
        while let Some(word) = words.next() {
            match word.to_str() {
                Some("--measure") => options.measure = true,
                Some("--view") => {
                    let view = words.next().unwrap_or_default();
                    let view = view.to_string_lossy();
                    options.view = Some(read_view(&view).ok_or("--view needs x,y,zoom")?);
                }
                Some("--after-update") => {
                    let version = words.next().unwrap_or_default();
                    options.after_update = Some(version.to_string_lossy().into_owned());
                }
                Some("--play") => options.play = words.next().map(PathBuf::from),
                Some("--picture") => options.picture = words.next().map(PathBuf::from),
                Some("--size") => {
                    let size = words.next().unwrap_or_default();
                    let numbers = read_numbers(&size.to_string_lossy());
                    let Some(&[width, height]) = numbers.as_deref() else {
                        return Err("--size needs width,height".to_owned());
                    };
                    options.size = Some([width as f32, height as f32]);
                }
                Some(other) if other.starts_with("--") => {
                    return Err(format!("unknown option \"{other}\""));
                }
                // Whole, as it is kept among the recent boards and told to others.
                _ => options.board = Some(std::path::absolute(&word).unwrap_or(word.into())),
            }
        }
        Ok(options)
    }
}

fn read_view(text: &str) -> Option<Camera> {
    let &[x, y, zoom] = &read_numbers(text)?[..] else {
        return None;
    };
    (x.is_finite() && y.is_finite() && zoom > 0.0).then_some(Camera {
        center: Point::new(x, y),
        zoom,
    })
}

fn read_numbers(text: &str) -> Option<Vec<f64>> {
    text.split(',')
        .map(|number| number.trim().parse().ok())
        .collect()
}

fn icon() -> egui::IconData {
    let (side, rgba) = icons::app_icon();
    egui::IconData {
        rgba,
        width: side,
        height: side,
    }
}

fn main() -> eframe::Result {
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == updates::INSTALL) {
        updates::install(words);
        return Ok(());
    }
    let options = match Options::read(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("boardcraft: {message}");
            std::process::exit(2);
        }
    };
    // The file is read while the window and the graphics card get ready.
    let opening = options.board.clone().map(Opening::start);
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if options.measure {
        // Waiting for the screen would hide how long a frame takes.
        wgpu_options.surface.present_mode = wgpu::PresentMode::AutoNoVsync;
    }
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            // How Linux finds its icon: the name of its .desktop file.
            .with_app_id("io.github.pedromf1999.boardcraft")
            .with_icon(icon())
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([480.0, 320.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        native,
        Box::new(|creation| Ok(Box::new(App::new(creation, options, opening)?))),
    )
}
