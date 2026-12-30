//! Every desktop on Linux has its own way to hang a picture.
//!
//! GNOME, Cinnamon, Budgie, MATE, KDE Plasma and Xfce take the picture and do their own fade. Sway, Hyprland and the like
//! show it with awww (once called swww) or swaybg. On plain X11, such as i3 or Openbox, Umber paints the root window itself.
use super::{Hang, Screen};
use crate::{
    label::Free,
    picture::{self, Bytes, Picture},
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{randr::ConnectionExt as _, xproto::*},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Desktop {
    Gnome,
    Cinnamon,
    Mate,
    Plasma,
    Xfce,
    Awww(&'static str),
    Swaybg,
    X11,
    Unknown,
}

fn var(n: &str) -> String {
    std::env::var(n).unwrap_or_default()
}

fn installed(program: &str) -> bool {
    var("PATH").split(':').any(|d| Path::new(d).join(program).is_file())
}

fn desktop() -> Desktop {
    let name = var("XDG_CURRENT_DESKTOP").to_lowercase();
    let is = |n: &str| name.contains(n);
    if is("cinnamon") {
        Desktop::Cinnamon
    } else if is("mate") {
        Desktop::Mate
    } else if is("gnome") || is("unity") || is("budgie") || is("pantheon") {
        Desktop::Gnome
    } else if is("kde") {
        Desktop::Plasma
    } else if is("xfce") {
        Desktop::Xfce
    } else if !var("WAYLAND_DISPLAY").is_empty() {
        if installed("awww") {
            Desktop::Awww("awww")
        } else if installed("swww") {
            Desktop::Awww("swww")
        } else if installed("swaybg") {
            Desktop::Swaybg
        } else {
            Desktop::Unknown
        }
    } else if !var("DISPLAY").is_empty() {
        Desktop::X11
    } else {
        Desktop::Unknown
    }
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program} did not start: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn screens() -> Vec<Screen> {
    let one = || vec![Screen { id: "all".into(), x: 0, y: 0, width: 3840, height: 2160 }];
    match desktop() {
        Desktop::Awww(program) => {
            // ": DP-1: 2560x1440, scale: 1, ..."
            let text = run(program, &["query"]).unwrap_or_default();
            let found: Vec<_> = text
                .lines()
                .filter_map(|l| {
                    let mut parts = l.trim_start_matches(':').trim().split(':');
                    let id = parts.next()?.trim().to_string();
                    let (w, h) = parts.next()?.trim().split(',').next()?.split_once('x')?;
                    Some(Screen { id, x: 0, y: 0, width: w.parse().ok()?, height: h.parse().ok()? })
                })
                .collect();
            if found.is_empty() { one() } else { found }
        }
        Desktop::X11 => x11_screens().unwrap_or_else(|_| one()),
        Desktop::Plasma => {
            let n = plasma("print(desktops().filter(d => d.screen >= 0).length)").ok().and_then(|t| t.parse::<usize>().ok()).unwrap_or(1);
            (0..n.max(1)).map(|i| Screen { id: i.to_string(), x: 0, y: 0, width: 3840, height: 2160 }).collect()
        }
        // The others hang one picture on all screens, or Umber can't tell them apart.
        _ => one(),
    }
}

/// Every desktop and every distribution has another one. There Umber goes back to what hung before it.
pub fn plain() -> Option<PathBuf> {
    None
}

/// The desktops don't say where their panels are, so this leaves room for a usual one at the top and at the bottom.
pub fn free(_: &Screen) -> Free {
    Free { top: 0.04, bottom: 0.96, ..Free::ALL }
}

pub fn busy() -> bool {
    false
}

pub fn note() -> Option<&'static str> {
    match desktop() {
        Desktop::Gnome | Desktop::Cinnamon | Desktop::Mate | Desktop::Plasma | Desktop::Xfce => {
            Some("Your desktop changes the picture its own way, so transitions have no effect here.")
        }
        Desktop::Swaybg => Some("swaybg can only cut. With awww installed there are transitions."),
        Desktop::Unknown => Some("Umber doesn't know this desktop yet. On Wayland it needs awww or swaybg."),
        _ => None,
    }
}

/// What the desktops write as an address: a space becomes %20.
fn address(p: &Path) -> String {
    let mut out = String::from("file://");
    for b in p.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { out.push(b as char) } else { out.push_str(&format!("%{b:02X}")) }
    }
    out
}

fn plasma(script: &str) -> Result<String, String> {
    let program = ["qdbus6", "qdbus", "qdbus-qt6", "qdbus-qt5"].into_iter().find(|p| installed(p));
    match program {
        Some(p) => run(p, &["org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell.evaluateScript", script]),
        None => run(
            "gdbus",
            &["call", "--session", "--dest", "org.kde.plasmashell", "--object-path", "/PlasmaShell", "--method", "org.kde.PlasmaShell.evaluateScript", script],
        )
        .map(|t| t.trim_matches(|c| "()',\\n ".contains(c)).to_string()),
    }
}

pub fn current() -> Vec<PathBuf> {
    let text = match desktop() {
        Desktop::Gnome => run("gsettings", &["get", "org.gnome.desktop.background", "picture-uri"]),
        Desktop::Cinnamon => run("gsettings", &["get", "org.cinnamon.desktop.background", "picture-uri"]),
        Desktop::Mate => run("gsettings", &["get", "org.mate.background", "picture-filename"]),
        _ => return Vec::new(),
    };
    let text = text.unwrap_or_default();
    let p = PathBuf::from(text.trim_matches('\'').trim_start_matches("file://").replace("%20", " "));
    if p.is_file() { vec![p] } else { Vec::new() }
}

pub fn hang(what: &[Hang], transition: &str, ms: u64) -> Result<(), String> {
    let Some(first) = what.first() else { return Ok(()) };
    let file = first.file.to_string_lossy().into_owned();
    match desktop() {
        Desktop::Gnome => {
            run("gsettings", &["set", "org.gnome.desktop.background", "picture-options", "zoom"])?;
            // GNOME has one for the dark look. Older ones don't know it, and that is fine.
            let _ = run("gsettings", &["set", "org.gnome.desktop.background", "picture-uri-dark", &address(&first.file)]);
            run("gsettings", &["set", "org.gnome.desktop.background", "picture-uri", &address(&first.file)]).map(drop)
        }
        Desktop::Cinnamon => {
            run("gsettings", &["set", "org.cinnamon.desktop.background", "picture-options", "zoom"])?;
            run("gsettings", &["set", "org.cinnamon.desktop.background", "picture-uri", &address(&first.file)]).map(drop)
        }
        Desktop::Mate => {
            run("gsettings", &["set", "org.mate.background", "picture-options", "zoom"])?;
            run("gsettings", &["set", "org.mate.background", "picture-filename", &file]).map(drop)
        }
        Desktop::Plasma => {
            let files: Vec<String> = what.iter().map(|h| address(&h.file)).collect();
            let script = format!(
                "const f = {}; desktops().filter(d => d.screen >= 0).forEach((d, i) => {{ d.wallpaperPlugin = 'org.kde.image'; \
                 d.currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; d.writeConfig('FillMode', 2); d.writeConfig('Image', f[i % f.length]); }});",
                serde_json::to_string(&files).map_err(|e| e.to_string())?
            );
            plasma(&script).map(drop)
        }
        Desktop::Xfce => {
            let all = run("xfconf-query", &["-c", "xfce4-desktop", "-l"])?;
            for p in all.lines().filter(|l| l.ends_with("/last-image")) {
                run("xfconf-query", &["-c", "xfce4-desktop", "-p", p, "-s", &file])?;
                let _ = run("xfconf-query", &["-c", "xfce4-desktop", "-p", &p.replace("last-image", "image-style"), "-n", "-t", "int", "-s", "5"]);
            }
            Ok(())
        }
        Desktop::Awww(program) => {
            let kind = match transition {
                "cut" => "none",
                "slide" => "left",
                "wipe" => "wipe",
                "circle" => "center",
                _ => "fade",
            };
            let seconds = format!("{}", ms as f32 / 1000.0);
            for h in what {
                let f = h.file.to_string_lossy();
                let mut args = vec!["img", &*f, "--transition-type", kind, "--transition-duration", &seconds, "--transition-fps", "60"];
                if h.screen.id != "all" {
                    args.extend(["-o", h.screen.id.as_str()]);
                }
                run(program, &args)?;
            }
            Ok(())
        }
        Desktop::Swaybg => {
            static LAST: Mutex<Option<std::process::Child>> = Mutex::new(None);
            let new = Command::new("swaybg")
                .args(["-m", "fill", "-i", &file])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("swaybg did not start: {e}"))?;
            // The new one lies on top before the old one goes, so nothing flashes.
            std::thread::sleep(Duration::from_millis(700));
            if let Some(mut old) = LAST.lock().unwrap_or_else(|e| e.into_inner()).replace(new) {
                let _ = old.kill();
                let _ = old.wait();
            }
            Ok(())
        }
        Desktop::X11 => x11_hang(what, transition, ms).map_err(|e| format!("The X server did not take the picture: {e}")),
        Desktop::Unknown => Err(note().unwrap_or_default().to_string()),
    }
}

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn x11_screens() -> Outcome<Vec<Screen>> {
    let (c, n) = x11rb::connect(None)?;
    let root = c.setup().roots[n].root;
    let mut out = Vec::new();
    if let Ok(m) = c.randr_get_monitors(root, true)?.reply() {
        for m in m.monitors {
            let id = String::from_utf8_lossy(&c.get_atom_name(m.name)?.reply()?.name).into_owned();
            out.push(Screen { id, x: m.x.into(), y: m.y.into(), width: m.width.into(), height: m.height.into() });
        }
    }
    if out.is_empty() {
        let g = c.get_geometry(root)?.reply()?;
        out.push(Screen { id: "all".into(), x: 0, y: 0, width: g.width.into(), height: g.height.into() });
    }
    Ok(out)
}

/// Paints in strips, because the server takes only so much at once.
fn put(c: &RustConnection, to: Pixmap, gc: Gcontext, depth: u8, s: &Screen, pixels: &[u8]) -> Outcome<()> {
    let row = s.width as usize * 4;
    let rows = ((c.maximum_request_bytes() - 64) / row).clamp(1, 512);
    for (i, strip) in pixels.chunks(rows * row).enumerate() {
        let y = s.y as i16 + (i * rows) as i16;
        c.put_image(ImageFormat::Z_PIXMAP, to, gc, s.width as u16, (strip.len() / row) as u16, s.x as i16, y, 0, depth, strip)?;
    }
    Ok(())
}

fn x11_hang(what: &[Hang], transition: &str, ms: u64) -> Outcome<()> {
    let (c, n) = x11rb::connect(None)?;
    let screen = &c.setup().roots[n];
    let (root, depth) = (screen.root, screen.root_depth);
    if depth != 24 && depth != 32 {
        return Err(format!("it has {depth} bits of color, and Umber needs 24").into());
    }
    let size = c.get_geometry(root)?.reply()?;
    let whole = Screen { id: String::new(), x: 0, y: 0, width: size.width.into(), height: size.height.into() };
    let atom = |name: &str| -> Outcome<Atom> { Ok(c.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let (now, eset) = (atom("_XROOTPMAP_ID")?, atom("ESETROOT_PMAP_ID")?);
    let old_pixmap = c.get_property(false, root, now, AtomEnum::PIXMAP, 0, 1)?.reply()?.value32().and_then(|mut v| v.next()).filter(|p| *p != 0);

    let pixmap = c.generate_id()?;
    c.create_pixmap(depth, pixmap, root, size.width, size.height)?.check()?;
    let gc = c.generate_id()?;
    c.create_gc(gc, pixmap, &CreateGCAux::new().foreground(screen.black_pixel))?;
    c.poly_fill_rectangle(pixmap, gc, &[Rectangle { x: 0, y: 0, width: size.width, height: size.height }])?;
    let mut olds = Vec::new();
    if let Some(p) = old_pixmap
        && c.copy_area(p, pixmap, gc, 0, 0, 0, 0, size.width, size.height)?.check().is_ok()
    {}
    for h in what {
        let new = picture::open(&h.file, Bytes::Bgra)?.fill(h.screen.width, h.screen.height)?;
        let mut old = Picture { width: new.width, height: new.height, pixels: Vec::new() };
        if transition != "cut" {
            let s = &h.screen;
            old.pixels = c.get_image(ImageFormat::Z_PIXMAP, pixmap, s.x as i16, s.y as i16, s.width as u16, s.height as u16, !0)?.reply()?.data;
            old.pixels.resize(new.pixels.len(), 0);
        }
        olds.push((&h.screen, old, new));
    }
    c.change_window_attributes(root, &ChangeWindowAttributesAux::new().background_pixmap(pixmap))?;
    if transition != "cut" {
        let start = Instant::now();
        let mut out = Vec::new();
        loop {
            let t = start.elapsed().as_secs_f32() * 1000.0 / ms.max(1) as f32;
            if t >= 1.0 {
                break;
            }
            for (s, old, new) in &olds {
                out.resize(new.pixels.len(), 0);
                picture::between(old, new, transition, t, &mut out);
                put(&c, pixmap, gc, depth, s, &out)?;
            }
            c.clear_area(false, root, 0, 0, 0, 0)?;
            c.get_input_focus()?.reply()?; // waits until the server is done
            std::thread::sleep(Duration::from_millis(8));
        }
    }
    for (s, _, new) in &olds {
        put(&c, pixmap, gc, depth, s, &new.pixels)?;
    }
    c.clear_area(false, root, 0, 0, whole.width as u16, whole.height as u16)?;
    for a in [now, eset] {
        c.change_property32(PropMode::REPLACE, root, a, AtomEnum::PIXMAP, &[pixmap])?;
    }
    // The picture has to outlive this connection, and the one before it can go.
    c.set_close_down_mode(CloseDown::RETAIN_PERMANENT)?;
    if let Some(p) = old_pixmap {
        let _ = c.kill_client(p)?.check();
    }
    c.sync()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses() {
        assert_eq!(super::address(std::path::Path::new("/home/a b/ä.jpg")), "file:///home/a%20b/%C3%A4.jpg");
    }
}
