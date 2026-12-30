//! The fonts that are on the computer. Umber brings none for words.

#[cfg(windows)]
fn windows_font(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    std::fs::read(dir.join("Fonts").join(name)).ok()
}

#[cfg(windows)]
pub fn system() -> Option<Vec<u8>> {
    windows_font("SegUIVar.ttf").or_else(|| windows_font("segoeui.ttf")).or_else(|| windows_font("arial.ttf"))
}

#[cfg(windows)]
pub fn other() -> Option<Vec<u8>> {
    windows_font("segoeui.ttf")
}

#[cfg(target_os = "macos")]
pub fn system() -> Option<Vec<u8>> {
    ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc"].iter().find_map(|p| std::fs::read(p).ok())
}

#[cfg(target_os = "macos")]
pub fn other() -> Option<Vec<u8>> {
    std::fs::read("/System/Library/Fonts/Supplemental/Arial Unicode.ttf").ok()
}

#[cfg(target_os = "linux")]
fn fontconfig(name: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family}\n%{file}", name]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (family, file) = text.split_once('\n')?;
    // fc-match always finds something. Only for "sans-serif" anything is right.
    (name == "sans-serif" || family.to_lowercase().contains(name.split(':').next().unwrap_or(name).to_lowercase().as_str())).then(|| std::fs::read(file).ok())?
}

#[cfg(target_os = "linux")]
pub fn system() -> Option<Vec<u8>> {
    ["Adwaita Sans", "Inter", "Ubuntu Sans", "Ubuntu", "Noto Sans", "sans-serif"].iter().find_map(|n| fontconfig(n)).or_else(|| {
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"].iter().find_map(|p| std::fs::read(p).ok())
    })
}

#[cfg(target_os = "linux")]
pub fn other() -> Option<Vec<u8>> {
    fontconfig("DejaVu Sans")
}

/// The files for the words on the wallpaper, the best one first.
pub fn label(kind: &str) -> Vec<Vec<u8>> {
    #[cfg(windows)]
    let own = match kind {
        "serif" => windows_font("georgia.ttf"),
        "italic" => windows_font("georgiai.ttf"),
        "book" => windows_font("pala.ttf"),
        "typewriter" => windows_font("consola.ttf"),
        "hand" => windows_font("segoepr.ttf"),
        _ => None,
    };
    #[cfg(target_os = "macos")]
    let own = match kind {
        "serif" => Some("Supplemental/Georgia.ttf"),
        "italic" => Some("Supplemental/Georgia Italic.ttf"),
        "book" => Some("Palatino.ttc"),
        "typewriter" => Some("Menlo.ttc"),
        "hand" => Some("Noteworthy.ttc"),
        _ => None,
    }
    .and_then(|f| std::fs::read(format!("/System/Library/Fonts/{f}")).ok());
    #[cfg(target_os = "linux")]
    let own = match kind {
        "serif" => &["Noto Serif", "DejaVu Serif", "Liberation Serif"][..],
        "italic" => &["Noto Serif:italic", "Liberation Serif:italic", "DejaVu Serif:italic"],
        "book" => &["P052", "TeX Gyre Pagella", "Liberation Serif", "DejaVu Serif"],
        "typewriter" => &["Adwaita Mono", "Noto Sans Mono", "DejaVu Sans Mono"],
        "hand" => &["Z003", "Comic Neue", "TeX Gyre Chorus"],
        _ => &[],
    }
    .iter()
    .find_map(|n| fontconfig(n));
    own.into_iter().chain(system()).chain(other()).collect()
}
