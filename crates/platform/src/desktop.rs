use crate::util::{self, hwnd, id, thread};
use crate::Post;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const OURS: usize = 0x534d_444b;
const PATIENCE: Duration = Duration::from_millis(300);
const ANSWER: Duration = Duration::from_millis(400);
const GLANCE: Duration = Duration::from_millis(10);
const MOST_NAMES: u32 = 1000;

pub struct Click {
    pub x: i32,
    pub y: i32,
    pub paste: bool,
    turn: u32,
}
impl Click {
    pub fn claim(&self) -> bool {
        OPEN.compare_exchange(self.turn, 0, SeqCst, SeqCst).is_ok()
    }
}

#[derive(Clone, Copy)]
enum Press {
    Down(POINT),
    Up,
}

static OPEN: AtomicU32 = AtomicU32::new(0);
static LISTENER: Mutex<Option<u32>> = Mutex::new(None);
thread_local! {
    static TO: RefCell<Option<Sender<Press>>> = const { RefCell::new(None) };
    static HELD: Cell<bool> = const { Cell::new(false) };
}

pub fn start(post: Post<Click>) {
    let mut listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
    if listener.is_some() {
        return;
    }
    let (ready, started) = channel();
    thread("desktop clicks", move || unsafe {
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        let (tx, rx) = channel();
        TO.set(Some(tx));
        let hooked = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0);
        let _ = ready.send(hooked.is_ok().then(|| GetCurrentThreadId()));
        let Ok(hooked) = hooked else { return };
        thread("desktop menu", move || answer(rx, post));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hooked);
        TO.set(None);
    });
    *listener = started.recv().ok().flatten();
}
pub fn stop() {
    if let Some(t) = LISTENER.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = unsafe { PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let what = w.0 as u32;
        if code == HC_ACTION as i32 && matches!(what, WM_RBUTTONDOWN | WM_RBUTTONUP) {
            let m = &*(l.0 as *const MSLLHOOKSTRUCT);
            if m.dwExtraInfo != OURS {
                let send = |p| TO.with_borrow(|t| t.as_ref().is_some_and(|t| t.send(p).is_ok()));
                let taken = if what == WM_RBUTTONUP {
                    HELD.take() && send(Press::Up)
                } else {
                    let ours = !meant_otherwise() && surface(m.pt).is_some() && send(Press::Down(m.pt));
                    HELD.set(ours);
                    ours
                };
                if taken {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
fn meant_otherwise() -> bool {
    unsafe { [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LBUTTON].into_iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) || GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

fn is(h: HWND, class: &str) -> bool {
    let mut b = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize]) == class
}
struct Surface {
    top: HWND,
    icons: bool,
}
fn surface(p: POINT) -> Option<Surface> {
    unsafe {
        let top = WindowFromPoint(p);
        let icons = is(top, "SysListView32");
        let view = if icons { GetParent(top).ok()? } else { top };
        let under = GetParent(view).ok()?;
        (is(view, "SHELLDLL_DefView") && (is(under, "Progman") || is(under, "WorkerW"))).then_some(Surface { top, icons })
    }
}
fn empty(p: POINT) -> bool {
    surface(p).is_some_and(|s| !s.icons || free(s.top, p))
}
fn free(list: HWND, p: POINT) -> bool {
    let since = Instant::now();
    unsafe {
        if SendMessageTimeoutW(list, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, PATIENCE.as_millis() as u32, None).0 == 0 {
            return false;
        }
        let mut found = std::ptr::null_mut();
        if AccessibleObjectFromWindow(list, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut found).is_err() || found.is_null() {
            return false;
        }
        let at = IAccessible::from_raw(found).accHitTest(p.x, p.y);
        at.is_ok_and(|v| v.vt() == VT_I4 && i32::try_from(&v) == Ok(0)) && since.elapsed() < PATIENCE
    }
}

fn answer(rx: Receiver<Press>, post: Post<Click>) {
    while let Ok(p) = rx.recv() {
        let Press::Down(at) = p else { continue };
        if !empty(at) {
            press(&[MOUSEEVENTF_RIGHTDOWN]);
            if rx.recv().is_ok() {
                press(&[MOUSEEVENTF_RIGHTUP]);
            }
            continue;
        }
        if rx.recv().is_err() {
            native(at);
            continue;
        }
        let turn = TURNS.fetch_add(1, SeqCst).wrapping_add(1).max(1);
        OPEN.store(turn, SeqCst);
        post(Click { x: at.x, y: at.y, paste: can_paste(), turn });
        let since = Instant::now();
        while OPEN.load(SeqCst) == turn && since.elapsed() < ANSWER {
            std::thread::sleep(GLANCE);
        }
        if OPEN.compare_exchange(turn, 0, SeqCst, SeqCst).is_ok() {
            native(at);
        }
    }
}
static TURNS: AtomicU32 = AtomicU32::new(0);

fn press(what: &[MOUSE_EVENT_FLAGS]) -> bool {
    let v: Vec<INPUT> = what.iter().map(|f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: *f, dwExtraInfo: OURS, ..Default::default() } } }).collect();
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) == v.len() as u32 }
}
fn native(at: POINT) -> bool {
    let since = Instant::now();
    while surface(at).is_none() && since.elapsed() < ANSWER {
        std::thread::sleep(GLANCE);
    }
    unsafe {
        if surface(at).is_some() && SetCursorPos(at.x, at.y).is_ok() && press(&[MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP]) {
            return true;
        }
        let Some((h, view)) = shell_view().ok().and_then(|(h, _)| Some((h, FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).ok()?))) else { return false };
        util::foreground(h);
        let place = (at.y as u16 as u32) << 16 | at.x as u16 as u32;
        PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(id(view) as usize), LPARAM(place as i32 as isize)).is_ok()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum IconView {
    Large,
    Medium,
    Small,
}
#[derive(Clone, Copy, Debug)]
pub enum IconSort {
    Name,
    Size,
    Kind,
    Date,
}
#[derive(Clone, Debug)]
pub enum Do {
    Refresh,
    Folder(String),
    Paste,
    Terminal,
    View(IconView),
    Sort(IconSort),
    More(i32, i32),
}
pub fn perform(d: Do, done: impl FnOnce(bool) + Send + 'static) {
    if matches!(d, Do::Paste) {
        std::thread::spawn(move || unsafe {
            let ok = OleInitialize(None).is_ok() && {
                let ok = paste().is_ok();
                OleUninitialize();
                ok
            };
            done(ok);
        });
        return;
    }
    thread("desktop", move || {
        done(match d {
            Do::More(x, y) => native(POINT { x, y }),
            Do::Terminal => terminal(),
            Do::Folder(name) => folder(&name).is_ok(),
            Do::Refresh => shell_view().and_then(|(_, v)| unsafe { v.cast::<IShellView>()?.Refresh() }).is_ok(),
            Do::View(v) => show(v).is_ok(),
            Do::Sort(s) => sort(s).is_ok(),
            Do::Paste => false,
        })
    });
}

fn shell_view() -> Result<(HWND, IFolderView2)> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut h = 0;
        let found = all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = found.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        Ok((hwnd(h as isize), browser.QueryActiveShellView()?.cast()?))
    }
}
fn show(v: IconView) -> Result<()> {
    let (mode, size) = match v {
        IconView::Large => (FVM_ICON, 96),
        IconView::Medium => (FVM_ICON, 48),
        IconView::Small => (FVM_SMALLICON, 16),
    };
    unsafe { shell_view()?.1.SetViewModeAndIconSize(mode, size) }
}
fn sort(s: IconSort) -> Result<()> {
    let (propkey, direction) = match s {
        IconSort::Name => (PKEY_ItemNameDisplay, SORT_ASCENDING),
        IconSort::Size => (PKEY_Size, SORT_DESCENDING),
        IconSort::Kind => (PKEY_ItemTypeText, SORT_ASCENDING),
        IconSort::Date => (PKEY_DateModified, SORT_DESCENDING),
    };
    unsafe { shell_view()?.1.SetSortColumns(&[SORTCOLUMN { propkey, direction }]) }
}

fn place() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s?.into())
    }
}
fn terminal() -> bool {
    let Ok(dir) = place() else { return false };
    let dir = dir.to_string_lossy();
    util::run("wt.exe", &format!("-d \"{dir}\""), false) || util::run("powershell.exe", &format!("-NoExit -Command \"Set-Location -LiteralPath '{}'\"", dir.replace('\'', "''")), false)
}
fn make(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    for n in 1..MOST_NAMES {
        let to = dir.join(if n == 1 { name.to_string() } else { format!("{name} ({n})") });
        match std::fs::create_dir(&to) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            r => return r.map(|()| to),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}
fn folder(name: &str) -> Result<()> {
    let to = HSTRING::from(make(&place()?, name).map_err(|_| Error::from(E_FAIL))?.as_path());
    unsafe {
        SHChangeNotify(SHCNE_MKDIR, SHCNF_PATHW | SHCNF_FLUSH, Some(to.as_ptr() as _), None);
        let rename = || -> Result<()> {
            let (h, view) = shell_view()?;
            util::foreground(h);
            let view: IShellView = view.cast()?;
            let mut item: *mut ITEMIDLIST = std::ptr::null_mut();
            SHParseDisplayName(&to, None, &mut item, 0, None)?;
            let how = (SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0 | SVSI_EDIT.0) as u32;
            let since = Instant::now();
            let mut r = view.SelectItem(ILFindLastID(item), how);
            while r.is_err() && since.elapsed() < ANSWER {
                std::thread::sleep(GLANCE);
                r = view.SelectItem(ILFindLastID(item), how);
            }
            CoTaskMemFree(Some(item as _));
            r
        };
        let _ = rename();
    }
    Ok(())
}

fn can_paste() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() }
}
fn moves(from: &IDataObject) -> bool {
    unsafe {
        let format = RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16;
        let want = FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let Ok(mut m) = from.GetData(&want) else { return false };
        let p = GlobalLock(m.u.hGlobal) as *const u32;
        let effect = if p.is_null() { 0 } else { p.read_unaligned() };
        let _ = GlobalUnlock(m.u.hGlobal);
        ReleaseStgMedium(&mut m);
        effect & DROPEFFECT_MOVE.0 != 0
    }
}
fn paste() -> Result<()> {
    unsafe {
        let from = OleGetClipboard()?;
        let to: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(place()?.as_path()), None)?;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        let cut = moves(&from);
        op.SetOperationFlags(if cut { FOF_ALLOWUNDO } else { FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION })?;
        if cut {
            op.MoveItems(&from, &to)?;
        } else {
            op.CopyItems(&from, &to)?;
        }
        op.PerformOperations()?;
        if cut && !op.GetAnyOperationsAborted()?.as_bool() {
            OleSetClipboard(None)?;
        }
        Ok(())
    }
}

pub fn probe() -> String {
    let list = shell_view().ok().and_then(|(h, _)| unsafe {
        let view = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).ok()?;
        FindWindowExW(Some(view), None, w!("SysListView32"), None).ok()
    });
    let Some(list) = list else { return "no icons on the desktop".into() };
    let since = Instant::now();
    let spots: Vec<bool> = (0..12).flat_map(|y| (0..12).map(move |x| POINT { x: 40 + x * 150, y: 40 + y * 85 })).map(|p| free(list, p)).collect();
    let took = since.elapsed() / spots.len() as u32;
    let rows: Vec<String> = spots.chunks(12).map(|r| r.iter().map(|f| if *f { '.' } else { '#' }).collect()).collect();
    format!("{took:?} for each spot, # is an icon\n{}", rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_new_folder_never_takes_a_name_that_is_there() {
        let dir = std::env::temp_dir().join(format!("smooth-desktop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let names: Vec<_> = (0..3).map(|_| make(&dir, "New folder").unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(names, ["New folder", "New folder (2)", "New folder (3)"]);
        assert!(make(&dir.join("gone"), "New folder").is_err());
    }
    #[test]
    fn only_one_side_answers_a_click() {
        let c = Click { x: 0, y: 0, paste: false, turn: 7 };
        OPEN.store(7, SeqCst);
        assert!(c.claim());
        assert!(!c.claim());
        OPEN.store(8, SeqCst);
        assert!(!c.claim());
        OPEN.store(0, SeqCst);
    }
}
