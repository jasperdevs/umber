//! Where Umber keeps its files.
use std::path::{Path, PathBuf};

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `UMBER_HOME` puts everything into one folder. The tests use it, and it makes Umber portable.
fn own_home() -> Option<PathBuf> {
    var("UMBER_HOME")
}

#[cfg(not(windows))]
fn home() -> PathBuf {
    var("HOME").unwrap_or_else(|| PathBuf::from("."))
}

/// The settings, small and worth a backup.
pub fn config() -> PathBuf {
    if let Some(h) = own_home() {
        return h;
    }
    #[cfg(windows)]
    return var("APPDATA").unwrap_or_else(std::env::temp_dir).join("Umber");
    #[cfg(target_os = "macos")]
    return home().join("Library/Application Support/Umber");
    #[cfg(all(unix, not(target_os = "macos")))]
    return var("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("umber");
}

/// The paintings that were downloaded. Everything here can be fetched again.
pub fn paintings() -> PathBuf {
    if let Some(h) = own_home() {
        return h.join("paintings");
    }
    #[cfg(windows)]
    return var("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("Umber").join("paintings");
    #[cfg(target_os = "macos")]
    return home().join("Library/Caches/Umber/paintings");
    #[cfg(all(unix, not(target_os = "macos")))]
    return var("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache")).join("umber/paintings");
}

/// Writes beside the file first and then moves it into place, so a crash never leaves half a file.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = path.with_extension(format!("part{}-{n}", std::process::id()));
    std::fs::write(&beside, bytes)?;
    std::fs::rename(&beside, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}
