//! The window. It is a program of its own that asks the one next to the clock, so that closing it gives all of its memory back.
mod look;
mod parts;

use crate::{
    NAME, REPOSITORY, VERSION, catalog, clock,
    catalog::Painting,
    engine::seconds_now,
    ipc,
    ipc::{Answer, Ask},
    label,
    picture::{self, Bytes, ease},
    settings::{self, ABOUT, KINDS},
    startup, store, wall,
};
use egui::{Align2, Color32, ColorImage, CursorIcon, Key, Rect, Sense, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, WidgetInfo, Role, pos2, vec2};
use look::{Look, icon};
use parts::{Place, layout};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, mpsc,
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Wall,
    Paintings,
    General,
    Changing,
    Look,
    About,
}

/// Where each setting is: its page, its section, and its picture.
const PLACES: &[(Page, &str, &str, &str)] = &[
    (Page::General, "Startup", "startup", icon::POWER),
    (Page::General, "Startup", "tray", icon::CLICK),
    #[cfg(windows)]
    (Page::General, "Startup", "between", icon::HOURGLASS),
    (Page::General, "On this computer", "space", icon::STORAGE),
    (Page::Changing, "Time", "every", icon::TIMER),
    (Page::Changing, "Time", "busy", icon::GAMES),
    (Page::Changing, "Paintings", "which", icon::FILTER),
    (Page::Changing, "Paintings", "order", icon::SHUFFLE),
    (Page::Changing, "Paintings", "screens", icon::DESKTOP),
    (Page::Look, "Transition", "transition", icon::TRANSITION),
    (Page::Look, "Transition", "seconds", icon::HOURGLASS),
    (Page::Look, "Light", "dim", icon::BRIGHTNESS),
    (Page::Look, "Light", "night", icon::TIMER),
    (Page::Look, "Light", "night-dim", icon::BRIGHTNESS),
    (Page::Look, "Light", "night-when", icon::DESKTOP),
    (Page::Look, "Light", "night-from", icon::TIMER),
    (Page::Look, "Light", "night-until", icon::TIMER),
    (Page::Look, "Name of the painting", "label", icon::INFO),
    (Page::Look, "Name of the painting", "label-place", icon::DESKTOP),
    (Page::Look, "Name of the painting", "label-dim", icon::BRIGHTNESS),
    (Page::Look, "Name of the painting", "label-font", icon::TUNE),
    (Page::Look, "Name of the painting", "label-size", icon::TUNE),
];

const BACK: &str = "Back to Umber";

const PAGES: &[(Page, &str, &str)] = &[
    (Page::Wall, "On the wall", icon::IMAGE),
    (Page::Paintings, "Paintings", icon::IMAGES),
    (Page::General, "General", icon::SETTINGS),
    (Page::Changing, "Changing", icon::TIMER),
    (Page::Look, "Look", icon::BRIGHTNESS),
    (Page::About, "About", icon::INFO),
];

fn page_name(p: Page) -> &'static str {
    PAGES.iter().find(|x| x.0 == p).map_or("", |x| x.1)
}

enum Job {
    Do(Ask),
    /// A large picture of a painting that is on this computer.
    Big(String),
    Small,
    Version,
}

#[derive(Default)]
struct Shared {
    answer: Option<Answer>,
    /// How many jobs are not done yet.
    waiting: usize,
    big: Option<(String, ColorImage)>,
    small: Option<Result<Arc<Vec<u8>>, String>>,
    version: Option<Result<Option<String>, String>>,
}

struct App {
    shared: Arc<Mutex<Shared>>,
    jobs: mpsc::Sender<Job>,
    looked: Option<(bool, Look)>,
    page: Page,
    search: String,
    kind: &'static str,
    screen: usize,
    answer: Answer,
    /// The place of each small picture in the file, and those that are on the graphics card now with the frame they were last seen in.
    small: Option<Arc<Vec<u8>>>,
    small_error: Option<String>,
    small_asked: bool,
    places: Vec<(usize, usize)>,
    textures: HashMap<usize, (TextureHandle, u64)>,
    big: Option<(String, TextureHandle)>,
    big_asked: String,
    /// When the sample of the transition started.
    sample: Option<f64>,
    asked_reset: bool,
    first: bool,
    first_every: &'static str,
    first_startup: bool,
    burst: Option<TextureHandle>,
    slide_menu: bool,
    /// The words on the small wall, with what they were made from.
    words: Option<(String, TextureHandle, Rect)>,
}

/// Opens the window and stays until it is closed. If there is one already, that comes to the front.
pub fn run() -> i32 {
    if ipc::front(ipc::Who::Window) {
        return 0;
    }
    // The part that changes the wallpaper starts with the window, if it doesn't run yet.
    let mut answer = ipc::ask(&Ask::Status);
    if answer.is_none() {
        if let Err(e) = startup::spawn(&["background"]) {
            eprintln!("umber: {e}");
        }
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            answer = ipc::ask(&Ask::Status);
            if answer.is_some() {
                break;
            }
        }
    }
    let Some(answer) = answer else {
        eprintln!("umber: The background part of Umber did not start.");
        return 1;
    };
    let first = !answer.state.welcomed;
    let size = if first { vec2(520.0, 560.0) } else { vec2(800.0, 634.0) };
    let mut viewport = egui::ViewportBuilder::default().with_title(NAME).with_app_id("umber").with_inner_size(size).with_min_inner_size(vec2(500.0, 440.0));
    if first {
        viewport = viewport.with_resizable(false).with_maximize_button(false);
    }
    // For pictures of other sizes: UMBER_SIZE=500x440
    if let Some((w, h)) = std::env::var("UMBER_SIZE").ok().as_deref().and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
        viewport = viewport.with_inner_size(vec2(w, h));
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, centered: true, persist_window: false, ..Default::default() };
    #[cfg(target_os = "macos")]
    {
        // Info.plist keeps the part in the menu bar out of the Dock. The window belongs there.
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activation_policy(ActivationPolicy::Regular);
        }));
    }
    match eframe::run_native(NAME, options, Box::new(move |cc| Ok(Box::new(App::new(cc, answer, first))))) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("umber: The window could not open: {e}. Everything also works from the terminal, see umber --help");
            #[cfg(windows)]
            if std::env::var_os("UMBER_PICTURE").is_none() {
                use windows::{Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW}, core::{HSTRING, w}};
                let text = HSTRING::from(format!(
                    "The window of Umber needs a graphics driver with OpenGL 2, and this computer has none that works.\n\n\
                     A newer driver from the maker of your graphics card helps. Until then, the icon next to the clock and the umber command do everything.\n\n{e}"
                ));
                unsafe { MessageBoxW(None, &text, w!("Umber"), MB_ICONWARNING) };
            }
            1
        }
    }
}

fn work(shared: Arc<Mutex<Shared>>, jobs: mpsc::Receiver<Job>, ctx: egui::Context) {
    for job in jobs {
        match job {
            Job::Do(ask) => {
                let a = ipc::ask(&ask);
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.waiting = s.waiting.saturating_sub(1);
                if a.is_some() {
                    s.answer = a;
                }
            }
            Job::Big(id) => {
                let file = store::path(&id);
                let made = picture::open(&file, Bytes::Rgba).and_then(|p| p.fill(1280, 720));
                if let Ok(p) = made {
                    let im = ColorImage::from_rgba_unmultiplied([1280, 720], &p.pixels);
                    shared.lock().unwrap_or_else(|e| e.into_inner()).big = Some((id, im));
                }
            }
            Job::Small => {
                let got = store::thumbs().map(Arc::new);
                shared.lock().unwrap_or_else(|e| e.into_inner()).small = Some(got);
            }
            Job::Version => {
                let got = store::newer_version();
                shared.lock().unwrap_or_else(|e| e.into_inner()).version = Some(got);
            }
        }
        ctx.request_repaint();
    }
}

/// Looks once a second how things are, and paints only if something is different.
fn watch(shared: Arc<Mutex<Shared>>, ctx: egui::Context) {
    let mut last = String::new();
    let mut gone = 0;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        match ipc::ask(&Ask::Status) {
            Some(a) => {
                gone = 0;
                let now = serde_json::to_string(&a).unwrap_or_default();
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                if now != last && s.waiting == 0 {
                    last = now;
                    s.answer = Some(a);
                    ctx.request_repaint();
                }
            }
            None => gone += 1,
        }
        // Umber was quit, and the window goes with it.
        if gone == 3 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        }
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, answer: Answer, first: bool) -> App {
        let ctx = cc.egui_ctx.clone();
        ctx.set_fonts(look::fonts());
        if let Some(dark) = look::dark() {
            ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
        } else if let Ok(t) = std::env::var("UMBER_THEME") {
            ctx.set_theme(if t == "dark" { egui::Theme::Dark } else { egui::Theme::Light });
        } else {
            ctx.set_theme(egui::ThemePreference::System);
        }
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (jobs, receive) = mpsc::channel();
        let (s, c) = (shared.clone(), ctx.clone());
        std::thread::spawn(move || work(s, receive, c));
        let (s, c) = (shared.clone(), ctx.clone());
        std::thread::spawn(move || watch(s, c));
        let c = ctx.clone();
        ipc::listen(ipc::Who::Window, move |_| {
            c.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            c.send_viewport_cmd(egui::ViewportCommand::Focus);
            c.request_repaint();
            "{}".into()
        });
        let page = match std::env::var("UMBER_PAGE").as_deref() {
            Ok("paintings") => Page::Paintings,
            Ok("general") => Page::General,
            Ok("changing") => Page::Changing,
            Ok("look") => Page::Look,
            Ok("about") => Page::About,
            _ => Page::Wall,
        };
        App {
            shared,
            jobs,
            looked: None,
            page,
            search: std::env::var("UMBER_SEARCH").unwrap_or_default(),
            kind: "all",
            screen: 0,
            first_every: "30m",
            first_startup: true,
            answer,
            small: None,
            small_error: None,
            small_asked: false,
            places: Vec::new(),
            textures: HashMap::new(),
            big: None,
            big_asked: String::new(),
            sample: None,
            asked_reset: false,
            first,
            burst: None,
            slide_menu: false,
            words: None,
        }
    }

    fn tell(&mut self, ask: Ask) {
        // The window shows a change of a setting at once, and doesn't wait for the wallpaper.
        match &ask {
            Ask::Set { name, value } => {
                let _ = self.answer.state.settings.set(name, value);
            }
            Ask::Pause { on } => {
                self.answer.state.paused = *on;
                self.answer.state.away &= *on;
            }
            Ask::Away { on } => self.answer.state.away = *on,
            Ask::Restore => self.answer.state.away = true,
            Ask::Next | Ask::Previous | Ask::Show { .. } => self.answer.state.away = false,
            Ask::Favorite { id, on } => {
                self.answer.state.favorites.retain(|f| f != id);
                if *on {
                    self.answer.state.favorites.push(id.clone());
                }
            }
            Ask::Hide { id, on } => {
                self.answer.state.hidden.retain(|f| f != id);
                if *on {
                    self.answer.state.hidden.push(id.clone());
                }
            }
            _ => {}
        }
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).waiting += 1;
        let _ = self.jobs.send(Job::Do(ask));
    }

    fn set(&mut self, name: &str, value: &str) {
        self.tell(Ask::Set { name: name.into(), value: value.into() });
    }

    fn working(&self) -> bool {
        self.answer.working || self.shared.lock().unwrap_or_else(|e| e.into_inner()).waiting > 0
    }

    fn collect(&mut self, ctx: &egui::Context) {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if s.waiting == 0
            && let Some(a) = s.answer.take()
        {
            self.answer = a;
        }
        if let Some((id, im)) = s.big.take() {
            self.big = Some((id, ctx.load_texture("big", im, TextureOptions::LINEAR)));
        }
        match s.small.take() {
            Some(Ok(data)) => {
                self.places.clear();
                let mut at = 0;
                for piece in store::split_thumbs(&data) {
                    self.places.push((at + 4, at + 4 + piece.len()));
                    at += 4 + piece.len();
                }
                self.small = Some(data);
                self.small_error = None;
            }
            Some(Err(e)) => self.small_error = Some(e),
            None => {}
        }
    }

    /// The small picture of a painting, if it is here. Only a few are made ready in each frame, so nothing stutters.
    fn small(&mut self, ctx: &egui::Context, i: usize) -> Option<egui::TextureId> {
        if !self.small_asked {
            self.small_asked = true;
            let _ = self.jobs.send(Job::Small);
        }
        let frame = ctx.cumulative_frame_nr();
        if let Some(t) = self.textures.get_mut(&i) {
            t.1 = frame;
            return Some(t.0.id());
        }
        let data = self.small.as_ref()?;
        let &(from, to) = self.places.get(i)?;
        let key = egui::Id::unique("made");
        let (last, n): (u64, u32) = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
        let n = if last == frame { n } else { 0 };
        if n >= 4 {
            ctx.request_repaint();
            return None;
        }
        ctx.data_mut(|d| d.insert_temp(key, (frame, n + 1)));
        let p = picture::decode(&data[from..to], Bytes::Rgba).ok()?;
        let im = ColorImage::from_rgba_unmultiplied([p.width as usize, p.height as usize], &p.pixels);
        let t = ctx.load_texture("small", im, TextureOptions::LINEAR);
        let id = t.id();
        self.textures.insert(i, (t, frame));
        if self.textures.len() > 80 {
            self.textures.retain(|_, t| t.1 + 30 > frame);
        }
        Some(id)
    }

    fn burst(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.burst
            .get_or_insert_with(|| {
                let light = include_bytes!("../../assets/window/burst-window.bin");
                let pixels = light.iter().map(|a| Color32::from_white_alpha(*a)).collect();
                ctx.load_texture("burst", ColorImage::new([128, 112], pixels), TextureOptions::LINEAR)
            })
            .id()
    }

    fn now(&self) -> Option<&'static Painting> {
        let now = &self.answer.state.now;
        catalog::get(now.get(self.screen).or(now.first())?)
    }

    fn setting(&mut self, ui: &mut Ui, look: &Look, name: &str, picture: &str, place: Place) {
        let Some(a) = ABOUT.iter().find(|a| a.name == name) else { return };
        let list = settings::choices(name).unwrap_or_default();
        let now = self.answer.state.settings.get(name).unwrap_or_default();
        let mut value: Option<String> = None;
        let is_slider = matches!(name, "dim" | "label-dim" | "night-dim");
        let is_switch = list.len() == 2 && list[0].0 == "on";
        let width = if is_switch { 72.0 } else if is_slider { 216.0 } else { 200.0 };
        let mut text = a.text.to_string();
        if name == "space" && self.answer.kept > 0 {
            text = format!("{} Now {} take {}.", a.text, count(self.answer.kept), size(self.answer.kept_bytes));
        }
        if name == "night-when" && self.answer.state.settings.needs_place() {
            text = match &self.answer.state.settings.place {
                Some(p) => {
                    let from = if p.exact { "where you are" } else { "your time zone" };
                    match p.next(seconds_now()) {
                        Some((set, rise)) => format!("Sunset is at {}, sunrise at {}, going by {from}.", clock::written(set), clock::written(rise)),
                        None => "The sun doesn't rise or set where you are today.".into(),
                    }
                }
                None => "Umber can't tell where you are. Choose your own times.".into(),
            };
        }
        parts::row(ui, look, picture, a.title, &text, width, place, |ui| {
            if is_switch {
                if parts::switch(ui, look, a.title, now == "on") {
                    value = Some(if now == "on" { "off" } else { "on" }.into());
                }
            } else if is_slider {
                let v: u32 = now.parse().unwrap_or(0);
                let held = egui::Id::unique((name, "now"));
                let shown = ui.data(|d| d.get_temp::<u32>(held)).unwrap_or(v);
                let moved = parts::slider(ui, look, a.title, v, 90, 160.0);
                ui.data_mut(|d| match moved {
                    Some((n, false)) => {
                        d.insert_temp(held, n);
                    }
                    Some((_, true)) => d.remove::<u32>(held),
                    None => {}
                });
                if let Some((n, true)) = moved {
                    value = Some(n.to_string());
                }
                ui.add_space(8.0);
                let shown = if shown == 0 { "Off".to_string() } else { format!("{shown}%") };
                ui.label(egui::RichText::new(shown).font(look.font(14.0)).color(look.text));
            } else if let Some(v) = parts::choose(ui, look, a.title, &list, &now, width) {
                value = Some(v.into());
            }
        });
        if let Some(v) = value {
            if name == "transition" || name == "seconds" {
                self.sample = Some(ui.input(|i| i.time));
            }
            self.set(name, &v);
        }
    }

    fn settings_page(&mut self, ui: &mut Ui, look: &Look, page: Page) {
        let mut section = "";
        let rows: Vec<_> = PLACES
            .iter()
            .filter(|p| p.0 == page)
            // What belongs to a switch is only there while that is on.
            .filter(|p| p.2.split_once('-').is_none_or(|(switch, _)| self.answer.state.settings.get(switch).is_none_or(|v| v == "on")))
            .filter(|p| !matches!(p.2, "night-from" | "night-until") || self.answer.state.settings.night_when == "times")
            .collect();
        for (i, p) in rows.iter().enumerate() {
            if p.1 != section {
                section = p.1;
                parts::heading(ui, look, section);
            }
            let place = Place { first: i == 0 || rows[i - 1].1 != section, last: rows.get(i + 1).is_none_or(|n| n.1 != section) };
            self.setting(ui, look, p.2, p.3, place);
        }
    }

    fn general(&mut self, ui: &mut Ui, look: &Look) {
        let mut ask = None;
        let away = self.answer.state.away;
        if away || self.answer.can_leave {
            parts::heading(ui, look, "Wallpaper");
            let text = if away { "It hangs now. Umber waits until you come back." } else { "Hangs it until you come back. Umber waits." };
            parts::row(ui, look, icon::DESKTOP, wall::PLAIN, text, 144.0, Place { first: true, last: true }, |ui| {
                if parts::button(ui, look, "", if away { BACK } else { "Show it" }, away, 128.0).clicked() {
                    ask = Some(Ask::Away { on: !away });
                }
            });
        }
        self.settings_page(ui, look, Page::General);
        parts::heading(ui, look, "Go back");
        let old = self.answer.can_restore && !cfg!(target_os = "linux");
        if old {
            parts::row(ui, look, icon::UNDO, "Your old wallpaper", "Hangs the one from before Umber.", 112.0, Place { first: true, last: false }, |ui| {
                if parts::button(ui, look, "", "Hang it", false, 96.0).clicked() {
                    ask = Some(Ask::Restore);
                }
            });
        }
        let place = Place { first: !old, last: true };
        let text = if self.asked_reset { "Favorites and hidden paintings stay." } else { "Puts every setting back as it was at the start." };
        let mut reset = self.asked_reset;
        parts::row(ui, look, icon::RESET, "Reset settings", text, if reset { 208.0 } else { 112.0 }, place, |ui| {
            if !reset {
                reset = parts::button(ui, look, "", "Reset", false, 96.0).clicked();
            } else {
                if parts::button(ui, look, "", "Cancel", false, 96.0).clicked() {
                    reset = false;
                }
                ui.add_space(8.0);
                if parts::button(ui, look, "", "Reset", true, 96.0).clicked() {
                    ask = Some(Ask::Reset);
                    reset = false;
                }
            }
        });
        self.asked_reset = reset;
        if let Some(a) = ask {
            self.tell(a);
        }
    }

    /// The page about the look starts with a small wall that shows it.
    fn look_page(&mut self, ui: &mut Ui, look: &Look) {
        ui.add_space(20.0);
        let width = ui.available_width();
        let high = (width * 9.0 / 16.0).min(196.0);
        let (whole, r) = ui.allocate_exact_size(vec2(width, high), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Show the transition"));
        let rect = Rect::from_center_size(whole.center(), vec2(high * 16.0 / 9.0, high));
        let ctx = ui.ctx().clone();
        let all = catalog::all();
        let now = self.now().and_then(|p| all.iter().position(|x| x.id == p.id)).unwrap_or(0);
        let next = self.answer.state.to_come.last().and_then(|id| all.iter().position(|x| x.id == *id)).filter(|i| *i != now).unwrap_or((now + 1) % all.len());
        let (old, new) = (self.small(&ctx, now), self.small(&ctx, next));
        let s = &self.answer.state.settings;
        let held = |name: &str| ui.data(|d| d.get_temp::<u32>(egui::Id::unique((name, "now"))));
        let v = held("dim").or(held("night-dim")).unwrap_or(s.dim_percent());
        let light = 1.0 - v as f32 / 100.0;
        let seconds = s.transition_ms() as f64 / 1000.0;
        // Forth, a moment to look, and back again.
        let time = ui.input(|i| i.time);
        let since = self.sample.map_or(f64::MAX, |t| time - t);
        let kind = s.transition.clone();
        let (from, to, t) = if since < seconds {
            (old, new, since / seconds)
        } else if since < seconds + 1.0 {
            (new, new, 1.0)
        } else if since < seconds * 2.0 + 1.0 {
            (new, old, (since - seconds - 1.0) / seconds)
        } else {
            (old, old, 1.0)
        };
        if since < seconds * 2.0 + 1.0 {
            ctx.request_repaint();
        }
        ui.painter().rect_filled(rect, look.popup_radius, look.card);
        if let (Some(from), Some(to)) = (from, to) {
            transition(ui, rect, from, to, &kind, t as f32, light, look.popup_radius);
            self.words(ui, rect, now);
        }
        parts::ring(ui, look, &r, look.popup_radius);
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.sample = Some(time);
        }
        ui.add_space(8.0);
        let g = layout(ui, "Click the picture to see the transition.", look.font(12.0), look.quiet, width, 1);
        let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y), Sense::hover());
        ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, r.top()), g, look.quiet);
        self.settings_page(ui, look, Page::Look);
        if let Some(n) = &self.answer.note {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(n).font(look.font(12.0)).color(look.quiet));
        }
    }

    /// The name of the painting on the small wall, larger than it is there so that it can be read.
    fn words(&mut self, ui: &Ui, wall: Rect, i: usize) {
        let s = &self.answer.state.settings;
        if s.label != "on" {
            return;
        }
        let mut s = s.clone();
        if let Some(n) = ui.data(|d| d.get_temp::<u32>(egui::Id::unique(("label-dim", "now")))) {
            s.label_dim = n.to_string();
        }
        let fine = ui.ctx().pixels_per_point();
        let (w, h) = ((wall.width() * fine) as u32, (wall.height() * fine) as u32);
        let key = format!("{i} {w} {h} {} {} {} {}", s.label_place, s.label_dim, s.label_font, s.label_size);
        if self.words.as_ref().is_none_or(|x| x.0 != key) {
            let Some(made) = label::set(&catalog::all()[i], &s, w, h, label::Free::ALL, 2.6) else { return };
            let at = Rect::from_min_size(pos2(made.x as f32, made.y as f32) / fine, vec2(made.width as f32, made.height as f32) / fine);
            self.words = Some((key, ui.ctx().load_texture("words", made.image(), TextureOptions::LINEAR), at));
        }
        if let Some((_, t, at)) = &self.words {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().with_clip_rect(wall.intersect(ui.clip_rect())).image(t.id(), at.translate(wall.min.to_vec2()), whole, Color32::WHITE);
        }
    }

    fn wall_page(&mut self, ui: &mut Ui, look: &Look) {
        let Some(p) = self.now() else {
            if self.working() {
                parts::empty(ui, look, "The first painting is on its way", "It is about 2 MB, so this takes a moment.");
            } else {
                parts::empty(ui, look, "No painting hangs here yet", self.answer.error.clone().as_deref().unwrap_or("Take the first one."));
                ui.add_space(12.0);
                let mut go = false;
                ui.vertical_centered(|ui| go = parts::button(ui, look, "", "Next painting", true, 96.0).clicked());
                if go {
                    self.tell(Ask::Next);
                }
            }
            return;
        };
        let ctx = ui.ctx().clone();
        ui.add_space(16.0);
        if self.answer.state.now.len() > 1 {
            ui.horizontal(|ui| {
                for i in 0..self.answer.state.now.len() {
                    if parts::button(ui, look, "", &format!("Screen {}", i + 1), i == self.screen, 0.0).clicked() {
                        self.screen = i;
                    }
                }
            });
            ui.add_space(12.0);
        }
        if self.big_asked != p.id && store::has(&p.id) {
            self.big_asked = p.id.clone();
            let _ = self.jobs.send(Job::Big(p.id.clone()));
        }
        // As large as fits, with the words and the buttons still in view.
        let room = ui.available_size();
        let width = room.x.min((room.y - 212.0).max(170.0) * 16.0 / 9.0).min(1280.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, width * 9.0 / 16.0), Sense::hover());
        let texture = match &self.big {
            Some((id, t)) if *id == p.id => Some(t.id()),
            _ => catalog::all().iter().position(|x| x.id == p.id).and_then(|i| self.small(&ctx, i)),
        };
        ui.painter().rect_filled(rect, look.popup_radius, look.card);
        if let Some(t) = texture {
            let light = 1.0 - self.answer.state.settings.dim_percent() as f32 / 100.0;
            parts::picture(ui, rect, t, look.popup_radius, Color32::from_gray((light * 255.0) as u8));
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new(&p.title).font(look.strong(20.0)).color(look.text));
        let by = if p.museum.is_empty() { p.by() } else { format!("{} · {}", p.by(), p.museum) };
        ui.add_space(2.0);
        ui.label(egui::RichText::new(by).font(look.font(14.0)).color(look.quiet));
        ui.add_space(12.0);
        let mut ask = None;
        let state = &self.answer.state;
        let liked = state.favorites.contains(&p.id);
        let paused = state.paused;
        let away = state.away;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if parts::button(ui, look, "", "Next", !away, 96.0).clicked() {
                ask = Some(Ask::Next);
            }
            ui.add_enabled_ui(!state.before.is_empty(), |ui| {
                if parts::button(ui, look, "", "Previous", false, 96.0).clicked() {
                    ask = Some(Ask::Previous);
                }
            });
            ui.add_enabled_ui(!away, |ui| {
                if parts::button(ui, look, "", if paused { "Resume" } else { "Pause" }, false, 96.0).clicked() {
                    ask = Some(Ask::Pause { on: !paused });
                }
            });
            let (heart, name) = if liked { (icon::HEART_FILLED, "Take it out of your favorites") } else { (icon::HEART, "Add it to your favorites") };
            if parts::icon_button(ui, look, heart, name, look.text).clicked() {
                ask = Some(Ask::Favorite { id: p.id.clone(), on: !liked });
            }
            if parts::icon_button(ui, look, icon::EYE_OFF, "Never show it again", look.text).clicked() {
                ask = Some(Ask::Hide { id: p.id.clone(), on: true });
            }
            if parts::icon_button(ui, look, icon::INFO, "Where it is from", look.text).clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(&p.source));
            }
        });
        if away || self.answer.can_leave {
            ui.add_space(8.0);
            if parts::button(ui, look, icon::DESKTOP, if away { BACK } else { wall::PLAIN }, away, 96.0).clicked() {
                ask = Some(Ask::Away { on: !away });
            }
        }
        ui.add_space(8.0);
        let line = self.status();
        ui.label(egui::RichText::new(line).font(look.font(12.0)).color(look.quiet));
        if let Some(a) = ask {
            self.tell(a);
        }
    }

    fn status(&self) -> String {
        let s = &self.answer.state;
        if let Some(e) = &self.answer.error {
            return e.clone();
        }
        if self.working() {
            return "Hanging a painting...".into();
        }
        if s.away {
            return format!("The {} hangs now. This painting waits for you.", wall::PLAIN.replacen("Old", "old", 1));
        }
        if s.paused {
            return "Paused. This one stays until you go on.".into();
        }
        if s.due == 0 {
            return "This one stays until you take the next.".into();
        }
        let left = s.due.saturating_sub(seconds_now());
        let n = |n: u64, what: &str| if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") };
        match left {
            0..60 => "The next one comes in less than a minute.".into(),
            60..5400 => format!("The next one comes in {}.", n(left / 60, "minute")),
            5400..172_800 => format!("The next one comes in {}.", n((left + 1800) / 3600, "hour")),
            _ => format!("The next one comes in {}.", n((left + 43200) / 86400, "day")),
        }
    }

    fn paintings_page(&mut self, ui: &mut Ui, look: &Look) {
        let mut kinds = vec![("all", "All paintings"), ("favorites", "Favorites"), ("hidden", "Hidden")];
        kinds.extend_from_slice(KINDS);
        kinds.extend([("dark", "Dark ones"), ("light", "Light ones")]);
        let state = &self.answer.state;
        let found: Vec<usize> = catalog::all()
            .iter()
            .enumerate()
            .filter(|(_, p)| match self.kind {
                "all" => true,
                "favorites" => state.favorites.contains(&p.id),
                "hidden" => state.hidden.contains(&p.id),
                "dark" => p.is_dark(),
                "light" => !p.is_dark(),
                k => p.kind == k,
            })
            .filter(|(_, p)| p.matches(&self.search))
            .map(|(i, _)| i)
            .collect();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let line = format!("{}. Click one to hang it.", count(found.len()));
            let g = layout(ui, &line, look.font(14.0), look.quiet, ui.available_width() - 216.0, 1);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 208.0, 32.0), Sense::hover());
            ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, look.quiet);
            if let Some(k) = parts::choose(ui, look, "Show", &kinds, self.kind, 200.0) {
                self.kind = k;
            }
        });
        ui.add_space(12.0);
        if found.is_empty() {
            match (self.kind, self.search.is_empty()) {
                ("favorites", true) => parts::empty(ui, look, "No favorites yet", "Point at a painting and click the heart."),
                ("hidden", true) => parts::empty(ui, look, "Nothing is hidden", "Paintings you never want to see again go here."),
                _ => parts::empty(ui, look, "No paintings match your search", ""),
            }
            return;
        }
        if let (None, Some(_)) = (&self.small, &self.small_error) {
            parts::empty(ui, look, "Couldn't load the small pictures", "Your wallpaper goes on. Check your internet and try again.");
            ui.add_space(12.0);
            let mut again = false;
            ui.vertical_centered(|ui| again = parts::button(ui, look, "", "Try again", true, 96.0).clicked());
            if again {
                self.small_error = None;
                self.small_asked = false;
            }
            return;
        }
        let gap = 12.0;
        // The bar needs its own room at the right.
        let width = ui.available_width() - 12.0;
        let across = ((width + gap) / (200.0 + gap)).ceil().max(2.0) as usize;
        let card = ((width + gap) / across as f32 - gap).floor();
        let high = (card * 9.0 / 16.0).floor() + 52.0;
        let rows = found.len().div_ceil(across);
        let mut ask = None;
        egui::ScrollArea::vertical().id_salt((self.kind, &self.search)).auto_shrink(false).show_rows(ui, high, rows, |ui, seen| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            for row in seen {
                ui.horizontal(|ui| {
                    for &i in found.iter().skip(row * across).take(across) {
                        if let Some(a) = self.card(ui, look, i, vec2(card, high)) {
                            ask = Some(a);
                        }
                    }
                });
            }
        });
        if let Some(a) = ask {
            self.tell(a);
        }
    }

    fn card(&mut self, ui: &mut Ui, look: &Look, i: usize, size: Vec2) -> Option<Ask> {
        let p = &catalog::all()[i];
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}, {}", p.title, p.by())));
        let shape = Rect::from_min_size(rect.min, vec2(size.x, (size.x * 9.0 / 16.0).floor()));
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(shape, look.popup_radius, look.card);
        if let Some(t) = self.small(&ctx, i) {
            parts::picture(ui, shape, t, look.popup_radius, Color32::WHITE);
        }
        // The two buttons on the picture count as a part of it.
        let over = ui.rect_contains_pointer(rect) || r.has_focus();
        let state = &self.answer.state;
        let liked = state.favorites.contains(&p.id);
        let hidden = state.hidden.contains(&p.id);
        let hangs = state.now.contains(&p.id);
        if over {
            ui.painter().rect_filled(shape, look.popup_radius, Color32::from_white_alpha(18));
        }
        let mut ask = None;
        let t = ctx.animate_bool_with_time(r.id.with("over"), over, 0.15);
        let chip = |ui: &mut Ui, n: f32, picture: &str, name: &str, t: f32| {
            let at = Rect::from_min_size(pos2(shape.right() - 8.0 - 32.0 * n - 4.0 * (n - 1.0), shape.top() + 8.0), Vec2::splat(32.0));
            let b = ui.interact(at, r.id.with(name), Sense::click());
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            let t = if b.has_focus() { 1.0 } else { t };
            ui.painter().rect_filled(at, look.radius, Color32::from_black_alpha(if b.hovered() { 220 } else { 160 }).gamma_multiply(t));
            ui.painter().text(at.center(), Align2::CENTER_CENTER, picture, look.icon(16.0), Color32::WHITE.gamma_multiply(t));
            b.on_hover_text(name).clicked()
        };
        if t > 0.0 || liked {
            let (heart, name) = if liked { (icon::HEART_FILLED, "Take it out of your favorites") } else { (icon::HEART, "Add it to your favorites") };
            if chip(ui, 1.0, heart, name, if liked { 1.0 } else { t }) {
                ask = Some(Ask::Favorite { id: p.id.clone(), on: !liked });
            }
        }
        if t > 0.0 {
            let (eye, name) = if hidden { (icon::EYE, "Show it again") } else { (icon::EYE_OFF, "Never show it") };
            if chip(ui, 2.0, eye, name, t) {
                ask = Some(Ask::Hide { id: p.id.clone(), on: !hidden });
            }
        }
        let title = layout(ui, &p.title, look.font(14.0), look.text, size.x, 1);
        let by = if hangs { format!("On the wall now · {}", p.artist) } else { p.by() };
        let by = layout(ui, &by, look.font(12.0), if hangs { look.accent } else { look.quiet }, size.x, 1);
        let y = shape.bottom() + 6.0;
        let under = y + title.size().y + 1.0;
        ui.painter().galley(pos2(rect.left(), y), title, look.text);
        ui.painter().galley(pos2(rect.left(), under), by, look.quiet);
        if r.has_focus() {
            ui.painter().rect_stroke(shape.expand(1.0), look.popup_radius, egui::Stroke::new(2.0, look.text), egui::StrokeKind::Outside);
        }
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && ask.is_none() {
            ask = Some(Ask::Show { id: p.id.clone() });
        }
        ask
    }

    fn about(&mut self, ui: &mut Ui, look: &Look) {
        let ctx = ui.ctx().clone();
        let one = Place { first: true, last: true };
        let link = |ui: &mut Ui, picture: &str, title: &str, text: &str, button: &str, url: String, place: Place| {
            parts::row(ui, look, picture, title, text, 112.0, place, |ui| {
                if parts::button(ui, look, "", button, false, 96.0).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                }
            });
        };
        parts::heading(ui, look, "Updates");
        let version = self.shared.lock().unwrap_or_else(|e| e.into_inner()).version.clone();
        let asking = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("asking"))).unwrap_or(false);
        match &version {
            Some(Ok(Some(v))) => link(ui, icon::SYNC, &format!("Umber {v} is out"), "Download it and install it over this one. Your settings stay.", "Get it", format!("{REPOSITORY}/releases/latest"), one),
            _ => {
                let text = match &version {
                    Some(Ok(_)) => "You have the newest version.",
                    Some(Err(_)) => "GitHub did not answer. Try again later.",
                    None if asking => "Looking...",
                    None => "Umber only looks when you ask.",
                };
                let mut go = false;
                parts::row(ui, look, icon::SYNC, "Check for updates", text, 112.0, one, |ui| go = parts::button(ui, look, "", "Check", false, 96.0).clicked());
                if go {
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("asking"), true));
                    self.shared.lock().unwrap_or_else(|e| e.into_inner()).version = None;
                    let _ = self.jobs.send(Job::Version);
                }
            }
        }
        parts::heading(ui, look, "Help");
        link(ui, icon::QUESTION, "Questions", "How it works, and what to do when something doesn't.", "Read", format!("{REPOSITORY}#questions"), one);
        parts::heading(ui, look, "Links");
        link(ui, icon::CODE, "GitHub", "The source code. Ask a question or report a bug here.", "Open", REPOSITORY.into(), Place { first: true, last: false });
        link(ui, icon::IMAGES, "Where the paintings are from", "Every painting with its museum and its scan. All are in the public domain.", "Open", format!("{REPOSITORY}/blob/main/PAINTINGS.md"), Place { first: false, last: true });
        parts::heading(ui, look, "Uninstall");
        link(ui, icon::DELETE, "Uninstall Umber", "Your old wallpaper comes back if you hang it on the General page first.", "How", format!("{REPOSITORY}#uninstall"), one);
        ui.add_space(24.0);
        let burst = self.burst(ui.ctx());
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        parts::picture(ui, Rect::from_min_size(pos2(r.left(), r.top() + 6.0), vec2(40.0, 35.0)), burst, 0, look.text);
        ui.painter().text(pos2(r.left() + 52.0, r.top() + 14.0), Align2::LEFT_CENTER, format!("{NAME} v{VERSION}"), look.strong(14.0), look.text);
        ui.painter().text(pos2(r.left() + 52.0, r.top() + 34.0), Align2::LEFT_CENTER, "Free and open source wallpaper changer", look.font(12.0), look.quiet);
        ui.add_space(8.0);
    }

    fn found_settings(&mut self, ui: &mut Ui, look: &Look) {
        let want = catalog::fold(&self.search);
        let hits: Vec<_> = PLACES
            .iter()
            .filter(|p| ABOUT.iter().any(|a| a.name == p.2 && want.split_whitespace().all(|w| catalog::fold(&format!("{} {} {} {}", a.title, a.text, p.1, page_name(p.0))).contains(w))))
            .collect();
        let paintings: Vec<usize> = catalog::all().iter().enumerate().filter(|(_, p)| p.matches(&self.search)).map(|(i, _)| i).collect();
        if hits.is_empty() && paintings.is_empty() {
            parts::empty(ui, look, "Nothing matches your search", "");
        }
        for p in hits.into_iter().take(8) {
            parts::heading(ui, look, &format!("{} > {}", page_name(p.0), p.1));
            self.setting(ui, look, p.2, p.3, Place { first: true, last: true });
        }
        if paintings.is_empty() {
            return;
        }
        parts::heading(ui, look, "Paintings");
        let (gap, across) = (12.0, 3);
        let card = ((ui.available_width() + gap) / across as f32 - gap).floor();
        let size = vec2(card, (card * 9.0 / 16.0).floor() + 52.0);
        let mut ask = None;
        for row in paintings.chunks(across).take(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &i in row {
                    if let Some(a) = self.card(ui, look, i, size) {
                        ask = Some(a);
                    }
                }
            });
        }
        if paintings.len() > across * 2 && parts::button(ui, look, "", &format!("Show all {}", paintings.len()), false, 96.0).clicked() {
            self.kind = "all";
            self.page = Page::Paintings;
        }
        if let Some(a) = ask {
            self.tell(a);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, look: &Look) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let burst = self.burst(ui.ctx());
        let mac = cfg!(target_os = "macos");
        let on_settings = !matches!(self.page, Page::Wall | Page::Paintings);
        let hint = if on_settings { "Settings and paintings" } else { "Find a painting" };
        if mac && parts::search(ui, look, hint, &mut self.search).changed() && !on_settings {
            self.page = Page::Paintings;
        }
        if mac {
            ui.add_space(12.0);
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        parts::picture(ui, Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 2.0), vec2(40.0, 35.0)), burst, 0, look.text);
        ui.painter().text(pos2(r.left() + 56.0, r.top() + 11.0), Align2::LEFT_CENTER, NAME, look.strong(14.0), look.text);
        ui.painter().text(pos2(r.left() + 56.0, r.top() + 29.0), Align2::LEFT_CENTER, format!("v{VERSION}"), look.font(12.0), look.quiet);
        ui.add_space(12.0);
        if !mac {
            if parts::search(ui, look, hint, &mut self.search).changed() && !on_settings {
                self.page = Page::Paintings;
            }
            ui.add_space(12.0);
        }
        for (page, name, picture) in PAGES {
            match page {
                Page::General => {
                    parts::line(ui, look);
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                    ui.painter().text(pos2(r.left() + 12.0, r.center().y - 2.0), Align2::LEFT_CENTER, "Settings", look.font(12.0), look.quiet);
                }
                Page::About => parts::line(ui, look),
                _ => {}
            }
            if parts::menu_row(ui, look, picture, name, self.page == *page) {
                self.page = *page;
                self.search.clear();
                self.asked_reset = false;
                self.slide_menu = false;
            }
        }
    }

    /// The first start: one window, one page, and who only presses Start has an app that works.
    fn welcome(&mut self, ui: &mut Ui, look: &Look) {
        let rect = ui.max_rect();
        let burst = self.burst(ui.ctx());
        let mut page = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(rect.min + vec2(32.0, 28.0), rect.max - vec2(32.0, 72.0))));
        let ui2 = &mut page;
        ui2.spacing_mut().item_spacing = Vec2::ZERO;
        let (r, _) = ui2.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        ui2.painter().rect_filled(r, 13, Color32::from_rgb(0x7a, 0x45, 0x26));
        parts::picture(ui2, Rect::from_center_size(r.center(), vec2(44.0, 38.5)), burst, 0, Color32::WHITE);
        ui2.add_space(12.0);
        ui2.label(egui::RichText::new("Welcome to Umber").font(look.strong(28.0)).color(look.text));
        ui2.add_space(4.0);
        ui2.label(egui::RichText::new("Great paintings take turns on your desktop, in 4K. Umber waits next to the clock.").font(look.font(14.0)).color(look.quiet));
        ui2.add_space(20.0);
        let list = settings::choices("every").unwrap_or_default();
        parts::row(ui2, look, icon::TIMER, "Change every", "How long a painting stays.", 168.0, Place { first: true, last: false }, |ui| {
            if let Some(v) = parts::choose(ui, look, "Change every", &list, self.first_every, 160.0) {
                self.first_every = v;
            }
        });
        parts::row(ui2, look, icon::POWER, "Launch on startup", "Start Umber when you log in.", 88.0, Place { first: false, last: true }, |ui| {
            if parts::switch(ui, look, "Launch on startup", self.first_startup) {
                self.first_startup = !self.first_startup;
            }
        });
        let foot = Rect::from_min_max(pos2(rect.left() + 32.0, rect.bottom() - 56.0), pos2(rect.right() - 32.0, rect.bottom() - 24.0));
        let mut foot = ui.new_child(UiBuilder::new().max_rect(foot).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let start = parts::button(&mut foot, look, "", "Start", true, 96.0);
        let enter = ui.input(|i| i.key_pressed(Key::Enter)) && ui.memory(|m| m.focused().is_none());
        if start.clicked() || enter {
            self.first = false;
            self.answer.state.welcomed = true;
            self.set("every", self.first_every);
            self.set("startup", if self.first_startup { "on" } else { "off" });
            self.tell(Ask::Welcomed);
            self.tell(Ask::Next);
            use egui::ViewportCommand as V;
            let ctx = ui.ctx().clone();
            let size = vec2(800.0, 634.0);
            ctx.send_viewport_cmd(V::Resizable(true));
            ctx.send_viewport_cmd(V::EnableButtons { close: true, minimized: true, maximize: true });
            ctx.send_viewport_cmd(V::InnerSize(size));
            if let Some(m) = ui.input(|i| i.viewport().monitor_size) {
                ctx.send_viewport_cmd(V::OuterPosition(((m - size) / 2.0).to_pos2()));
            }
        }
    }
}

/// One moment of a transition between two pictures.
#[expect(clippy::too_many_arguments)]
fn transition(ui: &Ui, rect: Rect, from: egui::TextureId, to: egui::TextureId, kind: &str, t: f32, light: f32, radius: u8) {
    let gray = |v: f32| Color32::from_gray((v * light * 255.0).round() as u8);
    if t >= 1.0 || kind == "cut" {
        parts::picture(ui, rect, to, radius, gray(1.0));
        return;
    }
    let e = ease(t);
    if kind == "black" {
        let (id, v) = if e < 0.5 { (from, 1.0 - e * 2.0) } else { (to, e * 2.0 - 1.0) };
        parts::picture(ui, rect, id, radius, gray(v));
        return;
    }
    parts::picture(ui, rect, from, radius, gray(1.0));
    let uv = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, 0.0), pos2(x1, 1.0));
    match kind {
        "slide" => {
            let x = egui::lerp(rect.right()..=rect.left(), e);
            ui.painter().image(to, Rect::from_min_max(pos2(x, rect.top()), rect.max), uv(0.0, e), gray(1.0));
        }
        "wipe" => {
            let x = egui::lerp(rect.left()..=rect.right(), e);
            ui.painter().image(to, Rect::from_min_max(rect.min, pos2(x, rect.bottom())), uv(0.0, e), gray(1.0));
        }
        "circle" => {
            let r = (rect.width() / 2.0).hypot(rect.height() / 2.0) * e;
            let mut m = egui::Mesh::with_texture(to);
            let mut point = |p: egui::Pos2| {
                let uv = pos2((p.x - rect.left()) / rect.width(), (p.y - rect.top()) / rect.height());
                m.vertices.push(egui::epaint::Vertex { pos: p, uv, color: gray(1.0) });
            };
            point(rect.center());
            const N: u32 = 96;
            for i in 0..N {
                point(rect.center() + Vec2::angled(i as f32 / N as f32 * std::f32::consts::TAU) * r);
            }
            for i in 0..N {
                m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
            }
            ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(egui::Shape::mesh(m));
        }
        _ => {
            let c = Color32::from_rgba_unmultiplied((light * 255.0) as u8, (light * 255.0) as u8, (light * 255.0) as u8, (e * 255.0) as u8);
            parts::picture(ui, rect, to, radius, c);
        }
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 painting".into() } else { format!("{n} paintings") }
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb < 1000.0 { format!("{mb:.0} MB") } else { format!("{:.1} GB", mb / 1000.0) }
}

/// Gives the title bar the color of the page, so that the window is one piece.
#[cfg(windows)]
fn paint_title(frame: &eframe::Frame, look: &Look) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::{COLORREF, HWND},
        Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
    };
    let Ok(h) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(h) = h.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as _);
    let c = look.page;
    let color = COLORREF(c.r() as u32 | (c.g() as u32) << 8 | (c.b() as u32) << 16);
    let dark: i32 = look.dark.into();
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &color as *const COLORREF as _, 4);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.looked.map_or([0.1, 0.1, 0.1, 1.0], |l| l.1.page.to_normalized_gamma_f32())
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.collect(&ctx);
        self.take_picture(&ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let look = match self.looked {
            Some((d, l)) if d == dark => l,
            _ => {
                let l = Look::new(dark, look::accent(dark));
                self.looked = Some((dark, l));
                ctx.all_styles_mut(|s| {
                    s.spacing.item_spacing = Vec2::ZERO;
                    s.spacing.scroll = egui::style::ScrollStyle::thin();
                    s.interaction.selectable_labels = false;
                    s.interaction.tooltip_delay = 0.5;
                    s.visuals.selection.bg_fill = l.accent.gamma_multiply(0.5);
                    s.visuals.selection.stroke.color = l.text;
                    s.visuals.window_fill = l.popup;
                    s.visuals.window_stroke = egui::Stroke::NONE;
                    s.visuals.window_corner_radius = l.radius.into();
                    s.visuals.menu_corner_radius = l.radius.into();
                    s.visuals.override_text_color = Some(l.text);
                    s.visuals.text_cursor.stroke = egui::Stroke::new(1.0, l.text);
                    s.text_styles.insert(egui::TextStyle::Body, l.font(14.0));
                    s.text_styles.insert(egui::TextStyle::Button, l.font(14.0));
                    s.text_styles.insert(egui::TextStyle::Small, l.font(12.0));
                });
                #[cfg(windows)]
                paint_title(_frame, &l);
                l
            }
        };
        let whole = ui.max_rect();
        ui.painter().rect_filled(whole, 0, look.page);
        if self.first {
            self.welcome(ui, &look);
            // Closed without an answer: nothing was changed, and Umber doesn't stay behind.
            if ctx.input(|i| i.viewport().close_requested()) {
                ipc::ask(&Ask::Quit);
            }
            return;
        }
        // Escape goes back from the search first, and then closes the window.
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(&ctx) {
            if !self.search.is_empty() {
                self.search.clear();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let narrow = whole.width() < 660.0;
        let bar = Rect::from_min_size(whole.min, vec2(look.sidebar_width, whole.height()));
        let left = if narrow { whole.left() } else { bar.right() };
        let rect = Rect::from_min_max(pos2(left + 24.0, whole.top()), whole.max);
        let mut page = ui.new_child(UiBuilder::new().id_salt("page").max_rect(rect));
        page.set_clip_rect(Rect::from_min_max(pos2(left, whole.top()), whole.max));
        self.page_ui(&mut page, &look, narrow);
        if !narrow {
            self.slide_menu = false;
        }
        if narrow && self.slide_menu {
            let layer = egui::Area::new(egui::Id::unique("menu")).fixed_pos(whole.min).order(egui::Order::Foreground);
            let shown = layer.show(&ctx, |ui| {
                ui.painter().rect_filled(bar, 0, look.sidebar);
                let mut side = ui.new_child(UiBuilder::new().max_rect(bar.shrink2(vec2(10.0, 12.0))));
                self.sidebar(&mut side, &look);
                ui.allocate_rect(bar, Sense::hover());
            });
            let away = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !bar.contains(p)));
            if away && !shown.response.is_pointer_button_down_on() {
                self.slide_menu = false;
            }
        } else if !narrow {
            ui.painter().rect_filled(bar, 0, look.sidebar);
            let mut side = ui.new_child(UiBuilder::new().id_salt("side").max_rect(bar.shrink2(vec2(10.0, 12.0))));
            self.sidebar(&mut side, &look);
        }
        // Keeps the minutes until the next one right.
        if self.page == Page::Wall {
            ctx.request_repaint_after(Duration::from_secs(20));
        }
    }
}

impl App {
    /// `UMBER_PICTURE=file.jpg` writes a picture of the window and closes it. The README and the tests use it.
    fn take_picture(&self, ctx: &egui::Context) {
        let Some(to) = std::env::var_os("UMBER_PICTURE") else { return };
        ctx.request_repaint();
        // Time for the small pictures to arrive.
        if ctx.input(|i| i.time) > 3.0 && !ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(egui::Id::unique("asked for a picture")), true)) {
            ctx.request_screenshot(move |im| {
                let p = picture::Picture { width: im.resolution()[0] as u32, height: im.resolution()[1] as u32, pixels: im.as_raw().to_vec() };
                let done = p.to_jpeg(Bytes::Rgba).and_then(|j| std::fs::write(&to, j).map_err(|e| e.to_string()));
                std::process::exit(if done.is_ok() { 0 } else { 1 });
            });
        }
    }

    fn page_ui(&mut self, ui: &mut Ui, look: &Look, narrow: bool) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(12.0);
        let searching = self.search.chars().count() >= 2;
        ui.horizontal(|ui| {
            if narrow {
                if parts::icon_button(ui, look, icon::MENU, "Menu", look.text).clicked() {
                    self.slide_menu = true;
                }
                ui.add_space(12.0);
            }
            ui.label(egui::RichText::new(page_name(self.page)).font(look.strong(28.0)).color(look.text));
        });
        match self.page {
            Page::Wall => {
                let mut inner = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap().with_max_x(ui.max_rect().right() - 24.0)));
                self.wall_page(&mut inner, look);
            }
            Page::Paintings => {
                let mut inner = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap().with_max_x(ui.max_rect().right() - 12.0)));
                self.paintings_page(&mut inner, look);
            }
            page => {
                egui::ScrollArea::vertical().id_salt((page == Page::About, page as u8, searching)).auto_shrink(false).show(ui, |ui| {
                    // The bar lies beside the rows, not on them.
                    let wide = (ui.available_width() - 24.0).min(1000.0);
                    ui.set_max_width(wide);
                    ui.set_width(wide);
                    match page {
                        _ if searching => self.found_settings(ui, look),
                        Page::General => self.general(ui, look),
                        Page::Look => self.look_page(ui, look),
                        Page::About => self.about(ui, look),
                        p => self.settings_page(ui, look, p),
                    }
                    ui.add_space(24.0);
                });
            }
        }
    }
}
