//! Every difference between the systems is here: colors, sizes, corners, fonts, and the person's own accent.
use egui::{Color32, FontFamily, FontId};

/// Colors with their opacity last, as in the design of the family.
const fn c(v: u32) -> Color32 {
    Color32::from_rgba_unmultiplied_const((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)
}

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub page: Color32,
    pub sidebar: Color32,
    pub popup: Color32,
    pub card: Color32,
    pub control: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub text: Color32,
    pub quiet: Color32,
    pub line: Color32,
    pub accent: Color32,
    /// Text and marks on the accent.
    pub on_accent: Color32,
    pub radius: u8,
    pub card_radius: u8,
    pub popup_radius: u8,
    pub sidebar_width: f32,
    pub menu_row: f32,
    pub row_gap: f32,
    pub scale: f32,
}

pub const WINDOWS: bool = cfg!(windows);
pub const MAC: bool = cfg!(target_os = "macos");

/// How bright a color is for the eye, 0 to 1.
fn brightness(c: Color32) -> f32 {
    let l = |v: u8| (v as f32 / 255.0).powf(2.2);
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (brightness(a) + 0.05, brightness(b) + 0.05);
    (a / b).max(b / a)
}

/// Somebody can choose a grey or a black accent. It must still be seen on the page.
fn seen(accent: Color32, page: Color32, dark: bool) -> Color32 {
    let to = if dark { Color32::WHITE } else { Color32::BLACK };
    (0..=20).map(|i| accent.lerp_to_gamma(to, i as f32 / 20.0)).find(|c| contrast(*c, page) >= 3.5).unwrap_or(to)
}

impl Look {
    pub fn new(dark: bool, accent: Option<Color32>) -> Look {
        let l = |v: [u32; 11], radius, card_radius, popup_radius, sidebar_width, menu_row, row_gap, scale| Look {
            dark,
            page: c(v[0]),
            sidebar: c(v[1]),
            popup: c(v[2]),
            card: c(v[3]),
            control: c(v[4]),
            hover: c(v[5]),
            selected: c(v[6]),
            text: c(v[7]),
            quiet: c(v[8]),
            line: c(v[9]),
            accent: seen(accent.unwrap_or(c(v[10])), c(v[0]), dark),
            on_accent: Color32::WHITE,
            radius,
            card_radius,
            popup_radius,
            sidebar_width,
            menu_row,
            row_gap,
            scale,
        };
        if WINDOWS {
            let v = if dark {
                [0x1f1f1fff, 0x1f1f1fff, 0x383838ff, 0x2d2d2dff, 0xffffff0f, 0xffffff15, 0xffffff15, 0xf5f5f5ff, 0xa2a2a2ff, 0xffffff10, 0x4cc2ffff]
            } else {
                [0xf3f3f3ff, 0xf3f3f3ff, 0xe4e4e4ff, 0xffffffff, 0x0000000d, 0x00000016, 0x0000000f, 0x1a1a1aff, 0x606060ff, 0x0000000a, 0x005fb8ff]
            };
            l(v, 4, 4, 8, 220.0, 36.0, 4.0, 1.0).finish()
        } else if MAC {
            let v = if dark {
                [0x202021ff, 0x26272aff, 0x2f2f31ff, 0xffffff08, 0xffffff13, 0xffffff12, 0xffffff22, 0xffffffd9, 0xffffff8c, 0xffffff0c, 0x007affff]
            } else {
                [0xffffffff, 0xecedeeff, 0xf4f4f4ff, 0x00000008, 0x00000014, 0x0000000d, 0x00000018, 0x000000d9, 0x00000080, 0x0000000d, 0x007affff]
            };
            l(v, 10, 12, 13, 232.0, 32.0, 0.0, 0.9286).finish()
        } else {
            let v = if dark {
                [0x222226ff, 0x2e2e32ff, 0x36363aff, 0xffffff14, 0xffffff1a, 0xffffff12, 0xffffff1a, 0xffffffff, 0xffffffa6, 0x0000005c, 0x3584e4ff]
            } else {
                [0xfafafbff, 0xebebedff, 0xffffffff, 0xffffffff, 0x0000061a, 0x00000612, 0x0000061a, 0x333338ff, 0x00000699, 0x00000617, 0x3584e4ff]
            };
            l(v, 9, 12, 15, 220.0, 38.0, 0.0, 1.0476).finish()
        }
    }

    /// Text on the accent is what can be read best, with a liking for what the system does.
    fn finish(mut self) -> Look {
        let (usual, other) = if WINDOWS && self.dark { (Color32::BLACK, Color32::WHITE) } else { (Color32::WHITE, Color32::BLACK) };
        self.on_accent = if contrast(usual, self.accent) >= 3.0 { usual } else { other };
        self
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::new(size * self.scale, FontFamily::Proportional)
    }

    pub fn strong(&self, size: f32) -> FontId {
        FontId::new(size * self.scale, FontFamily::Name("strong".into()))
    }

    pub fn icon(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("icons".into()))
    }
}

/// Microsoft's Fluent System Icons, only the ones that are used.
pub mod icon {
    pub const IMAGE: &str = "\u{f488}";
    pub const IMAGES: &str = "\u{e725}";
    pub const SETTINGS: &str = "\u{f6a9}";
    pub const TIMER: &str = "\u{ed88}";
    pub const SHUFFLE: &str = "\u{ef36}";
    pub const SEARCH: &str = "\u{f68f}";
    pub const HEART: &str = "\u{f479}";
    pub const HEART_FILLED: &str = "\u{f47d}";
    pub const EYE_OFF: &str = "\u{e5f5}";
    pub const EYE: &str = "\u{e5f2}";
    pub const POWER: &str = "\u{f60e}";
    pub const CLICK: &str = "\u{e445}";
    pub const MENU: &str = "\u{f560}";
    pub const DOWN: &str = "\u{f2a3}";
    pub const INFO: &str = "\u{f4a3}";
    pub const STORAGE: &str = "\u{ebc3}";
    pub const BRIGHTNESS: &str = "\u{e1fd}";
    pub const TRANSITION: &str = "\u{eb2b}";
    pub const DESKTOP: &str = "\u{f359}";
    pub const GAMES: &str = "\u{e68a}";
    pub const SYNC: &str = "\u{f190}";
    pub const QUESTION: &str = "\u{f63d}";
    pub const CODE: &str = "\u{f2ef}";
    pub const DELETE: &str = "\u{f34c}";
    pub const UNDO: &str = "\u{f199}";
    pub const DISMISS: &str = "\u{f369}";
    pub const FILTER: &str = "\u{f406}";
    pub const HOURGLASS: &str = "\u{ef6b}";
    pub const RESET: &str = "\u{f19f}";
}

/// The system's own font, and the icons.
pub fn fonts() -> egui::FontDefinitions {
    use egui::{FontData, epaint::text::VariationCoords};
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::empty();
    let mut add = |name: &str, data: FontData, families: &[FontFamily]| {
        f.font_data.insert(name.into(), Arc::new(data));
        for family in families {
            f.families.entry(family.clone()).or_default().push(name.into());
        }
    };
    let strong = FontFamily::Name("strong".into());
    let icons = FontFamily::Name("icons".into());
    let text = [FontFamily::Proportional, FontFamily::Monospace];
    if let Some(data) = system_font() {
        // The same file has every weight. A file with only one shows that one.
        let mut regular = FontData::from_owned(data);
        let mut heavy = regular.clone();
        regular.tweak.coords = VariationCoords::new([(b"wght", 400.0)]);
        heavy.tweak.coords = VariationCoords::new([(b"wght", 600.0)]);
        add("text", regular, &text);
        add("strong", heavy, std::slice::from_ref(&strong));
    }
    // Letters that the first one lacks.
    if let Some(data) = other_font() {
        add("other", FontData::from_owned(data), &[FontFamily::Proportional, FontFamily::Monospace, strong]);
    }
    add("icons", FontData::from_static(include_bytes!("../../assets/window/icons.ttf")), std::slice::from_ref(&icons));
    add("icons-filled", FontData::from_static(include_bytes!("../../assets/window/icons-filled.ttf")), &[icons]);
    f
}

#[cfg(windows)]
fn windows_font(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    std::fs::read(dir.join("Fonts").join(name)).ok()
}

#[cfg(windows)]
fn system_font() -> Option<Vec<u8>> {
    windows_font("SegUIVar.ttf").or_else(|| windows_font("segoeui.ttf")).or_else(|| windows_font("arial.ttf"))
}

#[cfg(windows)]
fn other_font() -> Option<Vec<u8>> {
    windows_font("segoeui.ttf")
}

#[cfg(target_os = "macos")]
fn system_font() -> Option<Vec<u8>> {
    ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc"].iter().find_map(|p| std::fs::read(p).ok())
}

#[cfg(target_os = "macos")]
fn other_font() -> Option<Vec<u8>> {
    std::fs::read("/System/Library/Fonts/Supplemental/Arial Unicode.ttf").ok()
}

#[cfg(target_os = "linux")]
fn fontconfig(name: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family}\n%{file}", name]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (family, file) = text.split_once('\n')?;
    // fc-match always finds something. Only for "sans-serif" anything is right.
    (name == "sans-serif" || family.to_lowercase().contains(&name.to_lowercase())).then(|| std::fs::read(file).ok())?
}

#[cfg(target_os = "linux")]
fn system_font() -> Option<Vec<u8>> {
    ["Adwaita Sans", "Inter", "Ubuntu Sans", "Ubuntu", "Noto Sans", "sans-serif"].iter().find_map(|n| fontconfig(n)).or_else(|| {
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"].iter().find_map(|p| std::fs::read(p).ok())
    })
}

#[cfg(target_os = "linux")]
fn other_font() -> Option<Vec<u8>> {
    fontconfig("DejaVu Sans")
}

/// The color the person chose for the whole system.
#[cfg(windows)]
pub fn accent(dark: bool) -> Option<Color32> {
    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW},
        core::w,
    };
    // Eight shades from light to dark, 4 bytes each.
    let mut b = [0u8; 32];
    let mut n = 32u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AccentPalette"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    let i = if dark { 4 } else { 16 };
    (r.is_ok() && n == 32).then(|| Color32::from_rgb(b[i], b[i + 1], b[i + 2]))
}

#[cfg(target_os = "macos")]
pub fn accent(_: bool) -> Option<Color32> {
    use objc2_app_kit::{NSColor, NSColorSpace};
    let c = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let b = |v: f64| (v * 255.0).round() as u8;
    Some(Color32::from_rgb(b(c.redComponent()), b(c.greenComponent()), b(c.blueComponent())))
}

#[cfg(target_os = "linux")]
fn gnome(key: &str) -> Option<String> {
    let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "linux")]
pub fn accent(_: bool) -> Option<Color32> {
    let v = match gnome("accent-color")?.as_str() {
        "teal" => 0x2190a4ff,
        "green" => 0x3a944aff,
        "yellow" => 0xc88800ff,
        "orange" => 0xed5b00ff,
        "red" => 0xe62d42ff,
        "pink" => 0xd56199ff,
        "purple" => 0x9141acff,
        "slate" => 0x6f8396ff,
        _ => return None,
    };
    Some(c(v))
}

/// Whether the person likes it dark. Nothing where egui asks the system itself.
pub fn dark() -> Option<bool> {
    #[cfg(target_os = "linux")]
    return gnome("color-scheme").map(|s| s.contains("dark"));
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_accent_can_be_seen_and_read() {
        for dark in [true, false] {
            for v in [0x000000ff, 0x4a4a4aff, 0xffffffff, 0xffff00ff, 0x0000ffff, 0x7a4526ff] {
                let l = Look::new(dark, Some(c(v)));
                assert!(contrast(l.accent, l.page) >= 3.4, "{dark} {v:x}");
                assert!(contrast(l.accent, l.on_accent) >= 3.0, "{dark} {v:x}");
            }
        }
    }
}
