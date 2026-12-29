//! The board itself: its model and reading its files. Nothing here knows
//! about windows or drawing, so the window and the command line share all of
//! it.

pub mod blk;
pub mod board;
pub mod calc;
pub mod changes;
pub mod clip;
pub mod clock;
pub mod connect;
pub mod door;
pub mod edit;
pub mod find;
pub mod geom;
pub mod hit;
pub mod layout;
pub mod letters;
pub mod lines;
pub mod links;
pub mod mail;
pub mod names;
pub mod ops;
pub mod pdfs;
pub mod picture;
pub mod pins;
pub mod scene;
pub mod spelling;
pub mod stamps;
pub mod svg;
pub mod tell;
pub mod text;
pub mod typing;
pub mod units;

/// The product name, as the user sees it.
pub const APP_NAME: &str = "BoardCraft";

/// The version of the whole workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
