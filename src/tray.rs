//! The part that waits next to the clock: the icon, its menu, and the engine behind it.
use crate::{
    engine::Running,
    ipc::{Answer, Ask},
    startup,
};

/// What the menu can do.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Next,
    Previous,
    Pause,
    Favorite,
    Away,
    Open,
    Quit,
}

#[cfg(not(target_os = "linux"))]
const ALL: [Do; 7] = [Do::Next, Do::Previous, Do::Pause, Do::Favorite, Do::Away, Do::Open, Do::Quit];

/// The words of the menu now, top to bottom. Nothing is a line.
fn menu(a: &Answer) -> Vec<Option<(Do, &'static str, bool)>> {
    let s = &a.state;
    let liked = s.now.first().is_some_and(|id| s.favorites.contains(id));
    vec![
        Some((Do::Next, "Next painting", true)),
        Some((Do::Previous, "Previous painting", !s.before.is_empty())),
        Some((Do::Pause, if s.paused { "Resume" } else { "Pause" }, !s.away)),
        Some((Do::Favorite, if liked { "Remove from favorites" } else { "Add to favorites" }, !s.now.is_empty())),
        None,
        Some((Do::Away, if s.away { "Back to Umber" } else { crate::wall::PLAIN }, s.away || a.can_leave)),
        Some((Do::Open, "Open Umber", true)),
        None,
        Some((Do::Quit, "Quit", true)),
    ]
}

fn tip(a: &Answer) -> String {
    match a.state.now.first().filter(|_| !a.state.away).and_then(|id| crate::catalog::get(id)) {
        // Windows cuts off long tips.
        Some(p) => format!("{}\n{}", p.title, p.by()).chars().take(120).collect(),
        None => crate::NAME.into(),
    }
}

fn act(what: Do, running: &Running) {
    let state = running.ask(Ask::Status).state;
    match what {
        Do::Next => running.tell(Ask::Next),
        Do::Previous => running.tell(Ask::Previous),
        Do::Pause => running.tell(Ask::Pause { on: !state.paused }),
        Do::Favorite => {
            if let Some(id) = state.now.first() {
                running.tell(Ask::Favorite { id: id.clone(), on: !state.favorites.contains(id) });
            }
        }
        Do::Away => running.tell(Ask::Away { on: !state.away }),
        Do::Open => {
            let _ = startup::spawn(&["open"]);
        }
        Do::Quit => running.tell(Ask::Quit),
    }
}

/// A click on the icon itself.
fn click(running: &Running) {
    let open = running.ask(Ask::Status).state.settings.tray == "open";
    act(if open { Do::Open } else { Do::Next }, running);
}

/// Runs until it is told to quit.
pub fn run() -> i32 {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    crate::picture::large_memory_apart();
    system::run()
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::{
                Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
                Threading::GetCurrentThreadId,
            },
            UI::WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, GetSystemMetrics, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SM_CXSMICON, SetTimer, TranslateMessage, WM_APP, WM_QUIT, WM_TIMER,
            },
        },
        core::w,
    };

    static THREAD: AtomicU32 = AtomicU32::new(0);

    fn wake(message: u32) {
        let _ = unsafe { PostThreadMessageW(THREAD.load(Ordering::Relaxed), message, WPARAM(0), LPARAM(0)) };
    }

    /// Whether the taskbar is light, which is a setting of its own.
    fn light() -> bool {
        let (mut v, mut n) = (0u32, 4u32);
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) }.is_ok() && v == 1
    }

    fn icon(light: bool) -> Option<Icon> {
        let want = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let all: [(i32, &[u8]); 5] = [
            (16, include_bytes!("../assets/window/burst-16.bin")),
            (20, include_bytes!("../assets/window/burst-20.bin")),
            (24, include_bytes!("../assets/window/burst-24.bin")),
            (32, include_bytes!("../assets/window/burst-32.bin")),
            (48, include_bytes!("../assets/window/burst-48.bin")),
        ];
        let (size, alpha) = all.into_iter().find(|i| i.0 >= want).unwrap_or(all[4]);
        let c = if light { 0 } else { 255 };
        Icon::from_rgba(alpha.iter().flat_map(|a| [c, c, c, *a]).collect(), size as u32, size as u32).ok()
    }

    struct Tray {
        icon: TrayIcon,
        items: Vec<(Do, MenuItem)>,
        light: bool,
    }

    impl Tray {
        fn new(a: &Answer) -> Option<Tray> {
            let list = Menu::new();
            let mut items = Vec::new();
            for m in menu(a) {
                match m {
                    Some((what, text, on)) => {
                        let i = MenuItem::with_id(format!("{what:?}"), text, on, None);
                        list.append(&i).ok()?;
                        items.push((what, i));
                    }
                    None => list.append(&PredefinedMenuItem::separator()).ok()?,
                }
            }
            let light = light();
            let icon = TrayIconBuilder::new().with_menu(Box::new(list)).with_menu_on_left_click(false).with_tooltip(tip(a)).with_icon(icon(light)?).build().ok()?;
            Some(Tray { icon, items, light })
        }

        fn update(&mut self, a: &Answer) {
            for (what, text, on) in menu(a).into_iter().flatten() {
                if let Some((_, i)) = self.items.iter().find(|i| i.0 == what) {
                    i.set_text(text);
                    i.set_enabled(on);
                }
            }
            let _ = self.icon.set_tooltip(Some(tip(a)));
            self.theme();
        }

        fn theme(&mut self) {
            let now = light();
            if now != self.light {
                self.light = now;
                let _ = self.icon.set_icon(icon(now));
            }
        }
    }

    pub fn run() -> i32 {
        let mut m = MSG::default();
        unsafe {
            THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
            // Makes the queue, so that no message from the engine is lost.
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        }
        let Some(running) = Running::start(|_| wake(WM_APP), || wake(WM_QUIT)) else { return 0 };
        let r = running.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some(what) = ALL.iter().find(|w| e.id.0 == format!("{w:?}")) {
                act(*what, &r);
            }
        })));
        let r = running.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                click(&r);
            }
        }));
        // With "Close" there is no icon, not even while a painting changes.
        let shown = |tray: &mut Option<Tray>| {
            let a = running.ask(Ask::Status);
            match tray {
                _ if a.state.closes() => *tray = None,
                Some(t) => t.update(&a),
                // At login the taskbar can come later than Umber.
                None => *tray = Tray::new(&a),
            }
        };
        let mut tray = None;
        shown(&mut tray);
        unsafe {
            // The theme of the taskbar can change at any time. A look each minute costs nothing.
            SetTimer(None, 0, 60_000, None);
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                match (m.hwnd.is_invalid(), m.message) {
                    (true, WM_APP) => shown(&mut tray),
                    (true, WM_TIMER) => match &mut tray {
                        Some(t) => t.theme(),
                        None => shown(&mut tray),
                    },
                    _ => {
                        let _ = TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                }
            }
        }
        0
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use block2::RcBlock;
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification};
    use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol};
    use std::{cell::RefCell, ptr::NonNull};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };

    type Shown = (TrayIcon, Vec<(Do, MenuItem)>);

    thread_local! {
        static TRAY: RefCell<Option<Shown>> = const { RefCell::new(None) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "UmberDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl NSApplicationDelegate for Delegate {
            /// Somebody opened Umber again from the Dock, Finder, or Spotlight.
            #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
            fn reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
                let _ = startup::spawn(&["open"]);
                false
            }
        }
    );

    fn build(a: &Answer) -> Option<Shown> {
        let list = Menu::new();
        let mut items = Vec::new();
        for m in menu(a) {
            match m {
                Some((what, text, on)) => {
                    let i = MenuItem::with_id(format!("{what:?}"), text, on, None);
                    list.append(&i).ok()?;
                    items.push((what, i));
                }
                None => list.append(&PredefinedMenuItem::separator()).ok()?,
            }
        }
        let alpha = include_bytes!("../assets/window/burst-mac.bin");
        let icon = Icon::from_rgba(alpha.iter().flat_map(|a| [0, 0, 0, *a]).collect(), 44, 36).ok()?;
        let icon = TrayIconBuilder::new().with_menu(Box::new(list)).with_menu_on_left_click(false).with_tooltip(tip(a)).with_icon_templated(icon).build().ok()?;
        Some((icon, items))
    }

    fn update(a: Answer) {
        dispatch2::DispatchQueue::main().exec_async(move || {
            TRAY.with_borrow_mut(|t| {
                let Some((icon, items)) = t else {
                    *t = build(&a);
                    return;
                };
                for (what, text, on) in menu(&a).into_iter().flatten() {
                    if let Some((_, i)) = items.iter().find(|i| i.0 == what) {
                        i.set_text(text);
                        i.set_enabled(on);
                    }
                }
                let _ = icon.set_tooltip(Some(tip(&a)));
            });
        });
    }

    pub fn run() -> i32 {
        let Some(mtm) = MainThreadMarker::new() else { return 1 };
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(mtm), init] };
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let Some(running) = Running::start(|a| update(a.clone()), || std::process::exit(0)) else { return 0 };
        let r = running.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some(what) = ALL.iter().find(|w| e.id.0 == format!("{w:?}")) {
                act(*what, &r);
            }
        })));
        let r = running.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                click(&r);
            }
        }));
        // Each Space has a wallpaper of its own, and the system only changes the one that is seen.
        let r = running.clone();
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| r.tell(Ask::Space));
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let _kept = unsafe { center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceActiveSpaceDidChangeNotification), None, None, &changed) };
        app.run();
        0
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use ksni::{blocking::TrayMethods, menu::StandardItem};
    use std::sync::{Mutex, OnceLock};

    struct Tray {
        running: Running,
        answer: Answer,
        named: bool,
    }

    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "umber".into()
        }
        fn title(&self) -> String {
            crate::NAME.into()
        }
        fn icon_name(&self) -> String {
            if self.named { "umber-symbolic".into() } else { String::new() }
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let one = |size: i32, alpha: &[u8]| ksni::Icon { width: size, height: size, data: alpha.iter().flat_map(|a| [*a, 255, 255, 255]).collect() };
            vec![one(24, include_bytes!("../assets/window/burst-24.bin")), one(48, include_bytes!("../assets/window/burst-48.bin"))]
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: tip(&self.answer), ..Default::default() }
        }
        fn activate(&mut self, _: i32, _: i32) {
            click(&self.running);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            menu(&self.answer)
                .into_iter()
                .map(|m| match m {
                    Some((what, text, on)) => {
                        StandardItem { label: text.into(), enabled: on, activate: Box::new(move |t: &mut Self| act(what, &t.running)), ..Default::default() }.into()
                    }
                    None => ksni::MenuItem::Separator,
                })
                .collect()
        }
    }

    /// The panel gives an icon from the theme its own color. It has to be installed for that.
    fn named() -> bool {
        let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        let home = std::env::var("HOME").map(|h| format!("{h}/.local/share")).unwrap_or_default();
        data.split(':').chain([home.as_str()]).any(|d| std::path::Path::new(d).join("icons/hicolor/symbolic/apps/umber-symbolic.svg").is_file())
    }

    pub fn run() -> i32 {
        static HANDLE: OnceLock<Mutex<ksni::blocking::Handle<Tray>>> = OnceLock::new();
        let changed = |a: &Answer| {
            if let Some(h) = HANDLE.get() {
                let a = a.clone();
                h.lock().unwrap_or_else(|e| e.into_inner()).update(move |t| t.answer = a);
            }
        };
        let Some(running) = Running::start(changed, || std::process::exit(0)) else { return 0 };
        let tray = Tray { answer: running.ask(Ask::Status), running: running.clone(), named: named() };
        // A desktop without a tray still gets its paintings. If a tray comes later, the icon comes with it.
        match tray.assume_sni_available(true).spawn() {
            Ok(h) => {
                let _ = HANDLE.set(Mutex::new(h));
            }
            Err(e) => eprintln!("umber: There is no place for the icon: {e}. Use umber open"),
        }
        loop {
            std::thread::park();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_says_what_a_click_will_do() {
        let mut a = Answer::default();
        let text = |a: &Answer, d: Do| menu(a).into_iter().flatten().find(|m| m.0 == d).map(|m| (m.1, m.2)).unwrap();
        assert_eq!(text(&a, Do::Pause).0, "Pause");
        assert!(!text(&a, Do::Previous).1);
        let id = crate::catalog::all()[0].id.clone();
        a.state.paused = true;
        a.state.now = vec![id.clone()];
        a.state.favorites = vec![id];
        assert_eq!(text(&a, Do::Pause).0, "Resume");
        assert_eq!(text(&a, Do::Favorite).0, "Remove from favorites");
        assert!(tip(&a).contains('\n'));
    }
}
