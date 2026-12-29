//! `umber` opens the window, `umber background` waits next to the clock, and everything else is for the terminal.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("background") => umber::tray::run(),
        None | Some("open") => umber::window::run(),
        // Older versions of macOS add a number of the process.
        Some(a) if a.starts_with("-psn") => umber::window::run(),
        _ => umber::cli::run(args),
    };
    std::process::exit(code);
}
