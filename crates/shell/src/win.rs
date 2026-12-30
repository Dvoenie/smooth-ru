use smooth_core::mcp::{Change, LARGEST};
use smooth_platform::util::{data_dir, hwnd, id};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemServices::{GUID_ACTIVE_POWERSCHEME, GUID_CONSOLE_DISPLAY_STATE, GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS, GUID_POWER_SAVING_STATUS};
use windows::Win32::System::Threading::{GetCurrentThreadId, GetCurrentThreadStackLimits};
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::GetPointerType;
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMDT_TOUCHPAD, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::Shell::{FrameworkInputPane, IFrameworkInputPane, IFrameworkInputPaneHandler, IFrameworkInputPaneHandler_Impl};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    Move,
    Up,
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ime {
    Preedit(String, usize),
    Commit(String),
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Move(isize, i32, i32),
    Leave(isize),
    Guest(Option<(i32, i32)>),
    Press(isize, Button, i32, i32),
    Release(isize, Button, i32, i32),
    Lost,
    Wheel(isize, Wheel, i32, i32),
    Touch(isize, Touch, i32, i32),
    Keyboard(isize, Option<(i32, i32, i32, i32)>),
    Key(u16),
    Char(char),
    Ime(Ime),
    Active(isize, bool),
    Shell(u32, isize),
    Clipboard,
    Settings(u32),
    Display,
    Plugged,
    Resumed,
    Visible(bool),
    Power,
    Plan,
    Saver(u8, bool),
    Brightness(u8),
    Explorer,
    Strip,
    Ending,
    Call(Call),
    Todo(Change),
    Drag(isize, crate::drop::Load, Option<(i32, i32)>),
    Drop(isize, crate::drop::Load, (i32, i32), Vec<String>, Vec<Vec<u8>>, Option<String>),
    Ask(isize, usize, crate::uia::Ask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Show = 1,
    Quit = 2,
    Wallpaper = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub delta: i32,
    pub fine: bool,
}
impl Wheel {
    fn new(delta: i32) -> Self {
        let mut from = INPUT_MESSAGE_SOURCE::default();
        let touchpad = unsafe { GetCurrentInputMessageSource(&mut from).is_ok() } && from.deviceType == IMDT_TOUCHPAD;
        Self { delta, fine: touchpad || delta % WHEEL_DELTA as i32 != 0 }
    }
    pub fn distance(self, lines: u32, h: f32) -> f32 {
        -(self.delta as f32) / WHEEL_DELTA as f32 * (lines as f32 * LINE).min(h)
    }
}
const LINE: f32 = 92.0 / 3.0;
pub fn wheel_lines() -> u32 {
    LINES.get().unwrap_or_else(|| {
        let mut n = 3u32;
        unsafe {
            let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut n as *mut _ as _), Default::default());
        }
        LINES.set(Some(n));
        n
    })
}

thread_local! {
    static LINES: Cell<Option<u32>> = const { Cell::new(None) };
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static TEXT_CURSOR: Cell<bool> = const { Cell::new(false) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static CALLED: Cell<bool> = const { Cell::new(false) };
    static GUEST: Cell<bool> = const { Cell::new(false) };
    static WATCHED: Cell<isize> = const { Cell::new(0) };
    static PLACING: Cell<bool> = const { Cell::new(false) };
    static IDS: Cell<[u32; 3]> = const { Cell::new([0; 3]) };
    static PANE: RefCell<Option<(IFrameworkInputPane, u32)>> = const { RefCell::new(None) };
}

pub const WAKE: u32 = WM_APP + 1;
pub const STRIP: u32 = WM_APP + 2;
const TODO: usize = 0x546f_446f;
const ANSWER_MS: u32 = 1000;

fn queue(q: &mut VecDeque<Ev>, e: Ev) {
    match (&e, q.back_mut()) {
        (Ev::Move(a, ..), Some(Ev::Move(b, ..))) | (Ev::Touch(a, Touch::Move, ..), Some(Ev::Touch(b, Touch::Move, ..))) if a == b => {
            q.pop_back();
        }
        (Ev::Wheel(a, new, x, y), Some(Ev::Wheel(b, was, u, v))) if (a, x, y) == (b, u, v) && was.delta.signum() == new.delta.signum() => {
            *was = Wheel { delta: was.delta + new.delta, fine: was.fine || new.fine };
            return;
        }
        _ => {}
    }
    q.push_back(e);
}
pub fn push(e: Ev) {
    QUEUE.with_borrow_mut(|q| queue(q, e));
    if !CALLED.replace(true) {
        unsafe {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}
pub fn next() -> Option<Ev> {
    let e = QUEUE.with_borrow_mut(|q| q.pop_front());
    if e.is_none() {
        CALLED.set(false);
    }
    e
}
fn finger(w: WPARAM) -> bool {
    let mut t = POINTER_INPUT_TYPE::default();
    unsafe { GetPointerType((w.0 & 0xffff) as u32, &mut t).is_ok() && t == PT_TOUCH }
}
pub fn text_cursor(on: bool) {
    if TEXT_CURSOR.replace(on) != on {
        unsafe {
            if let Ok(c) = LoadCursorW(None, if on { IDC_IBEAM } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
        }
    }
}

fn apart(said: (i32, i32), real: (i32, i32)) -> bool {
    (said.0 - real.0).abs().max((said.1 - real.1).abs()) > 4
}
fn from_a_device() -> bool {
    use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_UNAVAILABLE, INPUT_MESSAGE_SOURCE};
    let mut s = INPUT_MESSAGE_SOURCE::default();
    unsafe { GetCurrentInputMessageSource(&mut s) }.is_err() || s.originId != IMO_UNAVAILABLE
}
unsafe fn whose(h: HWND, x: i32, y: i32) {
    let mut p = POINT { x, y };
    let _ = unsafe { ClientToScreen(h, &mut p) };
    let guest = !from_a_device() && apart((p.x, p.y), smooth_platform::util::cursor());
    if GUEST.replace(guest) || guest {
        push(Ev::Guest(guest.then_some((p.x, p.y))));
    }
}
pub fn guest_left() {
    GUEST.set(false);
}

fn call_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("SmoothShellCall")) }
}

unsafe fn told(l: LPARAM) -> Option<Change> {
    unsafe {
        let c = (l.0 as *const COPYDATASTRUCT).as_ref()?;
        let size = c.cbData as usize;
        if c.dwData != TODO || c.lpData.is_null() || size > LARGEST {
            return None;
        }
        Change::unpack(std::slice::from_raw_parts(c.lpData as *const u8, size), &data_dir().to_string_lossy())
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let me = id(h);
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        let screen = |x: i32, y: i32| {
            let mut p = POINT { x, y };
            let _ = ClientToScreen(h, &mut p);
            (p.x, p.y)
        };
        let [shell, explorer, call] = IDS.get();
        if matches!(m, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) {
            whose(h, x, y);
        }
        match m {
            WM_MOUSEMOVE => {
                let_click_take_front(h);
                if WATCHED.replace(me) != me {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let (sx, sy) = screen(x, y);
                push(Ev::Move(me, sx, sy));
            }
            0x02A3 => {
                WATCHED.set(0);
                push(Ev::Leave(me));
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Left, sx, sy));
            }
            WM_RBUTTONDOWN => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Right, sx, sy));
            }
            WM_MBUTTONDOWN => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Middle, sx, sy));
            }
            WM_LBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Left, sx, sy));
            }
            WM_RBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Right, sx, sy));
            }
            WM_MBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Middle, sx, sy));
            }
            WM_CAPTURECHANGED => push(Ev::Lost),
            WM_MOUSEWHEEL => {
                push(Ev::Wheel(me, Wheel::new((w.0 >> 16) as i16 as i32), x, y));
            }
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, if TEXT_CURSOR.get() { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_MOUSEACTIVATE => return LRESULT(if takes_front(h) { MA_ACTIVATE } else { MA_NOACTIVATE } as isize),
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP if finger(w) => {
                let flags = (w.0 >> 16) as u32;
                if flags & POINTER_MESSAGE_FLAG_PRIMARY != 0 {
                    let what = match m {
                        _ if flags & POINTER_MESSAGE_FLAG_CANCELED != 0 => Touch::Lost,
                        WM_POINTERDOWN => Touch::Down,
                        WM_POINTERUP => Touch::Up,
                        _ => Touch::Move,
                    };
                    push(Ev::Touch(me, what, x, y));
                }
            }
            WM_POINTERCAPTURECHANGED if finger(w) => push(Ev::Touch(me, Touch::Lost, 0, 0)),
            WM_POINTERACTIVATE => return LRESULT(PA_NOACTIVATE as isize),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if w.0 as u16 != VK_PROCESSKEY.0 {
                    push(Ev::Key(w.0 as u16));
                }
                if m == WM_KEYDOWN {
                    return LRESULT(0);
                }
            }
            WM_WINDOWPOSCHANGING if !PLACING.get() => {
                (*(l.0 as *mut WINDOWPOS)).flags |= SWP_NOMOVE | SWP_NOSIZE;
            }
            WM_SYSCOMMAND | WM_CLOSE => return LRESULT(0),
            WM_IME_SETCONTEXT => {
                let flags = l.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize);
                return DefWindowProcW(h, m, w, LPARAM(flags));
            }
            WM_IME_STARTCOMPOSITION => {}
            WM_IME_COMPOSITION => {
                let flags = l.0 as u32;
                let c = ImmGetContext(h);
                if !c.is_invalid() {
                    if flags & GCS_RESULTSTR.0 != 0 {
                        if let Some(s) = ime_string(c, GCS_RESULTSTR) {
                            push(Ev::Ime(Ime::Commit(s)));
                        }
                    }
                    if flags & GCS_COMPSTR.0 != 0 {
                        if let Some(s) = ime_string(c, GCS_COMPSTR) {
                            let cur = ime_cursor(c, &s);
                            push(Ev::Ime(Ime::Preedit(s, cur)));
                        }
                    } else if flags == 0 {
                        push(Ev::Ime(Ime::Preedit(String::new(), 0)));
                    }
                    let _ = ImmReleaseContext(h, c);
                }
            }
            WM_IME_ENDCOMPOSITION => push(Ev::Ime(Ime::End)),
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) {
                    HIGH.set(u);
                } else {
                    let pair = [HIGH.take(), u];
                    let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
                    if let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() {
                        push(Ev::Char(c));
                    }
                }
            }
            WM_ACTIVATE => {
                push(Ev::Active(me, w.0 & 0xffff != WA_INACTIVE as usize));
                return DefWindowProcW(h, m, w, l);
            }
            WM_CLIPBOARDUPDATE => push(Ev::Clipboard),
            WM_SETTINGCHANGE => {
                LINES.set(None);
                push(Ev::Settings(w.0 as u32));
            }
            WM_SYSCOLORCHANGE => push(Ev::Settings(0)),
            WM_DISPLAYCHANGE | WM_DPICHANGED => push(Ev::Display),
            WM_DEVICECHANGE if matches!(w.0 as u32, DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE) => push(Ev::Plugged),
            WM_POWERBROADCAST => match w.0 as u32 {
                PBT_APMRESUMEAUTOMATIC => push(Ev::Resumed),
                PBT_POWERSETTINGCHANGE => {
                    let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                    if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                        push(Ev::Visible(s.Data[0] != 0));
                    } else if s.PowerSetting == GUID_ACTIVE_POWERSCHEME {
                        push(Ev::Plan);
                    } else if s.PowerSetting == GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS {
                        push(Ev::Brightness(s.Data[0]));
                    } else if s.PowerSetting == GUID_POWER_SAVING_STATUS {
                        push(Ev::Saver(1, s.Data[0] != 0));
                    } else if s.PowerSetting == ENERGY_SAVER {
                        push(Ev::Saver(2, s.Data[0] != 0));
                    }
                }
                _ => push(Ev::Power),
            },
            WM_WTSSESSION_CHANGE => match w.0 as u32 {
                WTS_SESSION_LOCK => push(Ev::Visible(false)),
                WTS_SESSION_UNLOCK => push(Ev::Visible(true)),
                _ => {}
            },
            WM_QUERYENDSESSION => {
                push(Ev::Ending);
                return LRESULT(1);
            }
            WM_ENDSESSION if w.0 != 0 => crate::guard::give_back(std::time::Duration::from_secs(2)),
            WM_GETOBJECT => {
                if let Some(r) = crate::uia::answer(h, w, l) {
                    return r;
                }
                return DefWindowProcW(h, m, w, l);
            }
            WM_COPYDATA => {
                let Some(c) = told(l) else { return LRESULT(0) };
                push(Ev::Todo(c));
                return LRESULT(1);
            }
            STRIP if w.0 == 1 => push(Ev::Strip),
            STRIP => push(Ev::Shell(4, 0)),
            _ if m == shell && shell != 0 => push(Ev::Shell(w.0 as u32, l.0)),
            _ if m == explorer && explorer != 0 => push(Ev::Explorer),
            _ if m == call && call != 0 => push(Ev::Call([Call::Quit, Call::Wallpaper].into_iter().find(|c| *c as usize == w.0).unwrap_or(Call::Show))),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

pub const CLASS: PCWSTR = w!("SmoothShell");
const HOST: PCWSTR = w!("SmoothShellHost");
const NOT_FULL_SCREEN: PCWSTR = w!("NonRudeHWND");
const ENERGY_SAVER: GUID = GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);

pub fn register() -> Result<()> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        IDS.set([RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated")), call_message()]);
        for name in [CLASS, HOST] {
            let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
            if RegisterClassW(&wc) == 0 {
                return Err(Error::from_thread());
            }
        }
        Ok(())
    }
}

fn home() -> HSTRING {
    smooth_platform::util::data_dir().as_os_str().into()
}
static ICONS: Mutex<Vec<(isize, [i16; 4])>> = Mutex::new(vec![]);
pub fn aim(at: Vec<(isize, [i16; 4])>) {
    *ICONS.lock().unwrap_or_else(|e| e.into_inner()) = at;
}
#[repr(C)]
struct MinRect {
    window: isize,
    rect: [i16; 4],
}
fn answer(q: &mut MinRect) -> bool {
    let all = ICONS.lock().unwrap_or_else(|e| e.into_inner());
    let icon = all.iter().find(|i| i.0 == q.window);
    icon.map(|i| q.rect = i.1).is_some()
}

static HEARS: AtomicIsize = AtomicIsize::new(0);
unsafe extern "system" fn listener(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_CLOSE {
            return LRESULT(0);
        }
        if m != IDS.get()[0] || m == 0 {
            return DefWindowProcW(h, m, w, l);
        }
        let asks = w.0 == HSHELL_GETMINRECT as usize;
        let _ = PostMessageW(Some(hwnd(HEARS.load(Ordering::Relaxed))), m, w, if asks { LPARAM(0) } else { l });
        if !asks || InSendMessageEx(None) != ISMEX_SEND {
            return LRESULT(0);
        }
        let (mut low, mut high) = (0, 0);
        GetCurrentThreadStackLimits(&mut low, &mut high);
        let (q, here) = (l.0 as *mut MinRect, std::ptr::addr_of!(l) as usize);
        let ours = q.is_aligned() && q.addr() > here.max(low) && q.addr() <= high - size_of::<MinRect>();
        LRESULT((ours && answer(&mut *q)) as isize)
    }
}
fn listen(host: isize) -> bool {
    HEARS.store(host, Ordering::Relaxed);
    let ids = IDS.get();
    let (ready, wait) = std::sync::mpsc::sync_channel(0);
    smooth_platform::util::thread("shell hook", move || unsafe {
        IDS.set(ids);
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let name = w!("SmoothShellHook");
        let wc = WNDCLASSW { lpfnWndProc: Some(listener), hInstance: hi.into(), lpszClassName: name, ..Default::default() };
        RegisterClassW(&wc);
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        let _ = ChangeWindowMessageFilterEx(h, ids[0], MSGFLT_ALLOW, None);
        if RegisterShellHookWindow(h).as_bool() && ready.send(()).is_ok() {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        }
        let _ = DestroyWindow(h);
    });
    wait.recv_timeout(std::time::Duration::from_secs(2)).is_ok()
}

pub fn host() -> Result<isize> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, HOST, &home(), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)?;
        if !listen(id(h)) {
            let _ = RegisterShellHookWindow(h);
        }
        for what in [GUID_CONSOLE_DISPLAY_STATE, GUID_ACTIVE_POWERSCHEME, GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS, GUID_POWER_SAVING_STATUS, ENERGY_SAVER] {
            let _ = RegisterPowerSettingNotification(h.into(), &what, DEVICE_NOTIFY_WINDOW_HANDLE);
        }
        let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
        for m in IDS.get() {
            let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
        }
        smooth_platform::clipboard::watch(id(h));
        Ok(id(h))
    }
}

pub fn pair(x: i32, y: i32, w: i32, h: i32) -> Result<(isize, isize)> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let common = WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let show = CreateWindowExW(common | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED, CLASS, w!(""), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None)?;
        if !smooth_platform::util::see_behind(id(show)) {
            let _ = SetLayeredWindowAttributes(show, COLORREF(0), 255, LWA_ALPHA);
        }
        let _ = ChangeWindowMessageFilterEx(show, STRIP, MSGFLT_ALLOW, None);
        let input = CreateWindowExW(common, CLASS, &HSTRING::from(smooth_core::APP), WS_POPUP, x, y, 1, 1, None, None, Some(hi.into()), None).inspect_err(|_| destroy(id(show)))?;
        SetWindowRgn(input, Some(CreateRectRgn(0, 0, 0, 0)), false);
        for h in [show, input] {
            let on = BOOL(1);
            use windows::Win32::Graphics::Dwm::*;
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            let _ = SetPropW(h, NOT_FULL_SCREEN, Some(HANDLE(1 as _)));
        }
        Ok((id(show), id(input)))
    }
}
fn takes_front(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 == 0 }
}
fn let_click_take_front(h: HWND) {
    let wanted = smooth_platform::wins::front_is_locked();
    if wanted != takes_front(h) {
        unsafe { SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) ^ WS_EX_NOACTIVATE.0 as i32) };
    }
}
pub fn place(h: isize, x: i32, y: i32, w: i32, h_px: i32) {
    PLACING.set(true);
    unsafe {
        let _ = SetWindowPos(hwnd(h), None, x, y, w, h_px, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOOWNERZORDER);
    }
    PLACING.set(false);
}
pub fn region(input: isize, origin: (i32, i32), boxes: &[(i32, i32, i32, i32, i32)]) {
    let (ox, oy) = origin;
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for (l, t, r, b, q) in boxes {
            let one = CreateRoundRectRgn(*l - ox, *t - oy, *r - ox + 1, *b - oy + 1, *q * 2, *q * 2);
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        SetWindowRgn(hwnd(input), Some(all), false);
    }
}
pub fn visible(h: isize, on: bool) {
    unsafe {
        let _ = ShowWindow(hwnd(h), if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}
pub fn raise(h: isize) {
    unsafe {
        let top = |w: &HWND| IsWindowVisible(*w).as_bool() && GetWindowLongW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        let after = FindWindowW(w!("SysDragImage"), None).ok().filter(top).unwrap_or(HWND_TOPMOST);
        let _ = SetWindowPos(hwnd(h), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}
pub fn below(h: isize, other: isize) {
    let to = |after| unsafe { SetWindowPos(hwnd(h), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
    let _ = to(HWND_NOTOPMOST);
    if unsafe { GetWindowLongW(hwnd(other), GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 == 0 {
        let _ = to(hwnd(other));
    }
}
pub fn destroy(h: isize) {
    unsafe {
        let _ = DestroyWindow(hwnd(h));
    }
}
pub fn nudge(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_NULL, WPARAM(0), LPARAM(0));
    }
}
pub fn captured() -> bool {
    unsafe { !GetCapture().is_invalid() }
}
pub fn capture(h: Option<isize>) {
    unsafe {
        match h {
            Some(_) if GUEST.get() => {}
            Some(h) => {
                SetCapture(hwnd(h));
            }
            None => {
                let _ = ReleaseCapture();
            }
        }
    }
}
pub fn cursor_confined() -> bool {
    unsafe {
        let mut r = RECT::default();
        GetClipCursor(&mut r).is_ok() && (r.right - r.left < GetSystemMetrics(SM_CXVIRTUALSCREEN) || r.bottom - r.top < GetSystemMetrics(SM_CYVIRTUALSCREEN))
    }
}
pub fn release_cursor() {
    unsafe {
        let _ = ClipCursor(None);
        if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
            SetCursor(Some(arrow));
        }
    }
}
pub fn focus(h: isize) {
    unsafe {
        smooth_platform::util::foreground(hwnd(h));
        let _ = SetFocus(Some(hwnd(h)));
    }
}
#[implement(IFrameworkInputPaneHandler)]
struct Pane(isize);
impl IFrameworkInputPaneHandler_Impl for Pane_Impl {
    fn Showing(&self, r: *const RECT, _: BOOL) -> Result<()> {
        push(Ev::Keyboard(self.0, unsafe { r.as_ref() }.map(|r| (r.left, r.top, r.right, r.bottom))));
        Ok(())
    }
    fn Hiding(&self, _: BOOL) -> Result<()> {
        push(Ev::Keyboard(self.0, None));
        Ok(())
    }
}
pub fn keyboard(h: isize, on: bool) -> Result<bool> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::WinRT::IInputPaneInterop;
    use windows::UI::ViewManagement::InputPane;
    unsafe {
        if let Some((pane, id)) = PANE.take() {
            let _ = pane.Unadvise(id);
        }
        let ours: InputPane = factory::<InputPane, IInputPaneInterop>()?.GetForWindow(hwnd(h))?;
        if !on {
            return ours.TryHide();
        }
        let pane: Result<IFrameworkInputPane> = CoCreateInstance(&FrameworkInputPane, None, CLSCTX_INPROC_SERVER);
        if let Ok(pane) = pane {
            if let Ok(id) = pane.AdviseWithHWND(hwnd(h), &IFrameworkInputPaneHandler::from(Pane(h))) {
                PANE.set(Some((pane, id)));
            }
        }
        ours.TryShow()
    }
}
pub fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}
unsafe fn ime_string(c: HIMC, kind: IME_COMPOSITION_STRING) -> Option<String> {
    unsafe {
        let bytes = ImmGetCompositionStringW(c, kind, None, 0);
        if bytes < 0 {
            return None;
        }
        if bytes == 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; bytes as usize / 2];
        let got = ImmGetCompositionStringW(c, kind, Some(buf.as_mut_ptr() as *mut _), bytes as u32);
        if got < 0 {
            return None;
        }
        buf.truncate(got as usize / 2);
        Some(String::from_utf16_lossy(&buf))
    }
}
fn utf16_to_char_offset(s: &str, utf16_pos: usize) -> usize {
    let mut units = 0;
    for (i, ch) in s.chars().enumerate() {
        if units >= utf16_pos {
            return i;
        }
        units += ch.len_utf16();
    }
    s.chars().count()
}
unsafe fn ime_cursor(c: HIMC, text: &str) -> usize {
    let pos = unsafe { ImmGetCompositionStringW(c, GCS_CURSORPOS, None, 0) };
    if pos <= 0 {
        0
    } else {
        utf16_to_char_offset(text, pos as usize)
    }
}
pub fn caret(h: isize, x: i32, y: i32, height: i32) {
    unsafe {
        let c = ImmGetContext(hwnd(h));
        if !c.is_invalid() {
            let p = POINT { x, y };
            let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: p, rcArea: Default::default() });
            let _ = ImmSetCandidateWindow(c, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: p, rcArea: RECT { left: x, top: y, right: x + 1, bottom: y + height + 3 } });
            let _ = ImmReleaseContext(hwnd(h), c);
        }
    }
}
pub fn cancel_ime(h: isize) {
    unsafe {
        let c = ImmGetContext(hwnd(h));
        if !c.is_invalid() {
            let _ = ImmNotifyIME(c, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            let _ = ImmReleaseContext(hwnd(h), c);
        }
    }
}

pub fn there() -> bool {
    unsafe { FindWindowW(HOST, &home()).is_ok() }
}
pub fn tell(change: &Change) -> bool {
    let bytes = change.pack(&data_dir().to_string_lossy());
    let c = COPYDATASTRUCT { dwData: TODO, cbData: bytes.len() as u32, lpData: bytes.as_ptr() as _ };
    unsafe {
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, HOST, None) {
            let mut taken = 0;
            let sent = SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, ANSWER_MS, Some(&mut taken));
            if sent.0 != 0 && taken == 1 {
                return true;
            }
            after = Some(h);
        }
    }
    false
}
pub fn call(c: Call) -> Option<u32> {
    unsafe {
        let h = FindWindowW(HOST, &home()).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), call_message(), WPARAM(c as usize), LPARAM(0)).ok().map(|_| pid)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn send(kind: usize, bytes: &[u8], size: usize) -> isize {
        let c = COPYDATASTRUCT { dwData: kind, cbData: size as u32, lpData: bytes.as_ptr() as _ };
        unsafe { proc(HWND::default(), WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize)) }.0
    }
    #[test]
    fn only_we_move_the_window_that_takes_the_clicks() {
        let _ = register();
        let (show, input) = pair(0, 0, 400, 300).unwrap();
        let at = || unsafe {
            let mut r = RECT::default();
            GetWindowRect(hwnd(input), &mut r).unwrap();
            (r.left, r.top, r.right - r.left, r.bottom - r.top)
        };
        place(input, 40, 230, 300, 70);
        assert_eq!(at(), (40, 230, 300, 70));
        unsafe { SetWindowPos(hwnd(input), None, 40, 155, 200, 60, SWP_NOZORDER | SWP_NOACTIVATE).unwrap() };
        assert_eq!(at(), (40, 230, 300, 70));
        place(input, 20, 230, 340, 70);
        assert_eq!(at(), (20, 230, 340, 70));
        destroy(input);
        destroy(show);
    }
    #[test]
    fn a_guest_is_where_the_pointer_is_not() {
        assert!(!apart((100, 100), (100, 100)) && !apart((100, 100), (104, 96)));
        assert!(apart((100, 100), (105, 100)) && apart((-1900, 20), (1900, 20)));
    }
    #[test]
    fn only_a_proper_change_is_taken() {
        let c = Change::Add { text: "Water the plants".into() };
        let good = c.pack(&data_dir().to_string_lossy());
        let other = c.pack("another folder");
        assert_eq!(send(TODO + 1, &good, good.len()), 0);
        assert_eq!(send(TODO, &other, other.len()), 0);
        assert_eq!(send(TODO, &good, good.len() - 1), 0);
        assert_eq!(send(TODO, &good, LARGEST + 1), 0);
        assert_eq!(send(TODO, b"\xff\xfe", 2), 0);
        assert_eq!(unsafe { proc(HWND::default(), WM_COPYDATA, WPARAM(0), LPARAM(0)) }.0, 0);
        assert_eq!(next(), None);
        assert_eq!(send(TODO, &good, good.len()), 1);
        assert_eq!((next(), next()), (Some(Ev::Todo(c)), None));
    }
    #[test]
    fn a_window_goes_to_its_icon() {
        let icon = [-640, 50, -610, 80];
        aim(vec![(10, icon)]);
        let ask = |window| {
            let mut q = MinRect { window, rect: [1, 2, 3, 4] };
            (answer(&mut q), q.rect)
        };
        assert_eq!((ask(10), ask(20)), ((true, icon), (false, [1, 2, 3, 4])));
        IDS.set([0xc123, 0, 0]);
        let mut q = MinRect { window: 10, rect: [0; 4] };
        for l in [0, 8, &raw mut q as isize] {
            let done = unsafe { listener(HWND::default(), 0xc123, WPARAM(HSHELL_GETMINRECT as usize), LPARAM(l)) };
            assert_eq!((done.0, q.rect), (0, [0; 4]));
        }
        IDS.set([0; 3]);
        aim(vec![]);
    }
    #[test]
    fn utf16_cursor_handles_cjk_and_surrogates() {
        assert_eq!(utf16_to_char_offset("hai'hao", 3), 3);
        assert_eq!(utf16_to_char_offset("明天下午", 2), 2);
        assert_eq!(utf16_to_char_offset("a😀b", 3), 2);
        assert_eq!(utf16_to_char_offset("a😀b", 4), 3);
        assert_eq!(utf16_to_char_offset("a😀b", 99), 3);
    }
    #[test]
    fn small_steps_of_a_touchpad_add_up() {
        let mut q = VecDeque::new();
        let step = |delta| Ev::Wheel(1, Wheel { delta, fine: true }, 20, 30);
        (0..120).for_each(|_| queue(&mut q, step(-1)));
        queue(&mut q, step(1));
        let all: Vec<_> = q.iter().map(|e| if let Ev::Wheel(_, w, ..) = e { w.delta } else { 0 }).collect();
        assert_eq!(all, [-120, 1], "turning back is a step of its own");
    }
    #[test]
    fn a_notch_scrolls_as_far_as_windows_says() {
        let notch = |lines| Wheel { delta: -120, fine: false }.distance(lines, 500.0);
        assert_eq!((notch(0), notch(3), notch(6), notch(u32::MAX)), (0.0, 92.0, 184.0, 500.0));
    }
}
