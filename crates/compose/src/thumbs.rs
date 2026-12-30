use crate::gfx::Gfx;
use crate::parts::{glide, round_clip};
use smooth_motion::Spring;
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, GetWindowRect, IsIconic, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED};
use windows::UI::Composition::*;
use windows_numerics::Vector2;

pub(crate) type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

pub(crate) fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

fn part(from: POINT, size: SIZE, to: SIZE) -> DWM_THUMBNAIL_PROPERTIES {
    const ENABLE_3D: u32 = 0x400_0000;
    let at = |p: POINT, s: SIZE| RECT { left: p.x, top: p.y, right: p.x + s.cx, bottom: p.y + s.cy };
    DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
        rcDestination: at(POINT::default(), to),
        rcSource: at(from, size),
        opacity: 255,
        fVisible: true.into(),
        ..Default::default()
    }
}

pub struct Live {
    pub visual: Visual,
    id: isize,
}

impl Live {
    pub(crate) fn new(gfx: &Gfx, win: HWND, source: isize, from: POINT, size: SIZE) -> Result<Live> {
        Live::drawn(gfx, win, source, from, size, size)
    }
    fn drawn(gfx: &Gfx, win: HWND, source: isize, from: POINT, size: SIZE, to: SIZE) -> Result<Live> {
        let (Some(make), Some(device)) = (shared(), gfx.device()) else { return Err(E_NOINTERFACE.into()) };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        unsafe {
            make(win, HWND(source as _), 2, &part(from, size, to), device.as_raw(), &mut v, &mut id).ok()?;
            let visual = if v.is_null() { Err(E_NOINTERFACE.into()) } else { IUnknown::from_raw(v).cast::<Visual>() };
            if visual.is_err() {
                let _ = DwmUnregisterThumbnail(id);
            }
            Ok(Live { visual: visual?, id })
        }
    }
    pub(crate) fn resize(&self, from: POINT, size: SIZE) -> Result<()> {
        unsafe { DwmUpdateThumbnailProperties(self.id, &part(from, size, size)) }
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

pub(crate) fn size_of(win: HWND, source: isize) -> Result<SIZE> {
    unsafe {
        let id = DwmRegisterThumbnail(win, HWND(source as _))?;
        let size = DwmQueryThumbnailSourceSize(id);
        let _ = DwmUnregisterThumbnail(id);
        size.and_then(|s| if s.cx > 0 && s.cy > 0 { Ok(s) } else { Err(E_FAIL.into()) })
    }
}

pub(crate) fn start_of(source: isize) -> POINT {
    let (h, mut all, mut seen) = (HWND(source as _), RECT::default(), RECT::default());
    let mut place = WINDOWPLACEMENT { length: size_of_val(&WINDOWPLACEMENT::default()) as u32, ..Default::default() };
    unsafe {
        if IsIconic(h).as_bool() && GetWindowPlacement(h, &mut place).is_ok() && place.flags.contains(WPF_RESTORETOMAXIMIZED) {
            let dpi = GetDpiForWindow(h);
            let side = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            return POINT { x: side, y: side };
        }
        let known = GetWindowRect(h, &mut all).and_then(|_| DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of_val(&seen) as u32));
        known.map_or(POINT::default(), |_| POINT { x: (seen.left - all.left).max(0), y: (seen.top - all.top).max(0) })
    }
}

fn on_pixels(q: Rect) -> Rect {
    rect(q.x.round(), q.y.round(), q.w, q.h)
}

pub struct Preview {
    pub visual: ContainerVisual,
    source: isize,
    at: Rect,
    pub fills: Rect,
    _live: Live,
}

impl Preview {
    pub fn new(gfx: &Gfx, win: isize, source: isize, at: Rect, radius: f32) -> Result<Preview> {
        let win = HWND(win as _);
        let size = size_of(win, source)?;
        let (w, h) = (size.cx as f32, size.cy as f32);
        let k = (at.w / w).min(at.h / h).min(1.0);
        let q = at.center((w * k).round().max(1.0), (h * k).round().max(1.0));
        let fills = on_pixels(q);

        let live = Live::drawn(gfx, win, source, start_of(source), size, SIZE { cx: q.w as i32, cy: q.h as i32 })?;
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(Vector2 { X: q.w, Y: q.h })?;
        visual.SetClip(&round_clip(c, rect(0.0, 0.0, q.w, q.h), radius)?)?;
        visual.Children()?.InsertAtTop(&live.visual)?;
        let p = Preview { visual, source, at, fills, _live: live };
        p.put(None)?;
        Ok(p)
    }
    pub fn suits(&self, source: isize, at: Rect) -> bool {
        self.source == source && (self.at.w - at.w).abs() < 1.5 && (self.at.h - at.h).abs() < 1.5
    }
    pub fn go(&mut self, at: Rect, on: Option<Spring>) -> Result<()> {
        if self.at == at {
            return Ok(());
        }
        self.fills = on_pixels(at.center(self.fills.w, self.fills.h));
        self.at = at;
        self.put(on)
    }
    fn put(&self, on: Option<Spring>) -> Result<()> {
        glide(&self.visual, self.fills.x, self.fills.y, on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_leaves_out_the_invisible_border() {
        let p = part(POINT { x: 8, y: 8 }, SIZE { cx: 2560, cy: 1392 }, SIZE { cx: 640, cy: 348 });
        let (source, drawn) = (p.rcSource, p.rcDestination);
        assert_eq!(source, RECT { left: 8, top: 8, right: 2568, bottom: 1400 });
        assert_eq!(drawn, RECT { left: 0, top: 0, right: 640, bottom: 348 });
    }
}
