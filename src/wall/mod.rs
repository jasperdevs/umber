//! Hangs pictures on the desktop. Each system does it in its own way.
use crate::label::Free;
use std::path::PathBuf;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use mac as system;
#[cfg(windows)]
use windows as system;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Screen {
    /// The system's own name for it.
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A picture and the screen it goes on.
#[derive(Debug, Clone)]
pub struct Hang {
    pub screen: Screen,
    pub file: PathBuf,
}

pub fn screens() -> Vec<Screen> {
    system::screens()
}

/// Hangs them all at the same time. `ms` is 0 for a cut.
pub fn hang(what: &[Hang], transition: &str, ms: u64) -> Result<(), String> {
    system::hang(what, if ms == 0 { "cut" } else { transition }, ms)
}

/// Whether an app fills the screen now, such as a game or a film.
pub fn busy() -> bool {
    system::busy()
}

/// The files that hang there now, one for each screen, as far as the system tells.
pub fn current() -> Vec<PathBuf> {
    system::current()
}

/// What `plain` is called in the window and in the menu.
pub const PLAIN: &str = if cfg!(windows) {
    "Windows wallpaper"
} else if cfg!(target_os = "macos") {
    "Mac wallpaper"
} else {
    "Old wallpaper"
};

/// The wallpaper that came with the system, if there is one.
pub fn plain() -> Option<PathBuf> {
    system::plain().filter(|p| p.is_file())
}

/// The part of this screen that no taskbar or dock covers.
pub fn free(screen: &Screen) -> Free {
    system::free(screen)
}

/// What the person should know about transitions here, if anything.
pub fn note() -> Option<&'static str> {
    system::note()
}
