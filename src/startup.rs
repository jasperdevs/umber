//! Starts Umber when the person logs in, or not. Only for this person, without admin rights.
use std::path::PathBuf;

/// The app itself, also when the small program for the terminal asks.
pub fn program() -> PathBuf {
    let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("umber"));
    // An AppImage runs from a folder that is gone later.
    if let Some(image) = std::env::var_os("APPIMAGE") {
        return PathBuf::from(image);
    }
    if cfg!(windows) { me.with_file_name("umber.exe") } else { me }
}

/// A test must not change how the computer starts.
pub fn is_test() -> bool {
    std::env::var_os("UMBER_HOME").is_some()
}

#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW},
        core::{HSTRING, w},
    };
    if is_test() {
        return Ok(());
    }
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        if on {
            let line = HSTRING::from(format!("\"{}\" background", program().display()));
            let bytes = (line.len() as u32 + 1) * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("Umber"), REG_SZ.0, Some(line.as_ptr() as _), bytes).ok().map_err(|e| e.message())
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, w!("Umber"));
            Ok(())
        }
    }
}

#[cfg(unix)]
pub fn set(on: bool) -> Result<(), String> {
    if is_test() {
        return Ok(());
    }
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("There is no home folder.")?);
    let program = program().display().to_string();
    let (file, text) = if cfg!(target_os = "macos") {
        let program = program.replace('&', "&amp;").replace('<', "&lt;");
        (
            home.join("Library/LaunchAgents/io.github.jasperdevs.umber.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.jasperdevs.umber</string>\n\
                 <key>ProgramArguments</key><array><string>{program}</string><string>background</string></array>\n\
                 <key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n"
            ),
        )
    } else {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        (
            config.join("autostart/umber.desktop"),
            format!("[Desktop Entry]\nType=Application\nName=Umber\nComment=Great paintings as your wallpaper\nExec=\"{program}\" background\nIcon=umber\nX-GNOME-Autostart-enabled=true\n"),
        )
    };
    if on {
        crate::places::write_whole(&file, text.as_bytes()).map_err(|e| e.to_string())
    } else {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// Starts the app without waiting for it.
pub fn spawn(args: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new(program());
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn().map(drop).map_err(|e| format!("{} did not start: {e}", program().display()))
}
