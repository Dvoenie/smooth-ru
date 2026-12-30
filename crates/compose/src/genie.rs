use crate::gfx::{lay, Gfx};
use crate::glass::{fade, span};
use crate::thumbs::{size_of, start_of, Live};
use smooth_shapes::Rect;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::UI::Composition::*;
use windows_future::{AsyncStatus, IAsyncOperation};
use windows_numerics::{Vector2, Vector3};

const STRIPS: usize = 48;
const LAP: f32 = 1.0;
const LOOK_AGAIN: Duration = Duration::from_millis(4);
const BENT: f32 = 0.5;
const LIFTS: f32 = 0.35;
const NECK: f32 = 0.24;
const FADES: f32 = 0.94;
const COVERS: Duration = Duration::from_millis(30);
const GIVES_WAY: Duration = Duration::from_millis(60);
const PATIENCE: Duration = Duration::from_secs(1);
const SHADOW: (f32, f32, u8) = (48.0, 14.0, 96);
const SHADED: f32 = 0.25;
const SETTLED: Duration = Duration::from_millis(250);
const REFRESH: Duration = Duration::from_secs(2);
const STILL: u64 = 5;
const NEAR: f32 = 3.0;

struct Shot {
    picture: IAsyncOperation<ICompositionSurface>,
    _stage: ContainerVisual,
    _live: Live,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    In,
    Out,
}

#[derive(Clone, Copy)]
pub struct Path {
    pub from: Rect,
    pub to: Rect,
    pub time: Duration,
    pub shadow: f32,
}

#[derive(Clone)]
pub struct Picture {
    surface: ICompositionSurface,
    size: (f32, f32),
    device: u64,
}

impl Picture {
    pub fn lasts(&self, gfx: &Gfx) -> bool {
        self.device == gfx.generation()
    }
    fn fits(&self, seen: Rect) -> bool {
        (self.size.0 - seen.w).abs() < NEAR && (self.size.1 - seen.h).abs() < NEAR
    }
}

pub struct Watch {
    pub source: isize,
    size: (i32, i32),
    stage: ContainerVisual,
    live: Live,
    next: Option<IAsyncOperation<ICompositionSurface>>,
    last: Option<Picture>,
    again: Instant,
    frame: Option<u64>,
}

fn changed(before: Option<u64>, now: Option<u64>) -> bool {
    before.zip(now).is_none_or(|(before, now)| now.saturating_sub(before) >= STILL)
}

impl Watch {
    pub fn new(gfx: &Gfx, win: isize, source: isize, now: Instant) -> Result<Watch> {
        let win = HWND(win as _);
        let whole = size_of(win, source)?;
        let live = Live::new(gfx, win, source, start_of(source), whole)?;
        let stage = gfx.compositor.CreateContainerVisual()?;
        stage.SetSize(Vector2 { X: whole.cx as f32, Y: whole.cy as f32 })?;
        stage.Children()?.InsertAtTop(&live.visual)?;
        Ok(Watch { source, size: (whole.cx, whole.cy), stage, live, next: None, last: None, again: now + SETTLED, frame: None })
    }
    pub fn picture(&self, seen: Rect) -> Option<Picture> {
        self.last.clone().filter(|p| p.fits(seen))
    }
    pub fn wait(&mut self, until: Instant) {
        self.again = self.again.max(until);
    }
    pub fn step(&mut self, gfx: &Gfx, win: isize, there: bool, now: Instant) -> Result<Instant> {
        if let Some(op) = &self.next {
            if op.Status()? == AsyncStatus::Started {
                return Ok(now + LOOK_AGAIN);
            }
            let surface = op.GetResults();
            self.next = None;
            if there {
                self.last = Some(Picture { surface: surface?, size: (self.size.0 as f32, self.size.1 as f32), device: gfx.generation() });
            }
        }
        if now < self.again {
            return Ok(self.again);
        }
        self.again = now + REFRESH;
        let frame = crate::desktop::frames();
        if !there || (self.last.is_some() && !changed(self.frame, frame)) {
            return Ok(self.again);
        }
        self.frame = frame;
        let whole = size_of(HWND(win as _), self.source)?;
        if self.size != (whole.cx, whole.cy) {
            self.live.resize(start_of(self.source), whole)?;
            self.stage.SetSize(Vector2 { X: whole.cx as f32, Y: whole.cy as f32 })?;
            self.size = (whole.cx, whole.cy);
        }
        self.next = Some(gfx.capture(&self.stage, SizeInt32 { Width: whole.cx, Height: whole.cy })?);
        Ok(now + LOOK_AGAIN)
    }
}

pub struct Genie {
    pub root: ContainerVisual,
    pub source: isize,
    pub way: Way,
    waits: bool,
    asked: Instant,
    size: (f32, f32),
    path: Path,
    device: u64,
    shot: Option<Shot>,
    picture: Option<ICompositionSurface>,
    until: Option<Instant>,
    pull: Option<CompositionPropertySet>,
    shade: Option<SpriteVisual>,
    gone: Option<Instant>,
}

impl Genie {
    pub fn taken(gfx: &Gfx, win: isize, source: isize, path: Path, way: Way) -> Result<Genie> {
        let from = path.from;
        let win = HWND(win as _);
        let whole = size_of(win, source)?;
        let size = (whole.cx as f32, whole.cy as f32);
        let live = Live::new(gfx, win, source, start_of(source), whole)?;
        let c = &gfx.compositor;
        let (root, stage) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        stage.SetSize(Vector2 { X: size.0, Y: size.1 })?;
        stage.Children()?.InsertAtTop(&live.visual)?;
        if way == Way::In {
            let holder = c.CreateContainerVisual()?;
            holder.SetOffset(Vector3 { X: from.x, Y: from.y, Z: 0.0 })?;
            holder.SetScale(Vector3 { X: from.w / size.0, Y: from.h / size.1, Z: 1.0 })?;
            holder.Children()?.InsertAtTop(&stage)?;
            root.Children()?.InsertAtTop(&holder)?;
        }
        let picture = gfx.capture(&stage, SizeInt32 { Width: whole.cx, Height: whole.cy })?;
        let shot = Some(Shot { picture, _stage: stage, _live: live });
        Ok(Genie { root, source, way, waits: way == Way::Out, asked: Instant::now(), size, path, device: gfx.generation(), shot, picture: None, until: None, pull: None, shade: None, gone: None })
    }
    pub fn painted(gfx: &Gfx, source: isize, last: Picture, path: Path, way: Way) -> Result<Genie> {
        let root = gfx.compositor.CreateContainerVisual()?;
        let mut g = Genie {
            root,
            source,
            way,
            waits: way == Way::Out,
            asked: Instant::now(),
            size: last.size,
            path,
            device: last.device,
            shot: None,
            picture: None,
            until: None,
            pull: None,
            shade: None,
            gone: None,
        };
        g.start(last.surface)?;
        Ok(g)
    }
    pub fn picture(&self) -> Option<Picture> {
        self.picture.clone().map(|surface| Picture { surface, size: self.size, device: self.device })
    }
    fn start(&mut self, picture: ICompositionSurface) -> Result<()> {
        self.pull = Some(self.pour(&picture)?);
        self.picture = Some(picture);
        self.shades(false)
    }
    fn shades(&self, on: bool) -> Result<()> {
        self.shade.as_ref().map_or(Ok(()), |s| s.SetIsVisible(on))
    }
    pub fn step(&mut self, now: Instant, there: bool) -> Option<Instant> {
        if self.pull.is_none() {
            let s = self.shot.as_ref()?;
            match s.picture.Status().ok()? {
                AsyncStatus::Started => return Some(now + LOOK_AGAIN),
                AsyncStatus::Completed => {
                    let picture = s.picture.GetResults().ok()?;
                    self.root.Children().and_then(|k| k.RemoveAll()).ok()?;
                    self.start(picture).ok()?;
                }
                _ => return None,
            }
        }
        if self.until.is_none() {
            if self.way == Way::In && there {
                return (now < self.asked + PATIENCE).then_some(now + LOOK_AGAIN);
            }
            self.shades(true).ok()?;
            self.run(self.pull.as_ref()?).ok()?;
            self.until = Some(now + self.path.time);
        }
        let until = self.until?;
        if now < until {
            return Some(until);
        }
        if self.way == Way::In {
            return None;
        }
        if self.gone.is_none() {
            if !there && now < until + PATIENCE {
                return Some(now + LOOK_AGAIN);
            }
            self.give_way().ok()?;
            self.gone = Some(now + COVERS + GIVES_WAY);
        }
        self.gone.filter(|t| now < *t)
    }
    fn give_way(&self) -> Result<()> {
        self.shades(false)?;
        fade(&self.root, None, 0.0, GIVES_WAY, COVERS)
    }
    pub fn waits(&self) -> bool {
        self.waits
    }
    pub fn lands(&mut self, now: Instant) -> bool {
        let there = self.waits && self.until.is_some_and(|t| now >= t);
        self.waits &= !there;
        there
    }
    fn run(&self, p: &CompositionPropertySet) -> Result<()> {
        let c = self.root.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let (start, end) = if self.way == Way::In { (0.0, 1.0) } else { (1.0, 0.0) };
        a.InsertKeyFrame(0.0, start)?;
        a.InsertKeyFrameWithEasingFunction(1.0, end, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(self.path.time))?;
        p.StartAnimation(h!("t"), &a)
    }
    fn pour(&mut self, picture: &ICompositionSurface) -> Result<CompositionPropertySet> {
        let c = self.root.Compositor()?;
        let p = c.CreatePropertySet()?;
        let follow = |o: &CompositionObject, name: &str, how: String| -> Result<()> {
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(how))?;
            e.SetReferenceParameter(h!("p"), &p)?;
            o.StartAnimation(&HSTRING::from(name), &e)
        };
        let own: CompositionObject = p.cast()?;
        let own = |name: String, how: String| -> Result<()> {
            p.InsertScalar(&HSTRING::from(&name), 0.0)?;
            follow(&own, &name, how)
        };
        let soft = |x: &str| format!("({x} * {x} * (3 - 2 * {x}))");
        let part = |from: f32, to: f32| format!("Clamp((p.t - {from:?}) / {:?}, 0, 1)", to - from);

        p.InsertScalar(h!("t"), if self.way == Way::In { 0.0 } else { 1.0 })?;
        own("bend".into(), soft(&part(0.0, BENT)))?;
        own("lift".into(), soft(&part(LIFTS, 1.0)))?;

        let Path { from, to, shadow, .. } = self.path;
        let down = to.cy() > from.cy();
        let (far, near, goal) = if down { (from.y, from.bottom(), to.cy()) } else { (from.bottom(), from.y, to.cy()) };
        let way = goal - far;
        for i in 0..=STRIPS {
            let v = i as f32 / STRIPS as f32;
            let near_part = if down { v } else { 1.0 - v };
            own(format!("y{i}"), format!("Lerp({far:?} + {way:?} * p.lift, {near:?} + {:?} * p.bend, {near_part:?})", goal - near))?;
            own(format!("k{i}"), format!("p.bend * {}", soft(&format!("Clamp((p.y{i} - {far:?}) / {:?}, 0, 1)", way * (1.0 - NECK)))))?;
        }

        let kids = self.root.Children()?;
        let tall = self.size.1 / STRIPS as f32;
        for i in 0..STRIPS {
            let b = c.CreateSurfaceBrushWithSurface(picture)?;
            lay(&b)?;
            b.SetOffset(Vector2 { X: 0.0, Y: -(i as f32) * tall })?;
            let v = c.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: self.size.0, Y: tall + if i + 1 < STRIPS { LAP } else { 0.0 } })?;
            v.SetBrush(&b)?;
            let left = |i: usize| format!("({:?} + {:?} * p.k{i})", from.x, to.x - from.x);
            let wide = |i: usize| format!("({:?} + {:?} * p.k{i})", from.w, to.w - from.w);
            let (a, z) = (i, i + 1);
            let k = format!("({} / {})", wide(a), wide(z));
            let how = format!(
                "Matrix4x4({} / {:?}, 0, 0, 0, ({} * {k} - {}) / {tall:?}, (p.y{z} * {k} - p.y{a}) / {tall:?}, 0, ({k} - 1) / {tall:?}, 0, 0, 1, 0, {}, p.y{a}, 0, 1)",
                wide(a),
                self.size.0,
                left(z),
                left(a),
                left(a)
            );
            follow(&v.cast()?, "TransformMatrix", how)?;
            kids.InsertAtBottom(&v)?;
        }
        if shadow > 0.0 {
            let (v, s) = (c.CreateSpriteVisual()?, c.CreateDropShadow()?);
            s.SetBlurRadius(SHADOW.0 * shadow)?;
            s.SetOffset(Vector3 { X: 0.0, Y: SHADOW.1 * shadow, Z: 0.0 })?;
            s.SetColor(windows::UI::Color { A: SHADOW.2, R: 0, G: 0, B: 0 })?;
            v.SetSize(Vector2 { X: from.w, Y: from.h })?;
            v.SetOffset(Vector3 { X: from.x, Y: from.y, Z: 0.0 })?;
            v.SetShadow(&s)?;
            follow(&v.cast()?, "Opacity", format!("1 - Clamp(p.bend / {SHADED:?}, 0, 1)"))?;
            kids.InsertAtBottom(&v)?;
            self.shade = Some(v);
        }
        follow(&self.root.cast()?, "Opacity", format!("1 - {}", part(FADES, 1.0)))?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_is_pictured_again_when_windows_counts_no_frames() {
        assert!(changed(None, None) && changed(None, Some(9)) && changed(Some(9), None));
        assert!(!changed(Some(9), Some(9 + STILL - 1)) && changed(Some(9), Some(9 + STILL)));
    }
}
