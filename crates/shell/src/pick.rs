use crate::jobs::{Link, Msg};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use std::sync::atomic::{AtomicI64, AtomicU8, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn shown(kind: &GUID, only: Option<(&str, PCWSTR)>, suggest: PCWSTR, more: FILEOPENDIALOGOPTIONS, title: Option<&str>) -> Option<IFileDialog> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileDialog = CoCreateInstance(kind, None, CLSCTX_ALL).ok()?;
        if let Some((name, pattern)) = only {
            let name = HSTRING::from(name);
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: pattern }]).ok()?;
        }
        if !suggest.is_null() {
            d.SetFileName(suggest).ok()?;
            d.SetDefaultExtension(w!("toml")).ok()?;
        }
        d.SetOptions(d.GetOptions().ok()? | more).ok()?;
        if let Some(title) = title {
            d.SetTitle(&HSTRING::from(title)).ok()?;
        }
        d.Show(None).ok()?;
        Some(d)
    }
}
fn path(i: IShellItem) -> Option<String> {
    unsafe { i.GetDisplayName(SIGDN_FILESYSPATH) }.ok().map(smooth_platform::util::take)
}
fn ask(kind: &GUID, only: Option<(&str, PCWSTR)>, suggest: PCWSTR) -> Option<String> {
    path(unsafe { shown(kind, only, suggest, Default::default(), None)?.GetResult() }.ok()?)
}
pub fn folder() -> Option<String> {
    path(unsafe { shown(&FileOpenDialog, None, PCWSTR::null(), FOS_PICKFOLDERS, None)?.GetResult() }.ok()?)
}
pub fn files() -> Vec<String> {
    let all = || unsafe { shown(&FileOpenDialog, None, PCWSTR::null(), FOS_ALLOWMULTISELECT, None)?.cast::<IFileOpenDialog>().ok()?.GetResults().ok() };
    let Some(all) = all() else { return vec![] };
    (0..unsafe { all.GetCount() }.unwrap_or(0)).filter_map(|i| path(unsafe { all.GetItemAt(i) }.ok()?)).collect()
}
pub fn batch(run: bool) -> Option<String> {
    let title = if run { tr("Choose and run a Zapret .bat file") } else { tr("Choose a Zapret .bat file") };
    path(unsafe { shown(&FileOpenDialog, Some((tr("Batch files (*.bat)"), w!("*.bat"))), PCWSTR::null(), FOS_FILEMUSTEXIST, Some(title))?.GetResult() }.ok()?)
}
pub fn picture() -> Option<String> {
    ask(&FileOpenDialog, Some((tr("Picture"), w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp"))), PCWSTR::null())
}
pub fn any() -> Option<String> {
    ask(&FileOpenDialog, None, PCWSTR::null())
}
pub fn program() -> Option<String> {
    ask(&FileOpenDialog, Some((tr("Programs"), w!("*.exe"))), PCWSTR::null())
}
pub fn settings(save: bool) -> Option<String> {
    let (kind, suggest) = if save { (&FileSaveDialog, w!("Smooth.toml")) } else { (&FileOpenDialog, PCWSTR::null()) };
    ask(kind, Some((tr("Settings"), w!("*.toml"))), suggest)
}

static AT: AtomicI64 = AtomicI64::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const LOOKING: u8 = 1;
const TAKEN: u8 = 2;
const DROPPED: u8 = 3;

fn under(x: i32, y: i32) -> Color {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        smooth_core::color::rgb((c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff))
    }
}
fn finish(state: u8) -> LRESULT {
    STATE.store(state, SeqCst);
    unsafe { PostQuitMessage(0) };
    LRESULT(1)
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && STATE.load(SeqCst) == LOOKING {
            let p = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            AT.store((p.x as i64) << 32 | p.y as u32 as i64, SeqCst);
            match w.0 as u32 {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(1),
                WM_LBUTTONUP => return finish(TAKEN),
                WM_RBUTTONUP => return finish(DROPPED),
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode == VK_ESCAPE.0 as u32 {
            return finish(DROPPED);
        }
        CallNextHookEx(None, code, w, l)
    }
}

pub fn colour(link: &Link) {
    if STATE.compare_exchange(IDLE, LOOKING, SeqCst, SeqCst).is_err() {
        return;
    }
    let (x, y) = smooth_platform::util::cursor();
    AT.store((x as i64) << 32 | y as u32 as i64, SeqCst);
    smooth_platform::util::thread("colour hook", || unsafe {
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), None, 0)];
        if hooks.iter().all(|h| h.is_ok()) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        } else {
            STATE.store(DROPPED, SeqCst);
        }
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let link = link.clone();
    smooth_platform::util::thread("colour", move || {
        let mut last = None;
        loop {
            let state = STATE.load(SeqCst);
            let at = AT.load(SeqCst);
            let (x, y) = ((at >> 32) as i32, at as i32);
            if state == DROPPED {
                link.send(Msg::Picked(None));
                break;
            }
            let now = (under(x, y), x, y, state == TAKEN);
            if last != Some(now) {
                last = Some(now);
                link.send(Msg::Picked(last));
            }
            if state == TAKEN {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        STATE.store(IDLE, SeqCst);
    });
}
