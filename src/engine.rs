//! The part that works: decides what comes next, fetches it, hangs it, and remembers it.
use crate::{
    catalog, ipc,
    ipc::{Answer, Ask},
    label,
    picture::{self, Bytes},
    places,
    settings::{Settings, State},
    startup, store,
    sun::{self, Place},
    wake, wall,
    wall::{Hang, Screen},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn seconds_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub struct Engine {
    pub state: State,
    pub error: Option<String>,
}

/// The wallpaper from before Umber is noted here, once.
fn before_umber() -> PathBuf {
    places::config().join("before.json")
}

fn read_before() -> Vec<PathBuf> {
    std::fs::read(before_umber()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl Engine {
    pub fn load() -> Engine {
        Engine { state: State::load(), error: None }
    }

    fn save(&mut self) {
        if let Err(e) = self.state.save() {
            self.error = Some(format!("The settings could not be saved: {e}"));
        }
    }

    pub fn answer(&self) -> Answer {
        let (kept, kept_bytes) = store::used();
        Answer {
            state: self.state.clone(),
            working: false,
            error: self.error.clone(),
            kept,
            kept_bytes,
            note: wall::note().map(Into::into),
            can_restore: read_before().iter().any(|p| p.is_file()),
            can_leave: wall::plain().is_some() || read_before().iter().any(|p| p.is_file()),
            screens: wall::screens().len(),
        }
    }

    fn wait_again(&mut self) {
        self.state.due = self.state.settings.interval().map_or(0, |s| seconds_now() + s);
    }

    /// How many different paintings hang at the same time.
    fn places(&self, screens: &[Screen]) -> usize {
        if self.state.settings.screens == "same" { 1 } else { screens.len().max(1) }
    }

    fn next(&mut self) -> Result<(), String> {
        let screens = wall::screens();
        let mut state = self.state.clone();
        let mut ids = Vec::new();
        let mut trouble = None;
        for _ in 0..self.places(&screens) {
            let Some(id) = state.draw(|_| true) else { break };
            let p = catalog::get(&id).ok_or("The painting is not in the list.")?;
            let id = match store::get(p) {
                Ok(_) => id,
                // Without internet it goes on with what is here.
                Err(e) => {
                    trouble = Some(e);
                    let now = state.now.clone();
                    match state.draw(|id| store::has(id) && !now.iter().any(|n| n == id) && !ids.iter().any(|n| n == id)) {
                        Some(id) => id,
                        None => break,
                    }
                }
            };
            if state.settings.order != "shuffle" {
                state.now = vec![id.clone()];
            }
            ids.push(id);
        }
        if ids.is_empty() {
            // Tries again before long, but doesn't hammer.
            self.state.due = if self.state.settings.interval().is_some() { seconds_now() + 300 } else { 0 };
            return Err(trouble.unwrap_or_else(|| "There is no painting to show.".into()));
        }
        state.now = self.state.now.clone();
        self.state = state;
        self.hang(ids, &screens, true)
    }

    /// Hangs these, one for each screen in turn, with the chosen transition.
    fn hang(&mut self, ids: Vec<String>, screens: &[Screen], remember: bool) -> Result<(), String> {
        let ms = self.state.settings.transition_ms();
        let transition = self.state.settings.transition.clone();
        self.hang_with(ids, screens, remember, &transition, ms)
    }

    fn hang_with(&mut self, ids: Vec<String>, screens: &[Screen], remember: bool, transition: &str, ms: u64) -> Result<(), String> {
        if screens.is_empty() {
            return Err("No screen is there to hang a painting on.".into());
        }
        if !before_umber().exists() {
            let now: Vec<PathBuf> = wall::current().into_iter().filter(|p| !p.starts_with(places::paintings())).collect();
            let _ = places::write_whole(&before_umber(), &serde_json::to_vec(&now).unwrap_or_default());
        }
        let dim = self.state.settings.dim_percent();
        let mut what = Vec::new();
        if self.state.settings.label == "on" {
            // Each screen has a shape and a taskbar of its own.
            for (i, s) in screens.iter().enumerate() {
                what.push(Hang { screen: s.clone(), file: labeled(&ids[i % ids.len()], &self.state.settings, dim, s)? });
            }
        } else {
            let mut files = Vec::new();
            for id in &ids {
                let file = store::get(Self::known(id)?)?;
                files.push(if dim > 0 { dimmed(&file, id, dim)? } else { file });
            }
            what.extend(screens.iter().enumerate().map(|(i, s)| Hang { screen: s.clone(), file: files[i % files.len()].clone() }));
        }
        wall::hang(&what, transition, ms)?;
        self.state.away = false;
        self.state.hung_dim = Some(dim);
        tidy_dimmed(&what.iter().map(|h| h.file.clone()).collect::<Vec<_>>());
        if remember && !self.state.now.is_empty() && self.state.now != ids {
            self.state.before.push(std::mem::take(&mut self.state.now));
            let many = self.state.before.len();
            if many > 200 {
                self.state.before.drain(..many - 200);
            }
        }
        self.state.now = ids;
        self.wait_again();
        Ok(())
    }

    fn again(&mut self, transition: &str, ms: u64) -> Result<(), String> {
        // It is seen when the person comes back.
        if self.state.away {
            return Ok(());
        }
        let screens = wall::screens();
        let mut ids = self.state.now.clone();
        ids.retain(|id| catalog::get(id).is_some());
        if ids.is_empty() {
            return self.next();
        }
        let due = self.state.due;
        ids.truncate(self.places(&screens));
        while ids.len() < self.places(&screens) {
            match self.state.draw(|id| !ids.iter().any(|i| i == id)) {
                Some(id) => ids.push(id),
                None => break,
            }
        }
        let done = self.hang_with(ids, &screens, false, transition, ms);
        self.state.due = due;
        done
    }

    /// Hangs something that is not a painting. Nothing changes after that until the person comes back.
    fn leave(&mut self, files: &[PathBuf]) -> Result<(), String> {
        if files.is_empty() {
            return Err("Your old wallpaper is not there anymore.".into());
        }
        let what: Vec<Hang> = wall::screens().into_iter().enumerate().map(|(i, screen)| Hang { screen, file: files[i % files.len()].clone() }).collect();
        wall::hang(&what, &self.state.settings.transition, self.state.settings.transition_ms())?;
        self.state.away = true;
        Ok(())
    }

    /// The painting from before hangs again, and the time until the next one starts anew.
    fn come_back(&mut self) -> Result<(), String> {
        if !self.state.away {
            return Ok(());
        }
        self.state.away = false;
        let hidden = self.state.now.iter().any(|id| self.state.hidden.contains(id));
        let (transition, ms) = (self.state.settings.transition.clone(), self.state.settings.transition_ms());
        let done = if hidden { self.next() } else { self.again(&transition, ms) };
        self.state.away = done.is_err();
        self.wait_again();
        done
    }

    /// Finds out where the sun sets, if that matters. The time zone says it at once, and only roughly.
    fn find_place(&mut self) {
        let s = &mut self.state.settings;
        if s.needs_place() {
            let zone = sun::zone();
            if s.place.as_ref().is_none_or(|p| p.zone != zone) {
                s.place = Place::of_zone(&zone);
            }
        }
    }

    /// The system knows it better, but may need some seconds.
    fn ask_place(&mut self) {
        if self.state.settings.needs_place()
            && let Some(p) = &mut self.state.settings.place
            && !p.asked
        {
            p.ask();
            self.save();
        }
    }

    fn known(id: &str) -> Result<&'static catalog::Painting, String> {
        catalog::find(id).ok_or_else(|| format!("There is no painting \"{id}\"."))
    }

    fn work(&mut self, ask: &Ask) -> Result<(), String> {
        match ask {
            Ask::Status | Ask::Quit => Ok(()),
            Ask::Next => self.next(),
            Ask::Previous => {
                let Some(last) = self.state.before.pop() else { return Err("There is no painting before this one.".into()) };
                let now = std::mem::take(&mut self.state.now);
                self.state.to_come.extend(now.iter().rev().cloned());
                let done = self.hang(last, &wall::screens(), false);
                if done.is_err() {
                    self.state.now = now;
                }
                done
            }
            Ask::Show { id } => {
                let p = Self::known(id)?;
                let screens = wall::screens();
                // The one that was chosen goes on the first screen, the others keep theirs.
                let mut ids = self.state.now.clone();
                ids.truncate(self.places(&screens));
                if ids.is_empty() { ids.push(p.id.clone()) } else { ids[0] = p.id.clone() }
                self.hang(ids, &screens, true)
            }
            Ask::Pause { on } => {
                self.state.paused = *on;
                self.wait_again();
                if *on { Ok(()) } else { self.come_back() }
            }
            Ask::Favorite { id, on } => {
                let id = &Self::known(id)?.id;
                self.state.favorites.retain(|f| f != id);
                if *on {
                    self.state.favorites.push(id.clone());
                    self.state.hidden.retain(|h| h != id);
                }
                Ok(())
            }
            Ask::Hide { id, on } => {
                let id = &Self::known(id)?.id;
                self.state.hidden.retain(|h| h != id);
                if *on {
                    self.state.hidden.push(id.clone());
                    self.state.favorites.retain(|f| f != id);
                    if self.state.now.contains(id) && !self.state.away {
                        return self.next();
                    }
                }
                Ok(())
            }
            Ask::Set { name, value } => {
                let old = self.state.settings.clone();
                self.state.settings.set(name, value)?;
                if name == "night" || name == "night-when" {
                    // Turned on again, it also asks again where it is.
                    self.state.settings.place = None;
                }
                self.find_place();
                if name == "startup" {
                    // Also when it was on already, because until the welcome page is done nothing is written.
                    self.state.welcomed = true;
                    return startup::set(value == "on");
                }
                if self.state.settings == old {
                    return Ok(());
                }
                match name.as_str() {
                    "every" => self.wait_again(),
                    _ if !self.state.settings.looks_like(&old) => self.again("fade", 400)?,
                    "screens" => self.again("fade", 400)?,
                    "which" => {
                        let fits = self.state.pool().iter().any(|p| self.state.now.contains(&p.id));
                        if !fits && !self.state.away {
                            self.next()?;
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            Ask::Reset => {
                let old = std::mem::take(&mut self.state.settings);
                self.wait_again();
                if old.startup != self.state.settings.startup {
                    startup::set(true)?;
                }
                if self.state.settings.looks_like(&old) { Ok(()) } else { self.again("fade", 400) }
            }
            Ask::Welcomed => {
                self.state.welcomed = true;
                startup::set(self.state.settings.startup == "on")
            }
            Ask::Restore => {
                let mut old: Vec<PathBuf> = read_before().into_iter().filter(|p| p.is_file()).collect();
                if old.is_empty() {
                    old.extend(wall::plain());
                }
                self.leave(&old)
            }
            Ask::Away { on: false } => self.come_back(),
            Ask::Away { on: true } => match wall::plain() {
                Some(file) => self.leave(&[file]),
                None => self.work(&Ask::Restore),
            },
            Ask::Again => self.again("cut", 0),
            Ask::Light => self.again("fade", 2000),
            Ask::Space => {
                let right = self.state.now.iter().all(|id| wall::current().iter().any(|f| f.file_stem().is_some_and(|n| n.to_string_lossy().starts_with(id.as_str()))));
                if right || self.state.paused || self.state.away || self.state.now.is_empty() { Ok(()) } else { self.again("cut", 0) }
            }
        }
    }

    /// Does it, saves, and says how things are now.
    pub fn handle(&mut self, ask: &Ask) -> Answer {
        let closed = self.state.closes();
        self.error = self.work(ask).err();
        if *ask != Ask::Status {
            self.save();
            if let Err(e) = wake::follow(&self.state, closed) {
                self.error.get_or_insert(e);
            }
        }
        let mut a = self.answer();
        a.error = self.error.clone();
        a
    }

    /// Fetches what comes next, so that the change itself needs no internet and no waiting. Then makes room.
    fn look_ahead(&mut self) {
        // Fills the shuffled list, so that what is fetched here is what really comes.
        if self.state.settings.order == "shuffle"
            && self.state.to_come.is_empty()
            && let Some(id) = self.state.draw(|_| true)
        {
            self.state.to_come.push(id);
            self.save();
        }
        let mut ahead = self.state.clone();
        let mut soon = Vec::new();
        for _ in 0..self.places(&wall::screens()) {
            let Some(id) = ahead.draw(|_| true) else { break };
            ahead.now = vec![id.clone()];
            if let Some(p) = catalog::get(&id) {
                let _ = store::get(p);
            }
            soon.push(id);
        }
        let keep: Vec<&String> = self.state.now.iter().chain(&self.state.favorites).chain(&soon).collect();
        store::tidy(self.state.settings.space_bytes(), &keep);
    }

    /// With "Keep them all", fetches one more that isn't here yet. False if there is nothing to do.
    fn fetch_one_more(&self) -> bool {
        self.state.settings.space == "all" && catalog::all().iter().find(|p| !self.state.hidden.contains(&p.id) && !store::has(&p.id)).is_some_and(|p| store::get(p).is_ok())
    }

    fn is_due(&self) -> bool {
        !self.state.paused && !self.state.away && self.state.due > 0 && seconds_now() >= self.state.due
    }
}

/// A darker copy. The name says which and how much, because the systems remember pictures by their name.
fn dimmed(file: &Path, id: &str, percent: u32) -> Result<PathBuf, String> {
    let to = places::paintings().join("dimmed").join(format!("{id}-{percent}.jpg"));
    if !to.exists() {
        let mut p = picture::open(file, Bytes::Rgba)?;
        p.dim(percent);
        places::write_whole(&to, &p.to_jpeg(Bytes::Rgba)?).map_err(|e| format!("The dimmed painting could not be saved: {e}"))?;
    }
    Ok(to)
}

/// A copy with the name of the painting on it, in the shape of this screen. So the words are neither cut off nor under the taskbar.
fn labeled(id: &str, s: &Settings, dim: u32, screen: &Screen) -> Result<PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let p = Engine::known(id)?;
    let file = store::get(p)?;
    let free = wall::free(screen);
    let mut h = std::hash::DefaultHasher::new();
    (dim, &s.label_place, &s.label_dim, &s.label_font, &s.label_size, screen.width, screen.height, format!("{free:?}")).hash(&mut h);
    let to = places::paintings().join("dimmed").join(format!("{id}-{:x}.jpg", h.finish()));
    if !to.exists() {
        let mut p2 = picture::open(&file, Bytes::Rgba)?;
        // As large as the painting has it.
        let scale = (p2.width as f32 / screen.width.max(1) as f32).min(p2.height as f32 / screen.height.max(1) as f32);
        let part = |n: u32| (n as f32 * scale).round().max(1.0) as u32;
        p2 = p2.fill(part(screen.width), part(screen.height))?;
        p2.dim(dim);
        if let Some(words) = label::set(p, s, p2.width, p2.height, free, 1.0) {
            words.draw(&mut p2);
        }
        places::write_whole(&to, &p2.to_jpeg(Bytes::Rgba)?).map_err(|e| format!("The painting with its name could not be saved: {e}"))?;
    }
    Ok(to)
}

fn tidy_dimmed(keep: &[PathBuf]) {
    for f in std::fs::read_dir(places::paintings().join("dimmed")).into_iter().flatten().flatten() {
        if !keep.contains(&f.path()) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// How many seconds it waits for more to do before it closes. The window asks every second.
const STAYS: u64 = 10;

/// The engine on a thread of its own, for the app that waits next to the clock.
#[derive(Clone)]
pub struct Running {
    send: mpsc::Sender<(Ask, Option<mpsc::Sender<Answer>>)>,
    last: Arc<Mutex<Answer>>,
    working: Arc<AtomicBool>,
    /// When the window or a command last asked something.
    asked: Arc<AtomicU64>,
}

impl Running {
    /// Nothing if Umber runs already. `changed` is called after everything that happened.
    pub fn start(changed: impl Fn(&Answer) + Send + 'static, quit: impl Fn() + Send + 'static) -> Option<Running> {
        let (send, receive) = mpsc::channel::<(Ask, Option<mpsc::Sender<Answer>>)>();
        let me = Running { send, last: Arc::default(), working: Arc::default(), asked: Arc::new(seconds_now().into()) };
        let mut engine = Engine::load();
        // Without asking the system yet, so that the start takes no time.
        me.last.lock().unwrap_or_else(|e| e.into_inner()).state = engine.state.clone();
        let there = me.clone();
        let answered = ipc::listen(ipc::Who::Background, move |line| match serde_json::from_str::<Ask>(line) {
            Ok(ask) => {
                there.asked.store(seconds_now(), Ordering::Relaxed);
                let a = there.ask(ask);
                there.asked.store(seconds_now(), Ordering::Relaxed);
                serde_json::to_string(&a).unwrap_or_default()
            }
            Err(_) => "{}".into(),
        });
        if !answered {
            return None;
        }
        let inner = me.clone();
        std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || {
                let tell = |engine: &Engine| {
                    let a = engine.answer();
                    *inner.last.lock().unwrap_or_else(|e| e.into_inner()) = a.clone();
                    changed(&a);
                    a
                };
                let mut screens = wall::screens();
                tell(&engine);
                if engine.state.now.is_empty() && engine.state.welcomed && !engine.state.away {
                    engine.handle(&Ask::Next);
                    tell(&engine);
                }
                let mut ahead = engine.state.welcomed;
                loop {
                    engine.find_place();
                    if std::mem::take(&mut ahead) {
                        engine.ask_place();
                        engine.look_ahead();
                        tell(&engine);
                    }
                    // Looks at the clock itself at least once a minute, because a sleeping computer doesn't count the seconds.
                    let more = engine.state.welcomed && engine.fetch_one_more();
                    let closes = engine.state.closes();
                    if closes && !more && !engine.is_due() && seconds_now().saturating_sub(inner.asked.load(Ordering::Relaxed)) > STAYS {
                        match wake::follow(&engine.state, true) {
                            Ok(()) => return quit(),
                            // Then it stays, so that the paintings go on.
                            Err(e) => engine.error = Some(e),
                        }
                    }
                    let wait = if more || closes { 1 } else if engine.state.paused || engine.state.away || engine.state.due == 0 { 60 } else { engine.state.due.saturating_sub(seconds_now()).clamp(1, 60) };
                    let wait = engine.state.settings.dim_changes_in().map_or(wait, |s| wait.min(s));
                    crate::picture::give_back_memory();
                    match receive.recv_timeout(Duration::from_secs(wait)) {
                        Ok((Ask::Quit, reply)) => {
                            if let Some(r) = reply {
                                let _ = r.send(engine.answer());
                            }
                            let _ = wake::clear();
                            quit();
                        }
                        Ok((ask, reply)) => {
                            inner.working.store(true, Ordering::Relaxed);
                            engine.handle(&ask);
                            inner.working.store(false, Ordering::Relaxed);
                            let a = tell(&engine);
                            if let Some(r) = reply {
                                let _ = r.send(a);
                            }
                            screens = wall::screens();
                            ahead = engine.state.welcomed;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let now = wall::screens();
                            if now != screens && !now.is_empty() && !engine.state.now.is_empty() && !engine.state.paused && !engine.state.away {
                                screens = now;
                                engine.handle(&Ask::Again);
                                tell(&engine);
                            }
                            if engine.is_due() {
                                if engine.state.settings.busy == "on" && wall::busy() {
                                    engine.state.due = seconds_now() + if engine.state.closes() { 300 } else { 60 };
                                    continue;
                                }
                                inner.working.store(true, Ordering::Relaxed);
                                engine.handle(&Ask::Next);
                                inner.working.store(false, Ordering::Relaxed);
                                tell(&engine);
                                ahead = engine.error.is_none();
                            } else if engine.state.dim_is_old() && !(engine.state.settings.busy == "on" && wall::busy()) {
                                engine.handle(&Ask::Light);
                                tell(&engine);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .ok()?;
        Some(me)
    }

    /// Waits until it is done. A look at how things are never waits.
    pub fn ask(&self, ask: Ask) -> Answer {
        let last = || {
            let mut a = self.last.lock().unwrap_or_else(|e| e.into_inner()).clone();
            a.working = self.working.load(Ordering::Relaxed);
            a
        };
        if ask == Ask::Status {
            return last();
        }
        let (send, receive) = mpsc::channel();
        let _ = self.send.send((ask, Some(send)));
        receive.recv().unwrap_or_else(|_| last())
    }

    /// Doesn't wait. For menus.
    pub fn tell(&self, ask: Ask) {
        let _ = self.send.send((ask, None));
    }
}
