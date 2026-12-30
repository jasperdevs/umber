//! How the window and the command line talk to the part of Umber that changes the wallpaper: one line of JSON each way.
use crate::{places, settings::State};
use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
pub enum Ask {
    Status,
    Next,
    Previous,
    Show { id: String },
    Pause { on: bool },
    Favorite { id: String, on: bool },
    Hide { id: String, on: bool },
    Set { name: String, value: String },
    Reset,
    Welcomed,
    Restore,
    /// Hangs the system's own wallpaper, or the painting again that was there before that.
    Away { on: bool },
    /// The screens changed. Hangs again what should be there.
    Again,
    /// The time of the day has another dim.
    Light,
    /// Another Space of a Mac is seen, which may still have an older painting.
    Space,
    Quit,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Answer {
    pub state: State,
    /// Something is being loaded or changed at the moment.
    pub working: bool,
    pub error: Option<String>,
    pub kept: usize,
    pub kept_bytes: u64,
    pub note: Option<String>,
    pub can_restore: bool,
    /// There is another wallpaper to go to.
    #[serde(default)]
    pub can_leave: bool,
    pub screens: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Who {
    Background,
    Window,
}

fn name(who: Who) -> std::io::Result<Name<'static>> {
    let what = if who == Who::Background { "background" } else { "window" };
    #[cfg(windows)]
    {
        use interprocess::local_socket::GenericNamespaced;
        use std::hash::{Hash, Hasher};
        // One for each person and each folder of settings.
        let mut h = std::hash::DefaultHasher::new();
        places::config().hash(&mut h);
        format!("umber-{what}-{:x}", h.finish()).to_ns_name::<GenericNamespaced>()
    }
    #[cfg(unix)]
    {
        use interprocess::local_socket::GenericFilePath;
        std::fs::create_dir_all(places::config())?;
        places::config().join(format!("{what}.sock")).to_fs_name::<GenericFilePath>()
    }
}

fn talk(who: Who, line: &str) -> std::io::Result<String> {
    let mut s = Stream::connect(name(who)?)?;
    s.write_all(line.as_bytes())?;
    s.write_all(b"\n")?;
    let mut answer = String::new();
    BufReader::new(&s).read_line(&mut answer)?;
    Ok(answer)
}

/// Nothing if Umber isn't running.
pub fn ask(ask: &Ask) -> Option<Answer> {
    serde_json::from_str(&talk(Who::Background, &serde_json::to_string(ask).ok()?).ok()?).ok()
}

/// Brings the window to the front, if there is one.
pub fn front(who: Who) -> bool {
    talk(who, "\"front\"").is_ok()
}

/// Answers every line that comes in, each caller on a thread of its own. False if somebody else does that already.
pub fn listen(who: Who, answer: impl Fn(&str) -> String + Send + Sync + 'static) -> bool {
    let running = talk(who, "\"there\"").is_ok();
    if running {
        return false;
    }
    #[cfg(unix)]
    let _ = std::fs::remove_file(places::config().join(if who == Who::Background { "background.sock" } else { "window.sock" }));
    let Ok(listener) = name(who).and_then(|n| ListenerOptions::new().name(n).create_sync()) else { return false };
    let answer = std::sync::Arc::new(answer);
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let answer = answer.clone();
            std::thread::spawn(move || {
                let mut line = String::new();
                let mut r = BufReader::new(&s);
                if std::io::Read::take(&mut r, 1 << 16).read_line(&mut line).is_ok() {
                    let mut text = answer(line.trim());
                    text.push('\n');
                    let _ = (&s).write_all(text.as_bytes());
                    let _ = (&s).flush();
                }
            });
        }
    });
    true
}
