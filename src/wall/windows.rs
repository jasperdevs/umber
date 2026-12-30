//! Windows hangs the picture itself. For a transition Umber lays a window with the new picture between the wallpaper
//! and the icons, moves or fades that, hangs the real wallpaper under it, and takes the window away. The compositor of
//! Windows does the fading, so it costs next to nothing, and between two paintings nothing of Umber is on the desktop.
use super::{Hang, Screen};
use crate::label::Free;
use crate::picture::{self, Bytes, Picture, ease};
use std::{
    path::PathBuf,
    sync::Once,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{
                BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateEllipticRgn, CreateRectRgn, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GdiFlush, GetDC, GetMonitorInfoW,
                HBITMAP, HDC, HGDIOBJ, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SRCCOPY, ScreenToClient, SelectObject, SetWindowRgn,
            },
        },
        System::{
            Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
            LibraryLoader::GetModuleHandleW,
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        UI::{
            Shell::{DWPOS_FILL, DesktopWallpaper, IDesktopWallpaper, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA, GetForegroundWindow, GetWindowLongPtrW, GetWindowLongW, GetWindowRect, IsWindowVisible, IsZoomed, LWA_ALPHA, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
                SMTO_NORMAL, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_PAINT, WNDCLASSW,
                WS_CAPTION, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
            },
        },
    },
    core::{BOOL, HSTRING, PCWSTR, PWSTR, w},
};

fn wallpaper() -> Result<IDesktopWallpaper, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(|e| format!("Windows does not answer about the wallpaper: {}", e.message()))
    }
}

fn take(text: PWSTR) -> String {
    unsafe {
        let s = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as _));
        s
    }
}

pub fn screens() -> Vec<Screen> {
    let Ok(wall) = wallpaper() else { return Vec::new() };
    let mut out = Vec::new();
    unsafe {
        for i in 0..wall.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(id) = wall.GetMonitorDevicePathAt(i).map(take) else { continue };
            // A screen that is known but not connected has no place.
            let Ok(r) = wall.GetMonitorRECT(&HSTRING::from(&id)) else { continue };
            if r.right > r.left && r.bottom > r.top {
                out.push(Screen { id, x: r.left, y: r.top, width: (r.right - r.left) as u32, height: (r.bottom - r.top) as u32 });
            }
        }
    }
    out.sort_by_key(|s| (s.x, s.y));
    out
}

pub fn current() -> Vec<PathBuf> {
    let Ok(wall) = wallpaper() else { return Vec::new() };
    screens()
        .iter()
        .filter_map(|s| unsafe { wall.GetWallpaper(&HSTRING::from(&s.id)).ok() })
        .map(|p| PathBuf::from(take(p)))
        .filter(|p| p.is_file())
        .collect()
}

/// The picture of Windows itself. Windows 11 has another one for the dark look.
pub fn plain() -> Option<PathBuf> {
    let (mut light, mut n) = (1u32, 4u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut u32 as _), Some(&mut n)) };
    let dir = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), PathBuf::from).join("Web\\Wallpaper\\Windows");
    let names = if light == 0 { ["img19.jpg", "img0.jpg"] } else { ["img0.jpg", "img19.jpg"] };
    names.into_iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

pub fn free(screen: &Screen) -> Free {
    let middle = POINT { x: screen.x + screen.width as i32 / 2, y: screen.y + screen.height as i32 / 2 };
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool() {
        return Free::ALL;
    }
    let (all, work) = (m.rcMonitor, m.rcWork);
    let (w, h) = ((all.right - all.left).max(1) as f32, (all.bottom - all.top).max(1) as f32);
    Free {
        left: (work.left - all.left) as f32 / w,
        top: (work.top - all.top) as f32 / h,
        right: (work.right - all.left) as f32 / w,
        bottom: (work.bottom - all.top) as f32 / h,
    }
}

pub fn busy() -> bool {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE => true,
        // Windows also says this about apps with a hidden window as large as the screen, such as Roblox Studio.
        Ok(s) if s == QUNS_BUSY => fills_screen(unsafe { GetForegroundWindow() }),
        _ => false,
    }
}

/// This window has no title bar, isn't just maximized, and covers its whole screen.
fn fills_screen(front: HWND) -> bool {
    unsafe {
        if front.is_invalid() || IsZoomed(front).as_bool() || !IsWindowVisible(front).as_bool() {
            return false;
        }
        let style = GetWindowLongW(front, GWL_STYLE) as u32;
        let extra = GetWindowLongW(front, GWL_EXSTYLE) as u32;
        if style & WS_CAPTION.0 == WS_CAPTION.0 || extra & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        GetWindowRect(front, &mut r).is_ok()
            && GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool()
            && r.left <= screen.rcMonitor.left
            && r.top <= screen.rcMonitor.top
            && r.right >= screen.rcMonitor.right
            && r.bottom >= screen.rcMonitor.bottom
    }
}

pub fn note() -> Option<&'static str> {
    None
}

/// The window the wallpaper is on, and the window of the icons if both are in the same one.
fn desktop() -> Option<(HWND, Option<HWND>)> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
        // Asks Explorer to put the wallpaper on a window of its own, as it does for its own fades.
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        // Windows 11 from version 24H2: icons and wallpaper are both inside Progman.
        if let Ok(icons) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
            && FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()).is_ok()
        {
            return Some((progman, Some(icons)));
        }
        // Before: the window that comes after the one with the icons.
        unsafe extern "system" fn look(top: HWND, found: LPARAM) -> BOOL {
            unsafe {
                if FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok()
                    && let Ok(behind) = FindWindowExW(None, Some(top), w!("WorkerW"), PCWSTR::null())
                {
                    *(found.0 as *mut Option<HWND>) = Some(behind);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
        let mut found: Option<HWND> = None;
        let _ = EnumWindows(Some(look), LPARAM(&raw mut found as isize));
        found.map(|h| (h, None))
    }
}

/// A picture in the memory of the system, so that a window can show it.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
}

impl Sheet {
    fn new(p: &Picture) -> Option<Sheet> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: p.width as i32,
                    biHeight: -(p.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            std::ptr::copy_nonoverlapping(p.pixels.as_ptr(), bits as *mut u8, (p.width * p.height * 4) as usize);
            let before = SelectObject(dc, bitmap.into());
            Some(Sheet { dc, bitmap, before })
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Paints from the sheet whenever Windows asks for a part again.
unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let sheet = HDC(GetWindowLongPtrW(h, GWLP_USERDATA) as _);
                let r = p.rcPaint;
                if !sheet.is_invalid() {
                    let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(sheet), r.left, r.top, SRCCOPY);
                }
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// One window on the desktop, as large as a screen.
struct Cover {
    window: HWND,
    sheet: Sheet,
    at: POINT,
    size: SIZE,
}

impl Cover {
    fn new(parent: HWND, below: Option<HWND>, screen: &Screen, p: &Picture) -> Option<Cover> {
        static CLASS: Once = Once::new();
        unsafe {
            let module = GetModuleHandleW(None).ok()?;
            CLASS.call_once(|| {
                let class = WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: module.into(), lpszClassName: w!("UmberCover"), ..Default::default() };
                RegisterClassW(&class);
            });
            let mut at = POINT { x: screen.x, y: screen.y };
            let _ = ScreenToClient(parent, &mut at);
            let size = SIZE { cx: screen.width as i32, cy: screen.height as i32 };
            let sheet = Sheet::new(p)?;
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                w!("UmberCover"),
                PCWSTR::null(),
                WS_CHILD,
                at.x,
                at.y,
                size.cx,
                size.cy,
                Some(parent),
                None,
                Some(module.into()),
                None,
            )
            .ok()?;
            SetWindowLongPtrW(window, GWLP_USERDATA, sheet.dc.0 as isize);
            let cover = Cover { window, sheet, at, size };
            // Right under the icons, over the wallpaper. Alone in its parent it is on top anyway.
            if below.is_some() && SetWindowPos(window, below, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_err() {
                return None;
            }
            Some(cover)
        }
    }

    fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOWNA);
            self.paint();
        }
    }

    /// Paints the picture once. From then on the compositor keeps it.
    fn paint(&self) {
        unsafe {
            let dc = GetDC(Some(self.window));
            let _ = BitBlt(dc, 0, 0, self.size.cx, self.size.cy, Some(self.sheet.dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(self.window), dc);
            let _ = GdiFlush();
        }
    }

    fn fade(&self, alpha: u8) {
        let _ = unsafe { SetLayeredWindowAttributes(self.window, COLORREF(0), alpha, LWA_ALPHA) };
    }

    /// Only this part of the window is there, `shown` wide from its left edge.
    fn part(&self, shown: i32) {
        unsafe {
            let part = CreateRectRgn(0, 0, shown, self.size.cy);
            SetWindowRgn(self.window, Some(part), true);
        }
    }

    fn slide(&self, shown: i32) {
        // First the place and then the part, so that nothing hangs over onto the next screen.
        let x = self.at.x + self.size.cx - shown;
        let _ = unsafe { SetWindowPos(self.window, None, x, self.at.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        self.part(shown);
    }

    fn circle(&self, t: f32) {
        let (cx, cy) = (self.size.cx as f32 / 2.0, self.size.cy as f32 / 2.0);
        let r = cx.hypot(cy) * t + 1.0;
        unsafe {
            let ring = CreateEllipticRgn((cx - r) as i32, (cy - r) as i32, (cx + r) as i32, (cy + r) as i32);
            // The window owns the ring from now on.
            SetWindowRgn(self.window, Some(ring), true);
        }
    }

}

impl Drop for Cover {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

fn answer_windows() {
    let mut m = MSG::default();
    unsafe {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

/// Calls `step` for every picture of the screen, from 0 to 1.
fn run(ms: u64, mut step: impl FnMut(f32)) {
    let start = Instant::now();
    let all = Duration::from_millis(ms.max(1));
    loop {
        let t = start.elapsed().as_secs_f32() / all.as_secs_f32();
        step(ease(t));
        answer_windows();
        if t >= 1.0 {
            return;
        }
        let before = Instant::now();
        // Waits for the screen. While it is off that returns at once, or not for long.
        if unsafe { DwmFlush() }.is_err() || before.elapsed() < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}

fn set(what: &[Hang]) -> Result<(), String> {
    let wall = wallpaper()?;
    unsafe {
        if wall.GetPosition().is_ok_and(|p| p != DWPOS_FILL) {
            let _ = wall.SetPosition(DWPOS_FILL);
        }
        for h in what {
            wall.SetWallpaper(&HSTRING::from(&h.screen.id), &HSTRING::from(h.file.as_path()))
                .map_err(|e| format!("Windows did not take the picture: {}", e.message()))?;
        }
    }
    Ok(())
}

pub fn hang(what: &[Hang], transition: &str, ms: u64) -> Result<(), String> {
    if transition == "cut" {
        return set(what);
    }
    let covers = |black: bool| -> Option<Vec<Cover>> {
        let (parent, icons) = desktop()?;
        what.iter()
            .map(|h| {
                let (w, hh) = (h.screen.width, h.screen.height);
                let p = if black {
                    Picture { width: w, height: hh, pixels: [0, 0, 0, 255].repeat((w * hh) as usize) }
                } else {
                    picture::open(&h.file, Bytes::Bgra).ok()?.fill(w, hh).ok()?
                };
                Cover::new(parent, icons, &h.screen, &p)
            })
            .collect()
    };
    // Without a place for the window it is a cut. The painting matters more than the way it comes.
    let Some(new) = covers(false) else { return set(what) };
    let black = if transition == "black" { covers(true) } else { None };
    match (transition, &black) {
        ("black", Some(black)) => {
            for b in black {
                b.fade(0);
                b.show();
            }
            run(ms / 2, |t| black.iter().for_each(|b| b.fade((t * 255.0) as u8)));
            for n in &new {
                n.fade(0);
                n.show();
            }
            run(ms / 2, |t| new.iter().for_each(|n| n.fade((t * 255.0) as u8)));
        }
        ("slide" | "wipe", _) => {
            let step = |n: &Cover, t: f32| {
                let shown = (n.size.cx as f32 * t) as i32;
                if transition == "slide" { n.slide(shown) } else { n.part(shown) }
            };
            for n in &new {
                n.fade(255);
                step(n, 0.0);
                n.show();
            }
            run(ms, |t| new.iter().for_each(|n| step(n, t)));
        }
        ("circle", _) => {
            for n in &new {
                n.fade(255);
                n.circle(0.0);
                n.show();
            }
            run(ms, |t| new.iter().for_each(|n| n.circle(t)));
        }
        _ => {
            for n in &new {
                n.fade(0);
                n.show();
            }
            run(ms, |t| new.iter().for_each(|n| n.fade((t * 255.0) as u8)));
        }
    }
    let done = set(what);
    // Explorer reads the file and fades by itself. All of that happens under the cover.
    let until = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < until {
        answer_windows();
        std::thread::sleep(Duration::from_millis(50));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, WINDOW_EX_STYLE, WINDOW_STYLE, WS_POPUP, WS_VISIBLE};

    /// Nobody sees these windows: they are fully transparent and let clicks through.
    fn fills(style: WINDOW_STYLE, extra: WINDOW_EX_STYLE, part: i32) -> bool {
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let extra = extra | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
            let window = CreateWindowExW(extra, w!("STATIC"), PCWSTR::null(), style | WS_VISIBLE, 0, 0, w / part, h / part, None, None, None, None).unwrap();
            let answer = fills_screen(window);
            DestroyWindow(window).unwrap();
            answer
        }
    }

    #[test]
    fn only_a_bare_window_over_the_whole_screen_counts() {
        let none = WINDOW_EX_STYLE(0);
        assert!(fills(WS_POPUP, none, 1));
        assert!(!fills(WS_POPUP, none, 2));
        assert!(!fills(WS_POPUP | WS_CAPTION, none, 1));
        assert!(!fills(WS_POPUP, WS_EX_TOOLWINDOW, 1));
    }
}
