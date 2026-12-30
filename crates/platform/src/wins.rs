use crate::image::{self, Pixels};
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, reg_u32, text};
use crate::Post;
use smooth_core::config::Profile;
use smooth_core::layout::{follow_room, land, Sides};
use smooth_core::tasks::Aside;
use smooth_core::{rect, Rect};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
    away: RefCell<HashSet<isize>>,
    desktops: OnceCell<Option<IVirtualDesktopManager>>,
}

pub fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn cloaked(h: HWND) -> bool {
    cloak(h) != 0
}
fn cloak(h: HWND) -> u32 {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v
}
pub fn elsewhere(h: isize) -> bool {
    cloaked(hwnd(h)) && !set_aside(hwnd(h))
}
pub fn all_desktops() -> (bool, bool) {
    let all = |name| reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name) == Some(0);
    (all("VirtualDesktopTaskbarFilter"), all("VirtualDesktopAltTabFilter"))
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE) || ex.contains(WS_EX_TOOLWINDOW | WS_EX_LAYERED) && !ex.contains(WS_EX_APPWINDOW)
}

fn store_app_above(h: HWND) -> bool {
    WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32).contains(WS_EX_TOPMOST) && class(h) == "ApplicationFrameWindow"
}
pub fn front_is_locked() -> bool {
    store_app_above(hwnd(foreground()))
}
fn set_aside(h: HWND) -> bool {
    let ask = || unsafe { CoCreateInstance::<_, IVirtualDesktopManager>(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).and_then(|m| m.IsWindowOnCurrentVirtualDesktop(h)) };
    store_app_above(h) && ask().is_ok_and(|here| here.as_bool())
}

pub fn stays(h: isize) -> bool {
    on_taskbar(hwnd(h), || false) == Some(None)
}
fn on_taskbar(h: HWND, away: impl FnOnce() -> bool) -> Option<Option<Aside>> {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return None;
        }
        let theirs = matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Shell_SystemDialogProxy");
        if theirs || cloaked(h) && !set_aside(h) && !away() {
            return None;
        }
        let asked = !GetPropW(h, w!("ITaskList_Deleted")).is_invalid();
        Some(if asked { Some(Aside::Asked) } else { click_through(ex).then_some(Aside::ClickThrough) })
    }
}

const DEEPEST: usize = 16;

pub fn beneath(over: isize, screen: Rect) -> Vec<(isize, Rect)> {
    let mut out = vec![];
    for h in all().into_iter().skip_while(|h| id(*h) != over).skip(1) {
        let Some((at, covers)) = shown_at(h, screen) else { continue };
        out.push((id(h), at));
        if covers || out.len() == DEEPEST {
            break;
        }
    }
    out.reverse();
    out
}

fn shown_at(h: HWND, screen: Rect) -> Option<(Rect, bool)> {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let (mut pid, mut r, mut kept) = (0, RECT::default(), 0);
        GetWindowThreadProcessId(h, Some(&mut pid));
        GetWindowRect(h, &mut r).ok()?;
        let at = rect((r.left - screen.x as i32) as f32, (r.top - screen.y as i32) as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let here = at.w > 0.0 && at.h > 0.0 && at.x < screen.w && at.y < screen.h && at.right() > 0.0 && at.bottom() > 0.0;
        let secret = GetWindowDisplayAffinity(h, &mut kept).is_ok() && kept != 0;
        if !here || secret || pid == GetCurrentProcessId() || cloaked(h) || crate::taskbar::is_clear(h) || matches!(class(h).as_str(), "Progman" | "WorkerW") {
            return None;
        }
        let whole = at.x <= 0.0 && at.y <= 0.0 && at.right() >= screen.w && at.bottom() >= screen.h;
        let layered = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32).contains(WS_EX_LAYERED);
        Some((at, whole && !layered && IsZoomed(h).as_bool()))
    }
}

pub fn solid() -> impl Iterator<Item = RECT> {
    all().into_iter().filter_map(|h| unsafe {
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let mut r = RECT::default();
        let hides = IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !overlay_style(ex) && !ex.contains(WS_EX_LAYERED);
        (hides && GetWindowRect(h, &mut r).is_ok() && r.right > r.left && !matches!(class(h).as_str(), "Progman" | "WorkerW") && !cloaked(h)).then_some(r)
    })
}

fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
pub fn profile(h: isize, app: &str) -> Option<Profile> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(hwnd(h)).ok()?;
        let get = |k: &PROPERTYKEY| s.GetValue(k).map(|v| v.to_string()).unwrap_or_default();
        let (name, command) = (get(&PKEY_AppUserModel_RelaunchDisplayNameResource), get(&PKEY_AppUserModel_RelaunchCommand));
        let icon = get(&PKEY_AppUserModel_RelaunchIconResource);
        let icon = Some(smooth_core::tasks::icon_file(&icon)).filter(|f| f.ends_with(".ico") && std::path::Path::new(f).is_file());
        let whole = !command.is_empty() && !name.is_empty() && !name.starts_with('@');
        whole.then(|| Profile { app: app.into(), name, icon: icon.unwrap_or_default().into(), command })
    }
}
fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
fn owner_of(h: HWND) -> Owner {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if class(h) == "ApplicationFrameWindow" {
            pid = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None).map_or(0, self::pid);
        }
        Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe: process_path(pid).unwrap_or_default(), pid }
    }
}

impl Lister {
    fn away(&self, h: HWND) -> bool {
        if cloak(h) & DWM_CLOAKED_SHELL == 0 {
            return false;
        }
        if self.away.borrow().contains(&id(h)) {
            return true;
        }
        let ask = || unsafe {
            let d = self.desktops.get_or_init(|| CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok()).as_ref()?;
            let here = d.IsWindowOnCurrentVirtualDesktop(h).ok()?.as_bool();
            Some(!here && d.GetWindowDesktopId(h).ok()? != GUID::zeroed())
        };
        let away = ask().unwrap_or(false);
        if away {
            self.away.borrow_mut().insert(id(h));
        }
        away
    }
    pub fn list(&self, all_desktops: bool) -> Vec<(Win, Option<Aside>)> {
        let mut owners = self.owners.borrow_mut();
        self.away.borrow_mut().retain(|h| elsewhere(*h));
        let out: Vec<(Win, Option<Aside>)> = all()
            .into_iter()
            .filter_map(|h| Some((h, on_taskbar(h, || all_desktops && self.away(h))?)))
            .filter_map(|(h, aside)| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let o = owners.entry(id(h)).or_insert_with(|| owner_of(h)).clone();
                let monitor = monitor_of(id(h));
                Some((Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: minimized(id(h)), monitor }, aside))
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.0.hwnd).collect();
        owners.retain(|h, o| live.contains(h) && o.pid != 0);
        out
    }
}

pub fn icon(h: isize) -> Option<Pixels> {
    let w = hwnd(h);
    let asked = |kind: u32| unsafe {
        let mut out = 0usize;
        SendMessageTimeoutW(w, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut out));
        out
    };
    let of_class = |i| unsafe { GetClassLongPtrW(w, i) };
    let read = |i: usize| (i != 0).then(|| image::from_hicon(HICON(i as _))).flatten();
    let own = [ICON_BIG, ICON_SMALL2, ICON_SMALL].into_iter().find_map(|k| read(asked(k)));
    own.or_else(|| [GCLP_HICON, GCLP_HICONSM].into_iter().find_map(|i| read(of_class(i)))).map(image::trim)
}

pub fn monitor_of(h: isize) -> isize {
    id_of(unsafe { MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST) })
}
pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
pub fn menu_of(process: u32, known: impl Fn(isize) -> bool) -> bool {
    let h = foreground();
    if process == 0 || pid(hwnd(h)) != process {
        return false;
    }
    unsafe {
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let open = GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(h), None), &mut i).is_ok() && (i.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0;
        open || !known(h) && IsWindowVisible(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool()
    }
}
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
pub fn all() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    let mut above: Vec<HWND> = vec![];
    while let Ok(h) = unsafe { FindWindowExW(None, above.last().copied(), w!("ApplicationFrameWindow"), None) } {
        if above.contains(&h) {
            break;
        }
        above.push(h);
    }
    above.retain(|h| !all.contains(h));
    above.append(&mut all);
    above
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn minimized(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() || cloaked(hwnd(h)) && set_aside(hwnd(h)) }
}
pub fn is_consent(h: isize) -> bool {
    minimized(h) && class(hwnd(h)) == "Credential Dialog Xaml Host"
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
            crate::util::foreground(w);
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
pub fn front(h: isize) {
    crate::util::foreground(unsafe { GetLastActivePopup(hwnd(h)) });
}

pub fn follow(rooms: &[(isize, Sides, Sides)]) {
    for h in all() {
        unsafe {
            let mut r = RECT::default();
            let filled = IsWindowVisible(h).as_bool() && IsZoomed(h).as_bool() && !IsIconic(h).as_bool();
            if !filled || pid(h) == GetCurrentProcessId() || GetWindowRect(h, &mut r).is_err() || fullscreen(h.0 as isize).is_some() {
                continue;
            }
            let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let Some((_, old, new)) = rooms.iter().find(|x| x.0 == monitor.0 as isize) else { continue };
            if !GetMonitorInfoW(monitor, &mut m).as_bool() {
                continue;
            }
            let (now, s) = ([r.left, r.top, r.right, r.bottom], m.rcMonitor);
            let most = 20 * GetDpiForWindow(h).max(96) as i32 / 96;
            let between = || (now[0] < s.left).then(|| follow_room(now, [s.left, s.top, s.right, s.bottom], *new, most)).flatten();
            if let Some([x, y, right, bottom]) = follow_room(now, *old, *new, most).or_else(between) {
                let _ = SetWindowPos(h, None, x, y, right - x, bottom - y, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
}

pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    pub seen: Rect,
    place: Rect,
    maximized: bool,
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
fn info(m: HMONITOR) -> Option<MONITORINFO> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(m, &mut i).as_bool().then_some(i) }
}
fn dpi(m: HMONITOR) -> f32 {
    let (mut x, mut y) = (96, 96);
    unsafe {
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    x as f32
}
fn invisible(w: HWND, r: RECT) -> Option<[f32; 4]> {
    let mut q = RECT::default();
    unsafe { DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).ok()? };
    Some([q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32))
}
fn usual_edges(w: HWND, dpi: u32) -> [f32; 4] {
    if !resizable(w) {
        return [0.0; 4];
    }
    let side = unsafe { GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) - 1 };
    [side as f32, 0.0, side as f32, side as f32]
}
fn resizable(w: HWND) -> bool {
    unsafe { GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 }
}
pub fn maximized(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
pub fn place_of(h: HWND) -> Option<Rect> {
    let (seen, maximized) = at(id(h))?;
    if !maximized {
        return Some(seen);
    }
    let r = RECT { left: seen.x as i32, top: seen.y as i32, right: seen.right() as i32, bottom: seen.bottom() as i32 };
    info(unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST) }).map(|i| from(i.rcWork))
}
pub fn in_front(h: isize) -> bool {
    !minimized(h) && unsafe { GetLastActivePopup(hwnd(h)) } == hwnd(foreground())
}
pub fn animates(h: isize, on: bool) {
    let off = BOOL::from(!on);
    let _ = unsafe { DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, size_of::<BOOL>() as u32) };
}
pub fn at(h: isize) -> Option<(Rect, bool)> {
    unsafe {
        let w = hwnd(h);
        if !IsIconic(w).as_bool() && !IsZoomed(w).as_bool() {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            return Some((within(from(r), invisible(w, r).unwrap_or_default()), false));
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let maximized = IsZoomed(w).as_bool() || p.flags.contains(WPF_RESTORETOMAXIMIZED);
        let screen = MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST);
        Some((within(from(p.rcNormalPosition), usual_edges(w, dpi(screen) as u32)), maximized))
    }
}
fn within(r: Rect, [left, top, right, bottom]: [f32; 4]) -> Rect {
    rect(r.x + left, r.y + top, r.w - left - right, r.h - top - bottom)
}
fn around(r: Rect, [left, top, right, bottom]: [f32; 4]) -> Rect {
    rect(r.x - left, r.y - top, r.w + left + right, r.h + top + bottom)
}
pub fn place(h: isize, seen: Rect, maximized: bool) -> bool {
    unsafe {
        let w = hwnd(h);
        let to = MonitorFromPoint(POINT { x: seen.cx() as i32, y: seen.cy() as i32 }, MONITOR_DEFAULTTONEAREST);
        let mut r = RECT::default();
        let shown = !IsIconic(w).as_bool() && !IsZoomed(w).as_bool() && GetWindowRect(w, &mut r).is_ok();
        let k = dpi(to) / dpi(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST));
        let edges = invisible(w, r).filter(|_| shown).map_or_else(|| usual_edges(w, dpi(to) as u32), |e| e.map(|e| (e * k).round()));
        let place = if resizable(w) {
            around(seen, edges)
        } else {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(w, &mut p);
            let own = from(if shown { r } else { p.rcNormalPosition });
            let put = seen.center(own.w * k, own.h * k);
            rect(put.x.max(seen.x).round(), put.y.max(seen.y).round(), put.w.round(), put.h.round())
        };
        move_to(h, &Landing { monitor: id_of(to), seen, place, maximized })
    }
}
pub fn raise(h: isize) {
    unsafe {
        if WINDOW_EX_STYLE(GetWindowLongW(hwnd(h), GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST) {
            return;
        }
        for order in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(hwnd(h), Some(order), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
pub fn tileable(w: &Win) -> bool {
    let h = hwnd(w.hwnd);
    unsafe {
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let alone = GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid());
        !w.minimized && resizable(h) && alone && !ex.contains(WS_EX_TOPMOST) && class(h) != "#32770" && fullscreen(w.hwnd).is_none() && !elevated(w.pid)
    }
}
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            edges = invisible(w, r).unwrap_or(edges);
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
pub fn peek(target: Option<(isize, isize)>) -> bool {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type Preview = unsafe extern "system" fn(BOOL, HWND, HWND, u32, *const RECT) -> HRESULT;
    let (window, above) = target.unwrap_or_default();
    unsafe {
        let Some(entry) = GetModuleHandleW(w!("dwmapi.dll")).ok().and_then(|m| GetProcAddress(m, PCSTR(113 as _))) else { return false };
        let preview = std::mem::transmute::<unsafe extern "system" fn() -> isize, Preview>(entry);
        preview(target.is_some().into(), hwnd(window), hwnd(above), if window == 0 { 1 } else { 3 }, std::ptr::null()).is_ok()
    }
}

pub fn minimize(h: isize) {
    unsafe {
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
pub fn resize(h: isize, up: bool) {
    unsafe {
        let w = hwnd(h);
        let style = GetWindowLongW(w, GWL_STYLE) as u32;
        let (needs, to) = match (up, IsZoomed(w).as_bool()) {
            (true, _) => (WS_MAXIMIZEBOX, SW_MAXIMIZE),
            (false, true) => (WS_MAXIMIZEBOX, SW_RESTORE),
            (false, false) => (WS_MINIMIZEBOX, SW_MINIMIZE),
        };
        if style & needs.0 != 0 {
            let _ = ShowWindowAsync(w, to);
        }
    }
}
pub fn halve(h: isize, right: bool) {
    unsafe {
        let w = hwnd(h);
        if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 || hung(h) || fullscreen(h).is_some() {
            return;
        }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() {
            return;
        }
        if IsZoomed(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        let mut r = RECT::default();
        if let (Ok(_), Some(q)) = (GetWindowRect(w, &mut r), seen(w)) {
            let (work, middle) = (i.rcWork, (i.rcWork.left + i.rcWork.right) / 2);
            let (left, end) = if right { (middle, work.right) } else { (work.left, middle) };
            let (x, y) = (left - (q.left - r.left), work.top - (q.top - r.top));
            let _ = SetWindowPos(w, None, x, y, end + r.right - q.right - x, work.bottom + r.bottom - q.bottom - y, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}
pub fn next_screen(h: isize, right: bool) {
    let all = crate::util::monitors();
    if let Some(l) = beside(&all, monitor_of(h), right).and_then(|m| landing(h, m.x + m.w / 2, m.y + m.h / 2)) {
        move_to(h, &l);
    }
}
fn beside(all: &[crate::util::Monitor], from: isize, right: bool) -> Option<&crate::util::Monitor> {
    let mut all: Vec<_> = all.iter().collect();
    all.sort_by_key(|m| (m.x, m.y));
    let at = all.iter().position(|m| m.id == from)?;
    (all.len() > 1).then(|| all[(at + if right { 1 } else { all.len() - 1 }) % all.len()])
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT, exclusive: impl FnOnce() -> bool) -> bool {
    if matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "XamlExplorerHostIslandWindow"
            | "IslandWindow"
            | "Windows.UI.Core.CoreWindow"
            | "ForegroundStaging"
            | "MultitaskingViewFrame"
    ) {
        return false;
    }
    if r.left > q.left || r.top > q.top || r.right < q.right || r.bottom < q.bottom {
        return false;
    }
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    let framed = maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP);
    !framed || exclusive()
}

pub fn behind_desktop() -> Vec<isize> {
    let below = |h: &HWND| unsafe { GetWindow(*h, GW_HWNDNEXT).ok() };
    let desktop = Some(unsafe { GetShellWindow() }).filter(|h| !h.is_invalid());
    std::iter::successors(desktop, below).skip(1).take(1000).map(id).collect()
}

pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) || !GetPropW(w, w!("NonRudeHWND")).is_invalid() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&class(w), style, IsZoomed(w).as_bool(), r, i.rcMonitor, || GetForegroundWindow() == w && game_running()).then_some(m.0 as isize)
    }
}
pub fn lies_over(h: isize, ours: isize) -> bool {
    let top = WINDOW_EX_STYLE(unsafe { GetWindowLongW(hwnd(h), GWL_EXSTYLE) } as u32).contains(WS_EX_TOPMOST);
    top && !stays(h) && above(h, ours) && !game_running()
}
fn above(h: isize, other: isize) -> bool {
    let next = |w: &HWND| unsafe { GetWindow(*w, GW_HWNDNEXT).ok() };
    std::iter::successors(Some(hwnd(h)), next).skip(1).take(1000).any(|w| id(w) == other)
}
pub fn scaled() -> Vec<isize> {
    let on = |w: HWND| unsafe {
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if !ex.contains(WS_EX_TOPMOST) || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let there = GetMonitorInfoW(m, &mut i).as_bool() && is_fullscreen_window(&class(w), WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32), IsZoomed(w).as_bool(), r, i.rcMonitor, || false);
        (there && process_path(pid(w)).is_some_and(|exe| is_scaler(&exe))).then_some(m.0 as isize)
    };
    all().into_iter().filter_map(on).collect()
}
fn is_scaler(exe: &str) -> bool {
    file_stem(exe).eq_ignore_ascii_case("LosslessScaling")
}
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        if cloaked(w) {
            return false;
        }
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        seen(w).is_some_and(|q| q.left < r && q.right > l && q.top < b && q.bottom > t)
    }
}
fn seen(w: HWND) -> Option<RECT> {
    let mut q = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            GetWindowRect(w, &mut q).ok()?;
        }
    }
    Some(q)
}
fn covers(r: RECT, q: RECT) -> bool {
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}
pub fn fills(h: isize, monitor: isize) -> bool {
    unsafe {
        let w = hwnd(h);
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        if m.0 as isize != monitor || IsIconic(w).as_bool() || cloaked(w) {
            return false;
        }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        IsZoomed(w).as_bool() || GetMonitorInfoW(m, &mut i).as_bool() && seen(w).is_some_and(|r| covers(r, i.rcWork))
    }
}
fn is_shell_overlay(class: &str, exe: &str) -> bool {
    if matches!(class, "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "ForegroundStaging") {
        return true;
    }
    is_start_host(exe) || file_stem(exe).eq_ignore_ascii_case("ShellExperienceHost")
}
fn is_start_host(exe: &str) -> bool {
    ["StartMenuExperienceHost", "SearchHost", "SearchApp", "SearchUI"].iter().any(|n| file_stem(exe).eq_ignore_ascii_case(n))
}
pub fn start_host(h: isize) -> bool {
    h != 0 && process_path(pid(hwnd(h))).is_some_and(|p| is_start_host(&p))
}
pub fn start_open() -> bool {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    unsafe { CoCreateInstance::<_, IAppVisibility>(&AppVisibility, None, CLSCTX_ALL).and_then(|v| v.IsLauncherVisible()) }.is_ok_and(|v| v.as_bool())
}

pub fn shell_overlay(h: isize) -> bool {
    if h == 0 {
        return false;
    }
    unsafe {
        let w = hwnd(h);
        let mut p = 0;
        GetWindowThreadProcessId(w, Some(&mut p));
        if p == 0 || p == GetCurrentProcessId() {
            return false;
        }
        let c = class(w);
        if c == "ApplicationFrameWindow" {
            if let Ok(inner) = FindWindowExW(Some(w), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(inner, Some(&mut p));
            }
        }
        let exe = process_path(p).unwrap_or_default();
        is_shell_overlay(&c, &exe)
    }
}

pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
pub fn presenting() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_PRESENTATION_MODE) }
}
pub fn watch_xbox(post: Post<bool>) {
    type Active = unsafe extern "system" fn() -> BOOL;
    type Changed = unsafe extern "system" fn(*const Watch);
    type Register = unsafe extern "system" fn(Changed, *const Watch, *mut isize) -> HRESULT;
    struct Watch(Active, Post<bool>);
    unsafe extern "system" fn changed(w: *const Watch) {
        let w = unsafe { &*w };
        (w.1)(unsafe { (w.0)() }.as_bool());
    }
    unsafe {
        let Ok(m) = LoadLibraryExW(w!("api-ms-win-gaming-experience-l1-1-0.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let Some(active) = GetProcAddress(m, s!("IsGamingFullScreenExperienceActive")) else { return };
        let Some(register) = GetProcAddress(m, s!("RegisterGamingFullScreenExperienceChangeNotification")) else { return };
        let active = std::mem::transmute::<unsafe extern "system" fn() -> isize, Active>(active);
        let register = std::mem::transmute::<unsafe extern "system" fn() -> isize, Register>(register);
        let watch: *const Watch = Box::leak(Box::new(Watch(active, post)));
        let mut registration = 0;
        let _ = register(changed, watch, &mut registration);
        changed(watch);
    }
}
pub fn listed_game(exe: &str) -> bool {
    const LIST: &str = r"System\GameConfigStore\Children";
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static LAST: RefCell<(String, bool, Option<Instant>)> = const { RefCell::new((String::new(), false, None)) });
    if exe.is_empty() {
        return false;
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != exe || !last.1 && last.2.is_none_or(|t| t.elapsed() > AGAIN) {
            let yes = reg_keys(HKEY_CURRENT_USER, LIST).iter().any(|k| reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath").is_some_and(|p| p.to_lowercase() == exe));
            *last = (exe.into(), yes, Some(Instant::now()));
        }
        last.1
    })
}

pub(crate) const ISLAND: &str = "XamlExplorerHostIslandWindow";
fn bubble_size(r: RECT, screen: RECT) -> bool {
    let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
    let ((w, h), (sw, sh)) = (size(r), size(screen));
    w > 0 && h > 0 && w * 3 < sw && h * 6 < sh
}
fn is_bubble(h: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && bubble_size(r, m.rcMonitor)
    }
}
pub fn hide_bubble(h: isize) {
    let h = hwnd(h);
    unsafe {
        if IsWindowVisible(h).as_bool() && class(h) == ISLAND && is_bubble(h) {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    List,
    Gone(isize, Rect),
    Dropped(isize),
    Foreground,
    Moved,
    Taskbar,
    Banner,
    Bubble(isize),
}

pub static NO_BANNERS: AtomicBool = AtomicBool::new(false);
type Stood = (isize, i32, i32);
static BANNER: Mutex<(Option<Stood>, isize)> = Mutex::new((None, 0));
const BELOW: i32 = 30000;

fn is_banner(h: HWND) -> bool {
    unsafe {
        let (mut r, mut p) = (RECT::default(), 0);
        if class(h) != "Windows.UI.Core.CoreWindow" || GetWindowRect(h, &mut r).is_err() || !banner_wide(r.right - r.left, GetDpiForWindow(h)) {
            return false;
        }
        GetWindowThreadProcessId(h, Some(&mut p));
        process_path(p).is_some_and(|e| file_stem(&e).eq_ignore_ascii_case("ShellExperienceHost"))
    }
}
fn banner_wide(w: i32, dpi: u32) -> bool {
    (w * 96 - 396 * dpi as i32).abs() <= 2 * 96
}
fn put(h: HWND, x: i32, y: i32) {
    let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
}
fn put_away(h: HWND) -> bool {
    let mut r = RECT::default();
    let mut b = BANNER.lock().unwrap();
    if b.1 == id(h) || cloaked(h) || unsafe { GetWindowRect(h, &mut r) }.is_err() || r.top >= BELOW {
        return false;
    }
    put(h, r.left, BELOW);
    b.0.replace((id(h), r.left, r.top)).is_none()
}
pub fn let_banner() -> bool {
    let mut b = BANNER.lock().unwrap();
    let Some((h, x, y)) = b.0.take().filter(|b| !cloaked(hwnd(b.0))) else { return false };
    b.1 = h;
    put(hwnd(h), x, y);
    true
}

pub static FOLLOW: AtomicBool = AtomicBool::new(false);
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static BANNERS: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
    static PLACE: Cell<Option<(isize, Rect)>> = const { Cell::new(None) };
}

pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        let what = match ev {
            EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED if (NO_BANNERS.load(Relaxed) || BANNERS.get().is_some()) && is_banner(h) => return banner(h, ev == EVENT_OBJECT_UNCLOAKED),
            EVENT_SYSTEM_FOREGROUND => {
                follow(h);
                keep(h);
                Change::Foreground
            }
            EVENT_SYSTEM_MOVESIZEEND => Change::Dropped(id(h)),
            EVENT_SYSTEM_MINIMIZESTART => {
                let last = PLACE.take().filter(|p| p.0 == id(h)).map(|p| p.1);
                let Some(seen) = last.or_else(|| place_of(h)) else { return tell(Change::List) };
                Change::Gone(id(h), seen)
            }
            EVENT_OBJECT_LOCATIONCHANGE => {
                keep(h);
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                match class(h).as_str() {
                    "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {}
                    ISLAND if is_bubble(h) => return tell(Change::Bubble(id(h))),
                    _ => return,
                }
                let now = Instant::now();
                if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                SHOWN.set(Some(now));
                crate::taskbar::cover();
                Change::Taskbar
            }
            _ => Change::List,
        };
        tell(what);
    }
    fn tell(what: Change) {
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what)
            }
        });
    }
    fn keep(h: HWND) {
        if unsafe { GetForegroundWindow() == h && !IsIconic(h).as_bool() } {
            PLACE.set(place_of(h).map(|r| (id(h), r)));
        }
    }
    unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj == OBJID_WINDOW.0 && child == 0 && NO_BANNERS.load(Relaxed) && is_banner(h) && put_away(h) {
            tell(Change::Banner);
        }
    }
    fn banner(h: HWND, there: bool) {
        if let Some(old) = BANNERS.take() {
            let _ = unsafe { UnhookWinEvent(old) };
        }
        if !there || !NO_BANNERS.load(Relaxed) {
            *BANNER.lock().unwrap() = (None, 0);
            return;
        }
        let e = EVENT_OBJECT_LOCATIONCHANGE;
        BANNERS.set(Some(unsafe { SetWinEventHook(e, e, None, Some(moved), 0, GetWindowThreadProcessId(h, None), WINEVENT_OUTOFCONTEXT) }));
        if put_away(h) {
            tell(Change::Banner);
        }
    }
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

pub fn describe(exe: &str) -> String {
    says(exe, "FileDescription").unwrap_or_else(|| file_stem(exe))
}
pub fn says(exe: &str, what: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\{what}", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_is_wider_than_the_notification_centre() {
        assert!(banner_wide(693, 168) && !banner_wide(630, 168) && !banner_wide(1, 168));
        assert!(banner_wide(396, 96) && banner_wide(495, 120) && !banner_wide(360, 96));
    }
    #[test]
    fn the_next_screen_goes_round() {
        let at = |id: isize, x: i32| crate::util::Monitor { id, name: String::new(), x, y: 0, w: 1920, h: 1080, scale: 1.0, primary: x == 0, work: Default::default() };
        let all = [at(1, 0), at(2, 1920), at(3, -1920)];
        let to = |from, right| beside(&all, from, right).map(|m| m.id);
        assert_eq!([to(3, true), to(1, true), to(2, true)], [Some(1), Some(2), Some(3)]);
        assert_eq!([to(3, false), to(1, false), to(9, false)], [Some(2), Some(3), None]);
        assert_eq!(beside(&all[..1], 1, true), None, "nowhere to go");
    }
    #[test]
    fn a_window_shows_the_icon_it_was_given() {
        unsafe {
            let w = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("icon"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(icon(id(w)).is_none());
            let i = LoadIconW(None, IDI_WARNING).unwrap();
            SendMessageW(w, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(i.0 as isize)));
            assert!(icon(id(w)).is_some_and(|p| p.w > 0 && p.bgra.iter().any(|b| *b != 0)));
            DestroyWindow(w).unwrap();
            assert!(icon(id(w)).is_none(), "gone");
        }
    }
    #[test]
    fn a_window_left_out_says_why() {
        unsafe {
            let window = |ex| CreateWindowExW(ex, w!("STATIC"), w!("aside"), WS_POPUP | WS_VISIBLE, -9000, -9000, 10, 10, None, None, None, None).unwrap();
            let mark = w!("ITaskList_Deleted");
            let plain = window(WS_EX_NOACTIVATE | WS_EX_APPWINDOW);
            assert_eq!(on_taskbar(plain, || false), Some(None));
            SetPropW(plain, mark, Some(HANDLE(1 as _))).unwrap();
            assert_eq!(on_taskbar(plain, || false), Some(Some(Aside::Asked)));
            RemovePropW(plain, mark).unwrap();
            assert_eq!(on_taskbar(plain, || false), Some(None));
            let glass = window(WS_EX_APPWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT);
            assert_eq!(on_taskbar(glass, || false), Some(Some(Aside::ClickThrough)));
            let tool = window(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
            SetPropW(tool, mark, Some(HANDLE(1 as _))).unwrap();
            assert_eq!(on_taskbar(tool, || false), None, "a helper, and nobody is asked about it");
            RemovePropW(tool, mark).unwrap();
            for w in [plain, glass, tool] {
                DestroyWindow(w).unwrap();
            }
        }
    }
    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen, || false));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen, || false));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen, || false), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen, || false));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen, || false));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen, || false));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen, || false));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen, || false));
    }
    #[test]
    fn a_game_that_keeps_its_frame_is_full_screen_when_windows_says_so() {
        let screen = RECT { left: 0, top: 0, right: 2304, bottom: 1440 };
        let part = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        for (style, zoomed) in [(WS_CAPTION | WS_THICKFRAME, false), (WS_CAPTION | WS_MAXIMIZE, true), (WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true)] {
            assert!(is_fullscreen_window("UnityWndClass", style, zoomed, screen, screen, || true));
            assert!(!is_fullscreen_window("UnityWndClass", style, zoomed, screen, screen, || false));
            assert!(!is_fullscreen_window("UnityWndClass", style, zoomed, part, screen, || true), "a window next to the game");
        }
        assert!(!is_fullscreen_window("WorkerW", WS_POPUP, false, screen, screen, || true), "the desktop");
    }
    #[test]
    fn a_bubble_is_small() {
        let screen = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(bubble_size(RECT { left: 2734, top: 960, right: 3026, bottom: 1037 }, screen));
        assert!(!bubble_size(screen, screen), "Task View");
        assert!(!bubble_size(RECT { left: 2200, top: 300, right: 3500, bottom: 700 }, screen), "Alt+Tab");
        assert!(!bubble_size(RECT::default(), screen));
    }
    #[test]
    fn what_lies_over_the_bar_does_not_move_it() {
        let make = |ex| id(unsafe { CreateWindowExW(ex, w!("STATIC"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None) }.unwrap());
        let bar = make(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
        let (shot, low) = (make(WS_EX_TOPMOST | WS_EX_TOOLWINDOW), make(WS_EX_TOOLWINDOW));
        assert!(lies_over(shot, bar));
        assert!(!lies_over(bar, shot), "the bar would be seen in front of it");
        assert!(!lies_over(low, bar), "not above it by itself");
        for h in [bar, shot, low] {
            let _ = unsafe { DestroyWindow(hwnd(h)) };
        }
    }
    #[test]
    fn one_program_scales_games() {
        assert!(is_scaler(r"C:\SteamLibrary\steamapps\common\Lossless Scaling\LosslessScaling.exe") && is_scaler(r"d:\losslessscaling.exe"));
        for other in [r"C:\Discord\Discord.exe", r"C:\Games\FakeLosslessScaling.exe", ""] {
            assert!(!is_scaler(other), "{other}");
        }
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(overlay_style(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!overlay_style(WS_EX_TOOLWINDOW | WS_EX_TOPMOST), "some players show a film in one");
        assert!(!overlay_style(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_APPWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
    #[test]
    fn shell_overlay_identifies_windows_start_and_excludes_desktop_and_apps() {
        assert!(is_start_host(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\searchhost.exe"));
        assert!(!is_start_host(r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe") && !is_start_host(r"C:\Windows\explorer.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe"));
        assert!(is_shell_overlay("MultitaskingViewFrame", r"C:\Windows\explorer.exe"));
        assert!(is_shell_overlay("XamlExplorerHostIslandWindow", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Progman", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("WorkerW", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("CabinetWClass", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Chrome_WidgetWin_1", r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!is_shell_overlay("GLFW30", r"C:\Program Files\Java\bin\javaw.exe"));
    }
}
