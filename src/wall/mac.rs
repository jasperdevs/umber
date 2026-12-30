//! macOS hangs the picture itself. For a transition Umber lays a clear window between the wallpaper and the icons, moves or
//! fades the new picture on it, hangs the real wallpaper under it, and takes the window away.
use super::{Hang, Screen};
use crate::{label::Free, picture::ease};
use dispatch2::run_on_main;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSImage, NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace, NSWorkspaceDesktopImageAllowClippingKey,
    NSWorkspaceDesktopImageScalingKey,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use objc2_quartz_core::{CALayer, CATransaction, kCAGravityResizeAspectFill};
use std::{
    cell::RefCell,
    path::PathBuf,
    time::{Duration, Instant},
};

/// `kCGDesktopWindowLevel` and one above it. The icons are 24 higher.
const LEVEL: isize = i32::MIN as isize + 21;

fn list(mtm: MainThreadMarker) -> Vec<(Screen, Retained<NSScreen>)> {
    NSScreen::screens(mtm)
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let f = s.frame();
            let id = format!("{} {}", s.localizedName(), i + 1);
            (Screen { id, x: f.origin.x as i32, y: f.origin.y as i32, width: f.size.width as u32, height: f.size.height as u32 }, s)
        })
        .collect()
}

pub fn screens() -> Vec<Screen> {
    run_on_main(|mtm| list(mtm).into_iter().map(|s| s.0).collect())
}

pub fn current() -> Vec<PathBuf> {
    run_on_main(|mtm| {
        let work = NSWorkspace::sharedWorkspace();
        list(mtm).iter().filter_map(|(_, s)| work.desktopImageURLForScreen(s)?.path()).map(|p| PathBuf::from(p.to_string())).collect()
    })
}

pub fn plain() -> Option<PathBuf> {
    Some("/System/Library/CoreServices/DefaultDesktop.heic".into())
}

/// macOS counts from the bottom.
pub fn free(screen: &Screen) -> Free {
    run_on_main(|mtm| {
        let Some((_, s)) = list(mtm).into_iter().find(|s| s.0.id == screen.id) else { return Free::ALL };
        let (all, work) = (s.frame(), s.visibleFrame());
        let (w, h) = (all.size.width.max(1.0), all.size.height.max(1.0));
        let (left, under) = (work.origin.x - all.origin.x, work.origin.y - all.origin.y);
        Free {
            left: (left / w) as f32,
            top: (1.0 - (under + work.size.height) / h) as f32,
            right: ((left + work.size.width) / w) as f32,
            bottom: (1.0 - under / h) as f32,
        }
    })
}

/// An app that fills the screen has a Space of its own there, and the wallpaper is not to be seen.
pub fn busy() -> bool {
    false
}

pub fn note() -> Option<&'static str> {
    None
}

fn set(what: &[Hang]) -> Result<(), String> {
    run_on_main(|mtm| {
        let work = NSWorkspace::sharedWorkspace();
        for (screen, s) in list(mtm) {
            let Some(h) = what.iter().find(|h| h.screen.id == screen.id) else { continue };
            let url = NSURL::fileURLWithPath(&NSString::from_str(&h.file.to_string_lossy()));
            // 3 is "in proportion, up or down". With clipping that fills the screen.
            let (scale, clip) = (NSNumber::new_isize(3), NSNumber::new_bool(true));
            let options: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
                NSDictionary::from_slices(&[NSWorkspaceDesktopImageScalingKey, NSWorkspaceDesktopImageAllowClippingKey], &[scale.as_ref(), clip.as_ref()])
            };
            unsafe { work.setDesktopImageURL_forScreen_options_error(&url, &s, &options) }
                .map_err(|e| format!("macOS did not take the picture: {}", e.localizedDescription()))?;
        }
        Ok(())
    })
}

struct Cover {
    window: Retained<NSWindow>,
    /// Black under the picture, only for "Through black".
    ground: Retained<CALayer>,
    /// Cuts the picture off, and the picture itself.
    frame: Retained<CALayer>,
    picture: Retained<CALayer>,
    size: CGSize,
}

thread_local! {
    static COVERS: RefCell<Vec<Cover>> = const { RefCell::new(Vec::new()) };
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } }
}

impl Cover {
    fn new(mtm: MainThreadMarker, screen: &NSScreen, file: &std::path::Path) -> Option<Cover> {
        let f = screen.frame();
        let image = NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(&file.to_string_lossy()))?;
        unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), f, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false);
            window.setReleasedWhenClosed(false);
            window.setOpaque(false);
            window.setHasShadow(false);
            window.setBackgroundColor(Some(&NSColor::clearColor()));
            window.setIgnoresMouseEvents(true);
            window.setLevel(LEVEL);
            window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
            let view = window.contentView()?;
            view.setWantsLayer(true);
            let root = view.layer()?;
            let whole = rect(0.0, 0.0, f.size.width, f.size.height);
            let (ground, frame, picture) = (CALayer::new(), CALayer::new(), CALayer::new());
            ground.setFrame(whole);
            ground.setBackgroundColor(Some(&NSColor::blackColor().CGColor()));
            ground.setOpacity(0.0);
            frame.setFrame(whole);
            frame.setMasksToBounds(true);
            frame.setOpacity(0.0);
            picture.setFrame(whole);
            picture.setMasksToBounds(true);
            picture.setContentsGravity(kCAGravityResizeAspectFill);
            let _: () = msg_send![&*picture, setContents: &*image];
            frame.addSublayer(&picture);
            root.addSublayer(&ground);
            root.addSublayer(&frame);
            Some(Cover { window, ground, frame, picture, size: f.size })
        }
    }

    fn step(&self, transition: &str, t: f32) {
        let (w, h) = (self.size.width, self.size.height);
        let e = ease(t) as f64;
        match transition {
            "black" => {
                self.ground.setOpacity(ease(t * 2.0));
                self.frame.setOpacity(ease(t * 2.0 - 1.0));
            }
            "slide" | "wipe" => {
                self.frame.setOpacity(1.0);
                let x = if transition == "slide" { w * (1.0 - e) } else { 0.0 };
                self.frame.setFrame(rect(x, 0.0, w * e, h));
            }
            "circle" => {
                self.frame.setOpacity(1.0);
                let r = (w / 2.0).hypot(h / 2.0) * e;
                self.frame.setFrame(rect(w / 2.0 - r, h / 2.0 - r, r * 2.0, r * 2.0));
                self.frame.setCornerRadius(r);
                self.picture.setFrame(rect(r - w / 2.0, r - h / 2.0, w, h));
            }
            _ => self.frame.setOpacity(ease(t)),
        }
    }
}

pub fn hang(what: &[Hang], transition: &str, ms: u64) -> Result<(), String> {
    // On the main thread nothing would draw the steps in between. That is the command line without the app behind it.
    if transition == "cut" || MainThreadMarker::new().is_some() {
        return set(what);
    }
    let ready = run_on_main(|mtm| {
        let covers: Option<Vec<Cover>> =
            list(mtm).iter().filter_map(|(s, n)| what.iter().find(|h| h.screen.id == s.id).map(|h| Cover::new(mtm, n, &h.file))).collect();
        let Some(covers) = covers else { return false };
        for c in &covers {
            c.window.orderFront(None);
        }
        COVERS.set(covers);
        true
    });
    if !ready {
        return set(what);
    }
    let start = Instant::now();
    loop {
        let t = start.elapsed().as_secs_f32() * 1000.0 / ms.max(1) as f32;
        run_on_main(|_| {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            COVERS.with_borrow(|all| all.iter().for_each(|c| c.step(transition, t.min(1.0))));
            CATransaction::commit();
        });
        if t >= 1.0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    let done = set(what);
    std::thread::sleep(Duration::from_millis(1500));
    run_on_main(|_| COVERS.take().iter().for_each(|c| c.window.close()));
    done
}
