//! Umber hangs great paintings on your desktop. This is everything but the start of the program.
pub mod catalog;
pub mod cli;
pub mod clock;
pub mod engine;
pub mod fonts;
pub mod ipc;
pub mod label;
pub mod picture;
pub mod places;
pub mod settings;
pub mod startup;
pub mod store;
pub mod sun;
pub mod tray;
pub mod wake;
pub mod wall;
pub mod window;

pub const NAME: &str = "Umber";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY: &str = "https://github.com/jasperdevs/umber";
