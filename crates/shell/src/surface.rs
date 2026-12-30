use crate::state::{Act, Field, State, Tab, What};
use crate::tempo::Tempo;
use crate::ui::{draw_sprite, Ctx, Drawn, Lit, Out, Rows, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{fade, go, scale, zoom};
use smooth_compose::orb::Turn;
use smooth_compose::parts::{glide, push, soft_edges, Blob, Caret, Frame, Glow, Lens, Marquee, Wave};
use smooth_compose::play;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Orb, Pane, Preview, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Edge, Island};
use smooth_core::date::Date;
use smooth_core::start::{Target, Tile, Zone};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

mod extras;

#[derive(Clone, Copy)]
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub pal: &'a Palette,
    pub tempo: Tempo,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
    pub win: isize,
}

impl Cx<'_> {
    fn at(self, motion: Motion) -> Self {
        Cx { motion, ..self }
    }
    fn other(self) -> Self {
        Cx { pal: self.st.other.as_ref().unwrap_or(self.pal), ..self }
    }
}

const TILE: f32 = 480.0;
const PICTURE_RADIUS: f32 = 9.0;
const PUSHED: f32 = 0.3;
const GRIP: f32 = 8.0;
const ABOVE: f32 = 40.0;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}
pub fn solid(r: Rect, k: f32) -> Rect {
    rect((r.x * k).round(), (r.y * k).round(), (r.w * k).round(), (r.h * k).round())
}

fn turn(cx: &Cx) -> Duration {
    cx.motion.content_out() + cx.motion.content_in()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
    Day(usize),
}

type Gone = (ContainerVisual, Visual, Instant);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    key: u64,
    y: f32,
    h: f32,
}
fn parts(rows: Option<&Rows>, total: f32, scale: f32) -> Vec<Part> {
    let tile = (TILE * scale).round() / scale;
    let sizes: Vec<_> = match rows {
        Some(r) => r.parts.clone(),
        None => (0..(total / tile).ceil().max(1.0) as u64).map(|i| (i, tile.min(total - i as f32 * tile).max(1.0))).collect(),
    };
    let mut y = 0.0;
    let mut put = |(key, h)| {
        y += h;
        Part { key, y: y - h, h }
    };
    sizes.into_iter().map(&mut put).collect()
}

const DRAG_SIZE: f32 = views::start::ICON_SIZE + 8.0;

pub struct DragIcon {
    host: ContainerVisual,
    layer: Layer,
}

impl DragIcon {
    pub fn land(&self, x: f32, y: f32, k: f32, motion: Motion) {
        let half = DRAG_SIZE / 2.0;
        let _ = glide(&self.layer.visual, ((x - half) * k).round(), ((y - half) * k).round(), motion.follow());
        let _ = fade(&self.layer.visual, None, 0.0, motion.content_in(), Duration::ZERO);
    }

    pub fn grouping(&self, on: bool, motion: Motion) {
        let _ = fade(&self.layer.visual, None, if on { 0.0 } else { 0.85 }, motion.content_in(), Duration::ZERO);
    }

    pub fn move_to(&self, x: f32, y: f32, scale: f32) {
        let half = DRAG_SIZE / 2.0;
        let _ = self.layer.visual.SetOffset(Vector3 { X: ((x - half) * scale).round(), Y: ((y - half - 10.0) * scale).round(), Z: 0.0 });
    }
}

impl Drop for DragIcon {
    fn drop(&mut self) {
        let _ = self.host.Children().and_then(|c| c.Remove(&self.layer.visual));
    }
}

struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    list: Option<Tab>,
    parts: Vec<Part>,
    painted: HashMap<u64, Layer>,
    pins: HashMap<Tile, (Layer, Rect, bool)>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    held: bool,
    area: Rect,
    total: f32,
    scroll: f32,
    followed: Option<f32>,
    lit: Option<(Lit, Layer)>,
    pushed: Option<(Instant, f32, f32, Spring)>,
    day: Option<Date>,
    out: Out,
}

fn hover(cx: &Cx, area: (f32, f32)) -> Result<Frame> {
    match cx.pal.edge {
        Some(_) => Frame::new(cx.gfx, area, (2.0 * cx.scale).round(), cx.pal.accent),
        None => Frame::new(cx.gfx, area, 0.0, cx.pal.glow),
    }
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32, rows: Option<&Rows>, day: Option<Date>) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        scroller.SetSize(Vector2 { X: a.w, Y: total * k })?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = hover(cx, (a.w, total * k))?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        let (list, parts) = (rows.map(|r| r.list), parts(rows, total, cx.scale));
        Ok(Body {
            clip,
            scroller,
            list,
            parts,
            painted: HashMap::new(),
            pins: HashMap::new(),
            hover,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            held: false,
            area,
            total,
            scroll: 0.0,
            followed: None,
            lit: None,
            pushed: None,
            day,
            out: Out::default(),
        })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool, was: Option<&HashMap<u64, f32>>) -> Result<()> {
        let k = cx.scale;
        let from = self.pushed.filter(|p| p.0.elapsed().as_secs() < 2).map_or(self.scroll, |p| p.1);
        let (top, bottom) = (self.scroll.min(from), self.scroll.max(from) + self.area.h);
        let near = |p: &Part, by: f32| p.y < bottom + by && p.y + p.h > top - by;
        let far = if again { TILE * 0.5 } else { TILE * 1.5 };
        let keep: HashSet<u64> = self.parts.iter().filter(|p| near(p, far)).map(|p| p.key).collect();
        let kids = self.scroller.Children()?;
        self.painted.retain(|key, l| {
            let keep = keep.contains(key);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        let mut behind = 0;
        for p in self.parts.iter().filter(|p| near(p, TILE * 0.5)) {
            let fresh = !self.painted.contains_key(&p.key);
            if !fresh && !again {
                continue;
            }
            if fresh {
                self.painted.insert(p.key, cx.gfx.layer()?);
            }
            let l = &self.painted[&p.key];
            let out = &mut self.out;
            l.paint(self.area.w, p.h, k, |painter| {
                painter.inner(rect(0.0, -p.y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.pal, cx.ctx);
                    if self.day.is_some() {
                        views::day(&mut ui);
                    } else {
                        views::body(&mut ui, w);
                    }
                    *out = ui.out;
                })
            })?;
            let before = was.and_then(|w| w.get(&p.key));
            if fresh {
                glide(&l.visual, 0.0, (before.unwrap_or(&p.y) * k).round(), None)?;
                if self.limit() > 0.0 || self.list.is_some() {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, self.area.h * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
                if was.is_some() && before.is_none() {
                    fade(&l.visual, Some(0.0), 1.0, turn(cx), Duration::ZERO)?;
                }
            }
            if before.is_some_and(|y| *y != p.y) {
                go(&l.visual, h!("Offset.Y"), None, (p.y * k).round(), cx.motion.trail(behind), Duration::ZERO)?;
                behind += 1;
            }
        }
        if !self.pins.is_empty() || !self.out.pin_cells.is_empty() && cx.st.pin_drag.is_some() {
            self.moving_pins(cx, w)?;
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    fn dismiss(&mut self, cx: &Cx, stay: &HashSet<u64>) -> Result<Vec<Gone>> {
        let time = cx.motion.dismissed();
        let mut out = vec![];
        for p in self.parts.iter().filter(|p| !stay.contains(&p.key)) {
            let Some(l) = self.painted.remove(&p.key) else { continue };
            let after = cx.motion.after(out.len());
            go(&l.visual, h!("Offset.X"), None, (self.area.w * cx.scale).round(), cx.motion.retreat(), after)?;
            let seen = after + time / 4;
            fade(&l.visual, None, 0.0, time, seen)?;
            out.push((self.scroller.clone(), l.visual.cast()?, Instant::now() + time + seen));
        }
        Ok(out)
    }
    fn arrange(&mut self, cx: &Cx, w: &What, parts: Vec<Part>, total: f32) -> Result<Vec<Gone>> {
        let k = cx.scale;
        let gone = self.dismiss(cx, &parts.iter().map(|p| p.key).collect())?;
        let was = std::mem::replace(&mut self.parts, parts).iter().map(|p| (p.key, p.y)).collect();
        self.total = total;
        for f in [Some(&self.hover), self.ring.as_ref(), self.focus.as_ref()].into_iter().flatten() {
            f.visual.SetSize(Vector2 { X: self.area.w * k, Y: total * k })?;
        }
        go(&self.scroller, h!("Size.Y"), None, total * k, cx.motion.trail(0), Duration::ZERO)?;
        let to = self.scroll.min(self.limit());
        if to != self.scroll {
            (self.scroll, self.pushed) = (to, None);
            glide(&self.scroller, 0.0, -(to * k).round(), cx.motion.trail(0))?;
        }
        self.mark(k, None)?;
        self.paint(cx, w, true, Some(&was))?;
        Ok(gone)
    }
    fn moving_pins(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let kids = self.scroller.Children()?;
        let mut old = std::mem::take(&mut self.pins);
        if let Some(d) = cx.st.pin_drag.as_ref().filter(|d| d.folder.is_some() == matches!(w, What::StartFolder(_))) {
            for (i, tile) in d.tiles.iter().enumerate() {
                if i == d.from {
                    continue;
                }
                let Some(&cell) = self.out.pin_cells.get(d.position(i)) else { continue };
                if cell.bottom() < self.scroll - cell.h || cell.y > self.scroll + self.area.h + cell.h {
                    continue;
                }
                let r = px(cell, cx.scale);
                let group = d.target == Target::Group(i);
                let previous = old.remove(tile);
                let fresh = previous.is_none();
                let (layer, prev, was_group) = match previous {
                    Some(l) => l,
                    None => {
                        let l = cx.gfx.layer()?;
                        kids.InsertAtTop(&l.visual)?;
                        let start = px(self.out.pin_cells.get(i).copied().unwrap_or(cell), cx.scale);
                        glide(&l.visual, start.x, start.y, None)?;
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
                        (l, start, false)
                    }
                };
                if fresh || was_group != group || layer.stale() || prev.w != r.w || prev.h != r.h {
                    layer.paint(cell.w, cell.h, cx.scale, |p| {
                        let ui = Ui::new(p, cx.st, cx.pal, cx.ctx);
                        views::start::paint_tile(&ui, ui.p.area(), tile, d.preview(i));
                    })?;
                }
                if prev != r {
                    glide(&layer.visual, r.x, r.y, cx.motion.follow())?;
                }
                if group && !was_group {
                    scale(&layer.visual, Some(0.62), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    fade(&layer.visual, Some(0.45), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                }
                self.pins.insert(tile.clone(), (layer, r, group));
            }
        }
        for (layer, ..) in old.into_values() {
            kids.Remove(&layer.visual)?;
        }
        Ok(())
    }

    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let (y, h) = self.marked();
        let w = if self.held { 6.0 } else { 3.0 };
        self.thumb.SetSize(Vector2 { X: (w * k).round(), Y: h * k })?;
        glide(&self.thumb, ((self.area.w - w - 1.0) * k).round(), y * k, spring)
    }
    fn marked(&self) -> (f32, f32) {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        ((self.area.h - h) * self.scroll / self.limit().max(1.0), h)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.pushed = None;
        self.slide(cx, w, to, spring)?;
        self.glimpse(cx)
    }
    fn push(&mut self, cx: &Cx, w: &What, speed: f32) -> Result<()> {
        let (was, to) = (self.scroll, (self.scroll + speed * PUSHED).clamp(0.0, self.limit()));
        if (to - was).abs() < 1.0 || cx.motion.reduced {
            return Ok(());
        }
        let spring = Spring::new(speed / (to - was), 1.0);
        (self.scroll, self.pushed) = (to, Some((Instant::now(), was, speed, spring)));
        self.paint(cx, w, false, None)?;
        push(&self.scroller, -(to * cx.scale).round(), -speed * cx.scale, spring)?;
        self.mark(cx.scale, Some(spring))?;
        self.glimpse(cx)
    }
    fn stop(&mut self, cx: &Cx, w: &What) -> Result<bool> {
        let Some((since, from, speed, spring)) = self.pushed else { return Ok(false) };
        let at = spring.sample(from, speed, self.scroll, since.elapsed().as_secs_f32()).0;
        let far = (at - self.scroll).abs() > 2.0;
        if far {
            self.go(cx, w, at, None)?;
        }
        self.pushed = None;
        Ok(far)
    }
    fn glimpse(&self, cx: &Cx) -> Result<()> {
        if self.held {
            return Ok(());
        }
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    fn slide(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        self.scroll = to;
        self.paint(cx, w, false, None)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        self.mark(cx.scale, spring)
    }
    fn follow(&mut self, cx: &Cx, w: &What, to: Option<f32>) -> Result<()> {
        let first = self.followed.is_none();
        if self.followed == to {
            return Ok(());
        }
        self.followed = to;
        let Some(to) = to.map(|y| y.clamp(0.0, self.limit())) else { return Ok(()) };
        let spring = cx.motion.glide().filter(|_| !first).map(|s| Spring::new(s.omega * 0.5, 1.0));
        self.slide(cx, w, to, spring)
    }
    fn light(&mut self, cx: &Cx, to: Option<&Lit>) -> Result<Option<Gone>> {
        if self.lit.as_ref().map(|l| &l.0) == to && !self.lit.as_ref().is_some_and(|l| l.1.stale()) {
            return Ok(None);
        }
        const ROOM: f32 = 6.0;
        let (k, time, first) = (cx.scale, cx.motion.content_in() * 2, self.followed.is_none());
        let next = to.map(|l| -> Result<_> {
            let layer = cx.gfx.layer()?;
            let (x, y) = (((l.r.x - ROOM) * k).floor(), ((l.r.y - ROOM) * k).floor());
            layer.paint(l.r.w + ROOM * 2.0, l.r.h + ROOM * 2.0, k, |p| p.text(&l.text, l.r.offset(-x / k, -y / k), l.style))?;
            glide(&layer.visual, x, y, None)?;
            if self.limit() > 0.0 {
                soft_edges(cx.gfx, &layer, &self.scroller.cast()?, self.area.h * k, 26.0 * k)?;
            }
            self.scroller.Children()?.InsertAtTop(&layer.visual)?;
            if !first {
                fade(&layer.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
            }
            Ok((l.clone(), layer))
        });
        let Some((_, old)) = std::mem::replace(&mut self.lit, next.transpose()?) else { return Ok(None) };
        fade(&old.visual, None, 0.0, time, Duration::ZERO)?;
        Ok(Some((self.scroller.clone(), old.visual.cast()?, Instant::now() + time)))
    }
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false, None)?;
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
}

struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
    badge: Option<Layer>,
}
impl Live {
    fn wear(&mut self, cx: &Cx, s: &Sprite) -> Result<()> {
        let Some((_, l)) = &self.pic else { return Ok(()) };
        let Some(b) = &s.badge else {
            return self.badge.take().map_or(Ok(()), |old| l.visual.Children()?.Remove(&old.visual));
        };
        let new = self.badge.is_none();
        if new {
            let v = cx.gfx.layer()?;
            l.visual.Children()?.InsertAtTop(&v.visual)?;
            self.badge = Some(v);
        }
        let Some(v) = &self.badge else { return Ok(()) };
        if new || self.sprite.badge != s.badge || self.sprite.r.w != s.r.w || v.stale() {
            let (k, at) = (cx.scale, b.place(s.r));
            v.paint(at.w, at.h, k * 2.0, |p| b.draw(p, p.area()))?;
            v.stretch()?;
            v.visual.SetSize(Vector2 { X: at.w * k, Y: at.h * k })?;
            v.visual.SetOffset(Vector3 { X: ((at.x - s.r.x) * k).round(), Y: ((at.y - s.r.y) * k).round(), Z: 0.0 })?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    Stop,
    By(f32),
    Push(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    Hop(f32),
    Dip,
}
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

pub struct Page {
    pane: Pane,
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    painted: (f32, f32),
    body: Option<Body>,
    day: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    skies: Vec<(Rect, Color, Orb)>,
    glows: Vec<(Rect, Color, Glow)>,
    turns: Vec<Turn>,
    chosen: Option<(Color, Blob)>,
    sprites: HashMap<String, Live>,
    previews: Vec<Preview>,
    fan: Option<extras::Fanned>,
    gone: Vec<Gone>,
    turned: bool,
    mixed: Option<Instant>,
    pub held: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, pane: &Pane) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        pane.content.Children()?.InsertAtTop(&root)?;
        pane.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            pane: pane.clone(),
            root,
            above,
            chrome,
            size: Rect::default(),
            painted: (0.0, 0.0),
            body: None,
            day: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            glows: vec![],
            skies: vec![],
            turns: vec![],
            chosen: None,
            sprites: HashMap::new(),
            previews: vec![],
            fan: None,
            gone: vec![],
            turned: false,
            mixed: None,
            held: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    fn part(&self, p: Place) -> Option<&Body> {
        match p {
            Place::Chrome(_) => None,
            Place::Body(_) => self.body.as_ref(),
            Place::Day(_) => self.day.as_ref(),
        }
    }
    fn lay(&mut self, cx: &Cx, w: &What, was: Option<Body>, room: Option<(Rect, f32)>, day: Option<Date>, swap: bool) -> Result<Option<Body>> {
        let rows = self.out.rows.clone().filter(|_| day.is_none());
        let list = rows.as_ref().map(|r| r.list);
        let Some((area, total)) = room else {
            match was {
                Some(mut b) if swap && b.list.is_some() && b.list == list => {
                    b.hover.hide(cx.motion.content_out())?;
                    self.gone.extend(b.dismiss(cx, &HashSet::new())?);
                    let last = self.gone.iter().map(|g| g.2).max().unwrap_or_else(Instant::now);
                    self.gone.push((self.root.clone(), b.clip.cast()?, last));
                }
                Some(b) if swap => self.retire(cx, b)?,
                Some(b) => self.drop_part(&b.clip),
                None => {}
            }
            return Ok(None);
        };
        let fits = |b: &Body| !swap && b.area == area && b.day == day;
        let mut b = match was {
            Some(mut b) if list.is_some() && fits(&b) && b.list == list => {
                let parts = parts(rows.as_ref(), total, cx.scale);
                let gone = if b.parts == parts { b.paint(cx, w, true, None).map(|_| vec![]) } else { b.arrange(cx, w, parts, total) };
                self.gone.extend(gone.inspect_err(|_| self.drop_part(&b.clip))?);
                return Ok(Some(b));
            }
            Some(b) if fits(&b) && b.total == total => b,
            was => {
                let mut b = Body::new(cx, &self.root, area, total, rows.as_ref(), day)?;
                if swap {
                    b.scroll = 0.0;
                    fade(&b.clip, Some(0.0), 1.0, turn(cx), Duration::ZERO)?;
                    if let Some(old) = was {
                        self.retire(cx, old)?;
                    }
                } else if let Some(old) = was {
                    self.drop_part(&old.clip);
                    b.scroll = if old.day == day { old.scroll.clamp(0.0, b.limit()) } else { 0.0 };
                    glide(&b.scroller, 0.0, -(b.scroll * cx.scale).round(), None)?;
                }
                b.mark(cx.scale, None)?;
                b
            }
        };
        let (follow, lit) = (self.out.follow.filter(|_| day.is_none()), self.out.lit.as_ref().filter(|_| day.is_none()));
        let left = b.paint(cx, w, true, None).and_then(|_| b.light(cx, lit)).and_then(|g| b.follow(cx, w, follow).map(|_| g));
        self.gone.extend(left.inspect_err(|_| self.drop_part(&b.clip))?);
        Ok(Some(b))
    }

    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = turn(cx);
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        let p = solid(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let resized = std::mem::replace(&mut self.painted, (p.w, p.h)) != (p.w, p.h);
        let soft = swap && matches!(w, What::Island(_)) && !cx.motion.content_in().is_zero();
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.pal, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        })?;
        self.out = out;
        self.parts(cx, soft)?;
        self.previews(cx, cx.motion.follow().filter(|_| !resized))?;
        self.fan(cx)?;
        self.sprites(cx)?;
        let (body, day) = (self.body.take(), self.day.take());
        self.body = self.lay(cx, w, body, self.out.body, None, swap)?;
        self.day = self.lay(cx, w, day, self.out.day, Some(cx.st.day), false)?;
        if swap {
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn blend(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let (time, size) = (turn(cx), self.size);
        let old = self.chrome.hold()?.filter(|_| !time.is_zero());
        let list = self.body.as_ref().and_then(|b| b.list);
        self.paint(cx, glass, w, at, swap)?;
        let emptied = self.body.is_none() && list.is_some() && list == self.out.list();
        let after = if emptied { cx.motion.dismissed() * 2 / 3 } else { Duration::ZERO };
        self.mixed = None;
        self.chrome.settle()?;
        if let Some(old) = old {
            if self.chrome.mix(old, time, after).is_ok() {
                self.mixed = Some(Instant::now() + after + time);
            } else {
                self.chrome.settle()?;
            }
        }
        if self.size != size {
            glass.top(&self.root, self.size.w, self.size.h)?;
            glass.top(&self.above, self.size.w, self.size.h)?;
        }
        Ok(())
    }

    fn part_out(&mut self, cx: &Cx, v: Visual, soft: bool) -> Result<()> {
        if !soft {
            self.drop_part(&v);
            return Ok(());
        }
        let time = cx.motion.content_in();
        fade(&v, None, 0.0, time, time.mul_f32(0.5))?;
        self.gone.push((self.root.clone(), v, Instant::now() + time.mul_f32(1.5)));
        Ok(())
    }

    fn parts(&mut self, cx: &Cx, soft: bool) -> Result<()> {
        let (k, pal, kids) = (cx.scale, cx.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c, bars)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.part_out(cx, w.2.visual.cast()?, soft)?;
                        }
                        let w = Wave::new(cx.gfx, r, c, bars)?;
                        if soft {
                            fade(&w.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        }
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.part_out(cx, w.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.part_out(cx, m.2.visual.cast()?, soft)?;
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    if soft {
                        fade(&m.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.part_out(cx, m.2.visual.cast()?, soft)?;
                }
            }
        }
        self.glows(cx)?;
        self.skies(cx)?;
        match self.out.chosen {
            Some((r, q, col)) => {
                let at = px(r, k);
                match &mut self.chosen {
                    Some((was, b)) => {
                        if *was != col {
                            *was = col;
                            b.color(cx.gfx, col)?;
                        }
                        b.go(at, cx.motion.slide())?;
                    }
                    None => {
                        let b = Blob::new(cx.gfx, area, at, q * k, col)?;
                        kids.InsertAtBottom(&b.visual)?;
                        self.chosen = Some((col, b));
                    }
                }
            }
            None => {
                if let Some((_, b)) = self.chosen.take() {
                    self.drop_part(&b.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let edge = cx.st.cfg.bar.edge;
        let (long, deep) = edge.turn((self.size.w, self.size.h));
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None, badge: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, edge.turn((long * 4.0, deep * 2.0)), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, cx.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        let ground = if s.draw.turns() { (0.5, 0.5) } else { edge.anchor() };
                        l.visual.SetCenterPoint(Vector3 { X: r.w * ground.0, Y: r.h * ground.1, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        let ground = edge.anchor();
                        holder.SetCenterPoint(Vector3 { X: r.w * ground.0, Y: r.h * ground.1, Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, cx.st.cfg.bar.grows(), edge.upright())?;
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.wear(cx, s)?;
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        self.raise_held()
    }
    fn raise_held(&self) -> Result<()> {
        if let Some((holder, _)) = self.held.as_ref().and_then(|k| self.sprites.get(k)?.pic.as_ref()) {
            let kids = self.above.Children()?;
            kids.Remove(holder)?;
            kids.InsertAtTop(holder)?;
        }
        Ok(())
    }
    pub fn carry(&mut self, edge: Edge, key: &str, at: f32, k: f32) -> Result<()> {
        if self.held.as_deref() != Some(key) {
            self.held = Some(key.into());
            self.raise_held()?;
        }
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            let r = edge.slide(s.r, at - edge.turn((s.r.w, s.r.h)).0 / 2.0);
            glide(&l.0, (r.x * k).round(), (r.y * k).round(), None)?;
        }
        Ok(())
    }

    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = |by: f32| cx.st.cfg.bar.edge.inward(by * cx.scale);
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(high) => play::hop(&v, up(high), cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, up(-7.0), cx.motion.bounce()),
        }
    }
    pub fn emerge(&self, cx: &Cx, at: f32, after: Duration) -> Result<()> {
        let edge = cx.st.cfg.bar.edge;
        let (x, y) = edge.inward(-30.0 * cx.scale);
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (edge.turn(l.sprite.r.center_point()).0 - at).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            let (offset, from) = if edge.upright() { (h!("Offset.X"), x) } else { (h!("Offset.Y"), y) };
            go(&p.visual, offset, on.map(|_| from), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw.turns()).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            _ => self.part(p).map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        let (host, above, x, y): (_, Visual, _, _) = match self.part(p) {
            Some(b) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn drag_icon(&self, cx: &Cx, tile: &Tile) -> Result<DragIcon> {
        let layer = cx.gfx.layer()?;
        layer.paint(DRAG_SIZE, DRAG_SIZE, cx.scale, |p| views::start::drag_icon(&Ui::new(p, cx.st, cx.pal, cx.ctx), tile))?;
        layer.visual.SetOpacity(0.85)?;
        self.above.Children()?.InsertAtTop(&layer.visual)?;
        Ok(DragIcon { host: self.above.clone(), layer })
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        for (b, place) in [(&self.body, Place::Body as fn(usize) -> Place), (&self.day, Place::Day)] {
            if let Some(b) = b.as_ref().filter(|b| b.area.contains(x, y)) {
                let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
                return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(place);
            }
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn first_setting(&self) -> Option<Act> {
        self.body.as_ref()?.out.spots.iter().map(|s| &s.act).find(|a| matches!(a, Act::Setting(..))).cloned()
    }
    pub fn landing(&self, i: usize) -> Option<(f32, f32)> {
        let b = self.body.as_ref()?;
        let r = b.out.pin_cells.get(i)?;
        Some((b.area.x + r.cx(), b.area.y + r.y + 35.0 - b.scroll))
    }
    pub fn pin_edge(&self, x: f32, y: f32) -> Option<f32> {
        let b = self.body.as_ref().filter(|b| b.area.contains(x, y))?;
        let bottom = b.out.pin_cells.last()?.bottom();
        let left = bottom - b.scroll - b.area.h;
        if y < b.area.y + 22.0 && b.scroll > 0.5 {
            Some(-b.scroll.min(46.0))
        } else if y > b.area.bottom() - 22.0 && left > 0.5 {
            Some(left.min(46.0))
        } else {
            None
        }
    }
    pub fn shift_pins(&mut self, cx: &Cx, w: &What, by: f32) -> Result<()> {
        if let Some(b) = &mut self.body {
            b.go(cx, w, b.scroll + by, cx.motion.follow())?;
        }
        Ok(())
    }
    pub fn pin_cell(&self, x: f32, y: f32) -> Option<Zone> {
        let b = self.body.as_ref().filter(|b| b.area.contains(x, y))?;
        let (x, y) = (x - b.area.x, y - b.area.y + b.scroll);
        let (i, r) = b.out.pin_cells.iter().enumerate().find(|(_, r)| r.contains(x, y))?;
        Some(Zone::at(i, (x - r.x) / r.w, (y - r.y) / r.h))
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) | Place::Day(i) => self.part(p)?.out.spots.get(i),
        }
    }
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(self.part(p).map_or(r, |b| r.offset(b.area.x, b.area.y - b.scroll)))
    }
    pub fn in_view(&self, p: Place, r: Rect) -> bool {
        self.part(p).is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    pub fn order(&self) -> Vec<Place> {
        let mut chrome: Vec<usize> = (0..self.out.spots.len()).collect();
        let mut all = vec![];
        for (b, place) in [(&self.body, Place::Body as fn(usize) -> Place), (&self.day, Place::Day)] {
            let Some(b) = b else { continue };
            let (top, bottom) = chrome.into_iter().partition(|i| self.out.spots[*i].r.y < b.area.y);
            chrome = bottom;
            all.extend(Vec::into_iter(top).map(Place::Chrome).chain((0..b.out.spots.len()).map(place)));
        }
        all.extend(chrome.into_iter().map(Place::Chrome));
        all
    }
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        let near = |f: &Frame, r: Rect| spring.filter(|_| f.seen().is_some_and(|a| hover_neighbors(a, r)));
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = hover(cx, (self.size.w, self.size.h))?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
            }
            Some((p, r, q)) => {
                if let Some(b) = self.part(p) {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                }
            }
            None => {}
        }
        let on = glow.map(|g| g.0);
        let wait = if on.is_some() { Duration::ZERO } else { time.mul_f32(0.5) };
        if let Some(f) = self.hover.as_ref().filter(|_| !matches!(on, Some(Place::Chrome(_)))) {
            f.hide_after(time, wait)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !matches!(on, Some(Place::Body(_)))) {
            b.hover.hide_after(time, wait)?;
        }
        if let Some(b) = self.day.as_ref().filter(|_| !matches!(on, Some(Place::Day(_)))) {
            b.hover.hide_after(time, wait)?;
        }
        Ok(())
    }

    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        for f in [&self.body, &self.day].into_iter().flatten().filter_map(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) | Place::Day(_) => {
                let Some(b) = (if matches!(p, Place::Day(_)) { &mut self.day } else { &mut self.body }) else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring.map(|r| r.0).or(b.out.caret)?, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    pub fn jump(&mut self, cx: &Cx, w: &What, y: f32) -> Result<Option<Place>> {
        let Some(b) = &mut self.body else { return Ok(None) };
        b.go(cx, w, y, cx.motion.follow().map(|s| Spring::new(s.omega, 1.0)))?;
        Ok(b.out.spots.iter().position(|s| s.r.y >= y && matches!(s.act, Act::Launch(_) | Act::AppFolder(_))).map(Place::Body))
    }
    pub fn reveal_event(&mut self, cx: &Cx, w: &What, i: usize) -> Result<()> {
        match &mut self.day {
            Some(b) => b.show(cx, w, views::day_row(cx.st, b.area.w, i)),
            None => Ok(()),
        }
    }
    pub fn scroll(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, turn: crate::win::Wheel, gliding: bool) -> Result<bool> {
        let spring = cx.motion.follow().filter(|_| !gliding && !turn.fine).map(|s| Spring::new(s.omega, 1.0));
        match self.list(at) {
            Some(b) => b.go(cx, w, b.scroll + turn.distance(crate::win::wheel_lines(), b.area.h), spring).map(|_| true),
            None => Ok(false),
        }
    }
    fn list(&mut self, at: Option<(f32, f32)>) -> Option<&mut Body> {
        let day = self.day.as_mut().filter(|b| b.limit() > 0.0 && at.is_some_and(|(x, y)| b.area.contains(x, y)));
        day.or(self.body.as_mut()).filter(|b| b.limit() > 0.0)
    }
    pub fn finger(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, does: Pull) -> Result<bool> {
        match (self.list(at), does) {
            (None, _) => Ok(false),
            (Some(b), Pull::Stop) => b.stop(cx, w),
            (Some(b), Pull::By(d)) => b.go(cx, w, b.scroll + d, None).map(|_| true),
            (Some(b), Pull::Push(speed)) => b.push(cx, w, speed).map(|_| true),
        }
    }
    pub fn edge(&self, x: f32, y: f32) -> Option<f32> {
        let b = self.body.as_ref().filter(|b| b.limit() > 0.0)?;
        let ((top, h), down) = (b.marked(), y - b.area.y);
        let on = rect(b.area.right() - GRIP, b.area.y, GRIP, b.area.h).contains(x, y);
        on.then(|| if (top..=top + h).contains(&down) { down - top } else { h / 2.0 })
    }
    pub fn hold(&mut self, cx: &Cx, on: bool) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        b.held = on;
        b.mark(cx.scale, None)?;
        fade(&b.thumb, None, on as u8 as f32, cx.motion.content_in(), Duration::ZERO)
    }
    pub fn drag(&mut self, cx: &Cx, w: &What, top: f32) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        let room = (b.area.h - b.marked().1).max(1.0);
        b.go(cx, w, (top - b.area.y) / room * b.limit(), None)
    }

    fn enter(&self, motion: Motion, (ax, ay): (f32, f32)) -> Result<()> {
        let into = motion.content_in();
        if !into.is_zero() {
            for v in [&self.root, &self.above] {
                fade(v, Some(0.0), 1.0, into, motion.content_out() / 2)?;
                v.SetCenterPoint(Vector3 { X: self.size.w * ax, Y: self.size.h * ay, Z: 0.0 })?;
                zoom(v, Some(0.95), 1.0, into * 3)?;
            }
        }
        Ok(())
    }
    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self) {
        let _ = self.pane.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = self.pane.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        if self.mixed.is_some_and(|t| now >= t) {
            self.mixed = None;
            let _ = self.chrome.settle();
        }
        let fan = self.fan.as_mut().and_then(|f| f.tick(now));
        self.gone.iter().map(|g| g.2).chain(self.mixed).chain(fan).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    twin: Option<Page>,
    old: Vec<(Page, Instant)>,
    pub rect: Rect,
}

enum Step {
    Swap,
    Turn,
    Blend,
    Paint,
    Stay,
}

fn step(cx: &Cx, glass: &Glass, page: &mut Page, old: &mut Vec<(Page, Instant)>, step: &Step, what: &What, r: Rect) -> Result<()> {
    match step {
        Step::Swap => page.blend(cx, glass, what, r, true),
        Step::Blend => page.blend(cx, glass, what, r, false),
        Step::Paint => page.paint(cx, glass, what, r, false),
        Step::Stay => Ok(()),
        Step::Turn => {
            let ring = page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &page.pane)?;
            let mut fill = || -> Result<()> {
                if let Some(at) = ring {
                    let size = solid(r, cx.scale);
                    let f = Frame::new(cx.gfx, (size.w, size.h), (2.0 * cx.scale).round(), cx.pal.accent)?;
                    f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                    next.root.Children()?.InsertAtTop(&f.visual)?;
                    next.size = size;
                    glass.pin(&next.root, next.size.w, next.size.h)?;
                    glass.pin(&next.above, next.size.w, next.size.h)?;
                    next.ring = Some(f);
                }
                next.paint(cx, glass, what, r, false)
            };
            fill().inspect_err(|_| next.remove())?;
            let out = cx.motion.content_out();
            let entered = next.enter(cx.motion, glass.anchor());
            let was = std::mem::replace(page, next);
            let left = was.leave(out);
            old.push((was, Instant::now() + out));
            entered.and(left)
        }
    }
}

impl Surface {
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let cx = &cx.at(cx.tempo.of(what));
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_) | What::StartFolder(_)) {
            glass.over()?;
        }
        if matches!(what, What::Island(Island::Apps) | What::Start) {
            glass.reach((ABOVE * cx.scale).round());
        }
        glass.style(style, cx.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let twin = cx.st.other.map(|_| Page::new(cx, &glass.other)).transpose()?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what, cx.ctx.monitor), swapped: false, page: Page::new(cx, &glass.own)?, twin, glass, old: vec![], rect: r };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.step(cx, &Step::Paint)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: solid(r, cx.scale), radius: views::radius(cx.st, &self.what, (r.w, r.h)) * cx.scale }
    }
    pub fn folder_icon(&self, id: u32, scale: f32) -> Option<Shape> {
        let body = self.page.body.as_ref()?;
        let index = body.out.spots.iter().position(|s| matches!(s.act, Act::StartTile(Tile::Folder(f)) if f == id))?;
        let at = Place::Body(index);
        let icon = views::start::tile_icon(self.page.place(at)?);
        self.page.in_view(at, icon).then(|| Shape { rect: solid(icon.offset(self.rect.x, self.rect.y), scale), radius: views::start::FOLDER_RADIUS * scale })
    }
    pub fn unfold(&self, cx: &Cx, icon: Option<Shape>) -> Result<()> {
        let cx = &cx.at(cx.tempo.of(&self.what));
        if self.glass.leaving() {
            for v in self.pages().flat_map(|p| [&p.root, &p.above]) {
                fade(v, None, 1.0, cx.motion.content_in(), Duration::ZERO)?;
            }
        } else {
            if let Some(from) = icon.filter(|_| !cx.motion.reduced) {
                self.glass.move_to(from, None)?;
            }
            self.pages().try_for_each(|p| p.enter(cx.motion, self.glass.anchor()))?;
        }
        self.glass.move_to(self.shape(cx, self.rect), cx.motion.panel())?;
        self.glass.fade_in(cx.motion.content_in())
    }
    pub fn fold(&self, motion: Motion, icon: Option<Shape>) -> Result<()> {
        let out = motion.content_out();
        let Some(to) = icon else { return self.glass.fade_out(out) };
        self.pages().try_for_each(|p| p.leave(out))?;
        self.glass.move_to(to, motion.retreat())?;
        self.glass.fade_out(self.glass.left(Instant::now()))
    }
    fn step(&mut self, cx: &Cx, how: &Step) -> Result<()> {
        step(cx, &self.glass, &mut self.page, &mut self.old, how, &self.what, self.rect)?;
        match &mut self.twin {
            Some(t) => step(&cx.other(), &self.glass, t, &mut self.old, how, &self.what, self.rect),
            None => Ok(()),
        }
    }
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        [Some(&self.page), self.twin.as_ref()].into_iter().flatten()
    }
    pub fn each<R>(&mut self, cx: &Cx, mut f: impl FnMut(&Cx, &mut Page, &What) -> Result<R>) -> Result<R> {
        let cx = &cx.at(cx.tempo.of(&self.what));
        if let Some(t) = &mut self.twin {
            f(&cx.other(), t, &self.what)?;
        }
        f(cx, &mut self.page, &self.what)
    }
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u64, spring: Option<Spring>) -> Result<()> {
        let cx = &cx.at(cx.tempo.between(&self.what, what));
        let key = views::key(cx.st, what, cx.ctx.monitor);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        let stays = matches!(what, What::Tip(_)) && (self.rect.cx() - r.cx()).abs() < 1.0 && self.rect.y == r.y;
        if change == views::Change::InPlace && other && !stays && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        let glides = views::glides(&self.what, what);
        self.what = what.clone();
        self.rect = r;
        let now = solid(r, cx.scale);
        let sized = (now.w, now.h) != (self.page.size.w, self.page.size.h);
        let how = match change {
            views::Change::Content => Step::Swap,
            views::Change::Page => Step::Turn,
            _ if sized && views::has_player(what) || dirty & views::topics(what) & views::topic::TURN != 0 => Step::Blend,
            _ if sized || other || dirty & views::topics(what) != 0 => Step::Paint,
            _ => Step::Stay,
        };
        if matches!(how, Step::Swap | Step::Turn) {
            self.key = key;
        }
        self.swapped |= matches!(how, Step::Swap);
        self.step(cx, &how)?;
        let shape = self.shape(cx, r);
        if glides {
            self.glass.glide_to(shape, spring)
        } else {
            self.glass.move_to(shape, spring)
        }
    }
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, cx.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove();
        }
        let again = |cx: &Cx, pane: &Pane, was: &Page| {
            let mut next = Page::new(cx, pane)?;
            next.turns = was.skies.iter().map(|s| s.2.turn()).collect();
            let mut fill = || -> Result<()> {
                next.paint(cx, &self.glass, &self.what, self.rect, false)?;
                for (b, old) in [(&mut next.body, &was.body), (&mut next.day, &was.day)] {
                    if let (Some(b), Some(old)) = (b, old) {
                        b.resume(cx, &self.what, old.scroll)?;
                    }
                }
                Ok(())
            };
            fill().inspect_err(|_| next.remove())?;
            Ok::<_, Error>(next)
        };
        let page = again(cx, &self.glass.own, &self.page)?;
        let twin = cx.st.other.map(|_| again(&cx.other(), &self.glass.other, self.twin.as_ref().unwrap_or(&self.page))).transpose().inspect_err(|_| page.remove())?;
        let was = [Some(std::mem::replace(&mut self.page, page)), std::mem::replace(&mut self.twin, twin)];
        for was in was.into_iter().flatten() {
            if style.fade.is_zero() {
                was.remove();
                continue;
            }
            was.skies.iter().for_each(|s| was.drop_part(&s.2.visual));
            was.leave(style.fade)?;
            self.old.push((was, Instant::now() + style.fade));
        }
        if style.fade.is_zero() {
            return Ok(());
        }
        self.pages().try_for_each(|p| fade(&p.root, Some(0.0), 1.0, style.fade, Duration::ZERO))
    }
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove();
            }
            now < *t
        });
        let glass = self.glass.tick(now).ok().flatten();
        let pages = [Some(&mut self.page), self.twin.as_mut()].into_iter().flatten().filter_map(|p| p.tick(now)).min();
        self.old.iter().map(|o| o.1).chain(glass).chain(pages).min()
    }
}

fn hover_neighbors(a: Rect, r: Rect) -> bool {
    let dx = (a.cx() - r.cx()).abs();
    let dy = (a.cy() - r.cy()).abs();
    (a.w - r.w).abs() <= 1.0 && dx.min(dy) < 1.0 && dx.hypot(dy) < r.w.max(r.h) * 1.6
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::gfx::whole;
    #[test]
    fn tray_hover_slides_in_both_directions_at_110_dpi() {
        let [a, b, c] = [5.0, 37.0, 69.0].map(|x| px(rect(x, 0.0, 32.0, 32.0), 110.0 / 96.0));
        for (from, to) in [(a, b), (b, a), (b, c), (c, b)] {
            assert!(hover_neighbors(from, to));
        }
        assert!(!hover_neighbors(a, c));
        assert!(!hover_neighbors(a, b.offset(0.0, 2.0)));
        assert!(!hover_neighbors(a, rect(b.x, b.y, a.w + 2.0, b.h)));
    }
    #[test]
    fn parts_fill_the_list_without_gaps() {
        let ends = |v: &[Part]| v.windows(2).all(|p| p[0].y + p[0].h == p[1].y);
        let strips = parts(None, TILE * 2.5, 1.0);
        assert_eq!((strips.len(), strips[2].h), (3, TILE * 0.5));
        assert_eq!(parts(None, 0.0, 1.0).len(), 1);
        let rows = Rows { list: Tab::Notes, parts: vec![(7, 62.0), (3, 62.0), (9, 34.0)] };
        let rows = parts(Some(&rows), 158.0, 1.0);
        assert_eq!(rows.iter().map(|p| p.key).collect::<Vec<_>>(), [7, 3, 9]);
        assert_eq!(rows[2].y + rows[2].h, 158.0);
        assert!(ends(&strips) && ends(&rows));
    }
    #[test]
    fn a_moving_window_keeps_its_size() {
        for size in [0.88, 1.0, 1.14, 1.3] {
            for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
                let k: f32 = size * screen;
                let at = |i: i32| solid(rect(545.0 + i as f32 / k, 231.0 - i as f32 / k, 880.0, 620.0), k);
                assert!((0..900).map(at).all(|r| (r.w, r.h) == (at(0).w, at(0).h)), "{k}");
            }
        }
    }
    #[test]
    fn strips_never_share_a_row_of_pixels() {
        for size in [0.88, 1.0, 1.14, 1.3] {
            for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
                let k: f32 = size * screen;
                let v = parts(None, TILE * 6.3, k);
                for p in v.windows(2) {
                    assert_eq!((p[0].y * k).round() as i32 + whole(p[0].h * k), (p[1].y * k).round() as i32, "{k}");
                }
            }
        }
    }
}
