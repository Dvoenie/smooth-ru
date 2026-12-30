use crate::image::Pixels;
use crate::util::Monitor;
use crate::wins;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("SmoothBackdrop");
const SPLIT: u32 = 0x052C;

thread_local! {
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    static DARK: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_WTSSESSION_CHANGE => match w.0 as u32 {
                WTS_SESSION_LOCK => LOCKED.set(true),
                WTS_SESSION_UNLOCK => LOCKED.set(false),
                _ => {}
            },
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => {
                let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                    DARK.set(s.Data[0] == 0);
                }
            }
            WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
            WM_ERASEBKGND => return LRESULT(1),
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

pub fn begin() -> Result<()> {
    unsafe {
        let me = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: CLASS, ..Default::default() });
        let ear = CreateWindowExW(Default::default(), CLASS, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None)?;
        let _ = RegisterPowerSettingNotification(ear.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let _ = WTSRegisterSessionNotification(ear, NOTIFY_FOR_THIS_SESSION);
        Ok(())
    }
}
pub fn unseen() -> bool {
    LOCKED.get() || DARK.get()
}

struct Seat {
    parent: HWND,
    icons: Option<HWND>,
}
fn seat() -> Option<Seat> {
    unsafe {
        let top = FindWindowW(w!("Progman"), None).ok()?;
        let raised = WINDOW_EX_STYLE(GetWindowLongW(top, GWL_EXSTYLE) as u32).contains(WS_EX_NOREDIRECTIONBITMAP);
        let inside = |class: PCWSTR| FindWindowExW(Some(top), None, class, None).ok();
        if !raised || inside(w!("WorkerW")).is_none() {
            SendMessageTimeoutW(top, SPLIT, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
        }
        if raised {
            return Some(Seat { parent: top, icons: Some(inside(w!("SHELLDLL_DefView"))?) });
        }
        let mut last = None;
        while let Ok(h) = FindWindowExW(None, last, w!("WorkerW"), None) {
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                return Some(Seat { parent: FindWindowExW(None, Some(h), w!("WorkerW"), None).ok()?, icons: None });
            }
            last = Some(h);
        }
        None
    }
}

pub struct Pane {
    hwnd: HWND,
    pub w: u32,
    pub h: u32,
}
impl Pane {
    pub fn new(m: &Monitor) -> Option<Pane> {
        unsafe {
            let seat = seat()?;
            let mut r = RECT::default();
            GetWindowRect(seat.parent, &mut r).ok()?;
            let me = GetModuleHandleW(None).ok()?;
            let ex = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
            let h = CreateWindowExW(ex, CLASS, None, WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS, m.x - r.left, m.y - r.top, m.w, m.h, Some(seat.parent), None, Some(me.into()), None).ok()?;
            let pane = Pane { hwnd: h, w: m.w as u32, h: m.h as u32 };
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA).ok()?;
            SetWindowPos(h, seat.icons.or(Some(HWND_TOP)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).ok()?;
            Some(pane)
        }
    }
    pub fn id(&self) -> isize {
        self.hwnd.0 as isize
    }
    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(self.hwnd)).as_bool() }
    }
    pub fn reveal(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
    pub fn hang(&self, p: &Pixels) -> Result<()> {
        unsafe {
            SetLayeredWindowAttributes(self.hwnd, COLORREF(0), 0, LWA_ALPHA)?;
            self.reveal();
            let about = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let dc = GetDC(Some(self.hwnd));
            let lines = SetDIBitsToDevice(dc, 0, 0, p.w, p.h, 0, 0, 0, p.h, p.bgra.as_ptr() as _, &about, DIB_RGB_COLORS);
            ReleaseDC(Some(self.hwnd), dc);
            if lines == 0 {
                return Err(E_FAIL.into());
            }
            SetLayeredWindowAttributes(self.hwnd, COLORREF(0), 255, LWA_ALPHA)
        }
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn taken() -> bool {
    unsafe extern "system" fn look(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let (shell, found) = &mut *(l.0 as *mut (u32, bool));
            let (mut pid, mut r) = (0, RECT::default());
            GetWindowThreadProcessId(h, Some(&mut pid));
            let big = GetWindowRect(h, &mut r).is_ok() && r.right - r.left >= 400 && r.bottom - r.top >= 300;
            *found = pid != *shell && pid != GetCurrentProcessId() && big && IsWindowVisible(h).as_bool() && wins::class(h) != "SmoothBackdrop";
            (!*found).into()
        }
    }
    unsafe {
        let Ok(top) = FindWindowW(w!("Progman"), None) else { return false };
        let mut state = (0u32, false);
        GetWindowThreadProcessId(top, Some(&mut state.0));
        let mut at = Some(top);
        while let Some(h) = at.filter(|_| !state.1) {
            let _ = EnumChildWindows(Some(h), Some(look), LPARAM(&mut state as *mut _ as isize));
            at = FindWindowExW(None, at.filter(|h| *h != top), w!("WorkerW"), None).ok();
        }
        state.1
    }
}

const ACROSS: usize = 32;
const DOWN: usize = 18;
const GAPS: usize = ACROSS * DOWN / 25;

pub fn seen(screens: &[Monitor]) -> Vec<bool> {
    let mut open: Vec<Vec<(i32, i32)>> = screens
        .iter()
        .map(|m| {
            let k = m.work;
            (0..ACROSS * DOWN).map(|i| ((k.x + k.w * ((i % ACROSS) as f32 + 0.5) / ACROSS as f32) as i32, (k.y + k.h * ((i / ACROSS) as f32 + 0.5) / DOWN as f32) as i32)).collect()
        })
        .collect();
    for r in wins::solid() {
        open.iter_mut().for_each(|o| o.retain(|(x, y)| *x < r.left || *x >= r.right || *y < r.top || *y >= r.bottom));
        if open.iter().all(|o| o.len() <= GAPS) {
            break;
        }
    }
    open.iter().map(|o| o.len() > GAPS).collect()
}

pub fn hertz() -> u32 {
    crate::util::monitors().iter().filter_map(|m| crate::scroll::refresh_rate(HMONITOR(m.id as _))).max().unwrap_or(60)
}

pub fn busy() -> bool {
    wins::game_running() || wins::fullscreen(unsafe { GetForegroundWindow() }.0 as isize).is_some()
}
