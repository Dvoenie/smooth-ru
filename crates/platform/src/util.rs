use smooth_core::color::{rgb, Contrast};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn id(h: HWND) -> isize {
    h.0 as isize
}
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
pub fn read(path: impl AsRef<Path>) -> Option<String> {
    read_up_to(path.as_ref(), 8 << 20)
}
fn read_up_to(path: &Path, most: u64) -> Option<String> {
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(most + 1).read_to_end(&mut b).ok()?;
    (b.len() as u64 <= most).then(|| String::from_utf8_lossy(&b).into_owned())
}
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SMOOTH_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(smooth_core::APP)
}

pub fn downloads() -> PathBuf {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.map_or_else(|_| data_dir(), |p| take(p).into())
}

pub fn windows_dir() -> String {
    std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
pub(crate) const EPOCH: i64 = 11_644_473_600;
pub fn to_local(utc: i64) -> i64 {
    unsafe {
        let t = ((utc + EPOCH) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        if FileTimeToSystemTime(&ft, &mut s).is_err() || SystemTimeToTzSpecificLocalTime(None, &s, &mut l).is_err() || SystemTimeToFileTime(&l, &mut out).is_err() {
            return utc;
        }
        ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH
    }
}
pub fn local_now() -> i64 {
    to_local(now())
}

pub const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
pub fn reg_keys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            let (mut b, mut n) = ([0u16; 256], 256);
            while RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = 256;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    Some(utf16(&reg_bytes(root, path, name)?))
}
pub fn utf16(b: &[u8]) -> String {
    text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
}
pub fn win11() -> bool {
    build() >= 22000
}
pub fn build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0))
}
pub fn live_glass() -> bool {
    win11() || build() >= 19041 && !BLIND.load(Ordering::Relaxed)
}
pub fn captures() -> bool {
    build() >= 20348
}
static BLIND: AtomicBool = AtomicBool::new(false);
pub fn see_behind(h: isize) -> bool {
    #[repr(C)]
    struct Accent {
        state: i32,
        flags: u32,
        colour: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        which: u32,
        data: *mut Accent,
        size: usize,
    }
    type Set = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
    let mut accent = Accent { state: 5, flags: 0, colour: 0, animation: 0 };
    let mut what = Attribute { which: 19, data: &mut accent, size: size_of::<Accent>() };
    let ok = !win11()
        && live_glass()
        && unsafe {
            let set = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute")));
            set.is_some_and(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(f)(hwnd(h), &mut what).as_bool())
        };
    BLIND.store(!ok, Ordering::Relaxed);
    ok
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_set_bytes(root: HKEY, path: &str, name: &str, value: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_BINARY.0, Some(value.as_ptr() as _), value.len() as u32).ok() }
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}
pub fn short_path(p: &std::path::Path) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut b)) } as usize;
    let long = p.to_string_lossy();
    if n == 0 || n >= b.len() || !long.contains(' ') {
        long.into_owned()
    } else {
        text(&b[..n])
    }
}

pub fn decimal_comma() -> bool {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sDecimal").is_some_and(|d| d == ",")
}
pub fn thousand_points() -> bool {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sThousand").is_some_and(|d| d == ".")
}

fn region(what: u32) -> String {
    let mut b = [0u16; 80];
    unsafe { windows::Win32::Globalization::GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut b)) };
    text(&b)
}
pub fn first_day() -> usize {
    region(windows::Win32::Globalization::LOCALE_IFIRSTDAYOFWEEK).parse().unwrap_or(0)
}

pub fn short_date(d: smooth_core::date::Date) -> String {
    use windows::Win32::Globalization::{GetDateFormatEx, DATE_SHORTDATE};
    let day = SYSTEMTIME { wYear: d.y as u16, wMonth: d.m as u16, wDay: d.d as u16, ..Default::default() };
    let mut b = [0u16; 128];
    unsafe { GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&day), PCWSTR::null(), Some(&mut b), PCWSTR::null()) };
    text(&b)
}

pub fn currency_sign() -> String {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sCurrency").unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLook {
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    pub h24: bool,
    pub language: &'static str,
    pub accent: Option<u32>,
}
fn ui_language() -> String {
    language_name(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { windows::Win32::Globalization::LCIDToLocaleName(id as u32, Some(&mut name), 0) };
    text(&name)
}
pub fn typed_languages() -> Vec<String> {
    let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
    let n = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList(Some(&mut all)) };
    all.iter().take(n.max(0) as usize).map(|k| language_name(k.0 as usize as u16)).collect()
}
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TRANSPARENCY: &str = "EnableTransparency";
const ANSWER_MS: u32 = 200;

fn look_changed(wait_ms: u32) {
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, wait_ms, None) };
}
pub fn set_transparency(on: bool) -> Result<()> {
    reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, TRANSPARENCY, on as u32)?;
    look_changed(ANSWER_MS);
    Ok(())
}

pub fn all_dark() -> bool {
    ["SystemUsesLightTheme", "AppsUseLightTheme"].iter().all(|v| reg_u32(HKEY_CURRENT_USER, PERSONALIZE, v) == Some(0))
}
pub fn set_all_dark(dark: bool) {
    for v in ["SystemUsesLightTheme", "AppsUseLightTheme"] {
        let _ = reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, v, !dark as u32);
    }
    look_changed(1000);
}

pub fn contrast() -> Option<Contrast> {
    unsafe {
        let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()).ok()?;
        let c = |i| rgb(GetSysColor(i).swap_bytes() >> 8);
        h.dwFlags.contains(HCF_HIGHCONTRASTON).then(|| Contrast {
            window: c(COLOR_WINDOW),
            text: c(COLOR_WINDOWTEXT),
            highlight: c(COLOR_HIGHLIGHT),
            highlight_text: c(COLOR_HIGHLIGHTTEXT),
            link: c(COLOR_HOTLIGHT),
        })
    }
}
pub fn system_look() -> SystemLook {
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let h24 = reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sShortTime").is_none_or(|f| f.contains('H'));
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, PERSONALIZE, TRANSPARENCY) != Some(0),
            animations: anim.as_bool(),
            h24,
            language: smooth_core::i18n::detect(&ui_language()),
            accent: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| c.swap_bytes() >> 8),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub primary: bool,
    pub work: smooth_core::Rect,
}
impl Monitor {
    pub fn same_screen(&self, other: &Monitor) -> bool {
        *self == Monitor { work: self.work, ..other.clone() }
    }
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Monitor>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let (r, k) = (i.monitorInfo.rcMonitor, i.monitorInfo.rcWork);
                out.push(Monitor {
                    id: m.0 as isize,
                    name: text(&i.szDevice),
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    scale: dx as f32 / 96.0,
                    primary: i.monitorInfo.dwFlags & 1 != 0,
                    work: smooth_core::rect(k.left as f32, k.top as f32, (k.right - k.left) as f32, (k.bottom - k.top) as f32),
                });
            }
            true.into()
        }
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorName {
    pub path: String,
    pub label: String,
}
pub fn monitor_names() -> HashMap<String, MonitorName> {
    let mut out = HashMap::new();
    unsafe {
        let mut paths = vec![];
        for _ in 0..3 {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return out;
            }
            paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let e = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None);
            paths.truncate(if e.is_ok() { np as usize } else { 0 });
            if e != ERROR_INSUFFICIENT_BUFFER {
                break;
            }
        }
        for p in &paths {
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            s.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            (s.header.adapterId, s.header.id) = (p.sourceInfo.adapterId, p.sourceInfo.id);
            let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            t.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            (t.header.adapterId, t.header.id) = (p.targetInfo.adapterId, p.targetInfo.id);
            if DisplayConfigGetDeviceInfo(&mut s.header) == 0 && DisplayConfigGetDeviceInfo(&mut t.header) == 0 {
                let path = text(&t.monitorDevicePath);
                if !path.is_empty() {
                    out.entry(text(&s.viewGdiDeviceName)).or_insert(MonitorName { path, label: text(&t.monitorFriendlyDeviceName).trim().to_owned() });
                }
            }
        }
    }
    out
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) != 0 }
}
pub fn monitor_at(x: i32, y: i32) -> isize {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}

pub fn open(target: &str) -> bool {
    let path = Path::new(target);
    if path.is_absolute() && path.exists() {
        open_item(path)
    } else {
        run(target, "", false)
    }
}
fn open_item(path: &Path) -> bool {
    let dir = path.parent().map(|p| HSTRING::from(p.as_os_str())).unwrap_or_default();
    unsafe {
        let item = ILCreateFromPathW(&HSTRING::from(path.to_string_lossy().replace('/', "\\")));
        if item.is_null() {
            return false;
        }
        let mut how = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_FLAG_NO_UI,
            lpVerb: w!("open"),
            lpDirectory: PCWSTR(dir.as_ptr()),
            lpIDList: item as _,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let done = ShellExecuteExW(&mut how).is_ok();
        ILFree(Some(item));
        done
    }
}
pub fn run(target: &str, args: &str, admin: bool) -> bool {
    let dir = std::path::Path::new(target).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    unsafe {
        let owner = admin.then(|| GetForegroundWindow()).filter(|w| crate::wins::pid(*w) == GetCurrentProcessId());
        let r = ShellExecuteW(owner, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}
pub fn expand(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').and_then(|(name, tail)| Some((std::env::var(name).ok()?, tail))) {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}
fn quoted(s: &str) -> String {
    let (mut out, mut slashes) = (String::from("\""), 0);
    for c in s.chars() {
        if c == '"' {
            out.push_str(&"\\".repeat(slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        out.push(c);
    }
    out + &"\\".repeat(slashes) + "\""
}
fn in_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).symlink_metadata().is_ok()))
}
pub fn shell(command: &str, admin: bool) -> bool {
    let program = if in_path("pwsh.exe") { "pwsh.exe".into() } else { system(r"WindowsPowerShell\v1.0\powershell.exe") };
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let args = format!("-NoExit -Command {}", quoted(command));
    unsafe { ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(program), &HSTRING::from(args), &HSTRING::from(home), SW_SHOWNORMAL).0 as isize > 32 }
}
pub fn programs() -> std::collections::HashMap<String, String> {
    const ENDS: [&str; 5] = [".exe", ".msc", ".cpl", ".bat", ".cmd"];
    let mut all = std::collections::HashMap::new();
    let dirs: Vec<_> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let names: Vec<(String, String)> =
        dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten()).map(|f| (f.file_name().to_string_lossy().to_lowercase(), f.path().to_string_lossy().into_owned())).collect();
    for end in ENDS {
        for (name, path) in names.iter().filter(|n| n.0.ends_with(end)) {
            all.entry(name.trim_end_matches(end).to_string()).or_insert_with(|| path.clone());
            all.entry(name.clone()).or_insert_with(|| path.clone());
        }
    }
    all
}
pub fn edit(path: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("edit"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}
pub fn system(name: &str) -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemDirectoryW(Some(&mut b)) };
    format!("{}\\{name}", text(&b))
}
pub fn explorer() -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemWindowsDirectoryW(Some(&mut b)) };
    format!("{}\\explorer.exe", text(&b))
}
pub fn files() -> String {
    let taken = |class: &str| reg_text(HKEY_CLASSES_ROOT, &format!(r"{class}\shell\open\command"), "").is_some_and(|c| !by_explorer(&c));
    let home = std::env::var("USERPROFILE").ok().filter(|p| Path::new(p).is_dir());
    home.filter(|_| taken("Folder") || taken("Directory")).unwrap_or_else(explorer)
}
fn by_explorer(command: &str) -> bool {
    let program = smooth_core::removal::split(command, |p| Path::new(p).is_file()).0.to_lowercase();
    program.is_empty() || program.rsplit(['\\', '/']).next() == Some("explorer.exe")
}
pub fn reveal(path: &str) {
    run(&explorer(), &format!("/select,\"{path}\""), false);
}

pub fn empty_recycle_bin() {
    for_dialogs();
    unsafe {
        let _ = SHEmptyRecycleBinW(None, None, 0);
    }
}
pub fn recycle(files: &[String]) -> bool {
    if files.is_empty() || !files.iter().all(|f| can_go(f)) {
        return false;
    }
    for_dialogs();
    let list: Vec<u16> = files.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).collect();
    let flags = FOF_ALLOWUNDO | FOF_WANTNUKEWARNING;
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(list.as_ptr()), fFlags: flags.0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}
fn can_go(file: &str) -> bool {
    let p = Path::new(file);
    p.is_absolute() && p.file_name().is_some()
}
fn for_dialogs() {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

pub fn foreground(w: HWND) {
    unsafe {
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if SendInput(&nothing, size_of::<INPUT>() as i32) == 1 {
            let _ = SetForegroundWindow(w);
        } else if !SetForegroundWindow(w).as_bool() {
            SwitchToThisWindow(w, true);
        }
    }
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

pub fn end_thread() -> ! {
    unsafe { ExitThread(0) }
}
pub fn end_process(code: u32) -> ! {
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), code);
    }
    std::process::abort()
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
pub fn started(pid: u32) -> Option<SystemTime> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut from, mut to, mut kernel, mut user) = Default::default();
        let r = GetProcessTimes(p, &mut from, &mut to, &mut kernel, &mut user);
        let mut code = 0;
        let ended = GetExitCodeProcess(p, &mut code).is_err() || code != STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(p);
        r.ok()?;
        if ended {
            return None;
        }
        let t = (from.dwHighDateTime as u64) << 32 | from.dwLowDateTime as u64;
        UNIX_EPOCH.checked_add(std::time::Duration::from_nanos(t.checked_sub(EPOCH as u64 * 10_000_000)? * 100))
    }
}
pub fn ancestry(pid: u32) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut all = std::collections::HashMap::new();
    unsafe {
        if let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                if !text(&e.szExeFile).eq_ignore_ascii_case("explorer.exe") {
                    all.insert(e.th32ProcessID, e.th32ParentProcessID);
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
    }
    let (mut out, mut at) = (vec![], pid);
    while let Some(parent) = all.remove(&at) {
        out.push(at);
        at = parent;
    }
    out
}
pub fn sha256(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut sum = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok();
    sum.iter().filter(|_| ok).map(|b| format!("{b:02x}")).collect()
}
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn idle_seconds() -> u32 {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let _ = GetLastInputInfo(&mut i);
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) / 1000
    }
}

pub fn user_name() -> String {
    use windows::Win32::Security::Authentication::Identity::*;
    unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) && n > 0 {
            return text(&b);
        }
    }
    std::env::var("USERNAME").unwrap_or_default()
}

pub fn account_picture() -> Option<String> {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{}", own_sid()?);
    ["Image192", "Image208", "Image240", "Image448", "Image96"].into_iter().filter_map(|n| reg_text(HKEY_LOCAL_MACHINE, &key, n)).find(|p| Path::new(p).is_file())
}
fn own_sid() -> Option<String> {
    use windows::Win32::Security::*;
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let mut b = [0u64; 16];
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut 0);
        let _ = CloseHandle(t);
        r.ok()?;
        let sid = (*(b.as_ptr() as *const TOKEN_USER)).User.Sid;
        let who = (*GetSidIdentifierAuthority(sid)).Value.iter().fold(0, |n, b| n << 8 | *b as u64);
        let parts = (0..*GetSidSubAuthorityCount(sid) as u32).map(|i| *GetSidSubAuthority(sid, i));
        Some(parts.fold(format!("S-1-{who}"), |s, p| format!("{s}-{p}")))
    }
}

pub mod session {
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::RemoteDesktop::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const HIBERFILE_REDUCED: u8 = 1;

    pub fn signed_in() -> i64 {
        unsafe {
            let (mut p, mut n) = (PWSTR::null(), 0);
            if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfo, &mut p, &mut n).is_err() {
                return 0;
            }
            let at = if n as usize >= size_of::<WTSINFOW>() { (p.0 as *const WTSINFOW).read_unaligned().LogonTime } else { 0 };
            WTSFreeMemory(p.0 as _);
            at
        }
    }
    pub fn ending() -> bool {
        unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
    }
    pub fn lock() {
        unsafe {
            let _ = LockWorkStation();
        }
    }
    pub fn sign_out() {
        unsafe {
            let _ = ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    fn allow() -> Result<()> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid)?;
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let r = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
            let _ = CloseHandle(t);
            r
        }
    }
    fn modern_standby() -> bool {
        let mut can = SYSTEM_POWER_CAPABILITIES::default();
        unsafe { GetPwrCapabilities(&mut can) && can.AoAc && !can.SystemS3 }
    }
    pub fn sleep() {
        let _ = allow();
        std::thread::spawn(|| unsafe {
            if !modern_standby() {
                SetSuspendState(false, false, false);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
            if let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) {
                SendMessageW(h, WM_SYSCOMMAND, Some(WPARAM(SC_MONITORPOWER as usize)), Some(LPARAM(2)));
                let _ = DestroyWindow(h);
            }
        });
    }
    pub fn hibernate() {
        let _ = allow();
        std::thread::spawn(|| unsafe { SetSuspendState(true, false, false) });
    }
    pub fn can_hibernate() -> bool {
        const MENU: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FlyoutMenuSettings";
        let mut c = SYSTEM_POWER_CAPABILITIES::default();
        let able = unsafe { GetPwrCapabilities(&mut c) } && c.SystemS4 && c.HiberFilePresent && c.HiberFileType != HIBERFILE_REDUCED;
        able && super::reg_u32(super::HKEY_LOCAL_MACHINE, MENU, "ShowHibernateOption") != Some(0)
    }
    pub fn restart(recovery: bool) {
        let _ = allow();
        let how = EWX_REBOOT | EWX_RESTARTAPPS;
        unsafe {
            let _ = ExitWindowsEx(if recovery { how | EWX_BOOTOPTIONS } else { how }, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    pub fn shut_down() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED);
        }
    }
}

pub mod sound {
    use windows::core::*;
    use windows::Win32::Media::Audio::*;

    pub fn ring() {
        let file = std::env::var("SystemRoot").map(|d| std::path::PathBuf::from(d).join("Media").join("Alarm01.wav")).ok().filter(|f| f.exists());
        unsafe {
            let _ = match file {
                Some(f) => PlaySoundW(&HSTRING::from(f.as_path()), None, SND_FILENAME | SND_ASYNC | SND_LOOP),
                None => PlaySoundW(w!("Notification.Looping.Alarm"), None, SND_ALIAS | SND_ASYNC | SND_LOOP),
            };
        }
    }
    pub fn remind() {
        unsafe {
            let _ = PlaySoundW(w!("Notification.Reminder"), None, SND_ALIAS | SND_ASYNC);
        }
    }
    pub fn stop() {
        unsafe {
            let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
        }
    }
}

pub fn give_back() {
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::SystemServices::*;
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn commands_reach_the_shell_as_they_were_typed() {
        use super::{expand, quoted};
        assert_eq!(quoted("ping 1.1.1.1"), "\"ping 1.1.1.1\"");
        assert_eq!(quoted(r#"echo "a b" c\"#), r#""echo \"a b\" c\\""#);
        std::env::set_var("SMOOTH_WORD", "x y");
        assert_eq!(expand(r"%smooth_word%\a 5% %no_such_word% b"), r"x y\a 5% %no_such_word% b");
    }
    #[test]
    fn no_whole_drive_goes_to_the_recycle_bin() {
        assert!([r"C:\a.txt", r"D:\Old things\", r"\\server\share\a.txt"].iter().all(|f| super::can_go(f)));
        assert!(![r"D:\", "D:", r"\\server\share", r"\\server\share\", "a.txt", r"\a.txt", r"D:\a\..", ""].iter().any(|f| super::can_go(f)));
    }
    #[test]
    fn a_file_that_is_too_long_is_not_read() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}", std::process::id()));
        std::fs::write(&p, "12345").unwrap();
        assert_eq!((super::read_up_to(&p, 5).as_deref(), super::read_up_to(&p, 4)), (Some("12345"), None));
        std::fs::remove_file(&p).unwrap();
        assert_eq!(super::read(&p), None);
    }
    #[test]
    fn the_number_of_the_account_is_the_one_in_the_registry() {
        let sid = super::own_sid().unwrap();
        assert!(!super::reg_keys(super::HKEY_USERS, &sid).is_empty());
    }
    #[test]
    fn knows_the_language_of_windows() {
        let name = super::ui_language();
        assert!(name.len() >= 2 && name.is_ascii(), "{name}");
    }
    #[test]
    fn a_new_work_area_is_still_the_same_screen() {
        let was = super::Monitor { id: 1, name: "A".into(), x: 0, y: 0, w: 1920, h: 1200, scale: 1.0, primary: true, work: smooth_core::rect(0.0, 0.0, 1920.0, 1200.0) };
        let reserved = super::Monitor { work: smooth_core::rect(0.0, 0.0, 1920.0, 1140.0), ..was.clone() };
        assert!(reserved.same_screen(&was));
        assert!(!super::Monitor { scale: 1.5, ..was.clone() }.same_screen(&was));
    }
    #[test]
    fn programs_of_windows_are_where_they_should_be() {
        for f in ["cmd.exe", "taskmgr.exe", "DisplaySwitch.exe", r"WindowsPowerShell\v1.0\powershell.exe"].map(super::system).into_iter().chain([super::explorer()]) {
            assert!(std::path::Path::new(&f).is_absolute() && std::path::Path::new(&f).is_file(), "{f}");
        }
    }
    #[test]
    fn folders_may_belong_to_another_program() {
        for ours in [r"%SystemRoot%\Explorer.exe", r#""C:\Windows\explorer.exe" /root,"%1""#, "explorer.exe", ""] {
            assert!(super::by_explorer(ours), "{ours}");
        }
        for other in [r#""C:\Program Files\Arke\arke.exe" "%1""#, r#"D:\Apps\arke.exe "%1""#] {
            assert!(!super::by_explorer(other), "{other}");
        }
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
