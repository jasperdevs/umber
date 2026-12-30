//! What the person chose, and where Umber is right now.
use crate::{catalog, catalog::Painting, places};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Every value a setting can have, with its name in the window. The command line uses the first one.
pub const EVERY: &[(&str, &str, u64)] = &[
    ("1m", "1 minute", 1),
    ("5m", "5 minutes", 5),
    ("15m", "15 minutes", 15),
    ("30m", "30 minutes", 30),
    ("1h", "1 hour", 60),
    ("3h", "3 hours", 180),
    ("6h", "6 hours", 360),
    ("12h", "12 hours", 720),
    ("1d", "Day", 1440),
    ("1w", "Week", 10080),
    ("never", "Never", 0),
];
pub const KINDS: &[(&str, &str)] = &[("land", "Landscapes"), ("sea", "Sea and ships"), ("city", "Towns and buildings"), ("people", "People and stories"), ("things", "Animals and things")];
pub const WHICH: &[(&str, &str)] = &[
    ("all", "All paintings"),
    ("favorites", "Favorites"),
    ("dark", "Dark ones"),
    ("light", "Light ones"),
    ("land", "Landscapes"),
    ("sea", "Sea and ships"),
    ("city", "Towns and buildings"),
    ("people", "People and stories"),
    ("things", "Animals and things"),
];
pub const ORDER: &[(&str, &str)] = &[("shuffle", "Shuffled"), ("painter", "By painter"), ("year", "Oldest first")];
pub const TRANSITION: &[(&str, &str)] =
    &[("cut", "Cut"), ("fade", "Fade"), ("black", "Through black"), ("slide", "Slide"), ("wipe", "Wipe"), ("circle", "Circle")];
pub const SECONDS: &[(&str, &str)] = &[("0.3", "0.3 seconds"), ("0.5", "0.5 seconds"), ("1", "1 second"), ("2", "2 seconds"), ("3", "3 seconds"), ("5", "5 seconds"), ("10", "10 seconds")];
pub const SCREENS: &[(&str, &str)] = &[("different", "A different one on each"), ("same", "The same on all")];
pub const SPACE: &[(&str, &str)] = &[("100", "100 MB"), ("250", "250 MB"), ("500", "500 MB"), ("1000", "1 GB"), ("all", "Keep them all")];
pub const DIM: &[(&str, &str)] = &[
    ("0", "Off"), ("10", "10%"), ("20", "20%"), ("30", "30%"), ("40", "40%"), ("50", "50%"), ("60", "60%"), ("70", "70%"), ("80", "80%"), ("90", "90%"),
];
pub const LABEL_PLACE: &[(&str, &str)] = &[
    ("bottom-left", "Bottom left"),
    ("bottom-middle", "Bottom middle"),
    ("bottom-right", "Bottom right"),
    ("top-left", "Top left"),
    ("top-middle", "Top middle"),
    ("top-right", "Top right"),
];
pub const LABEL_FONT: &[(&str, &str)] = &[
    ("plain", "Plain"),
    ("bold", "Bold"),
    ("serif", "Serif"),
    ("italic", "Italic"),
    ("book", "Old book"),
    ("typewriter", "Typewriter"),
    ("hand", "Handwriting"),
];
pub const LABEL_SIZE: &[(&str, &str)] = &[("small", "Small"), ("medium", "Medium"), ("large", "Large")];
pub const YES: &[(&str, &str)] = &[("on", "On"), ("off", "Off")];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub every: String,
    pub order: String,
    pub which: String,
    pub transition: String,
    pub seconds: String,
    pub screens: String,
    pub dim: String,
    pub space: String,
    pub startup: String,
    pub busy: String,
    pub tray: String,
    pub between: String,
    pub label: String,
    #[serde(rename = "label-place")]
    pub label_place: String,
    #[serde(rename = "label-dim")]
    pub label_dim: String,
    #[serde(rename = "label-font")]
    pub label_font: String,
    #[serde(rename = "label-size")]
    pub label_size: String,
}

impl Default for Settings {
    fn default() -> Self {
        let s = |t: &str| t.to_string();
        Settings {
            every: s("30m"),
            order: s("shuffle"),
            which: s("all"),
            transition: s("fade"),
            seconds: s("2"),
            screens: s("different"),
            dim: s("0"),
            space: s("500"),
            startup: s("on"),
            busy: s("on"),
            tray: s("next"),
            between: s("stay"),
            label: s("off"),
            label_place: s("bottom-left"),
            label_dim: s("20"),
            label_font: s("plain"),
            label_size: s("medium"),
        }
    }
}

/// Name on the command line, title and sentence in the window.
pub struct About {
    pub name: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

pub const ABOUT: &[About] = &[
    About { name: "every", title: "Change every", text: "How long a painting stays." },
    About { name: "which", title: "Which paintings", text: "Take all of them, or only some." },
    About { name: "order", title: "Order", text: "Shuffled shows each one once before any comes again." },
    About { name: "transition", title: "Transition", text: "How one painting becomes the next." },
    About { name: "seconds", title: "Transition time", text: "How long that takes. A cut takes no time." },
    About { name: "dim", title: "Dim", text: "Makes every painting darker, so icons and eyes have it easier." },
    About { name: "label", title: "Name on the wallpaper", text: "Shows the title, the painter and the year." },
    About { name: "label-place", title: "Name position", text: "Where the name stands." },
    About { name: "label-dim", title: "Name dimness", text: "How much the name fades into the painting." },
    About { name: "label-font", title: "Name font", text: "The letters it is written in." },
    About { name: "label-size", title: "Name size", text: "How large the letters are." },
    About { name: "screens", title: "More than one screen", text: "What hangs on your other screens." },
    About { name: "busy", title: "Wait for games and films", text: "Nothing changes while an app fills the screen." },
    About { name: "startup", title: "Launch on startup", text: "Start Umber when you log in." },
    About { name: "tray", title: "Icon left click", text: "What happens when you click Umber's icon." },
    // Only Windows can wake Umber at any time.
    #[cfg(windows)]
    About { name: "between", title: "Between paintings", text: "Closed, it uses no memory and has no icon. Windows starts it for the next one." },
    About { name: "space", title: "Space for paintings", text: "Older ones make room for new ones. Favorites stay." },
];

pub const TRAY: &[(&str, &str)] = &[("next", "Next painting"), ("open", "Open Umber")];

pub const BETWEEN: &[(&str, &str)] = &[("stay", "Stay next to the clock"), ("close", "Close")];

pub fn choices(name: &str) -> Option<Vec<(&'static str, &'static str)>> {
    Some(match name {
        "every" => EVERY.iter().map(|e| (e.0, e.1)).collect(),
        "order" => ORDER.to_vec(),
        "which" => WHICH.to_vec(),
        "transition" => TRANSITION.to_vec(),
        "seconds" => SECONDS.to_vec(),
        "screens" => SCREENS.to_vec(),
        "dim" => DIM.to_vec(),
        "space" => SPACE.to_vec(),
        "label-place" => LABEL_PLACE.to_vec(),
        "label-dim" => DIM.to_vec(),
        "label-font" => LABEL_FONT.to_vec(),
        "label-size" => LABEL_SIZE.to_vec(),
        "startup" | "busy" | "label" => YES.to_vec(),
        "tray" => TRAY.to_vec(),
        "between" if cfg!(windows) => BETWEEN.to_vec(),
        _ => return None,
    })
}

impl Settings {
    fn field(&mut self, name: &str) -> Option<&mut String> {
        Some(match name {
            "every" => &mut self.every,
            "order" => &mut self.order,
            "which" => &mut self.which,
            "transition" => &mut self.transition,
            "seconds" => &mut self.seconds,
            "screens" => &mut self.screens,
            "dim" => &mut self.dim,
            "space" => &mut self.space,
            "startup" => &mut self.startup,
            "busy" => &mut self.busy,
            "tray" => &mut self.tray,
            "between" => &mut self.between,
            "label" => &mut self.label,
            "label-place" => &mut self.label_place,
            "label-dim" => &mut self.label_dim,
            "label-font" => &mut self.label_font,
            "label-size" => &mut self.label_size,
            _ => return None,
        })
    }

    pub fn get(&self, name: &str) -> Option<String> {
        self.clone().field(name).cloned()
    }

    /// Takes only values from the lists above.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let list = choices(name).ok_or_else(|| {
            format!("There is no setting {name}. There are {}.", ABOUT.iter().map(|a| a.name).collect::<Vec<_>>().join(", "))
        })?;
        let value = value.to_lowercase();
        if !list.iter().any(|c| c.0 == value) {
            return Err(format!("{name} can be {}.", list.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")));
        }
        *self.field(name).expect("a name with choices has a field") = value;
        Ok(())
    }

    /// Puts back the default where a file from another version, or a hand, wrote something unknown.
    fn repair(mut self) -> Self {
        let plain = Settings::default();
        for a in ABOUT {
            let value = self.get(a.name).unwrap_or_default();
            if self.set(a.name, &value).is_err() {
                let _ = self.set(a.name, &plain.get(a.name).unwrap_or_default());
            }
        }
        self
    }

    /// Seconds between two paintings, or nothing for never.
    pub fn interval(&self) -> Option<u64> {
        EVERY.iter().find(|e| e.0 == self.every).map(|e| e.2 * 60).filter(|s| *s > 0)
    }

    pub fn transition_ms(&self) -> u64 {
        if self.transition == "cut" { 0 } else { (self.seconds.parse::<f64>().unwrap_or(1.0) * 1000.0) as u64 }
    }

    /// 0 leaves the painting as it is, 90 takes away most of the light.
    pub fn dim_percent(&self) -> u32 {
        self.dim.parse().unwrap_or(0)
    }

    pub fn label_dim_percent(&self) -> u32 {
        self.label_dim.parse().unwrap_or(0)
    }

    /// Whether a painting looks the same on the wall with these as with those.
    pub fn looks_like(&self, other: &Settings) -> bool {
        let words = |s: &Settings| (s.label == "on").then(|| [&s.label_place, &s.label_dim, &s.label_font, &s.label_size].map(String::clone));
        self.dim == other.dim && words(self) == words(other)
    }

    pub fn space_bytes(&self) -> u64 {
        self.space.parse::<u64>().map(|m| m * 1_000_000).unwrap_or(u64::MAX)
    }
}

/// What Umber remembers from one start to the next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    pub paused: bool,
    /// The system's own wallpaper hangs there, until the person comes back.
    pub away: bool,
    pub favorites: Vec<String>,
    pub hidden: Vec<String>,
    /// What hangs on each screen, in the order of the system.
    pub now: Vec<String>,
    /// Shown before, the last one at the end.
    pub before: Vec<Vec<String>>,
    /// Shuffled and still to come, the next one at the end.
    pub to_come: Vec<String>,
    /// When the next change is due, in seconds since 1970.
    pub due: u64,
    pub welcomed: bool,
}

pub fn file() -> PathBuf {
    places::config().join("umber.json")
}

impl State {
    pub fn load() -> State {
        let read = |p: PathBuf| std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<State>(&b).ok());
        let mut s = match read(file()) {
            Some(s) => s,
            None => {
                // Keep what can't be read, in case somebody wants it back.
                if file().exists() {
                    let _ = std::fs::copy(file(), file().with_extension("unreadable.json"));
                }
                State::default()
            }
        };
        s.settings = s.settings.repair();
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        places::write_whole(&file(), &serde_json::to_vec_pretty(self)?)
    }

    /// Nothing of Umber runs between two paintings.
    pub fn closes(&self) -> bool {
        cfg!(windows) && self.welcomed && self.settings.between == "close"
    }

    pub fn fits(&self, p: &Painting) -> bool {
        !self.hidden.contains(&p.id)
            && match self.settings.which.as_str() {
                "all" => true,
                "favorites" => self.favorites.contains(&p.id),
                "dark" => p.is_dark(),
                "light" => !p.is_dark(),
                kind => p.kind == kind,
            }
    }

    /// Everything that may come, in the chosen order. If nothing fits, for example without favorites, it is everything.
    pub fn pool(&self) -> Vec<&'static Painting> {
        let mut all: Vec<_> = catalog::all().iter().filter(|p| self.fits(p)).collect();
        if all.is_empty() {
            all = catalog::all().iter().filter(|p| !self.hidden.contains(&p.id)).collect();
        }
        if all.is_empty() {
            all = catalog::all().iter().collect();
        }
        match self.settings.order.as_str() {
            "painter" => all.sort_by_key(|p| (catalog::fold(p.artist.rsplit(' ').next().unwrap_or("")), p.artist.clone(), year(p), p.id.clone())),
            "year" => all.sort_by_key(|p| (year(p), p.id.clone())),
            _ => {}
        }
        all
    }

    /// Takes the next painting. `usable` says no to those that can't be shown now, for example without internet.
    pub fn draw(&mut self, usable: impl Fn(&str) -> bool) -> Option<String> {
        let pool = self.pool();
        if self.settings.order != "shuffle" {
            let last = self.now.last().and_then(|id| pool.iter().position(|p| p.id == *id));
            let start = last.map_or(0, |i| i + 1);
            return (0..pool.len()).map(|i| &pool[(start + i) % pool.len()].id).find(|id| usable(id)).cloned();
        }
        let ids: std::collections::HashSet<&str> = pool.iter().map(|p| p.id.as_str()).collect();
        self.to_come.retain(|id| ids.contains(id.as_str()));
        for fresh in [false, true] {
            if fresh || self.to_come.is_empty() {
                self.to_come = pool.iter().map(|p| p.id.clone()).collect();
                fastrand::shuffle(&mut self.to_come);
                // What hangs there now should come last, not first.
                let (mut old, new): (Vec<_>, Vec<_>) = std::mem::take(&mut self.to_come).into_iter().partition(|id| self.now.contains(id));
                old.extend(new);
                self.to_come = old;
            }
            if let Some(i) = self.to_come.iter().rposition(|id| usable(id)) {
                return Some(self.to_come.remove(i));
            }
        }
        None
    }
}

fn year(p: &Painting) -> i32 {
    p.year.split(|c: char| !c.is_ascii_digit()).find(|t| t.len() == 4).and_then(|t| t.parse().ok()).unwrap_or(9999)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_takes_its_choices_and_nothing_else() {
        let mut s = Settings::default();
        assert_eq!(s.clone().repair(), s, "the defaults are choices");
        for a in ABOUT {
            for (value, _) in choices(a.name).unwrap() {
                s.set(a.name, value).unwrap();
                assert_eq!(s.get(a.name).unwrap(), value);
            }
            assert!(s.set(a.name, "nonsense").is_err());
        }
        assert!(s.set("nonsense", "on").is_err());
    }

    #[test]
    fn a_damaged_value_becomes_the_default() {
        let s: Settings = serde_json::from_str(r#"{"every":"77y","transition":"wipe"}"#).unwrap();
        let s = s.repair();
        assert_eq!((s.every.as_str(), s.transition.as_str()), ("30m", "wipe"));
    }

    #[test]
    fn a_picture_is_made_again_only_when_it_looks_different() {
        let old = Settings::default();
        let with = |changes: &[(&str, &str)]| {
            let mut s = old.clone();
            changes.iter().for_each(|(n, v)| s.set(n, v).unwrap());
            s
        };
        assert!(old.looks_like(&with(&[("every", "1h"), ("label-font", "hand")])), "nobody sees the font of words that are off");
        assert!(!old.looks_like(&with(&[("dim", "30")])));
        assert!(!old.looks_like(&with(&[("label", "on")])));
        assert!(!with(&[("label", "on")]).looks_like(&with(&[("label", "on"), ("label-place", "top-right")])));
    }

    #[test]
    fn shuffle_shows_each_once_before_any_again() {
        let mut s = State::default();
        let n = s.pool().len();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..n {
            let id = s.draw(|_| true).unwrap();
            assert!(seen.insert(id.clone()));
            s.now = vec![id];
        }
        let last = s.now[0].clone();
        assert_ne!(s.draw(|_| true).unwrap(), last, "never the same twice in a row");
    }

    #[test]
    fn in_order_it_goes_round() {
        let mut s = State::default();
        s.settings.order = "year".into();
        let pool: Vec<_> = s.pool().iter().map(|p| p.id.clone()).collect();
        s.now = vec![pool[pool.len() - 1].clone()];
        assert_eq!(s.draw(|_| true).unwrap(), pool[0]);
        assert_eq!(s.draw(|id| id == pool[3]).unwrap(), pool[3], "skips what can't be shown");
        assert!(s.draw(|_| false).is_none());
    }

    #[test]
    fn no_favorites_yet_means_all_but_hidden() {
        let mut s = State::default();
        s.settings.which = "favorites".into();
        s.hidden.push(catalog::all()[0].id.clone());
        assert_eq!(s.pool().len(), catalog::all().len() - 1);
        s.favorites.push(catalog::all()[1].id.clone());
        assert_eq!(s.pool().len(), 1);
    }
}
