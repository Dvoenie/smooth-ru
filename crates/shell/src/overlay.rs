use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, solid, Cx, Place, Surface};
use crate::tempo::Tempo;
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::desktop::{area, frames, pictures};
use smooth_compose::genie::{Genie, Path, Picture, Watch, Way};
use smooth_compose::painter::Shared;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Amount, Backdrop, Bitmap, Desktop, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::{Color, Haze};
use smooth_core::config::{Area, Backing, Edge, Island, StartAt, SwitcherAt, TrayDrop};
use smooth_core::layout::Seat;
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::{strip_rect, Strip};
use smooth_platform::util::Monitor;
use smooth_platform::wins::{self, Landing};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const BUTTONS: f32 = 138.0;
const BUTTONS_HIGH: f32 = 48.0;

fn buttons(edge: Edge, scale: f32, whole: i32) -> i32 {
    ((if edge.upright() { BUTTONS_HIGH } else { BUTTONS } * scale).round() as i32).min(whole)
}

mod behind;
mod capsule;
use behind::Wall;

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    pub from: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    pub at: (i32, i32),
    pub grip: (f32, f32),
    pub home: Rect,
    pub to: Option<Landing>,
}

pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    panel_owner(st, w).filter(|_| !floats(st, w))
}
pub fn floats(st: &State, w: &What) -> bool {
    panel_owner(st, w).is_some() && (st.cfg.bar.floats() || *w == What::Start && st.cfg.search.start_at != StartAt::Pill)
}

pub fn panel_owner(st: &State, w: &What) -> Option<Island> {
    match w {
        What::Code | What::Shot if st.apart() => None,
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => layout::widget_owner(w),
    }
}
pub fn arrange(st: &State, sh: &Shared, ctx: &mut Ctx, open: Option<&Panel>, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.no_place.get() == Some(ctx.monitor) {
        st.no_place.set(None);
    }
    let places = layout::islands(st, sh, ctx, grown);
    let pill = places.iter().find(|p| p.0 == Island::Pill && st.pill_lies(ctx.monitor)).map(|p| p.1);
    let Some((p, b)) = open.zip(pill) else { return places };
    let a = place_of(st, sh, *ctx, &Panel { from: layout::anchored(&p.what, p.from, &places), ..p.clone() }, None, (0.0, 0.0));
    if a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom() {
        return places;
    }
    st.no_place.set(Some(ctx.monitor));
    layout::islands(st, sh, ctx, grown)
}

pub fn place_of(st: &State, sh: &Shared, ctx: Ctx, p: &Panel, apps: Option<Rect>, shift: (f32, f32)) -> Rect {
    let s = views::size(st, sh, ctx, &p.what);
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    match &p.what {
        w if movable(w) => layout::shifted(ctx, s, shift),
        What::Launcher => layout::high(ctx, s),
        What::Switcher if st.cfg.switcher.place == SwitcherAt::Bar => {
            let middle = Seat { at: edge.turn(screen).0 / 2.0, ..Default::default() };
            layout::above(st, ctx, edge.place(screen, middle), s, 10.0)
        }
        w if in_the_middle(w) => layout::middle(ctx, s),
        w if centred(st, w) => views::start::middle(st, ctx, s),
        What::StartFolder(_) => p.from.center(s.0, s.1),
        What::Shot | What::Code if st.apart() => layout::notice(st, ctx, s, None),
        What::Menu(_) if edge.upright() && p.from.w > 0.0 && edge.seat(screen, p.from).off < layout::strip(st) => layout::above(st, ctx, p.from, s, 4.0),
        What::Menu(_) => layout::at(st, ctx, if p.from.w > 0.0 { p.from.right() - s.0 } else { p.from.x }, p.from.bottom(), s),
        What::Tip(_) => layout::above(st, ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
        w if floats(st, w) => layout::popover(st, ctx, p.from, s),
        _ => layout::above(st, ctx, p.from, s, 10.0),
    }
}

fn centred(st: &State, w: &What) -> bool {
    *w == What::Start && st.cfg.search.start_at == StartAt::Middle
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher | What::Storage | What::Launcher)
}
pub fn movable(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Storage)
}

const REACH: f32 = 40.0;

fn pin(desk: &ContainerVisual, edge: Edge, m: &Monitor) -> Result<()> {
    let (x, y) = match edge {
        Edge::Bottom => (0.0, 1.0),
        Edge::Right => (1.0, 0.0),
        Edge::Top | Edge::Left => (0.0, 0.0),
    };
    desk.SetRelativeOffsetAdjustment(Vector3 { X: x, Y: y, Z: 0.0 })?;
    desk.SetOffset(Vector3 { X: -x * m.w as f32, Y: -y * m.h as f32, Z: 0.0 })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    Pill,
    Panel,
    Gone,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub away: bool,
    pub revealed: bool,
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub window: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    pub picker: Option<Panel>,
    pub held: Option<(Island, f32, isize)>,
    pub cargo: Option<Cargo>,
    pub shift: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Folder,
    Sheet,
    Pop,
    Notice,
    Bar(Island),
}

const STRIP_TRIES: u8 = 5;

fn ask_again(tries: &mut u8, lost: bool) -> bool {
    *tries = if lost { tries.saturating_add(1) } else { 0 };
    lost && *tries <= STRIP_TRIES
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    reach: i32,
    pub edge: Edge,
    depth: f32,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    feeler: SpriteVisual,
    touch: Touch,
    band: Option<Glass>,
    pub filled: bool,
    line: Option<(Frame, Color)>,
    windows: ContainerVisual,
    bars: ContainerVisual,
    panels: ContainerVisual,
    style: GlassStyle,
    wall: Option<Wall>,
    desktop: Option<Desktop>,
    behind_at: Option<Instant>,
    frame: u64,
    taken: u64,
    moved: Instant,
    pictured: Instant,
    stirred: Instant,
    lens: Lens,
    strip: Option<Strip>,
    strip_tries: u8,
    pub bar: Vec<(Island, Surface)>,
    carriers: Vec<(Island, Carrier)>,
    capsules: Vec<capsule::Capsule>,
    loose: Option<Island>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    folder: Option<Surface>,
    tip: Option<Surface>,
    notice: Option<Surface>,
    pub told: Option<Pill>,
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    fading_drags: Vec<(ContainerVisual, Instant)>,
    genies: Vec<Genie>,
    pub kept: HashMap<isize, Picture>,
    watched: Option<Watch>,
    shot_flight: Option<ContainerVisual>,
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    alone: bool,
    unseen: bool,
    dark: Option<bool>,
    kept_off: bool,
    covers: bool,
    spared: i32,
    guest: isize,
    hide_at: Option<Instant>,
    out: bool,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, covered: bool, game: bool) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input, covered, game).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize, covered: bool, game: bool) -> Result<Overlay> {
        let (scale, edge) = (m.scale * st.cfg.general.size / 100.0, st.cfg.bar.edge);
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let desk = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&desk)?;
        pin(&desk, edge, m)?;
        let (windows, bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let touch = Touch::new(gfx, edge.turn((620.0 * scale, 150.0 * scale)), Self::glow(st))?;
        let feeler = c.CreateSpriteVisual()?;
        feeler.SetSize(Vector2 { X: 1.0, Y: 1.0 })?;
        desk.Children()?.InsertAtTop(&feeler)?;
        desk.Children()?.InsertAtTop(&windows)?;
        desk.Children()?.InsertAtTop(&touch.visual)?;
        desk.Children()?.InsertAtTop(&bars)?;
        desk.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale, flat: false },
            m: m.clone(),
            scale,
            show,
            reach: if edge.upright() { m.w } else { m.h },
            edge,
            depth: layout::strip(st),
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            feeler,
            band: None,
            line: None,
            filled: false,
            windows,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st), edge.inward(-1.0))?,
            wall: None,
            desktop: None,
            behind_at: None,
            frame: 0,
            taken: 0,
            moved: Instant::now(),
            pictured: Instant::now(),
            stirred: Instant::now(),
            lens: Lens::new(gfx)?,
            strip: None,
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            capsules: vec![],
            loose: None,
            pop: None,
            sheet: None,
            menu: None,
            folder: None,
            tip: None,
            notice: None,
            told: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            genies: vec![],
            kept: HashMap::new(),
            watched: None,
            shot_flight: None,
            held: None,
            region: vec![],
            side: if covered { Side::Gone } else { Side::Here },
            alone: false,
            unseen: false,
            dark: None,
            kept_off: covered,
            covers: false,
            spared: 0,
            guest: 0,
            hide_at: None,
            out: false,
        };
        if !covered {
            win::visible(show, true);
        }
        if !game {
            win::visible(input, true);
        }
        Ok(o)
    }
    pub fn icon(&self, id: &str) -> Option<[i16; 4]> {
        let bar = self.surface(Slot::Bar(Island::Apps)).filter(|_| self.side.shows(Island::Apps))?;
        let r = bar.page.out.sprites.iter().find(|s| s.key == id)?.r.offset(bar.rect.x, bar.rect.y);
        pixels(r, self.scale, (self.m.x, self.m.y))
    }
    fn shadow(st: &State) -> (f32, f32) {
        let soft = if st.cfg.look.glass == smooth_core::config::Glass::Liquid { 0.7 } else { 1.0 };
        let deep = if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 };
        (deep * soft * if st.pal.dark { 1.0 } else { 0.55 }, st.cfg.look.corners / 100.0)
    }
    fn glow(st: &State) -> Color {
        st.pal.accent.alpha(0.55)
    }
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    pub fn make_room(&mut self, keyboard: Option<(i32, i32, i32, i32)>) {
        let m = &self.m;
        let free = keyboard.map_or(m.h, |r| smooth_core::layout::above_keyboard((m.x, m.y, m.x + m.w, m.y + m.h), r));
        self.ctx.h = free as f32 / self.scale;
    }
    fn whole_screen(&self) -> (f32, f32) {
        (self.m.w as f32, self.m.h as f32)
    }
    pub fn seat(&self, r: Rect) -> Seat {
        self.edge.seat((self.ctx.w, self.ctx.h), r)
    }
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }
    pub fn along(&self, (sx, sy): (i32, i32)) -> f32 {
        self.edge.turn(self.desktop_point(sx, sy)).0
    }
    pub fn off_edge(&self, (sx, sy): (i32, i32)) -> i32 {
        self.edge.seat(self.whole_screen(), rect((sx - self.m.x) as f32, (sy - self.m.y) as f32, 0.0, 0.0)).off as i32
    }
    pub fn on_desktop(&self, at: (f32, f32), r: Rect) -> (i32, i32, RECT) {
        let point = |x: f32, y: f32| (self.m.x + (x * self.scale).round() as i32, self.m.y + (y * self.scale).round() as i32);
        let ((x, y), (left, top), (right, bottom)) = (point(at.0, at.1), point(r.x, r.y), point(r.right(), r.bottom()));
        (x, y, RECT { left, top, right, bottom })
    }

    pub fn restyle(&mut self, st: &State, tempo: Tempo, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let liquid = !solid && st.cfg.look.glass == smooth_core::config::Glass::Liquid;
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => Backdrop::Wallpaper(self.paper(b, liquid.then_some(st.pal.haze))?),
            None => Backdrop::Live,
        };
        let kept = self.desktop.take().filter(|d| liquid && d.lasts());
        let backdrop = if liquid {
            let wall = if let Backdrop::Wallpaper(b) = &backdrop { Some(b) } else { None };
            let (plain, haze) = (st.pal.solid, st.pal.haze);
            let desktop = match kept {
                Some(mut d) => d.dress(wall, plain, haze).map(|_| d)?,
                None => {
                    self.stirred = Instant::now();
                    self.behind_at = Some(self.stirred);
                    Desktop::new(&self.gfx, self.show, self.whole_screen(), wall, plain, haze)?
                }
            };
            let scene = desktop.scene();
            self.desktop = Some(desktop);
            Backdrop::Desktop(scene)
        } else {
            backdrop
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st), self.edge.inward(-1.0))?;
        self.style.liquid = liquid.then_some(self.scale);
        let look = &st.cfg.look;
        self.style.amount = Amount { blur: look.blur, bend: look.bend, fringe: look.fringe, flex: look.flex };
        let turned = self.dark.replace(st.pal.dark).is_some_and(|was| was != st.pal.dark);
        let time = if turned { tempo.content_in() * 2 } else { Duration::ZERO };
        self.style.fade = time;
        self.feel(st)?;
        let mut done = Ok(());
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion: *tempo, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.folder, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.notice, &mut self.cargo].into_iter().flatten())
        {
            done = done.and(s.redo(&cx, &self.style));
        }
        if let Some(b) = &self.band {
            done = done.and(b.style(&self.style, &st.pal));
        }
        for c in &self.capsules {
            done = done.and(c.glass.style(&self.style, &st.pal));
        }
        done = done.and(self.touch.tint(Self::glow(st)));
        self.style.fade = Duration::ZERO;
        self.target = None;
        if let Some((l, _)) = self.line.take() {
            self.bars.Children()?.Remove(&l.visual)?;
        }
        done
    }

    fn surfaces(&self) -> impl Iterator<Item = &Surface> {
        self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.folder, &self.sheet, &self.menu, &self.tip, &self.notice].into_iter().flatten()).chain(self.leaving.iter().map(|l| &l.0))
    }

    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.forget_strip();
            return;
        }
        let deep = (layout::strip(st) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, self.edge, deep);
    }
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || !smooth_platform::taskbar::calm(Duration::from_secs(1)) {
            return;
        }
        let deep = (layout::strip(st) * self.scale).round() as i32;
        let Some(work) = smooth_platform::taskbar::work_area(self.m.id) else { return };
        if ask_again(&mut self.strip_tries, smooth_platform::taskbar::strip_uncovered(work, &self.m, self.edge, deep)) {
            self.strip = None;
            self.reserve(st, true);
        }
    }
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let r = strip_rect(&self.m, self.edge, ((st.cfg.bar.distance + views::bar::PILL_H) * self.scale).round() as i32);
        (r.left, r.top, r.right, r.bottom)
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_tries = 0;
    }

    fn whole(&self, st: &State) -> bool {
        let wanted = match st.cfg.bar.backing {
            Backing::Off => false,
            Backing::Filled => self.filled,
            Backing::Always => !self.kept_off,
        };
        wanted && self.side == Side::Here
    }
    fn band_place(&self, st: &State, over: f32) -> Rect {
        let (all, deep) = (self.whole_screen(), (layout::strip(st) * self.scale).round());
        self.edge.place(all, Seat { at: -over, len: self.edge.turn(all).0 + 2.0 * over, off: -over, deep: deep + over })
    }
    pub fn on_band(&self, st: &State, x: f32, y: f32) -> bool {
        self.whole(st) && self.band_place(st, 0.0).contains(x * self.scale, y * self.scale) || self.capsule_places().any(|r| r.contains(x, y))
    }
    fn feel(&self, st: &State) -> Result<()> {
        let live = matches!(self.style.backdrop, Backdrop::Live) && self.side == Side::Here;
        if live {
            let (all, off) = (self.whole_screen(), (layout::strip(st) + REACH - 2.0) * self.scale);
            let r = self.edge.place(all, Seat { at: self.edge.turn(all).0 / 2.0, off, ..Default::default() });
            self.feeler.SetOffset(Vector3 { X: r.x.round(), Y: r.y.round(), Z: 0.0 })?;
            if let (Err(_), Ok(b)) = (self.feeler.Brush(), self.gfx.compositor.CreateHostBackdropBrush()) {
                self.feeler.SetBrush(&b)?;
            }
        }
        self.feeler.SetIsVisible(live)
    }
    fn flat(&self, r: Rect) -> bool {
        self.edge.turn((r.w, r.h)).1 <= views::bar::PILL_H
    }
    fn unite(&mut self, st: &State, motion: Motion) -> Result<()> {
        let (whole, time) = (self.whole(st), motion.popover());
        if whole && self.band.is_none() {
            let b = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            b.style(&self.style, &st.pal)?;
            b.flat()?;
            self.bars.Children()?.InsertAtBottom(&b.root)?;
            self.band = Some(b);
        }
        if let Some(b) = &self.band {
            b.move_to(Shape { rect: self.band_place(st, 4.0), radius: 0.0 }, None)?;
            match (whole, b.visible()) {
                (true, false) => b.fade_in(time)?,
                (false, true) => b.fade_out(time)?,
                _ => {}
            }
        }
        if self.side == Side::Gone && self.band.is_some() {
            return Ok(());
        }
        let time = if self.band.is_some() { time } else { Duration::ZERO };
        for (i, s) in &self.bar {
            let flat = matches!(s.what, What::Island(_)) && self.flat(s.rect) && self.loose != Some(*i);
            if !self.joins(*i) {
                s.glass.bare(whole && flat, time)?;
            }
        }
        self.capsules.iter().try_for_each(|c| c.glass.bare(whole && self.flat(c.rect), time))
    }

    fn trace(&mut self, st: &State, motion: Motion) -> Result<()> {
        let (wanted, time) = (st.cfg.bar.line && !self.kept_off, motion.popover());
        if self.side == Side::Gone {
            if !wanted {
                self.hide_at = self.hide_at.or((!self.out).then(|| Instant::now() + time));
            } else if self.out {
                self.wake();
            } else {
                self.hide_at = None;
            }
        }
        if !wanted || self.side == Side::Here {
            return self.line.as_ref().map_or(Ok(()), |l| l.0.hide(time));
        }
        let color = if st.alerts(self.m.id) { st.pal.warn } else { st.pal.accent.alpha(0.8) };
        if self.line.is_none() {
            let f = Frame::new(&self.gfx, (self.m.w as f32, self.m.h as f32), 0.0, color)?;
            self.bars.Children()?.InsertAtBottom(&f.visual)?;
            self.line = Some((f, color));
        }
        let Some((line, was)) = &mut self.line else { return Ok(()) };
        if std::mem::replace(was, color) != color {
            line.color(&self.gfx, color)?;
        }
        const SIZE: (f32, f32) = (120.0, 3.0);
        let place = Seat { at: layout::alone(st, self.ctx, SIZE.0), len: SIZE.0, off: SIZE.1, deep: SIZE.1 };
        line.go(px(self.edge.place((self.ctx.w, self.ctx.h), place), self.scale), SIZE.1 * self.scale / 2.0, None, time)
    }

    pub fn refresh(&mut self, st: &State, tempo: Tempo, shown: &Shown, dirty: u64) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, window, menu, tip) = (mine(&shown.panel), mine(&shown.window), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let id = self.m.id;
        let owner = |w: &What| grows_from(st, w).filter(|o| st.islands_on(id).any(|i| i == *o));
        let grown = panel.as_ref().and_then(|p| Some((owner(&p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let edge = self.edge;
        let mut places = arrange(st, &sh, &mut self.ctx, panel.as_ref(), grown);
        if let Some(what @ What::Quick(Quick::Tray | Quick::Main)) = panel.as_ref().map(|p| &p.what) {
            if let Some(x) = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == *what).map(|s| s.rect.x) {
                layout::hold(st, self.ctx, &mut places, Island::Status, x);
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1 = edge.slide(p.1, layout::alone(st, self.ctx, edge.turn((p.1.w, p.1.h)).0));
            }
        }
        self.depth = layout::strip(st);
        if self.whole(st) {
            let (x, y) = edge.inward(-layout::sink(st));
            for (_, r) in places.iter_mut().filter(|p| edge.upright() || p.1.h <= views::bar::PILL_H) {
                *r = r.offset(x, y);
            }
        }
        let capsules = layout::capsules(st, self.ctx, &places, grown.map(|g| g.0));
        let held = shown.held.filter(|h| h.2 == self.m.id);
        self.loose = held.map(|h| h.0);
        if let Some((i, at, _)) = held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                let (len, all) = (edge.turn((p.1.w, p.1.h)).0, edge.turn((self.ctx.w, self.ctx.h)).0);
                p.1 = edge.slide(p.1, (at - len / 2.0).clamp(0.0, (all - len).max(0.0)));
            }
        }
        let grow = edge.anchor();
        let foot = |r: Rect| (r.x + r.w * grow.0, r.y + r.h * grow.1);
        let (side, scale) = (self.side, self.scale);
        let source = |w: &What, bar: &[(Island, Surface)]| {
            let i = panel_owner(st, w).filter(|i| edge.upright() && *w != What::Start && side.shows(*i))?;
            let r = bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)?;
            Some(Shape { rect: solid(r, scale), radius: views::radius(st, &What::Island(i), (r.w, r.h)) * scale })
        };
        let source_was = panel.as_ref().and_then(|p| source(&p.what, &self.bar));
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion: *tempo, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut failed = Ok(());
        let mut note = |r: Result<()>| {
            if failed.is_ok() {
                failed = r;
            }
        };
        let mut shut = false;
        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|w| grows_from(st, w) == Some(*i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    let motion = tempo.between(&s.what, &what);
                    shut |= !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    let spring = match panel {
                        _ if held || unseen => None,
                        _ if views::glides(&s.what, &what) => motion.glide(),
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    let mut update = || -> Result<()> {
                        let painted = s.update(&cx, &what, *r, dirty, spring);
                        if opens || held {
                            s.glass.lift((0.0, 0.0), motion.feedback())?;
                            if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                                self.bars.Children()?.Remove(&c.visual)?;
                                self.bars.Children()?.InsertAtTop(&c.visual)?;
                            }
                        }
                        if *i == Island::Apps {
                            let open = panel.as_ref().is_some_and(|p| p.what == What::Start);
                            s.each(&cx, |cx, p, _| p.turn(cx, open))?;
                        }
                        painted
                    };
                    note(update());
                    self.bar.push((*i, s));
                }
                None => {
                    let slides = *i == Island::Pill && what == What::Island(*i);
                    let make = || -> Result<(Surface, Carrier)> {
                        let s = Surface::new(&cx, &self.style, size, &what, *r, grow)?;
                        let c = Carrier::new(&self.gfx, &s.glass)?;
                        self.bars.Children()?.InsertAtTop(&c.visual)?;
                        Ok((s, c))
                    };
                    let motion = tempo.of(&what);
                    let enter = |s: &Surface, c: &Carrier| -> Result<()> {
                        if first || slides || !self.side.shows(*i) {
                            c.stow()?;
                            s.glass.show()?;
                            if !first && self.side.shows(*i) {
                                c.enter(self.away(st, *r, 0.0, 0.5), motion.emerge(0.4), motion.content_out(), motion.content_out())?;
                            }
                            return Ok(());
                        }
                        let from = if *i == Island::Pill { (foot(*r).0 * self.scale, foot(*r).1 * self.scale) } else { px(*r, self.scale).center_point() };
                        s.glass.pop_in(from, motion.popover(), motion.panel())
                    };
                    match make() {
                        Ok((s, c)) => {
                            note(enter(&s, &c));
                            self.carriers.push((*i, c));
                            self.bar.push((*i, s));
                        }
                        Err(e) => note(Err(e)),
                    }
                }
            }
        }
        if shut {
            self.freshen();
        }
        for (i, s) in old {
            let motion = tempo.of(&s.what);
            note(s.glass.pop_out(motion.popover(), motion.retreat()));
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            if let (Island::Pill, Some(c)) = (i, &c) {
                note(c.leave(self.away(st, s.rect, 0.0, 0.72), motion.sink(), Duration::ZERO, motion.popover(), None));
            }
            self.leaving.push((s, c));
        }

        let motion = tempo.area(Area::Bar);
        note(self.merge(st, tempo, capsules, grow, unseen));
        note(self.unite(st, motion));
        note(self.trace(st, motion));
        note(self.feel(st));
        if first {
            self.carry(st, tempo, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion: *tempo, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };

        let floating = panel.clone().filter(|p| owner(&p.what).is_none()).map(|p| Panel { from: layout::anchored(&p.what, p.from, &places), ..p });
        let at_bar = st.cfg.switcher.place == SwitcherAt::Bar && panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let from = if floating.as_ref().is_some_and(|p| in_the_middle(&p.what) && !at_bar || centred(st, &p.what)) { (0.5, 0.5) } else { grow };
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| place_of(st, &sh, cx.ctx, p, apps, shown.shift);
        let news = self.told.is_some() && !panel.as_ref().is_some_and(|p| matches!(p.what, What::Shot | What::Code));
        let news = news.then(|| {
            let open = panel.as_ref().map(|p| places.iter().find(|i| Some(i.0) == grows_from(st, &p.what)).map_or_else(|| rect_of(p), |i| i.1));
            layout::notice(st, cx.ctx, views::size(st, &sh, cx.ctx, &What::Notice), open)
        });
        let motion = tempo.of(&What::Notice);
        match (self.notice.as_mut(), news) {
            (Some(s), Some(r)) => note(s.update(&cx, &What::Notice, r, dirty, motion.glide())),
            (None, Some(r)) => {
                let (up, along) = (r.cy() < cx.ctx.h / 2.0, st.cfg.alerts.position.place().map_or(0.5, |p| p.1));
                let make = || -> Result<Surface> {
                    let s = Surface::new(&cx, &self.style, size, &What::Notice, r, (along, if up { 0.0 } else { 1.0 }))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    Ok(s)
                };
                match make() {
                    Ok(s) => {
                        let from = (r.x + r.w * along, if up { r.y } else { r.bottom() });
                        note(s.glass.pop_in((from.0 * self.scale, from.1 * self.scale), motion.popover(), motion.panel()));
                        self.notice = Some(s);
                    }
                    Err(e) => note(Err(e)),
                }
            }
            (Some(_), None) => {
                let s = self.notice.take().unwrap();
                note(s.glass.pop_out(motion.popover().mul_f32(0.8), motion.retreat()));
                self.leaving.push((s, None));
            }
            (None, None) => {}
        }
        let mut folder = None;
        if let Some((p, f)) = panel.as_ref().filter(|p| p.what == What::Start).zip(st.start_folder()) {
            let from = grown.and_then(|(i, _)| self.island(i)).unwrap_or_else(|| rect_of(p));
            folder = Some(Panel { what: What::StartFolder(f.id), monitor: p.monitor, from });
        }
        let turned = folder.as_ref().map(|p| &p.what).xor(self.folder.as_ref().map(|s| &s.what));
        let folder_icon = turned.and_then(|w| {
            let What::StartFolder(id) = w else { return None };
            self.surface(grown.map_or(Slot::Pop, |(i, _)| Slot::Bar(i)))?.folder_icon(*id, self.scale)
        });
        let slots = [
            (&mut self.pop, floating, from, &self.panels),
            (&mut self.sheet, window, (0.5, 0.5), &self.windows),
            (&mut self.folder, folder, (0.5, 0.5), &self.panels),
            (&mut self.menu, menu, (0.0, 0.0), &self.panels),
            (&mut self.tip, tip, grow, &self.panels),
        ];
        for (slot, want, anchor, layer) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let (r, motion) = (rect_of(&p), tempo.of(&p.what));
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    note(s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) }));
                }
                (None, Some(p)) => {
                    let (r, motion) = (rect_of(&p), tempo.of(&p.what));
                    if matches!(p.what, What::StartFolder(_)) {
                        let mut make = || -> Result<Surface> {
                            let s = match self.leaving.iter().position(|(s, _)| s.what == p.what) {
                                Some(i) => {
                                    let mut s = self.leaving.remove(i).0;
                                    layer.Children()?.Remove(&s.glass.root)?;
                                    s.update(&cx, &p.what, r, views::topic::ALL, motion.panel())?;
                                    s
                                }
                                None => Surface::new(&cx, &self.style, size, &p.what, r, anchor)?,
                            };
                            layer.Children()?.InsertAtTop(&s.glass.root)?;
                            s.unfold(&cx, folder_icon)?;
                            Ok(s)
                        };
                        match make() {
                            Ok(s) => *slot = Some(s),
                            Err(e) => note(Err(e)),
                        }
                        continue;
                    }
                    let make = || -> Result<Surface> {
                        let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                        layer.Children()?.InsertAtTop(&s.glass.root)?;
                        Ok(s)
                    };
                    let s = match make() {
                        Ok(s) => s,
                        Err(e) => {
                            note(Err(e));
                            continue;
                        }
                    };
                    if let Some(from) = source_was.filter(|_| panel.as_ref().is_some_and(|open| open.what == p.what)) {
                        note(s.unfold(&cx, Some(from)));
                        *slot = Some(s);
                        continue;
                    }
                    let at = match &p.what {
                        What::Menu(_) => (p.from.right(), p.from.bottom()),
                        What::Shot | What::Code => (p.from.cx(), p.from.cy()),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        What::Switcher => foot(r),
                        _ => edge.turn((edge.turn(p.from.center_point()).0, edge.turn(foot(r)).1)),
                    };
                    let at = (at.0 * self.scale, at.1 * self.scale);
                    note(if p.what == What::Switcher { s.glass.rise(at, motion.popover(), motion.panel()) } else { s.glass.pop_in(at, motion.popover(), motion.panel()) });
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    let motion = tempo.of(&s.what);
                    note(match s.what {
                        What::StartFolder(_) => s.fold(motion, folder_icon),
                        _ => match source(&s.what, &self.bar) {
                            Some(to) => s.fold(motion, Some(to)),
                            None => s.glass.pop_out(motion.popover().mul_f32(0.8), motion.retreat()),
                        },
                    });
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        note(self.haul(st, tempo, shown.cargo.as_ref(), dirty));
        self.mask(st);
        failed
    }

    fn carried(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.carried(c).is_some()
    }
    pub fn haul(&mut self, st: &State, tempo: Tempo, cargo: Option<&Cargo>, dirty: u64) -> Result<()> {
        let motion = tempo.area(Area::Previews);
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion: *tempo, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.carried(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                let shown = s.glass.show();
                self.cargo = Some(s);
                shown?;
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                let gone = s.glass.pop_out(motion.popover(), motion.retreat());
                self.leaving.push((s, None));
                gone?;
            }
            (None, None) => {}
        }
        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    pub fn nest(&self) -> Option<Rect> {
        let s = self.seat(self.pop.as_ref()?.rect);
        let r = self.edge.place((self.ctx.w, self.ctx.h), Seat { off: 0.0, deep: s.far(), ..s });
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    pub fn settle(&self, st: &State) {
        let surfaces = self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.folder, &self.sheet, &self.menu, &self.tip, &self.notice, &self.cargo].into_iter().flatten());
        for g in surfaces.map(|s| &s.glass).chain(self.capsules.iter().map(|c| &c.glass)) {
            let _ = g.settle();
        }
        self.carry(st, Tempo::new(&st.cfg.look, false, true), None, |i| self.side.shows(i).then_some(true));
    }

    fn strip(&self) -> i32 {
        (2.0 * self.scale).round().max(2.0) as i32
    }

    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.covers {
            v.push((0, 0, self.m.w, self.m.h, 0));
        }
        if self.side != Side::Here && !self.kept_off {
            let r = strip_rect(&Monitor { x: 0, y: 0, ..self.m.clone() }, self.edge, self.strip());
            v.push(match self.edge {
                Edge::Right => (r.left, r.top + self.spared, r.right, r.bottom, 0),
                _ => (r.left, r.top, r.right - self.spared, r.bottom, 0),
            });
        }
        if self.whole(st) {
            let r = self.band_place(st, 0.0);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for r in self.capsule_places() {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.folder, &self.sheet, &self.menu, &self.notice].into_iter().flatten()) {
            let r = solid(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, (s.rect.w, s.rect.h)) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let (screen, margin) = ((self.ctx.w, self.ctx.h), st.cfg.bar.distance + 1.0);
        let (s, whole) = (self.seat(r), self.edge.turn(screen).0);
        let (mut from, mut to, mut deep) = (s.at, s.end(), s.off + s.deep / 2.0);
        if i == Island::Pill && self.edge.upright() {
            let half = views::bar::pill_slot(st, &self.gfx.shared) / 2.0;
            (from, to, deep) = (from.min(s.middle() - half), to.max(s.middle() + half), s.off.min(st.cfg.bar.distance) + views::bar::PILL_H);
        }
        if from < margin {
            from = 0.0;
        }
        if to > whole - margin {
            to = whole;
        }
        self.edge.place(screen, Seat { at: from, len: to - from, off: 0.0, deep })
    }

    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Folder, &mut self.folder), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu), (Slot::Notice, &mut self.notice)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Folder => self.folder.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Notice => self.notice.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    pub fn drag_sheet(&mut self, st: &State, tempo: Tempo, by: (f32, f32)) -> Option<(f32, f32)> {
        let ctx = self.ctx;
        self.with(st, tempo, Slot::Sheet, |cx, s| {
            let size = (s.rect.w, s.rect.h);
            let (r, rest, what) = (layout::shifted(ctx, size, by), layout::middle(ctx, size), s.what.clone());
            s.update(cx, &what, r, 0, None).ok().map(|_| (r.x - rest.x, r.y - rest.y))
        })
        .flatten()
    }
    pub fn with<R>(&mut self, st: &State, tempo: Tempo, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion: *tempo, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Folder => self.folder.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Notice => self.notice.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    pub fn tray_drop(&self, st: &State, (x, y): (f32, f32), key: &str, pinned: bool) -> TrayDrop {
        let panels = [&self.menu, &self.sheet, &self.pop].into_iter().flatten().chain(self.bar.iter().map(|b| &b.1).filter(|s| !matches!(s.what, What::Island(_))));
        if let Some(s) = panels.into_iter().find(|s| s.rect.contains(x, y)) {
            let over = s.page.out.spots.iter().find(|p| p.drag.is_some() && p.r.inset(-2.0, -2.0).offset(s.rect.x, s.rect.y).contains(x, y));
            return over.and_then(|p| p.drag.clone()).map_or(TrayDrop::Keep, TrayDrop::Among);
        }
        let islands = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect);
        let Some(all) = islands.reduce(|a, r| rect(a.x.min(r.x), a.y.min(r.y), a.right().max(r.right()) - a.x.min(r.x), a.bottom().max(r.bottom()) - a.y.min(r.y))) else { return TrayDrop::Keep };
        if !all.inset(-12.0, -12.0).contains(x, y) {
            return if pinned { TrayDrop::Out } else { TrayDrop::Keep };
        }
        let others: Vec<&String> = st.cfg.bar.tray_pins.iter().filter(|k| *k != key && st.tray.iter().any(|t| t.available() && t.pin_key == **k)).collect();
        if others.is_empty() {
            return if pinned { TrayDrop::Keep } else { TrayDrop::Pin(None) };
        }
        let Some(tray) = self.surface(Slot::Bar(Island::Tray)).filter(|s| s.rect.inset(-14.0, -14.0).contains(x, y)) else { return TrayDrop::Keep };
        let along = |p: (f32, f32)| self.edge.turn(p).0;
        let centres = tray.page.out.spots.iter().filter_map(|p| Some((p.drag.as_ref()?, along(p.r.offset(tray.rect.x, tray.rect.y).center_point())))).filter(|p| p.0 != key);
        TrayDrop::Pin(centres.filter(|p| p.1 > along((x, y))).map(|p| p.0.clone()).next())
    }
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Folder, Slot::Pop, Slot::Notice];
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)).chain([Slot::Sheet]));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                if !self.to_the_edge(st, i, f.rect).contains(x, y) {
                    return None;
                }
                let ((at, _), (len, deep)) = (self.edge.turn((x - f.rect.x, y - f.rect.y)), self.edge.turn((f.rect.w, f.rect.h)));
                let inside = if self.edge.upright() { deep.min(views::bar::PILL_H) } else { deep } / 2.0;
                let at = if (0.0..len).contains(&at) { at } else { at.clamp(inside, (len - inside).max(inside)) };
                let r = self.edge.place((f.rect.w, f.rect.h), Seat { at, off: inside, ..Default::default() });
                Some((r.x, r.y))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn edge(&self, s: Slot, x: f32, y: f32) -> Option<f32> {
        let f = self.surface(s)?;
        f.page.edge(x - f.rect.x, y - f.rect.y)
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }
    pub fn resting_island(&self, st: &State, i: Island) -> Option<Rect> {
        let mut ctx = self.ctx;
        layout::islands(st, &self.gfx.shared, &mut ctx, None).into_iter().find(|(k, _)| *k == i).map(|(_, r)| r)
    }

    pub fn resting(&self, st: &State, i: Island) -> Option<Rect> {
        let (_, s) = self.bar.iter().find(|b| b.0 == i)?;
        Some(if matches!(s.what, What::Island(_)) { s.rect } else { layout::foot(st, s.rect) })
    }
    pub fn anchor(&self, st: &State) -> Rect {
        let nothing = Seat { at: layout::alone(st, self.ctx, 0.0), off: st.cfg.bar.distance, ..Default::default() };
        self.island(Island::Pill).unwrap_or_else(|| self.edge.place((self.ctx.w, self.ctx.h), nothing))
    }

    pub fn magnify(&mut self, at: Option<(f32, f32)>, motion: Motion) {
        self.moved = Instant::now();
        if let Some(at) = at {
            self.lens_to(at);
        }
        let _ = self.lens.strength(at.is_some() as u8 as f32, motion.popover());
    }
    pub fn lens_to(&self, (x, y): (f32, f32)) {
        let r = self.island(Island::Apps).unwrap_or_default();
        let _ = self.lens.follow(self.edge.turn((x - r.x, y - r.y)).0 * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for s in self.bar.iter().map(|b| &b.1).chain(&self.pop) {
            s.pages().for_each(|p| p.levels(v, time));
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave()) || self.pop.as_ref().is_some_and(|s| s.page.has_wave())
    }

    fn away(&self, st: &State, r: Rect, pull: f32, scale: f32) -> Away {
        let far = if self.edge.upright() { r.w.max(views::bar::PILL_H) + 22.0 } else { 68.0 } + st.cfg.bar.distance;
        let ((x, y), (dx, dy)) = (self.edge.inward(-far * self.scale), self.edge.turn((pull, 0.0)));
        Away { x: x + dx, y: y + dy, scale }
    }
    fn carry(&self, st: &State, tempo: Tempo, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let motion = tempo.area(Area::Bar);
        let cx = Cx { gfx: &self.gfx, st, pal: &st.pal, tempo, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, win: self.show };
        let x = from.unwrap_or(self.edge.turn((self.ctx.w, self.ctx.h)).0 / 2.0);
        let far = |s: Seat| if self.alone { 0.0 } else { (s.at - x).max(x - s.end()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(self.seat(self.united(l.0, l.1.rect)))).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let whole = self.united(i, s.rect);
            let shared = self.capsules.iter().find(|c| c.lead() == Some(i)).map(|c| &c.carrier);
            let carriers = || [Some(c), shared].into_iter().flatten();
            let place = self.seat(whole);
            let f = far(place);
            let pull = if self.alone { 0.0 } else { ((x - place.middle()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let near = (1.0 - f / 600.0).max(0.0);
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let at = x - self.seat(s.rect).at;
                    let _ = s.pages().try_for_each(|p| p.emerge(&cx, at, after));
                }
                carriers().try_for_each(|c| c.enter(self.away(st, whole, pull, 0.66 - 0.36 * near), motion.emerge(near), after, motion.content_out()))
            } else {
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                let run_up = motion.run_up(near).filter(|_| !self.alone && !self.kept_off);
                carriers().try_for_each(|c| c.leave(self.away(st, whole, pull * 0.6, 0.72), motion.sink(), after, motion.sinking(), run_up))
            };
        }
        longest + motion.sinking()
    }

    pub fn step_aside(&mut self, st: &State, tempo: Tempo, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        self.moved = Instant::now();
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        self.part_pill();
        let time = self.carry(st, tempo, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                self.lift_up(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        self.out = false;
        self.stir();
        self.behind_at = self.desktop.is_some().then(Instant::now);
        win::visible(self.show, true);
        self.lift_up(self.show);
        self.lift_up(self.input);
    }
    pub fn keep_off(&mut self, st: &State, on: bool) -> bool {
        let news = std::mem::replace(&mut self.kept_off, on) != on;
        if news {
            self.mask(st);
        }
        news
    }
    pub fn cover(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.covers, on) != on {
            if on {
                self.lift_up(self.input);
            }
            self.mask(st);
        }
    }
    pub fn corner(&self) -> (i32, i32, i32, i32) {
        let (m, right) = (&self.m, self.m.x + self.m.w);
        match self.edge {
            Edge::Right => (right - self.strip(), m.y, right, m.y + buttons(self.edge, m.scale, m.h)),
            _ => (right - buttons(self.edge, m.scale, m.w), m.y, right, m.y + self.strip()),
        }
    }
    pub fn spare(&mut self, st: &State, on: bool) {
        let w = if on { buttons(self.edge, self.m.scale, self.m.w.min(self.m.h)) } else { 0 };
        if std::mem::replace(&mut self.spared, w) != w {
            self.mask(st);
        }
    }
    pub fn spares(&self, (x, y): (i32, i32)) -> bool {
        self.side != Side::Here && if self.edge == Edge::Right { y < self.m.y + self.spared } else { x >= self.m.x + self.m.w - self.spared }
    }
    pub fn touched(&mut self, motion: Motion, at: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone && (self.out || self.hide_at.is_some()) {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let r = self.edge.place(self.whole_screen(), Seat { at: at * self.scale, ..Default::default() });
        let _ = self.touch.at(r.x, r.y, time);
    }
    pub fn lift(&self, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let by = if up && !motion.reduced { (3.0 * self.scale).round() } else { 0.0 };
        let _ = s.glass.lift(self.edge.inward(by), motion.follow());
    }
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        let apart = st.notice(self.m.id) == Some(Pill::Shot);
        if !apart && (st.pill(self.m.id) != Pill::Shot || self.edge.upright() && !st.pill_lies(self.m.id)) {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let slot = if apart { Slot::Notice } else { Slot::Bar(Island::Pill) };
        let pill = self.surface(slot).filter(|s| !time.is_zero() && (apart || self.side.shows(Island::Pill) && matches!(s.what, What::Island(_))))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    fn icon_place(&self, app: &str) -> Option<Rect> {
        let s = self.surface(Slot::Bar(Island::Apps)).filter(|_| self.side.shows(Island::Apps))?;
        s.page.out.sprites.iter().find(|p| p.key == app).map(|p| px(p.r.offset(s.rect.x, s.rect.y), self.scale))
    }
    pub fn watch(&mut self, h: Option<isize>) {
        if self.watched.as_ref().map(|w| w.source) != h {
            self.watched = h.and_then(|h| Watch::new(&self.gfx, self.show, h, Instant::now()).ok());
        }
    }
    pub fn genie(&mut self, st: &State, time: Duration, source: isize, seen: Rect, app: &str, way: Way) -> bool {
        if time.is_zero() || self.side == Side::Gone {
            return false;
        }
        if self.genies.iter().any(|g| g.source == source && g.way == way) {
            return true;
        }
        let to = self.icon_place(app).unwrap_or_else(|| {
            let (all, size) = (self.whole_screen(), st.cfg.bar.icon_size * self.scale);
            self.edge.place(all, Seat { at: (self.edge.turn(all).0 - size) / 2.0, len: size, off: -size, deep: size })
        });
        let shadow = if wins::at(source).is_some_and(|a| a.1) { 0.0 } else { self.scale };
        let path = Path { from: seen.offset(-self.m.x as f32, -self.m.y as f32), to, time, shadow };
        let running = self.genies.iter().position(|g| g.source == source);
        let last = match way {
            Way::In => self.watched.as_ref().filter(|w| w.source == source).and_then(|w| w.picture(seen)),
            Way::Out => running.and_then(|i| self.genies[i].picture()).or_else(|| self.kept.get(&source).cloned()),
        };
        let made = match (last.filter(|p| p.lasts(&self.gfx)), way) {
            (Some(last), _) => Genie::painted(&self.gfx, source, last, path, way),
            (None, _) => Genie::taken(&self.gfx, self.show, source, path, way),
        };
        let Some(mut g) = made.ok().filter(|g| self.windows.Children().and_then(|k| k.InsertAtBottom(&g.root)).is_ok()) else { return false };
        if let Some(i) = running {
            let old = self.genies.remove(i);
            let _ = old.root.Parent().and_then(|p| p.Children()?.Remove(&old.root));
        }
        let seen = there(&g);
        g.step(Instant::now(), seen);
        self.genies.push(g);
        self.span(self.full());
        true
    }
    pub fn land(&self, motion: Motion) {
        let pill = || self.surface(Slot::Bar(Island::Pill)).filter(|_| self.side.shows(Island::Pill));
        if let Some(s) = self.notice.as_ref().or_else(pill).filter(|_| !motion.reduced) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    fn full(&self) -> i32 {
        if self.edge.upright() {
            self.m.w
        } else {
            self.m.h
        }
    }
    fn span(&mut self, deep: i32) {
        if deep != self.reach {
            self.reach = deep;
            let r = strip_rect(&self.m, self.edge, deep);
            win::place(self.show, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    fn fit(&mut self, now: Instant) -> Option<Instant> {
        let open = [&self.pop, &self.folder, &self.sheet, &self.menu, &self.tip, &self.notice, &self.cargo].into_iter().any(|s| s.is_some())
            || self.desktop.is_some()
            || !self.genies.is_empty()
            || self.bar.iter().any(|b| !matches!(b.1.what, What::Island(_)))
            || !self.leaving.is_empty()
            || !self.fading_drags.is_empty()
            || self.shot_flight.is_some()
            || self.held.is_some()
            || self.target.iter().flatten().any(|f| f.at().is_some());
        let furthest = self.bar.iter().map(|b| self.seat(b.1.rect).far()).fold(self.depth, f32::max);
        let rest = (!open).then(|| ((furthest + REACH) * self.scale).ceil() as i32);
        let left = self.bar.iter().map(|b| b.1.glass.left(now)).max().unwrap_or_default();
        let h = |still| smooth_core::layout::show_height(self.reach, rest, self.full(), still);
        let (to, then) = (h(left.is_zero()), h(true));
        self.span(to);
        (to != then).then(|| now + left)
    }

    fn freshen(&self) {
        if matches!(self.style.backdrop, Backdrop::Live) {
            for (_, s) in &self.bar {
                let _ = s.glass.freshen();
            }
        }
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.folder, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.notice, &mut self.cargo].into_iter().flatten())
        {
            soon(s.tick(now));
        }
        soon(self.rest(now));
        soon(self.band.as_ref().and_then(|b| b.tick(now).ok().flatten()));
        let mut gone = false;
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            let keep = s.glass.leaving();
            if !keep {
                gone |= !matches!(s.what, What::Tip(_));
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => s.glass.root.Parent().and_then(|p| p.Children()?.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if gone {
            self.freshen();
        }
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        let mut busy = None;
        self.genies.retain_mut(|g| {
            let t = g.step(now, there(g));
            if g.lands(now) || (t.is_none() && g.waits()) {
                wins::activate(g.source);
            }
            busy = busy.max(t);
            if t.is_none() {
                if let Some(p) = g.picture().filter(|_| g.way == Way::In) {
                    self.kept.insert(g.source, p);
                }
                let _ = g.root.Parent().and_then(|p| p.Children()?.Remove(&g.root));
            }
            t.is_some()
        });
        soon(busy);
        let moving = busy.or_else(|| self.surfaces().any(|s| s.glass.moving(now)).then(|| now + Duration::from_millis(100)));
        if let Some(w) = &mut self.watched {
            if let Some(t) = moving {
                w.wait(t);
            }
            match w.step(&self.gfx, self.show, !wins::minimized(w.source), now) {
                Ok(t) => soon(Some(t)),
                Err(_) => self.watched = None,
            }
        }
        if busy.is_some() {
            self.behind_at = self.behind_at.max(busy);
        }
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            self.stir();
            self.out = true;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        if busy.is_none() && (self.behind_at.is_some_and(|t| now >= t) || self.uncovered(now)) {
            self.look_behind(now);
        }
        soon(self.behind_at);
        soon(self.fit(now));
        next
    }
    pub fn raise(&self) {
        if !self.out {
            self.lift_up(self.show);
        }
        if self.side != Side::Gone || !self.kept_off {
            self.lift_up(self.input);
        }
    }
    fn lift_up(&self, h: isize) {
        if self.guest != 0 && smooth_platform::wins::exists(self.guest) {
            win::below(h, self.guest);
        } else {
            win::raise(h);
        }
    }
    pub fn make_way(&mut self, guest: isize) {
        if std::mem::replace(&mut self.guest, guest) != guest {
            self.raise();
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.genies.iter().filter(|g| g.waits()).for_each(|g| wins::activate(g.source));
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

fn there(g: &Genie) -> bool {
    match g.way {
        Way::In => !wins::minimized(g.source),
        Way::Out => wins::in_front(g.source),
    }
}

fn pixels(r: Rect, scale: f32, (x, y): (i32, i32)) -> Option<[i16; 4]> {
    let at = |from: i32, v: f32| i16::try_from(from + (v * scale).round() as i32).ok();
    Some([at(x, r.x)?, at(y, r.y)?, at(x, r.right())?, at(y, r.bottom())?])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_icon_has_a_place_on_the_desktop() {
        let icon = rect(300.0, 20.0, 24.0, 24.0);
        assert_eq!(pixels(icon, 1.25, (-1920, 120)), Some([-1545, 145, -1515, 175]));
        assert_eq!(pixels(icon, 1.5, (0, -1080)), Some([450, -1050, 486, -1014]));
        assert_eq!(pixels(icon, 1.0, (32700, 0)), None, "never at the other end of the desktop");
    }
    #[test]
    fn a_lost_strip_is_asked_for_a_few_times_only() {
        let mut tries = 0;
        assert!(!ask_again(&mut tries, false));
        let asked = (0..600).filter(|_| ask_again(&mut tries, true)).count();
        assert_eq!(asked, STRIP_TRIES as usize);
        assert!(!ask_again(&mut tries, false));
        assert!(ask_again(&mut tries, true));
    }
    #[test]
    fn the_buttons_of_a_window_follow_the_scaling_of_its_screen() {
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|k| buttons(Edge::Top, k, 3840)), [138, 173, 207, 276]);
        assert_eq!(buttons(Edge::Top, 2.0, 200), 200);
        assert_eq!(buttons(Edge::Right, 1.5, 2160), 72, "an upright bar only leaves their height");
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            for what in [What::Quick(Quick::Main), What::Weather] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Status));
            }
            for i in [Island::Memory, Island::Cpu, Island::Gpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper] {
                assert_eq!(grows_from(&st, &What::Widget(i)), (!floating).then_some(i), "{i:?}");
            }
            assert_eq!(grows_from(&st, &What::Widget(Island::Apps)), None);
            assert_eq!(grows_from(&st, &What::Windows("app".into())), None);
        }
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            assert_eq!([What::Home, What::Quick(Quick::Main), What::Widget(Island::Cpu)].map(|w| grows_from(&st, &w)), [None; 3]);
        }
    }
    #[test]
    fn a_pill_never_lies_on_what_is_open_beside_an_upright_bar() {
        let sh = Gfx::fonts().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        for (edge, w, h) in [(Edge::Left, 1920.0, 1080.0), (Edge::Right, 1920.0, 1080.0), (Edge::Left, 1366.0, 768.0), (Edge::Right, 1080.0, 1920.0)] {
            let mut st = State::new(Default::default(), look);
            let mut ctx = Ctx { apps: 0, monitor: 0, w, h, flat: false };
            st.cfg.bar.edge = edge;
            st.volume_until = Some(Instant::now() + Duration::from_secs(60));
            let place = |all: &[(Island, Rect)], i: Island| all.iter().find(|p| p.0 == i).map(|p| p.1).unwrap();
            let free = arrange(&st, &sh, &mut ctx, None, None);
            assert!(st.pill_lies(0) && place(&free, Island::Pill).w > views::bar::PILL_H, "it has room");
            for (what, i) in [(What::Home, Island::Pill), (What::Start, Island::Pill), (What::Quick(Quick::Main), Island::Status), (What::Weather, Island::Status)] {
                let open = Panel { what, monitor: 0, from: place(&free, i) };
                let now = arrange(&st, &sh, &mut ctx, Some(&open), None);
                let (a, b) = (place_of(&st, &sh, ctx, &Panel { from: layout::anchored(&open.what, open.from, &now), ..open.clone() }, None, (0.0, 0.0)), place(&now, Island::Pill));
                assert!(a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom(), "{edge:?} {w}x{h} {:?}: {a:?} {b:?}", open.what);
                assert!(now.iter().zip(&free).all(|(n, f)| n.0 == Island::Pill || n == f));
            }
            assert_eq!(arrange(&st, &sh, &mut ctx, None, None), free);
        }
    }
    #[test]
    fn start_opens_where_it_is_told_to() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (floating, edge) in [(false, Edge::Bottom), (true, Edge::Bottom), (true, Edge::Left)] {
            (st.cfg.bar.floating_panels, st.cfg.bar.edge) = (floating && !edge.upright(), edge);
            for at in [StartAt::Pill, StartAt::Middle, StartAt::Button] {
                st.cfg.search.start_at = at;
                assert_eq!(floats(&st, &What::Start), floating || at != StartAt::Pill);
                assert_eq!(floats(&st, &What::Home), floating, "the others do not care");
            }
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
