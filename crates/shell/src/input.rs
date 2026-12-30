use crate::acts::At;
use crate::app::{App, Tick};
use crate::drop::{self, Does, Hint, Load};
use crate::jobs::Msg;
use crate::layout::{middle, GAP};
use crate::overlay::{in_the_middle, movable, Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{DragIcon, Place, Poke, Pull};
use crate::take::Beat;
use crate::ui::{g, Role};
use crate::uia::Ask;
use crate::views::topic;
use crate::win::{self, Button, Ev, Touch};
use smooth_core::config::{Area, Bar, General, Island, Look, Merge, Scrolling, TrayDrop, Wheel};
use smooth_core::edit::{Move, TextBox};
use smooth_core::fan::{pulled, Swing, STRIDE};
use smooth_core::finger::{self, Finger, Lift, Step, Under};
use smooth_core::i18n::{plural, tr};
use smooth_core::layout::{drop_at, drop_index, move_item, Item, Seat};
use smooth_core::places::Places;
use smooth_core::search::{other_layout, score, score_exact};
use smooth_core::start::{Drag, Target, Tile};
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Spring};
use smooth_platform::{apps, audio, clipboard, keys, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::WHEEL_DELTA;

const REST: u64 = 450;
const CALLING: u64 = 550;
const NEXT: u64 = 60;

pub enum Grab {
    None,
    Press { win: isize, slot: Slot, place: Place, label: String, window: Option<isize>, button: Button, shift: bool, x: f32, y: f32, drag: Option<String>, pin: Option<Tile>, take: Option<u64> },
    Slide(Slide, Rect, bool),
    Text(Field, Slot),
    Scroll(Slot, f32),
    App(String, isize),
    Start { win: isize, slot: Slot, icons: Vec<DragIcon> },
    Tray,
    Rim(Island, f32, f32),
    Island(Island, f32),
    Window,
    Beside,
    Sheet((f32, f32)),
    Cards(Tug),
}

pub struct Tug {
    from: f32,
    at: f32,
    last: (f32, Instant),
    pace: f32,
}

#[derive(Debug, PartialEq)]
enum Reach {
    Window(isize),
    Panel(What),
    Desktop,
}
fn reach(st: &State, monitor: isize, slot: Slot, act: &Act) -> Option<Reach> {
    match (slot, act) {
        (Slot::Bar(_) | Slot::Pop, Act::App(id)) => match st.windows_on(id, monitor)[..] {
            [] => None,
            [w] => Some(Reach::Window(w.hwnd)),
            _ => Some(Reach::Panel(What::Windows(id.clone()))),
        },
        (Slot::Bar(_), Act::Toggle(w @ What::Widget(Island::Apps | Island::Share))) => Some(Reach::Panel(w.clone())),
        (Slot::Bar(_), Act::ShowDesktop) => Some(Reach::Desktop),
        (Slot::Pop, Act::Window(w)) | (Slot::Bar(_) | Slot::Pop, Act::One(_, w)) => Some(Reach::Window(*w)),
        _ => None,
    }
}
fn device(on: Option<&Act>) -> Option<String> {
    match on? {
        Act::Share(what) => what.device().cloned(),
        _ => None,
    }
}
#[derive(Debug, PartialEq)]
enum Goal {
    Pin(Option<String>),
    Open(String),
    Send(Option<String>),
    Bin,
}

pub struct Touching {
    win: isize,
    finger: Finger,
    from: (i32, i32),
    on: Option<(Slot, Option<Place>)>,
    felt: bool,
}
pub const RESTS: Duration = Duration::from_secs(4);

const PAGE_LINES: f32 = 10.0;
const APP_DRAG: f32 = 5.0;
const GROUP_DELAY: u64 = 220;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
const CARD_DRAG: f32 = 6.0;
const LOWERED: f32 = 0.25;
const FLING: f32 = 0.2;
const SLIDES: f32 = 4.0;
const FASTEST: f32 = 40.0;
const SLOWEST: f32 = 0.4;
const ROLLS: f32 = 0.9;
const PACE_OVER: f32 = 0.03;
const STOPPED: Duration = Duration::from_millis(60);
const WINDOW_DRAG: f32 = 14.0;
const TURN: f32 = 0.02;
const HANDLE: f32 = 66.0;
const GUEST_STAYS: u64 = 20_000;
const LEVEL: Duration = Duration::from_millis(1500);

impl App {
    pub fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(..) | Ev::Leave(_) if self.finger.is_some() => {}
            Ev::Move(h, x, y) if matches!(self.grab, Grab::None) => {
                self.touched = None;
                self.moved(h, x, y)
            }
            Ev::Move(h, x, y) => {
                self.touched = None;
                self.late = Some((h, x, y));
                match (&self.beat, self.index(h)) {
                    (None, Some(n)) => self.beat = Some((Beat::start(&self.link, self.screens[n].m.id, self.st.hertz), false)),
                    (Some((_, true)), _) => return,
                    _ => {}
                }
                self.catch_up();
            }
            Ev::Guest(at) => {
                self.guest = at;
                match at {
                    Some(_) => self.later(Tick::Guest, GUEST_STAYS),
                    None => self.cancel(Tick::Guest),
                }
            }
            Ev::Leave(h) => {
                if matches!(self.grab, Grab::None) && !self.run.hands_off && self.guest.is_none() && !self.dropping {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Touch(h, t, x, y) => self.touch(h, t, x, y),
            Ev::Keyboard(h, at) if self.keyboard == Some(h) => self.make_room(h, at),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            Ev::Ime(ime) => self.ime(ime),
            _ => {}
        }
    }

    fn at_the_edge(&mut self, n: usize) {
        if self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        if self.st.cfg.bar.edge_glow && self.at_edge(&self.screens[n]) {
            let at = self.screens[n].along(self.last);
            self.screens[n].touched(*self.motion, at);
        }
        self.after(Tick::Reveal, 30);
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Pop, _))) {
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let along = |p: (f32, f32)| self.screens[n].edge.turn(p).0;
        let at = along((x, y));
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                self.point_clip();
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { win, slot, place, x: px, y: py, pin: Some(pin), button: Button::Left, .. } => {
                if *win == h && (x - px).hypot(y - py) > APP_DRAG {
                    let (slot, place, pin) = (*slot, *place, pin.clone());
                    self.hide_tip();
                    self.feel(n, slot, place, None);
                    let mut icons = vec![];
                    self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, _| p.drag_icon(cx, &pin).map(|i| icons.push(i))));
                    self.point(n, None);
                    self.st.pin_drag = Drag::new(&self.st.start_pins(), self.st.start_folder, &pin);
                    self.grab = Grab::Start { win: h, slot, icons };
                    self.dirty |= topic::SEARCH;
                    self.drag_pin(n, x, y);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG && !self.st.cfg.bar.locked => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, at);
                    }
                    (slot, Some(key)) if far > APP_DRAG && *slot != Slot::Bar(Island::Apps) && !self.st.cfg.bar.locked => {
                        let (slot, place) = (*slot, *place);
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        self.point(n, None);
                        self.grab = Grab::Tray;
                        self.st.tray_drag = Some(TrayDrag { key, pinned: slot == Slot::Bar(Island::Tray), to: TrayDrop::Keep });
                        self.dirty |= topic::TRAY;
                        self.drag_tray();
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.can_drag(n, *i) => {
                        let (i, place, from) = (*i, *place, along((*px, *py)));
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.take_island(n, i, from, at);
                    }
                    (_, None) if far > CARD_DRAG && self.pulls(n, *slot) => {
                        let (slot, place) = (*slot, *place);
                        self.feel(n, slot, place, None);
                        self.point(n, None);
                        self.take_cards(x);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest().unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, thick) => {
                let (s, r, thick) = (s.clone(), *r, *thick);
                self.slide(&s, r, thick, x);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, (x, y), true);
            }
            Grab::Scroll(slot, d) => {
                let (slot, d) = (*slot, *d);
                self.scroll_to(n, slot, y - d);
            }
            Grab::App(..) => self.drag_app(n, at),
            Grab::Start { .. } => self.drag_pin(n, x, y),
            Grab::Rim(i, px, py) => {
                if (x - px).hypot(y - py) > ISLAND_DRAG && self.can_drag(n, *i) {
                    self.take_island(n, *i, along((*px, *py)), at);
                }
            }
            Grab::Island(i, grip) => self.drag_island(n, *i, at - grip),
            Grab::Cards(_) => self.pull_cards(n, x),
            Grab::Beside => {}
            Grab::Tray => self.drag_tray(),
            Grab::Sheet(from) => {
                let by = (x - from.0, y - from.1);
                if let Some(at) = self.screens[n].drag_sheet(&self.st, self.motion, by) {
                    self.shown.shift = at;
                }
            }
            Grab::Window => {}
        }
    }
    pub fn beat(&mut self) {
        if let Some(b) = &mut self.beat {
            b.1 = true;
            self.catch_up();
        }
    }
    fn catch_up(&mut self) {
        if let Some((h, x, y)) = self.late.take() {
            self.moved(h, x, y);
            let _ = self.gfx.compositor.RequestCommitAsync();
        }
    }

    fn drag_tray(&mut self) {
        let Some(d) = &self.st.tray_drag else { return };
        let (sx, sy) = self.last;
        let on = self.screens.iter().find(|s| (s.m.x..s.m.x + s.m.w).contains(&sx) && (s.m.y..s.m.y + s.m.h).contains(&sy));
        let to = on.map_or(TrayDrop::Keep, |s| s.tray_drop(&self.st, s.desktop_point(sx, sy), &d.key, d.pinned));
        let picture = self.st.tray.iter().position(|t| t.pin_key == d.key).and_then(|i| self.st.icon(&format!("tray:{i}")));
        if let Some(b) = picture {
            for s in &mut self.screens {
                let _ = s.hold(*self.motion, &b, (24.0, 24.0), self.last, 0.0);
            }
        }
        let mine = matches!(&to, TrayDrop::Among(k) if *k == d.key);
        if let Some(d) = self.st.tray_drag.as_mut().filter(|d| d.to != to && !mine) {
            d.to = to;
            self.dirty |= topic::TRAY;
        }
    }
    fn drop_tray(&mut self, keep: bool) {
        for s in &mut self.screens {
            s.let_go(*self.motion, true);
        }
        self.dirty |= topic::TRAY;
        let row: Vec<String> = self.st.tray_icons().into_iter().map(|i| self.st.tray[i].pin_key.clone()).collect();
        let Some(d) = self.st.tray_drag.take().filter(|_| !keep) else { return };
        self.set(|c| {
            d.pins(&mut c.bar);
            if matches!(d.to, TrayDrop::Among(_)) {
                c.bar.tray_order = smooth_core::layout::reorder(&c.bar.tray_order, &row);
            }
        });
    }
    pub fn check_tray(&mut self) {
        if self.st.tray_drag.as_ref().is_some_and(|d| !self.st.tray.iter().any(|t| t.available() && t.pin_key == d.key)) {
            win::capture(None);
            self.let_go();
        }
        let empty = |s: &crate::overlay::Overlay| s.m.id == self.st.monitor && crate::views::bar::other_tray(&self.st, s.ctx).is_empty();
        if self.st.tray_drag.is_none() && self.panel() == Some(&What::Widget(Island::Tray)) && self.screens.iter().any(empty) {
            self.close(!self.soft);
        }
    }

    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some() || s.on_band(&self.st, x, y)
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    fn modal_allows(&self, slot: Slot) -> bool {
        if self.shown.menu.is_some() {
            slot == Slot::Menu
        } else {
            self.st.start_folder.is_none() || slot == Slot::Folder
        }
    }

    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).filter(|(s, _)| self.modal_allows(*s)).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        let edge = hit.zip(at).filter(|((_, s, _), (x, y))| self.screens[n].edge(*s, *x, *y).is_some()).map(|(h, _)| (h.0, h.1));
        if edge != self.edge {
            for ((w, slot), on) in [(self.edge, false), (edge, true)].into_iter().filter_map(|(e, on)| Some((e?, on))) {
                if let Some(k) = self.index(w) {
                    let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hold(cx, on));
                }
            }
            self.edge = edge;
        }
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        self.point_at_tray(n, hit, at);
        if hit == self.hover {
            if let (true, Some(at)) = (over_apps, at) {
                self.screens[n].lens_to(at);
            }
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        self.try_wheel();
        self.media_keys();
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, _| p.hover(cx, None)));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(i, false, *self.motion);
                }
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(None, *self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, _| p.hover(cx, place)));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(i, true, *self.motion);
            }
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(at, *self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::text_cursor(spot.as_ref().is_some_and(|s| s.role == Role::Field));
        let mut pointed = None;
        if self.panel() == Some(&What::Switcher) && self.switch_cursor.is_none() {
            pointed = spot.as_ref().and_then(|s| window_of(&s.act));
            let chosen = pointed.filter(|_| !self.st.in_cards() && !self.st.cfg.switcher.by_click);
            if let Some(i) = self.st.switch.iter().position(|x| Some(*x) == chosen).filter(|i| *i != self.st.selected) {
                self.st.selected = i;
                self.dirty |= topic::VIEW;
            }
        }
        if self.st.pointed != pointed {
            self.st.pointed = pointed;
            self.dirty |= topic::VIEW;
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
        match peek_change(self.peeked, self.peek_target().map(|t| t.0), self.peek_panel_hovered()) {
            Peek::Wait => self.after(Tick::Peek, 400),
            Peek::Switch => self.peek_now(),
            Peek::End => self.end_peek(),
            Peek::Gap if !self.waiting(Tick::Peek) => self.after(Tick::Peek, 120),
            Peek::Gap => {}
            Peek::Keep => self.cancel(Tick::Peek),
        }
    }

    fn may_peek(&self) -> bool {
        self.st.cfg.bar.peek && !self.run.hands_off && self.shown.menu.is_none() && matches!(self.grab, Grab::None)
    }
    fn peek_panel_hovered(&self) -> bool {
        self.may_peek() && matches!(self.panel(), Some(What::Windows(_))) && matches!(self.hover, Some((_, Slot::Pop, _)))
    }
    pub fn looks_at(&self, h: isize) -> bool {
        if h == 0 {
            self.peek_target().is_some_and(|t| t.0 == 0)
        } else {
            self.peek_panel_hovered() && self.st.wins.iter().any(|w| w.hwnd == h)
        }
    }

    fn peek_target(&self) -> Option<(isize, isize)> {
        let (input, slot, Some(place)) = self.hover.filter(|_| self.may_peek())? else { return None };
        let screen = &self.screens[self.index(input)?];
        match (slot, &screen.spot(slot, place)?.0.act) {
            (Slot::Bar(_), Act::ShowDesktop) => Some((0, screen.show)),
            (Slot::Pop, Act::Window(h) | Act::CloseWindow(h)) if self.peek_panel_hovered() => self.st.wins.iter().any(|w| w.hwnd == *h && !wins::elsewhere(*h)).then_some((*h, screen.show)),
            _ => None,
        }
    }
    pub fn peek_now(&mut self) {
        self.cancel(Tick::Peek);
        if let Some(target) = self.peek_target() {
            if (target.0 == 0 || wins::exists(target.0)) && wins::peek(Some(target)) {
                self.peeked = Some(target.0);
                return;
            }
        }
        self.end_peek();
    }
    pub fn end_peek(&mut self) {
        self.cancel(Tick::Peek);
        if self.peeked.take().is_some() {
            wins::peek(None);
        }
    }

    fn point_at_tray(&mut self, n: usize, hit: Option<(isize, Slot, Option<Place>)>, at: Option<(f32, f32)>) {
        let icon = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).and_then(|(s, r)| match s.act {
            Act::Tray(i) if !self.run.hands_off => Some((self.st.tray.get(i)?, r)),
            _ => None,
        });
        let (Some((icon, r)), Some((x, y))) = (icon, at) else { return self.tray_hover.end() };
        let (x, y, place) = self.screens[n].on_desktop((x, y), r);
        self.tray_hover.to(icon, x, y, place);
    }

    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        if self.dropping {
            let to = hit.zip(spot).and_then(|((w, slot, _), s)| reach(&self.st, self.screens[self.index(w)?].m.id, slot, &s.0));
            if to.is_some() {
                self.after(Tick::Tip, 450);
            }
            return;
        }
        if self.preview_menu() {
            if matches!(hit, Some((_, Slot::Menu, _))) {
                self.cancel(Tick::Unhover);
                return;
            }
            if matches!(spot, Some((Act::Tray(_) | Act::App(_), _))) {
                self.cancel(Tick::Unhover);
                self.after(Tick::Tip, 100);
                return;
            }
            self.after(Tick::Unhover, 320);
        }
        if matches!((&spot, self.panel()), (Some((Act::Tray(_), _)), Some(What::Quick(_) | What::Widget(Island::Tray))) | (Some((Act::App(_), _)), Some(What::Widget(Island::Apps)))) {
            self.after(Tick::Tip, 350);
            return;
        }
        if matches!(spot, Some((Act::Tray(_), _))) && matches!(hit, Some((_, Slot::Bar(Island::Tray), _))) && (self.soft || self.panel().is_none()) {
            self.cancel(Tick::Unhover);
            self.after(Tick::Tip, 350);
            return;
        }
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let calling = if calling { CALLING } else { 0 };
        let rest = REST + calling;
        let wait = self.st.cfg.look.wait_of(Area::Previews) as u64;
        let windows = match &spot {
            Some((Act::App(id), _)) => hit.filter(|h| matches!(h.1, Slot::Bar(_))).and_then(|h| self.index(h.0)).filter(|n| self.st.previewed(id, self.screens[*n].m.id)).map(|_| id.clone()),
            _ => None,
        };
        let over_them = matches!(hit, Some((_, Slot::Pop, _)));
        let mut stays = !self.soft;
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.panel().and_then(|w| crate::overlay::panel_owner(&self.st, w)) == Some(i)));
            match (&windows, self.panel()) {
                (Some(a), Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                (Some(_), Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, wait.min(NEXT));
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            stays = over_it;
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.shown.panel.is_none() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.shown.panel.is_none() {
            self.after(Tick::Tip, wait + calling);
        } else if windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
        if stays && !over_them && matches!(self.panel(), Some(What::Windows(_))) && self.st.previews.settle() {
            self.dirty |= topic::APPS | topic::TURN;
        }
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    pub fn renew_tip(&mut self) -> bool {
        let Some(What::Tip(old)) = self.shown.tip.as_ref().map(|p| &p.what) else { return false };
        let now = self.hover.and_then(|(win, slot, place)| self.screens[self.index(win)?].spot(slot, place?)).and_then(|(s, r)| Some((s.tip.clone()?, r)));
        if now.as_ref().is_some_and(|(t, _)| t == old) {
            return false;
        }
        let tip = self.shown.tip.take();
        self.shown.tip = tip.zip(now).map(|(p, (t, from))| Panel { what: What::Tip(t), from, ..p });
        true
    }
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() && !self.preview_menu() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        if self.dropping {
            match reach(&self.st, mon, slot, &s.act) {
                Some(Reach::Panel(w)) => self.open_soft(w, mon, r),
                Some(Reach::Desktop) => {
                    if !self.run.hands_off && self.st.wins.iter().any(|w| !w.minimized) && wins::behind_desktop().is_empty() {
                        self.show_desktop();
                    }
                }
                Some(Reach::Window(w)) => {
                    self.close(false);
                    if !self.run.hands_off {
                        wins::activate(w);
                    }
                }
                None => {}
            }
            return;
        }
        let group = match (&s.act, self.panel()) {
            (Act::Tray(i), panel) if matches!(panel, Some(What::Quick(_) | What::Widget(Island::Tray))) || (slot == Slot::Bar(Island::Tray) && (panel.is_none() || self.soft)) => {
                let pid = self.st.tray.get(*i).map(smooth_platform::tray::owner_pid).unwrap_or(0);
                let owner = |w: &smooth_platform::wins::Win| self.st.owner.get(&w.hwnd).filter(|id| !id.is_empty());
                self.st
                    .wins
                    .iter()
                    .find(|w| pid != 0 && w.pid == pid)
                    .and_then(owner)
                    .or_else(|| {
                        // A separate tray process may share the executable with one window group.
                        // Avoid guessing between distinct profiles of the same application.
                        let path = (pid != 0).then(|| smooth_platform::util::process_path(pid)).flatten()?;
                        let mut groups = self.st.wins.iter().filter(|w| !w.exe.is_empty() && w.exe.eq_ignore_ascii_case(&path)).filter_map(owner);
                        let first = groups.next()?;
                        groups.all(|other| other == first).then_some(first)
                    })
                    .cloned()
            }
            (Act::App(id), Some(What::Widget(Island::Apps))) if self.st.owner.values().any(|x| x == id) => Some(id.clone()),
            _ => None,
        };
        if let Some(id) = group {
            if slot == Slot::Bar(Island::Tray) {
                self.cancel(Tick::Unhover);
                self.open_soft(What::Windows(id), mon, r);
                return;
            }
            self.st.look_at(&id, mon);
            self.st.preview_popup = true;
            self.shown.menu = Some(Panel { what: What::Windows(id), monitor: mon, from: r });
            self.dirty |= topic::VIEW | topic::APPS;
            return;
        }
        if self.preview_menu() {
            self.close_menu();
        }
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.previewed(id, mon) {
                if self.soft || self.shown.panel.is_none() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.shown.panel.is_none() {
            return self.open_soft(What::Shot, mon, r);
        }
        if matches!(s.act, Act::Tray(_)) {
            self.tray_hover.rest();
        }
        let own = self.panel().and_then(|w| crate::overlay::grows_from(&self.st, w));
        if matches!(slot, Slot::Bar(i) if own != Some(i)) && !self.soft && self.shown.panel.is_some() {
            return;
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft && slot != Slot::Pop {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        self.dropping = false;
        if matches!(self.grab, Grab::Window | Grab::Tray | Grab::Start { .. }) {
            win::capture(None);
            return self.let_go();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.tray_hover.end();
        self.end_peek();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.preview_menu() && !matches!(hit, Some((Slot::Menu, _))) {
            self.close_menu();
        }
        if let Some(menu) = self.shown.menu.as_ref().filter(|_| !matches!(hit, Some((Slot::Menu, _)))) {
            let open = match &menu.what {
                What::Menu(Menu::App(id)) => Some(id.as_str()),
                _ => None,
            };
            let requested = match (button, hit) {
                (Button::Right, Some((slot @ Slot::Bar(Island::Apps), Some(place)))) => self.screens[n].spot(slot, place).and_then(|(spot, _)| match &spot.alt {
                    Act::Open(What::Menu(Menu::App(id))) => Some(id.as_str()),
                    _ => None,
                }),
                _ => None,
            };
            if !smooth_core::tasks::switch_menu(open, requested) {
                return self.leave_menu();
            }
        }
        if beside(self.panel(), hit) {
            self.end_switch(true);
            win::capture(Some(h));
            self.grab = Grab::Beside;
            return;
        }
        let opened = self.opened.take().filter(|_| button == Button::Left && !self.soft && self.panel().is_some());
        let spot = hit.and_then(|(slot, place)| self.screens[n].spot(slot, place?));
        if opened.is_some_and(|(from, when)| clicked_again(from, self.pointer(), when.elapsed(), spot.is_none())) {
            return self.close(true);
        }
        if self.shown.menu.is_none() && self.st.start_folder.is_some() && !matches!(hit, Some((Slot::Folder, _))) {
            return self.show_folder(None);
        }
        let Some((slot, place)) = hit else {
            if self.screens[n].on_band(&self.st, x, y) {
                if button == Button::Right {
                    self.open_menu(What::Menu(Menu::Bar(None)), self.screens[n].m.id, rect(x, y, 0.0, 0.0));
                } else if !self.panel().is_some_and(in_the_middle) {
                    self.close(true);
                }
            }
            return;
        };
        if slot == Slot::Sheet {
            self.close(false);
            self.take_keyboard(h);
        }
        if let Some(d) = self.screens[n].edge(slot, x, y).filter(|_| button == Button::Left) {
            win::capture(Some(h));
            self.grab = Grab::Scroll(slot, d);
            return self.scroll_to(n, slot, y - d);
        }
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            if self.is_island(n, slot) && button == Button::Right {
                self.open_menu(What::Menu(Menu::Bar(None)), self.screens[n].m.id, rect(x, y, 0.0, 0.0));
            } else if button == Button::Left && self.pulls(n, slot) {
                win::capture(Some(h));
                self.take_cards(x);
            } else {
                self.set_field(self.home_field());
                if let Some(from) = self.handle(n, slot, y).filter(|_| button == Button::Left) {
                    win::capture(Some(h));
                    self.grab = Grab::Sheet((x - from.0, y - from.1));
                } else if let (Slot::Bar(i), Button::Left, true) = (slot, button, self.is_island(n, slot)) {
                    win::capture(Some(h));
                    self.grab = Grab::Rim(i, x, y);
                }
            }
            return;
        };
        let place = place.unwrap();
        let leaves = match self.st.field {
            Some(Field::Rename(_)) => !matches!(spot.act, Act::Field(_)),
            Some(Field::FolderName) => !matches!(spot.act, Act::Field(Field::FolderName)),
            _ => false,
        };
        if leaves {
            self.set_field(None);
        }
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_) | Act::TodoRename(_)) {
            self.keep_open(h);
        }
        if slot == Slot::Sheet && matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && wins::foreground() != h {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                let thick = spot.r.h > 26.0;
                self.slide(s, r, thick, x);
                Grab::Slide(s.clone(), r, thick)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                let under = self.place_caret(n, slot, *f, (x, y), win::held(VK_SHIFT));
                self.tick_line(*f, under);
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                let beside = slot == Slot::Bar(Island::Tray) && r.contains(x, y) && !r.center(24.0, 24.0).contains(x, y);
                let drag = spot.drag.clone().filter(|_| !beside);
                let pin = match &spot.act {
                    Act::StartTile(tile) => Some(tile.clone()),
                    _ => None,
                };
                Grab::Press { win: h, slot, place, label: spot.label.clone(), window: window_of(&spot.act), button, shift: win::held(VK_SHIFT), x, y, drag, pin, take: spot.take }
            }
        };
    }
    fn handle(&self, n: usize, slot: Slot, y: f32) -> Option<(f32, f32)> {
        let s = self.screens[n].surface(slot).filter(|s| matches!(s.what, What::Settings(_)) || movable(&s.what) && y < s.rect.y + HANDLE)?;
        let rest = middle(self.screens[n].ctx, (s.rect.w, s.rect.h));
        Some((s.rect.x - rest.x, s.rect.y - rest.y))
    }
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let at = at.map(|(x, y)| (x - s.rect.x, y - s.rect.y));
            s.each(cx, |cx, page, _| {
                page.press(cx, place, at)?;
                match page.spot(place).and_then(|p| p.pic.as_ref()) {
                    Some(key) => page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                    None => Ok(()),
                }
            })
        });
    }
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        self.catch_up();
        self.beat = None;
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window | Grab::Tray | Grab::Start { .. } | Grab::Press { pin: Some(_), button: Button::Left, .. }) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, window, button: b, shift, pin, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                if hit != Some((slot, Some(place))) || spot.label != label || window_of(&spot.act) != window {
                    return;
                }
                if pin.is_some() && !matches!(&spot.act, Act::StartTile(t) if Some(t) == pin.as_ref()) {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => {
                        let opens = matches!(spot.act, Act::Toggle(_));
                        self.act(spot.act.app().filter(|_| shift).cloned().map_or(spot.act, Act::NewWindow), at);
                        self.opened = opens.then(|| (self.pointer(), Instant::now()));
                    }
                    Button::Right => {
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, Slot::Bar(i)) if self.is_island(n, slot) => Act::Open(What::Menu(Menu::Bar(Some(i)))),
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::One(_, w) if self.st.cfg.bar.middle_click_closes => self.act(Act::CloseWindow(w), at),
                        Act::App(id) | Act::One(id, _) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) | Act::CloseWindow(w) => self.close_window(w),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, _) => self.drop_app(n, &id),
            Grab::Start { win, slot, icons } => {
                self.cancel(Tick::StartScroll);
                self.cancel(Tick::StartGroup);
                self.dirty |= topic::SEARCH;
                if let Some(d) = self.st.pin_drag.take().filter(|d| win == h && button == Button::Left && d.folder == self.st.start_folder && self.panel() == Some(&What::Start)) {
                    if matches!(d.tiles[d.from], smooth_core::start::Tile::Folder(_)) {
                        self.land_pin(win, slot, icons, if d.target == Target::Insert { d.gap } else { d.from });
                    }
                    let mut pins = self.st.start_pins();
                    if d.finish(&mut pins, tr("New folder")) {
                        self.arrange(|p| *p = pins);
                    }
                }
            }
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => self.drop_window(),
            Grab::Tray => self.drop_tray(false),
            Grab::Cards(p) => self.throw_cards(p),
            Grab::Sheet(_) => self.dirty |= topic::VIEW,
            _ => {}
        }
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    pub fn let_go(&mut self) {
        (self.late, self.beat) = (None, None);
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Start { win, slot, icons } => {
                self.cancel(Tick::StartScroll);
                self.cancel(Tick::StartGroup);
                if let Some(d) = self.st.pin_drag.take() {
                    self.land_pin(win, slot, icons, d.from);
                }
                self.dirty |= topic::SEARCH;
                if let Some(n) = self.index(win) {
                    self.point(n, None);
                }
            }
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Tray => self.drop_tray(true),
            Grab::Sheet(_) => self.dirty |= topic::VIEW,
            Grab::Cards(p) => self.throw_cards(p),
            Grab::Text(..) | Grab::Scroll(..) | Grab::Rim(..) | Grab::Beside => {}
        }
    }

    fn slide(&mut self, s: &Slide, r: Rect, thick: bool, x: f32) {
        let v = if thick { (x - r.x - r.h / 2.0) / (r.w - r.h) } else { (x - r.x) / r.w };
        self.slide_to(s, v.clamp(0.0, 1.0));
    }
    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    (x.volume, x.muted) = (v, false);
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                let all = self.st.cfg.quick.all_screens;
                for x in self.st.screens.iter_mut().filter(|x| all || x.monitor == *m) {
                    x.level = v;
                    let _ = self.to.light.send(smooth_platform::power::Cmd::Set(x.monitor, v));
                }
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Tint => self.set(|c| c.look.tint = Look::THICKEST * v),
            Slide::Pointer => self.set(|c| c.look.pointer_size = 1.0 + (Look::POINTER_MOST - 1.0) * v),
            Slide::Knob(k) => self.set(|c| k.turn(c, v)),
            Slide::Pace(p) => self.set(|c| p.turn(c, v)),
            Slide::Wheel(d) => {
                let app = self.st.program.clone();
                self.set(|c| c.scroll.change(app.as_deref(), |f| d.turn(f, v)));
            }
            Slide::Rate => {
                let hertz = self.st.hertz;
                self.set(|c| c.live.turn(v, hertz));
            }
            Slide::Distance => self.set(|c| c.bar.distance = (Bar::DISTANCE_MAX * v).round()),
            Slide::Size => {
                self.st.size = Some(General::size_at(v));
                self.dirty |= topic::VIEW;
            }
            Slide::Growth => self.set(|c| c.bar.growth = ((Bar::GROWTH_MIN + (Bar::GROWTH_MAX - Bar::GROWTH_MIN) * v) * 20.0).round() / 20.0),
            Slide::Recent => self.set(|c| c.bar.recent = (Bar::RECENT_MAX as f32 * v).round() as u8),
            Slide::Shadows => self.set(|c| c.look.shadows = (v * 20.0).round() * 5.0),
            Slide::Corners => self.set(|c| c.look.corners = (v * 20.0).round() * 5.0),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
        }
    }
    fn slide_end(&mut self, s: &Slide) {
        match (s, &self.st.track) {
            (Slide::Seek, Some(t)) => {
                let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
            }
            (Slide::Distance | Slide::Size, _) => self.later(Tick::Settled, 300),
            (Slide::Volume, _) if self.st.cfg.quick.chime => {
                let _ = self.to.audio.send(audio::Cmd::Chime);
            }
            _ => {}
        }
    }

    fn land_pin(&mut self, win: isize, slot: Slot, icons: Vec<crate::surface::DragIcon>, i: usize) {
        let Some(n) = self.index(win) else { return };
        let screen = &self.screens[n];
        let Some((x, y)) = screen.surface(slot).and_then(|s| s.page.landing(i)) else { return };
        if self.motion.follow().is_none() {
            return;
        }
        for icon in &icons {
            icon.land(x, y, screen.scale, *self.motion);
        }
        self.landing = icons;
        self.later(Tick::Landed, self.motion.content_in().as_millis() as u64 + 20);
    }

    pub fn scroll_pins(&mut self) {
        let Grab::Start { win, slot, .. } = self.grab else { return };
        let Some(n) = self.index(win) else { return };
        let (x, y) = self.screens[n].desktop_point(self.last.0, self.last.1);
        let Some(by) = self.screens[n].surface(slot).and_then(|s| s.page.pin_edge(x - s.rect.x, y - s.rect.y)) else { return };
        self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, w| p.shift_pins(cx, w, by)));
        self.drag_pin(n, x, y);
    }
    fn drag_pin(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Start { win, slot, icons } = &self.grab else { return };
        let screen = &self.screens[n];
        if screen.input != *win {
            return;
        }
        let Some(s) = screen.surface(*slot) else { return };
        icons.iter().for_each(|i| i.move_to(x - s.rect.x, y - s.rect.y, screen.scale));
        let cell = s.page.pin_cell(x - s.rect.x, y - s.rect.y);
        let outside = self.st.start_folder.is_some() && !s.rect.contains(x, y) && screen.hit(&self.st, x, y).is_some_and(|(slot, _)| screen.surface(slot).is_some_and(|s| s.what == What::Start));
        let Some(d) = &mut self.st.pin_drag else { return };
        let edge = s.page.pin_edge(x - s.rect.x, y - s.rect.y).is_some();
        let old = (d.gap, d.target);
        d.aim(cell, outside);
        if old == (d.gap, d.target) {
            if edge {
                self.after(Tick::StartScroll, 170);
            } else {
                self.cancel(Tick::StartScroll);
            }
            return;
        }
        let target = d.target;
        let group = matches!(target, Target::Group(_));
        if matches!(old.1, Target::Group(_)) != group {
            icons.iter().for_each(|i| i.grouping(group, *self.motion));
        }
        if edge {
            self.after(Tick::StartScroll, 170);
        } else {
            self.cancel(Tick::StartScroll);
        }
        self.cancel(Tick::StartGroup);
        if matches!(target, Target::Wait(_)) {
            self.after(Tick::StartGroup, GROUP_DELAY);
        }
        self.dirty |= topic::SEARCH;
    }

    pub fn arm_start_group(&mut self) {
        let Grab::Start { icons, .. } = &self.grab else { return };
        let Some(d) = self.st.pin_drag.as_mut().filter(|d| matches!(d.target, Target::Wait(_))) else { return };
        d.arm();
        icons.iter().for_each(|i| i.grouping(true, *self.motion));
        self.dirty |= topic::SEARCH;
    }

    fn drag_app(&mut self, n: usize, x: f32) {
        let Grab::App(key, _) = &self.grab else { return };
        let key = key.clone();
        let (scale, edge) = (self.screens[n].scale, self.screens[n].edge);
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let start = edge.turn((s.rect.x, s.rect.y)).0;
        let all: Vec<_> = s.page.out.spots.iter().filter_map(|p| Some((p, p.drag.as_ref()?, p.act.app()?))).collect();
        let Some(from) = all.iter().position(|c| *c.1 == key) else { return };
        let centres: Vec<(String, f32)> = all.iter().map(|(p, _, id)| (id.to_string(), edge.turn(p.r.center_point()).0 + start)).collect();
        let at = x.clamp(centres[0].1, centres[centres.len() - 1].1) - start;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.each(cx, |_, p, _| p.carry(edge, &key, at, scale)));
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, x);
        if centres[to].0 != centres[from].0 {
            let place = |st: &State, k: &str| st.order.iter().position(|o| o == k);
            if let (Some(a), Some(b)) = (place(&self.st, &centres[from].0), place(&self.st, &centres[to].0)) {
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| {
            s.each(cx, |_, p, _| {
                p.held = None;
                Ok(())
            })
        });
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    fn can_drag(&self, n: usize, i: Island) -> bool {
        !self.st.cfg.bar.locked && self.screens[n].side == Side::Here && self.is_island(n, Slot::Bar(i))
    }
    fn take_island(&mut self, n: usize, i: Island, px: f32, x: f32) {
        let Some(r) = self.screens[n].island(i) else { return };
        let grip = px - self.screens[n].seat(r).middle();
        self.hide_tip();
        self.st.keys = None;
        self.close(false);
        self.grab = Grab::Island(i, grip);
        self.drag_island(n, i, x - grip);
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32) {
        self.shown.held = Some((i, x, self.screens[n].m.id));
        self.dirty |= topic::VIEW;
        let (s, mut bar) = (&self.screens[n], self.st.cfg.bar.clone());
        let item = |i: Island, r: Rect| match i {
            Island::Pill if s.edge.upright() => Item { kind: i, w: crate::views::bar::pill_slot(&self.st, &self.gfx.shared) },
            _ => Item { kind: i, w: s.edge.turn((r.w, r.h)).0 },
        };
        let Some(held) = s.island(i).map(|r| item(i, r)) else { return };
        let rows = Bar::ZONES.map(|z| s.bar.iter().filter(|b| bar.zone(b.0) == Some(z)).map(|b| item(b.0, b.1.rect)).collect::<Vec<_>>());
        let Some(now) = rows.iter().enumerate().find_map(|(z, r)| Some((z, r.iter().position(|k| k.kind == i)?))) else { return };
        let others = rows.map(|r| r.into_iter().filter(|k| k.kind != i).collect::<Vec<_>>());
        let whole = bar.gathered();
        let open = [0, 1, 2].map(|z| whole.is_none_or(|w| w == Bar::ZONES[z]).then_some(&others[z][..]));
        let to = drop_at(open, held, x, now, s.edge.turn((s.ctx.w, s.ctx.h)).0, |a, b| if bar.together(a, b) { 0.0 } else { GAP }, bar.distance);
        let mut under = s.bar.iter().filter(|b| bar.merge == Merge::Hand && ![i, Island::Pill].contains(&b.0) && matches!(b.1.what, What::Island(_))).map(|b| (b.0, s.seat(b.1.rect)));
        let under = under.find(|(_, r)| r.at <= x && x < r.end()).and_then(|(k, r)| Some((k, bar.zone(k)?, r.middle() > x)));
        let (zone, next) = match under {
            Some((k, z, before)) => (z, before.then_some(k)),
            None if to == now => (Bar::ZONES[to.0], bar.row(Bar::ZONES[to.0]).iter().skip_while(|k| **k != i).nth(1).copied()),
            None => (Bar::ZONES[to.0], others[to.0].get(to.1).map(|k| k.kind)),
        };
        bar.place(i, zone, next, under.map(|u| u.0));
        if bar != self.st.cfg.bar {
            self.set(|c| c.bar = bar);
        }
    }

    fn scroll_to(&mut self, n: usize, slot: Slot, y: f32) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.drag(cx, &what, y - s.rect.y)
        });
        self.rests();
    }
    fn rests(&mut self) {
        if crate::uia::listening() {
            self.later(Tick::Rested, 100);
        }
    }
    fn wheel(&mut self, h: isize, turn: win::Wheel, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if self.st.in_cards() && self.panel() == Some(&What::Switcher) {
            self.turned -= turn.delta;
            let steps = self.turned / WHEEL_DELTA as i32;
            self.turned -= steps * WHEEL_DELTA as i32;
            if steps != 0 {
                self.choose(steps as isize);
            }
            return;
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, place)) = self.screens[n].hit(&self.st, x, y) else { return };
        if !self.modal_allows(slot) {
            return;
        }
        let shown = self.screens[n].surface(slot);
        if let Some(What::Windows(id)) = shown.map(|s| &s.what) {
            let pages = crate::views::widgets::page_count(&self.st, self.screens[n].ctx, id);
            let current = self.st.preview_page.min(pages - 1);
            self.st.preview_page = if turn.delta < 0 { (current + 1).min(pages - 1) } else { current.saturating_sub(1) };
            self.dirty |= topic::APPS | topic::TURN;
            return;
        }

        let dial = shown.zip(place).and_then(|(s, p)| match (&s.what, &s.page.spot(p)?.act) {
            (what, Act::Slide(to @ (Slide::App(_) | Slide::Volume))) if crate::views::has_player(what) => Some(to.clone()),
            (What::Quick(Quick::Main), Act::Slide(Slide::Volume) | Act::Mixer) => Some(Slide::Volume),
            _ => None,
        });
        if let Some(to) = dial {
            let app = self.st.player().filter(|_| to != Slide::Volume);
            let now = app.map_or(self.st.sound.volume, |s| s.volume);
            if to != Slide::Volume || !self.st.sound.muted || turn.delta > 0 {
                self.slide_to(&to, (now + turn.delta as f32 / 120.0 * TURN).clamp(0.0, 1.0));
            }
            return;
        }
        let over = place.filter(|p| matches!(p, Place::Chrome(_))).and_then(|p| Some(self.screens[n].spot(slot, p)?.0.act.clone()));
        if let Some(Act::Slide(s)) = over {
            if let Some(v) = self.place_of(&s) {
                self.turned += turn.delta;
                let steps = self.turned / 60;
                if steps != 0 {
                    self.turned -= steps * 60;
                    self.slide_to(&s, (v + steps as f32 / 100.0).clamp(0.0, 1.0));
                }
                return;
            }
        }
        let act = place.filter(|_| matches!(slot, Slot::Bar(_))).and_then(|p| self.screens[n].spot(slot, p)).map(|(s, _)| &s.act);
        match act {
            Some(Act::Tray(_)) => return,
            Some(act) if act.app().is_some() && self.st.cfg.bar.wheel != Wheel::Nothing => {
                let (id, monitor) = (act.app().cloned().unwrap_or_default(), self.screens[n].m.id);
                return self.wheel_over(id, monitor, turn.delta);
            }
            _ => {}
        }
        let island = self.screens[n].surface(slot).and_then(|s| if let What::Island(i) = s.what { Some(i) } else { None });
        let keyboard = place.and_then(|p| self.screens[n].spot(slot, p)).is_some_and(|(s, _)| matches!(s.act, Act::Open(What::Menu(Menu::Keyboard))));
        if island == Some(Island::Desktops) || island.is_some() && !keyboard && self.st.cfg.bar.scrolling == Scrolling::Desktops {
            let steps = self.steps.turn(turn.delta, turn.fine, Instant::now());
            return self.next_desk(-steps as isize);
        }
        if matches!(island, Some(Island::Pill | Island::Status)) {
            self.turned += turn.delta;
            if keyboard {
                let steps = self.turned / 120;
                if steps != 0 {
                    self.turned -= steps * 120;
                    self.next_layout(-steps);
                }
                return;
            }
            let steps = self.turned / 60;
            self.turned -= steps * 60;
            if steps != 0 {
                self.volume(steps);
            }
            return;
        }
        let leaves = self.screens[n].surface(slot).filter(|s| s.page.out.leaves.zip(s.local(x, y)).is_some_and(|(r, (x, y))| r.contains(x, y)));
        if let Some(whole) = leaves.map(|s| s.what == What::Calendar || self.st.month) {
            self.turned += turn.delta;
            let steps = self.turned / 120;
            if steps != 0 {
                self.turned -= steps * 120;
                self.st.day = self.st.leaf(-steps as i64, whole);
                self.dirty |= topic::VIEW;
            }
            return;
        }
        let gliding = self.trying.is_some();
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let at = s.local(x, y);
            s.each(cx, |cx, p, w| p.scroll(cx, w, at, turn, gliding))
        });
        self.rests();
        self.hover = None;
        if matches!(self.grab, Grab::Start { .. }) {
            self.drag_pin(n, x, y);
        } else {
            self.point(n, Some((x, y)));
            self.point_clip();
        }
    }
    fn wheel_over(&mut self, id: String, monitor: isize, delta: i32) {
        let notch = if self.st.cfg.bar.wheel == Wheel::Windows { 120 } else { 60 };
        self.turned += delta;
        let steps = self.turned / notch;
        self.turned -= steps * notch;
        if steps == 0 {
            return;
        }
        if self.st.cfg.bar.wheel == Wheel::Volume {
            let _ = self.to.audio.send(audio::Cmd::App(audio::Turn { programs: self.st.programs(&id), app: id, by: steps }));
            return;
        }
        let all = self.windows_of(&id, monitor);
        if all.is_empty() {
            return;
        }
        let last = self.flipped.map(|(h, t)| (h, t.elapsed().as_millis()));
        if last.is_some_and(|l| l.1 < 120) {
            return;
        }
        let now = last.filter(|l| l.1 < 600).map_or(self.st.active, |l| l.0);
        let mut row = all.clone();
        row.sort_by_key(|w| self.st.opened.iter().position(|o| o == w));
        let to = smooth_core::tasks::beside(&row, now, steps > 0).unwrap_or(all[0]);
        if to != now {
            self.close(false);
            self.flipped = Some((to, Instant::now()));
            wins::activate(to);
        }
    }
    fn place_of(&self, s: &Slide) -> Option<f32> {
        match s {
            Slide::Volume => Some(self.st.sound.volume),
            Slide::Brightness(m) => self.st.screens.iter().find(|x| x.monitor == *m).map(|x| x.level),
            Slide::App(exe) => self.st.sound.sessions.iter().find(|x| x.exe == *exe).map(|x| x.volume),
            _ => None,
        }
    }
    pub fn go_to_letter(&mut self, monitor: isize, l: char, keys: bool) {
        let Some(y) = crate::views::start::letters(&self.st).into_iter().find(|x| x.0 == l).map(|x| x.1) else { return };
        let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) else { return };
        let is_start = |s: &Slot| self.screens[n].surface(*s).is_some_and(|s| s.what == What::Start);
        let Some(slot) = [Slot::Pop, Slot::Bar(Island::Pill)].into_iter().find(is_start) else { return };
        let first = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, w| p.jump(cx, w, y)));
        if let (Some(Ok(Some(p))), true) = (first, keys) {
            self.focus_on(n, slot, p);
        }
    }
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    pub fn volume_shown(&mut self) {
        self.st.hush();
        self.st.volume_of = None;
        self.st.volume_until = Some(Instant::now() + LEVEL);
        self.dirty |= topic::SOUND | topic::PILL;
    }
    pub fn brightness_shown(&mut self, percent: u8) {
        self.st.hush();
        self.st.light = Some((percent as f32 / 100.0, Instant::now() + LEVEL));
        self.dirty |= topic::PILL;
    }

    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start if self.st.start_folder.is_some() => None,
            What::Start | What::Launcher => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            What::Widget(i) => self.st.tools.field(*i).map(Field::Tool),
            _ => None,
        }
    }
    fn composing(&self) -> bool {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if let Some(f) = self.st.field {
            if let Some(t) = self.st.drafts.get_mut(&f) {
                if t.preedit.take().is_some() {
                    self.dirty |= topic::EDIT;
                }
            }
        }
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            let draft = self.st.drafts.entry(f).or_default();
            if f == Field::Seconds {
                *draft = TextBox::new(&self.st.cfg.alerts.brief().as_secs().to_string());
                draft.select_all();
            }
        } else if let Some(h) = self.keyboard.take() {
            let _ = win::keyboard(h, false);
            self.make_room(h, None);
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, (x, y): (f32, f32), select: bool) -> Option<usize> {
        if self.composing() {
            self.cancel_ime();
        }
        let (a, size) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.offset(s.rect.x, s.rect.y), q)))?;
        let sh = self.gfx.shared.clone();
        let masked = self.st.masked(f);
        let t = self.st.drafts.get_mut(&f)?;
        let shown = if masked { "•".repeat(t.len()) } else { smooth_core::notes::laid_out(&t.text) };
        let (wrap, y) = if t.lines { (Some(a.w), y - a.y) } else { (None, 1.0) };
        let (place, under) = sh.char_at(&shown, size, wrap, (x - a.x, y));
        t.place(place, select);
        self.dirty |= topic::EDIT;
        under
    }
    fn line_key(&mut self, f: Field, k: VIRTUAL_KEY, shift: bool) -> bool {
        const FAR: f32 = 1e4;
        if !matches!(k, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END) {
            return false;
        }
        let Some((n, slot)) = self.front() else { return false };
        let Some((a, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f)) else { return false };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&f).filter(|t| t.lines) else { return false };
        let text = smooth_core::notes::laid_out(&t.text);
        let r = sh.place_of(&text, size, Some(a.w), t.caret);
        let to = match k {
            VK_UP => (r.x, r.cy() - r.h),
            VK_DOWN => (r.x, r.cy() + r.h),
            VK_PRIOR => (r.x, r.cy() - r.h * PAGE_LINES),
            VK_NEXT => (r.x, r.cy() + r.h * PAGE_LINES),
            VK_HOME => (0.0, r.cy()),
            _ => (FAR, r.cy()),
        };
        let at = match to {
            (_, y) if y < 0.0 => 0,
            (_, y) if y > sh.measure(&text, size, 400, Some(a.w)).1.max(r.bottom()) => t.len(),
            to => sh.char_at(&text, size, Some(a.w), to).0,
        };
        t.place(at, shift);
        self.dirty |= topic::EDIT;
        true
    }
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_Z if ctrl => t.undo(shift),
            VK_Y if ctrl => t.undo(true),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                if !s.is_empty() && !f.secret() {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(s) = clipboard::read_text(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn ime(&mut self, ime: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        match ime {
            win::Ime::Preedit(s, cursor) => {
                self.st.drafts.entry(f).or_default().set_preedit(&s, cursor);
                self.dirty |= topic::EDIT;
            }
            win::Ime::Commit(s) => {
                let changed = !s.is_empty();
                self.st.drafts.entry(f).or_default().commit_preedit(&s);
                self.dirty |= topic::EDIT;
                if changed {
                    self.edited(f);
                }
            }
            win::Ime::End => {
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    if t.preedit.take().is_some() {
                        self.dirty |= topic::EDIT;
                    }
                }
            }
        }
    }
    pub fn typed(&mut self, c: char) {
        if self.key_used || c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if let Some(m) = &self.shown.menu {
            let (letters, monitor) = (m.what == What::Menu(Menu::Letters), m.monitor);
            let l = c.to_uppercase().next().unwrap_or(c);
            if letters && crate::views::start::letters(&self.st).iter().any(|x| x.0 == l) {
                self.close_menu();
                self.go_to_letter(monitor, l, true);
            } else if !letters {
                self.menu_letter(l);
            }
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                (self.st.results, self.st.selected) = (crate::search::typed(&self.st, &self.st.query(), &self.st.results), 0);
                self.reveal = true;
                self.st.seeking = self.st.files_wanted().is_some();
                match self.st.files_wanted() {
                    Some(q) if self.st.index.files > 0 => self.to.index.find(q),
                    _ => self.later(Tick::Files, 120),
                }
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::AlarmName => self.rename_alarm(),
            Field::Tool(f) => self.edited_tool(f),
            _ => {}
        }
    }

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        self.key_used = false;
        if matches!(self.grab, Grab::Start { .. }) {
            self.key_used = true;
            if k == VK_ESCAPE {
                win::capture(None);
                self.let_go();
            }
            return;
        }
        if self.composing() {
            return;
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.panel().is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let letters = self.shown.menu.as_ref().is_some_and(|m| m.what == What::Menu(Menu::Letters));
        let searching = self.searches() && !self.st.query().is_empty();
        match k {
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if ctrl && !menu && self.move_tile(k) => return,
            VK_ESCAPE if menu => return self.leave_menu(),
            VK_ESCAPE if self.panel() == Some(&What::Launcher) => return self.shut(true),
            VK_ESCAPE if self.st.start_folder.is_some() => {
                if self.st.field == Some(Field::FolderName) {
                    self.st.drafts.remove(&Field::FolderName);
                    return self.set_field(None);
                }
                return self.show_folder(None);
            }
            VK_ESCAPE if self.st.peek && self.panel() == Some(&What::Clips) => return self.peek(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Settings) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    Some(Field::Search) if self.st.sieve.iter().any(|s| !s.is_empty()) => {
                        self.st.sieve = Default::default();
                        self.dirty |= topic::EDIT;
                        self.edited(Field::Search);
                    }
                    Some(f) if f.secret() => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    Some(f @ Field::Rename(_)) => {
                        self.st.drafts.remove(&f);
                        self.renamed();
                    }
                    _ => self.shut(true),
                }
                return;
            }
            _ if self.clips_key(k, ctrl) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_LEFT | VK_RIGHT if searching && !menu && !ctrl && !shift && self.search_side(k == VK_RIGHT) => return,
            VK_UP | VK_DOWN if menu && !letters => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP if searching && !menu && self.focus.is_none() && self.st.selected == 0 && self.st.command().is_some() => {
                if let Some(c) = crate::search::earlier(&self.st) {
                    self.recall(&c);
                }
                return;
            }
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if searching && !menu && self.focus.is_none() => {
                let (n, at) = (self.st.results.len(), self.st.selected);
                if n > 0 {
                    self.st.selected = match k {
                        VK_UP => (at + n - 1) % n,
                        VK_DOWN => (at + 1) % n,
                        VK_PRIOR => at.saturating_sub(crate::views::start::ROWS),
                        _ => (at + crate::views::start::ROWS).min(n - 1),
                    };
                    self.reveal = true;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            _ if !menu && self.storage_key(k) => return,
            VK_F2 if !menu => {
                if let Some(i) = self.pointed_todo() {
                    self.rename(i);
                }
                return;
            }
            VK_RETURN if matches!(self.st.field, Some(Field::Rename(_))) => return self.renamed(),
            VK_RETURN if self.focus.is_none() && self.enter_line() => return,
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        self.chose(&h);
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_) | Act::Shell(_, true) | Act::Run(_, _, true))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                self.key_used = true;
                return self.press_focus(false);
            }
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if !ctrl && self.line_key(f, k, shift) {
                self.reveal = true;
                return;
            }
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    fn move_tile(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(Act::StartTile(tile)) = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.act.clone()) else { return false };
        let folder = self.st.start_folder;
        let row = crate::views::start::cols(&self.st, folder.is_some()) as isize;
        let by = match k {
            VK_LEFT => -1,
            VK_RIGHT => 1,
            VK_UP => -row,
            _ => row,
        };
        self.arrange(|p| {
            p.shift(folder, &tile, by);
        });
        let at = self.st.start_pins().tiles(folder).and_then(|t| t.iter().position(|t| *t == tile));
        self.focus = at.map(|i| (w, slot, Place::Body(i)));
        true
    }
    fn search_side(&mut self, right: bool) -> bool {
        let Some((n, slot)) = self.front() else { return false };
        let Some(s) = self.screens[n].surface(slot) else { return false };
        let order = s.page.order();
        let open = order.iter().position(|p| s.page.spot(*p).is_some_and(|spot| opens_result(&spot.act, spot.role, self.st.selected)));
        let Some(open) = open else { return false };
        let focus = self.focus.filter(|f| f.1 == slot).and_then(|f| order.iter().position(|p| *p == f.2));
        if right {
            if focus.is_none() && !self.st.drafts.get(&Field::Search).is_some_and(at_end) {
                return false;
            }
            if focus.is_none_or(|i| i < open) {
                self.focus_on(n, slot, order[open]);
            }
        } else if focus.is_some_and(|i| i >= open) {
            self.show_focus(None);
            self.set_field(Some(Field::Search));
        } else {
            return false;
        }
        true
    }
    pub fn keyboard(&self) -> At {
        let monitor = self.front_panel().map_or(self.st.monitor, |p| p.monitor);
        let r = self.screens.iter().find(|s| s.m.id == monitor).map(|s| s.anchor(&self.st)).unwrap_or_default();
        At { monitor, slot: Slot::Pop, from: r, x: r.cx(), y: r.y }
    }
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.front_panel())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let slot = match &p.what {
            What::Menu(_) => Slot::Menu,
            w if movable(w) => Slot::Sheet,
            What::Start if self.st.start_folder().is_some() => Slot::Folder,
            w => crate::overlay::grows_from(&self.st, w).map_or(Slot::Pop, Slot::Bar),
        };
        Some((n, slot))
    }
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None if self.panel() == Some(&What::Storage) && s.page.place(Place::Body(0)).is_some() => return self.focus_on(n, slot, Place::Body(0)),
                None => return self.step(1),
            },
        };
        let nested = self.panel() == Some(&What::Storage);
        let holds = |a: &Rect, b: &Rect| a != b && a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.bottom() >= b.bottom();
        let outer = |r: &Rect| !nested || !all.iter().any(|(_, o)| holds(o, r) && !holds(o, &here));
        let best = all
            .iter()
            .filter(|(_, r)| outer(r))
            .filter_map(|&(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn menu_letter(&mut self, l: char) {
        let Some((n, Slot::Menu)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(Slot::Menu) else { return };
        let order = s.page.order();
        let from = self.focus.filter(|f| f.1 == Slot::Menu).and_then(|f| order.iter().position(|p| *p == f.2)).map_or(0, |i| i + 1);
        let begins = |p: &&Place| s.page.spot(**p).is_some_and(|s| s.label.chars().next().is_some_and(|c| c.to_uppercase().next() == Some(l)));
        if let Some(p) = order[from..].iter().chain(&order[..from]).find(begins).copied() {
            self.focus_on(n, Slot::Menu, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, page, w| page.focus(cx, w, None)));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, page, w| page.focus(cx, w, Some(p))));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
            }
        }
        crate::uia::focused(self);
    }
    fn below(&self, slot: Slot, r: Rect) -> (f32, f32) {
        if matches!(slot, Slot::Bar(_)) && self.st.cfg.bar.edge.upright() {
            r.center_point()
        } else {
            (r.x, r.bottom())
        }
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        let act = if menu { s.alt } else { s.act };
        if let Act::Letter(l) = act {
            self.close_menu();
            return self.go_to_letter(self.screens[n].m.id, l, true);
        }
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { self.below(slot, r) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    pub fn check_focus(&mut self) {
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if self.panel() == Some(&What::Switcher) && self.switch_cursor.is_none() {
            let over = self.hover.and_then(|(w, s, p)| window_of(&self.screens[self.index(w)?].spot(s, p?)?.0.act));
            if over != self.st.pointed {
                self.hover = None;
            }
        }
        if std::mem::take(&mut self.focus_tray) && matches!(self.panel(), Some(What::Quick(Quick::Main) | What::Widget(Island::Tray))) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, _| p.hover(cx, place)));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What, any: bool| {
            let here = a.here();
            let open = a.shown.panel.as_ref().filter(|_| !a.soft).map(|p| (&p.what, p.monitor));
            match answer(open, &w, here, any) {
                Answer::Close => a.close(true),
                Answer::Open => a.open(w, Some(here), None),
                Answer::Move => {
                    let before = a.before;
                    a.close(false);
                    a.before = before;
                    a.open(w, Some(here), None)
                }
            }
        };
        match k {
            Key::Language => self.look_at_keyboard(),
            Key::Win => toggle(self, What::Start, true),
            Key::System => {
                let here = self.here();
                if self.shown.menu.as_ref().is_some_and(|m| m.what == What::Menu(Menu::System) && m.monitor == here) {
                    return self.leave_menu();
                }
                let before = self.before;
                self.close(false);
                self.before = before;
                let from = self.screen(here).and_then(|s| {
                    let bar = s.surface(Slot::Bar(Island::Apps)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
                    let button = bar.page.out.spots.iter().find(|b| matches!(b.act, Act::Toggle(What::Start)));
                    Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
                });
                if let Some(r) = from {
                    self.open_menu(What::Menu(Menu::System), here, rect(r.cx(), r.cy(), 0.0, 0.0));
                }
            }
            Key::Search => toggle(self, What::Start, false),
            Key::Launch => toggle(self, What::Launcher, false),
            Key::Clips => toggle(self, What::Clips, false),
            Key::Space(n) => self.open_space_of(n as u8 + 1),
            Key::Tile => self.tile_here(),
            Key::Sound => toggle(self, What::Quick(Quick::Sound), false),
            Key::Quick => toggle(self, What::Quick(Quick::Main), false),
            Key::Notifications => {
                if self.screen(self.here()).is_some_and(|s| crate::views::crowded_out(&self.st, s.ctx)) {
                    self.st.month = false;
                }
                if self.panel() == Some(&What::Home) && self.st.tab != Tab::Notes {
                    self.set_field(None);
                    self.st.tab = Tab::Notes;
                    self.open(What::Home, Some(self.here()), None);
                } else {
                    self.st.tab = Tab::Notes;
                    toggle(self, What::Home, false);
                }
            }
            Key::Tray => {
                let here = self.here();
                let arrow = self.screens.iter().any(|s| s.m.id == here && !crate::views::bar::other_tray(&self.st, s.ctx).is_empty());
                self.open(if arrow { What::Widget(Island::Tray) } else { What::Quick(Quick::Main) }, Some(here), None);
                self.focus_tray = true;
            }
            Key::App(n, new) => {
                let at = At { monitor: self.st.main, ..self.keyboard() };
                if let Some(id) = self.st.apps_on(at.monitor).get(n).map(|t| t.id.clone()) {
                    self.act(if new { Act::NewWindow(id) } else { Act::App(id) }, at);
                }
            }
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Lock(num, on) => self.hint(g::KEYBOARD, if num { "Num Lock" } else { "Caps Lock" }, if on { tr("On") } else { tr("Off") }),
            Key::Switch(back) | Key::SwitchApp(back) => {
                if self.switch_all.is_empty() {
                    self.begin_switch(back, matches!(k, Key::SwitchApp(_)));
                } else {
                    self.choose(if back { -1 } else { 1 });
                }
            }
            Key::Native(k, shift) => self.native(VIRTUAL_KEY(k), shift),
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.aimed();
                self.end_switch(to.is_none());
                if let Some(h) = to {
                    self.unfold(h);
                }
            }
        }
    }
    fn native(&mut self, k: VIRTUAL_KEY, shift: bool) {
        let program = match k {
            VK_L => return util::session::lock(),
            VK_UP | VK_DOWN => return wins::resize(wins::foreground(), k == VK_UP),
            VK_LEFT | VK_RIGHT => {
                let (h, right) = (wins::foreground(), k == VK_RIGHT);
                if self.st.wins.iter().any(|w| w.hwnd == h) {
                    util::thread("move", move || if shift { wins::next_screen(h, right) } else { wins::halve(h, right) });
                }
                return;
            }
            VK_S if shift => "ms-screenclip:".into(),
            VK_G => "ms-gamebar:".into(),
            VK_I => "ms-settings:".into(),
            VK_P => util::system("DisplaySwitch.exe"),
            VK_E => util::files(),
            VK_R => return self.run_dialog(),
            VK_D | VK_M => return self.show_desktop(),
            _ => return,
        };
        self.close(false);
        let tools = self.st.cfg.tools.clone();
        util::thread("open", move || crate::acts::launch(&tools, &program));
    }
    fn begin_switch(&mut self, back: bool, same: bool) {
        use smooth_core::tasks::{begin, by_use, nearby};
        self.windows();
        self.switch_on = self.here();
        self.turned = 0;
        let st = &mut self.st;
        let everywhere = wins::all_desktops().1;
        let stacked: Vec<isize> = st.wins.iter().map(|w| w.hwnd).filter(|h| everywhere || !wins::elsewhere(*h)).collect();
        let mut list = by_use(&stacked, &self.recent);
        if same {
            let app = self.recent.first().and_then(|h| st.owner.get(h));
            list.retain(|h| app.is_some() && st.owner.get(h) == app);
        } else if st.cfg.switcher.this_screen {
            list = nearby(list, |h| st.wins.iter().any(|w| w.hwnd == h && w.monitor == self.switch_on));
        }
        let minimized = list.first().is_some_and(|h| wins::minimized(*h));
        st.selected = begin(&list, &self.recent, minimized, back);
        st.switch = Places::of(list.clone());
        self.switch_all = list;
        st.drafts.remove(&Field::Filter);
        self.after(Tick::Switcher, self.st.cfg.look.wait_of(Area::AltTab) as u64);
    }
    fn choose(&mut self, by: isize) {
        let (n, now) = (self.st.switch.len(), Instant::now());
        let (slid, pace) = self.st.slide.map_or((0.0, 0.0), |s| s.at(now));
        let was = self.st.selected as f32 + slid;
        self.unpoint();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            let from = was - self.st.selected as f32;
            if self.st.in_cards() && self.panel() == Some(&What::Switcher) && from.abs() <= SLIDES {
                self.slide_home(from, pace, self.motion.of(&What::Switcher).coast());
            }
            self.dirty |= topic::VIEW;
        }
    }
    fn slide_home(&mut self, from: f32, pace: f32, on: Option<Spring>) {
        let now = Instant::now();
        let mut slide = Animated::new(from);
        slide.push(pace);
        slide.go(now, 0.0, on);
        self.st.slide = Some(slide).filter(|s| !s.settled(now));
    }
    fn pulls(&self, n: usize, slot: Slot) -> bool {
        self.st.cfg.look.pull > 0.0 && self.st.in_cards() && self.screens[n].surface(slot).is_some_and(|s| s.what == What::Switcher)
    }
    fn cards_per(&self) -> Option<f32> {
        let card = self.screens.iter().find_map(|s| s.surface(Slot::Pop)?.page.out.fan.as_ref())?.card.0;
        (!self.st.switch.is_empty()).then_some(self.st.cfg.look.pull / (card * STRIDE))
    }
    fn take_cards(&mut self, x: f32) {
        let now = Instant::now();
        let at = self.st.selected as f32 + self.st.slide.take().map_or(0.0, |s| s.value(now));
        self.switch_cursor = Some(self.pointer());
        self.st.swing = Swing { slid: 0.0, lift: 1.0, held: true };
        self.grab = Grab::Cards(Tug { from: x, at, last: (x, now), pace: 0.0 });
        self.dirty |= topic::VIEW;
    }
    fn pull_cards(&mut self, n: usize, x: f32) {
        let (Some(per), count, now) = (self.cards_per(), self.st.switch.len(), Instant::now()) else { return };
        let Grab::Cards(p) = &mut self.grab else { return };
        let gone = (now - p.last.1).as_secs_f32();
        if gone > 0.0 {
            let new = (gone / PACE_OVER).min(1.0);
            p.pace += ((x - p.last.0) / gone - p.pace) * new;
            p.last = (x, now);
        }
        let (to, slid) = pulled(p.at, (x - p.from) * per, count);
        let lift = (1.0 - (to as f32 + slid - p.at).abs() / LOWERED).max(0.0);
        self.st.swing = Swing { slid, lift, held: true };
        if to != self.st.selected || lift == 0.0 && self.st.pointed.is_some() {
            self.st.selected = to;
            self.st.pointed = self.st.pointed.filter(|_| lift > 0.0);
            self.dirty |= topic::VIEW;
        } else if self.dirty & topic::VIEW == 0 {
            let to = self.st.swing;
            let _ = self.screens[n].with(&self.st, self.motion, Slot::Pop, |cx, s| s.each(cx, |_, p, _| p.swing(to)));
        }
    }
    fn throw_cards(&mut self, p: Tug) {
        let (at, now) = (self.st.selected as f32 + self.st.swing.slid, Instant::now());
        self.unpoint();
        self.st.swing = Swing::default();
        self.dirty |= topic::VIEW;
        let Some(per) = self.cards_per() else { return };
        let pace = if now - p.last.1 < STOPPED { p.pace } else { 0.0 };
        let far = (pace * FLING * per).clamp(-SLIDES, SLIDES);
        let to = pulled(at, far, self.st.switch.len()).0;
        self.st.selected = to;
        let (from, pace) = (at - to as f32, -pace * per);
        let on = self.motion.of(&What::Switcher).coast().map(|s| match pace * from < 0.0 {
            true => Spring::new((pace / from).abs().clamp(s.omega * SLOWEST, s.omega), s.zeta.max(ROLLS)),
            false => s,
        });
        self.slide_home(from, pace.clamp(-FASTEST, FASTEST), on);
    }
    fn unpoint(&mut self) {
        self.st.slide = None;
        self.st.pointed = None;
        if self.st.in_cards() {
            self.switch_cursor = Some(self.pointer());
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.switch_on), None);
        }
    }
    fn end_switch(&mut self, back: bool) {
        if self.panel() == Some(&What::Switcher) {
            self.close(back);
        } else {
            self.clear_switch();
        }
    }
    pub fn clear_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch = Places::default();
        (self.st.pointed, self.st.swing, self.st.slide) = (None, Swing::default(), None);
        self.switch_all.clear();
    }
    pub fn close_window(&mut self, h: isize) {
        if let Some(i) = self.st.switch.iter().position(|x| *x == h).filter(|_| !self.st.in_cards()) {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
        wins::close(h);
        self.after(Tick::Windows, 200);
    }
    pub fn keep_places(&mut self, new: &[isize]) {
        if !self.switch_all.is_empty() {
            self.switch_all.retain(|h| self.st.owner.contains_key(h));
            self.switch_all.extend(new);
            if self.switch_all.is_empty() {
                return self.end_switch(true);
            }
            let here = self.st.switch.iter().filter(|h| self.st.owner.contains_key(h));
            let now: Vec<isize> = here.chain(new.iter().filter(|h| self.fits(**h))).copied().collect();
            let was = self.st.switch.get(self.st.selected).copied();
            if self.st.switch.sync(&now) {
                self.st.slide = None;
                self.st.selected = self.st.switch.choice(was, self.st.selected);
                self.hover = self.hover.filter(|_| !self.st.in_cards());
                self.dirty |= topic::VIEW | topic::TURN;
            }
        }
        if let Some(Panel { what: What::Windows(id), monitor, .. }) = self.shown.menu.as_ref().filter(|_| self.preview_menu()).or(self.shown.panel.as_ref()) {
            let now: Vec<isize> = self.st.windows_on(id, *monitor).iter().map(|w| w.hwnd).collect();
            if self.st.previews.sync(&now) {
                self.dirty |= topic::APPS | topic::TURN;
            }
        }
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(true),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN if self.st.in_cards() => return self.choose(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.aimed() {
                    self.close_window(h);
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.pointed = None;
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let windows = &s.page.out.spots[..self.st.switch.len().min(s.page.out.spots.len())];
        let Some(here) = windows.get(self.st.selected).map(|s| s.r) else { return };
        let best = windows.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn fits(&self, h: isize) -> bool {
        let (st, q) = (&self.st, self.st.draft(Field::Filter).trim());
        let Some(w) = st.wins.iter().find(|w| w.hwnd == h) else { return false };
        let app = st.owner.get(&h).map(|o| st.app_name(o)).unwrap_or_default();
        let mistaken = |o: String| score_exact(&o, &app).or(score_exact(&o, &w.title)).is_some();
        q.is_empty() || score(q, &app).or(score_exact(q, &w.title)).is_some() || other_layout(q).is_some_and(mistaken)
    }
    fn filter_switcher(&mut self) {
        self.unpoint();
        self.st.switch = Places::of(self.switch_all.iter().filter(|h| self.fits(**h)).copied().collect());
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            let front = wins::foreground();
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }

    fn touch(&mut self, h: isize, t: Touch, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let (at, now) = (self.screens[n].desktop_point(sx, sy), Instant::now());
        if t != Touch::Lost {
            self.touched = Some(((sx, sy), now));
        }
        if t == Touch::Down {
            self.finger_lost();
            if !matches!(self.grab, Grab::None) {
                return;
            }
            self.last = (sx, sy);
            self.at_the_edge(n);
            self.point(n, None);
            let on = self.screens[n].hit(&self.st, at.0, at.1);
            let spot = on.and_then(|(s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| (matches!(s.act, Act::Slide(_)), s.take.is_some()));
            let under = match (on, spot) {
                (Some((slot, _)), _) if self.pull(n, slot, at, Pull::Stop) => Under::Moving,
                (_, Some((true, _))) => Under::Slider,
                (Some((slot, _)), Some((_, false)) | None) if self.is_island(n, slot) => [Under::Bar, Under::Column][self.screens[n].edge.upright() as usize],
                _ => Under::Page,
            };
            self.finger = Some(Touching { win: h, finger: Finger::down(under, at, now), from: (sx, sy), on, felt: false });
            if under != Under::Moving {
                self.finger_feels(Some(at));
                self.later(Tick::Hold, finger::HOLD.as_millis() as u64);
            }
            return;
        }
        let Some(f) = self.finger.as_mut().filter(|f| f.win == h) else { return };
        let (from, on) = (f.from, f.on);
        let start = self.screens[n].desktop_point(from.0, from.1);
        match t {
            Touch::Down => {}
            Touch::Lost => self.finger_lost(),
            Touch::Move => {
                let step = f.finger.moved(at, now);
                if !f.finger.resting() {
                    self.cancel(Tick::Hold);
                    self.finger_feels(None);
                }
                match step {
                    Step::Nothing => {}
                    Step::Take => {
                        self.press(h, Button::Left, from.0, from.1);
                        self.moved(h, sx, sy);
                    }
                    Step::Follow => self.moved(h, sx, sy),
                    Step::Scroll(by) => _ = on.is_some_and(|(slot, _)| self.pull(n, slot, start, Pull::By(by))),
                }
            }
            Touch::Up => {
                let lift = f.finger.lift(now);
                self.cancel(Tick::Hold);
                self.finger_feels(None);
                self.finger = None;
                match lift {
                    Lift::Nothing => {}
                    Lift::Tap => {
                        let field = on.and_then(|(s, p)| self.screens[n].spot(s, p?)).is_some_and(|(s, _)| matches!(s.act, Act::Field(_)));
                        self.click(h, Button::Left, from);
                        if field && self.st.field.is_some() && !self.run.hands_off && win::keyboard(h, true).is_ok() {
                            self.keyboard = Some(h);
                        }
                    }
                    Lift::Drop => {
                        self.release(h, Button::Left, sx, sy);
                        self.gone(h);
                    }
                    Lift::Push(speed) => _ = on.is_some_and(|(slot, _)| self.pull(n, slot, start, Pull::Push(speed))),
                }
            }
        }
    }
    pub fn finger_held(&mut self) {
        let Some((win, from, on)) = self.finger.as_ref().filter(|f| f.finger.resting()).map(|f| (f.win, f.from, f.on)) else { return };
        let Some(n) = self.index(win) else { return };
        let menu = match on {
            Some((slot, place)) => self.is_island(n, slot) || place.and_then(|p| self.screens[n].spot(slot, p)).is_some_and(|(s, _)| !matches!(s.alt, Act::None)),
            None => {
                let (x, y) = self.screens[n].desktop_point(from.0, from.1);
                self.screens[n].on_band(&self.st, x, y)
            }
        };
        if menu {
            self.finger_feels(None);
            if let Some(f) = &mut self.finger {
                f.finger.spend();
            }
            self.click(win, Button::Right, from);
        }
    }
    fn finger_lost(&mut self) {
        let Some(f) = &self.finger else { return };
        let (win, dragging) = (f.win, f.finger.dragging());
        self.cancel(Tick::Hold);
        self.finger_feels(None);
        self.finger = None;
        if dragging {
            win::capture(None);
            self.let_go();
            self.gone(win);
        }
    }
    fn finger_feels(&mut self, at: Option<(f32, f32)>) {
        let Some(f) = self.finger.as_mut().filter(|f| f.felt != at.is_some()) else { return };
        f.felt = at.is_some();
        let (win, Some((slot, Some(place)))) = (f.win, f.on) else { return };
        if let Some(n) = self.index(win) {
            self.feel(n, slot, place, at);
        }
    }
    fn click(&mut self, h: isize, button: Button, (x, y): (i32, i32)) {
        self.press(h, button, x, y);
        self.release(h, button, x, y);
        self.gone(h);
    }
    fn gone(&mut self, h: isize) {
        if let Some(n) = self.index(h) {
            self.point(n, None);
        }
        if self.soft {
            self.later(Tick::Unhover, RESTS.as_millis() as u64);
        }
    }
    fn pull(&mut self, n: usize, slot: Slot, (x, y): (f32, f32), does: Pull) -> bool {
        let done = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let at = s.local(x, y);
            s.each(cx, |cx, p, w| p.finger(cx, w, at, does))
        });
        self.rests();
        matches!(done, Some(Ok(true)))
    }
    fn make_room(&mut self, h: isize, keyboard: Option<(i32, i32, i32, i32)>) {
        if let Some(n) = self.index(h) {
            self.screens[n].make_room(keyboard);
            self.dirty |= topic::VIEW;
        }
    }

    pub fn dragged(&mut self, h: isize, load: Load, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                self.dropping = true;
                self.point(n, Some((x, y)));
                drop::hint(self.goal(n, x, y, load).map(|g| match g {
                    Goal::Bin => Hint { does: Does::Move, text: tr("Recycle Bin").into() },
                    Goal::Pin(_) => Hint { does: Does::Link, text: tr("Pin to the bar").into() },
                    Goal::Open(id) => Hint { does: Does::Copy, text: tr("Open with {}").replace("{}", &self.st.app_name(&id)) },
                    Goal::Send(to) => {
                        let name = self.st.share.near.iter().find(|d| Some(&d.id) == to.as_ref()).map(|d| tr("Send to {}").replace("{}", &d.name));
                        Hint { does: Does::Copy, text: name.unwrap_or_else(|| tr("Send files").into()) }
                    }
                }));
                let on_pill = load != Load::Other && matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill), _)));
                if on_pill && self.shown.panel.is_none() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(What::Home, m, r);
                    }
                }
                self.cancel(Tick::Unhover);
            }
            None => {
                self.point(n, None);
                self.dropping = false;
                self.after(Tick::Unhover, 350)
            }
        }
    }
    fn goal(&self, n: usize, x: f32, y: f32, load: Load) -> Option<Goal> {
        let (slot, place) = self.screens[n].hit(&self.st, x, y)?;
        let files = matches!(load, Load::Files | Load::Programs);
        let on = place.and_then(|p| self.screens[n].spot(slot, p)).map(|s| &s.0.act);
        let shares = slot == Slot::Bar(Island::Share) || slot == Slot::Pop && self.panel() == Some(&What::Widget(Island::Share));
        if shares && load != Load::Other && self.to.share.is_some() {
            return Some(Goal::Send(device(on)));
        }
        if files && matches!(on, Some(Act::Url(to)) if to == crate::views::bar::BIN) {
            return Some(Goal::Bin);
        }
        if load == Load::Programs && slot == Slot::Bar(Island::Apps) && !self.st.cfg.bar.locked {
            let s = self.screens[n].surface(slot)?;
            let along = |p: (f32, f32)| self.screens[n].edge.turn(p).0;
            let at = along((x - s.rect.x, y - s.rect.y));
            let mut before = s.page.out.spots.iter().filter(|p| along(p.r.center_point()) < at).filter_map(|p| p.act.app().cloned());
            return Some(Goal::Pin(before.next_back()));
        }
        on?.app().filter(|id| files && apps::opens_files(id)).map(|id| Goal::Open(id.clone()))
    }
    fn recycle(&self, files: Vec<String>) {
        let name = std::path::Path::new(&files[0]).file_name().map_or(files[0].clone(), |n| n.to_string_lossy().into());
        let what = if files.len() == 1 { name } else { plural(files.len() as u64, "item", "items") };
        let link = self.link.clone();
        util::thread("recycle", move || {
            if util::recycle(&files) {
                link.send(Msg::Binned(what));
            }
        });
    }
    pub fn dropped(&mut self, h: isize, load: Load, at: (i32, i32), files: Vec<String>, pictures: Vec<Vec<u8>>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        let goal = self.index(h).and_then(|n| {
            let (x, y) = self.screens[n].desktop_point(at.0, at.1);
            Some((self.goal(n, x, y, load)?, self.screens[n].m.id))
        });
        self.dragged(h, load, None);
        match goal.filter(|g| !files.is_empty() || matches!(g.0, Goal::Send(_))) {
            Some((Goal::Send(to), monitor)) => {
                self.later(Tick::Unhover, 1200);
                return self.share_drop(to, monitor, files, pictures, text);
            }
            Some((Goal::Bin, _)) => return self.recycle(files),
            Some((Goal::Open(id), _)) => return self.open_files(id, files),
            Some((Goal::Pin(after), _)) => {
                let link = self.link.clone();
                util::thread("shortcuts", move || link.send(Msg::Dropped(files.iter().map(|f| apps::shortcut(f)).collect(), after)));
                return self.later(Tick::Unhover, 350);
            }
            None => {}
        }
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if !pictures.is_empty() {
            crate::jobs::bring(&self.link, pictures, text);
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.later(Tick::Unhover, 1200);
    }
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        if !self.modal_allows(slot) {
            return;
        }
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.entry(*f).or_default().set(&t);
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => {
                let (x, y) = self.below(slot, r);
                self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x, y })
            }
        }
    }

    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let from = if s.edge.upright() {
            let p = s.seat(rect(ux, uy, 0.0, 0.0));
            s.edge.place((s.ctx.w, s.ctx.h), Seat { off: p.off + if p.off + 180.0 > s.ctx.w { -170.0 } else { 31.0 }, ..p })
        } else {
            let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
            rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0)
        };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from });
        self.dirty |= topic::VIEW;
    }
}

#[derive(Debug, PartialEq)]
enum Peek {
    Wait,
    Switch,
    Keep,
    Gap,
    End,
}

fn peek_change(current: Option<isize>, target: Option<isize>, inside: bool) -> Peek {
    match (current, target, inside) {
        (None, Some(_), _) => Peek::Wait,
        (Some(_), None, true) => Peek::Gap,
        (Some(_), None, false) => Peek::End,
        (Some(a), Some(b), _) if a != b => Peek::Switch,
        _ => Peek::Keep,
    }
}

fn at_end(t: &TextBox) -> bool {
    t.anchor == t.caret && t.caret == t.len()
}

fn opens_result(act: &Act, role: Role, selected: usize) -> bool {
    role == Role::Button && matches!(act, Act::Result(i) if *i == selected)
}

fn beside(open: Option<&What>, hit: Option<(Slot, Option<Place>)>) -> bool {
    open == Some(&What::Switcher) && !matches!(hit, Some((Slot::Pop, _)))
}

fn window_of(act: &Act) -> Option<isize> {
    match act {
        Act::Window(h) | Act::CloseWindow(h) => Some(*h),
        _ => None,
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Open,
    Close,
    Move,
}
fn answer(open: Option<(&What, isize)>, key: &What, here: isize, any: bool) -> Answer {
    match open {
        Some((w, _)) if !any && w != key => Answer::Open,
        Some((_, screen)) if screen == here => Answer::Close,
        Some(_) => Answer::Move,
        None => Answer::Open,
    }
}

fn clicked_again(from: (i32, i32), at: (i32, i32), since: Duration, empty: bool) -> bool {
    !pointer_moved(&mut Some(from), at) && (empty || since < Duration::from_millis(500))
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_window_shows_after_a_rest_and_changes_at_once() {
        assert_eq!(peek_change(None, Some(1), true), Peek::Wait);
        assert_eq!(peek_change(Some(1), Some(1), true), Peek::Keep);
        assert_eq!(peek_change(Some(1), None, true), Peek::Gap);
        assert_eq!(peek_change(Some(1), Some(2), true), Peek::Switch);
        assert_eq!(peek_change(Some(2), None, false), Peek::End);
        assert_eq!(peek_change(None, None, true), Peek::Keep);
        assert_eq!(peek_change(None, None, false), Peek::Keep);
    }
    #[test]
    fn right_enters_the_selected_results_actions_only_after_editing() {
        let mut t = TextBox::new("докер");
        assert!(at_end(&t));
        t.go(Move::Left, false);
        assert!(!at_end(&t));
        t.go(Move::End, true);
        assert!(!at_end(&t));
        assert!(!opens_result(&Act::Result(1), Role::Radio(true), 1));
        assert!(!opens_result(&Act::Result(0), Role::Button, 1));
        assert!(opens_result(&Act::Result(1), Role::Button, 1));
    }

    #[test]
    fn a_second_click_closes_what_has_grown_over_the_button() {
        let (at, soon, later) = ((500, 300), Duration::from_millis(200), Duration::from_secs(3));
        assert!(clicked_again(at, (502, 299), soon, false) && clicked_again(at, at, later, true));
        assert!(!clicked_again(at, at, later, false), "by now it is meant for what is there");
        assert!(!clicked_again(at, (540, 300), soon, true));
    }

    #[test]
    fn a_dragged_file_brings_one_window_forward_or_offers_all() {
        let look = util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.main, st.bars) = (1, vec![1, 2]);
        let (bar, app) = (Slot::Bar(Island::Apps), Act::App("a".into()));
        assert_eq!(reach(&st, 1, bar, &app), None, "nothing is started");
        for hwnd in [1, 2] {
            st.owner.insert(hwnd, "a".into());
            st.wins.push(wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: hwnd });
        }
        assert_eq!(reach(&st, 1, bar, &app), Some(Reach::Panel(What::Windows("a".into()))));
        assert_eq!(reach(&st, 1, Slot::Pop, &Act::Window(2)), Some(Reach::Window(2)));
        assert_eq!(reach(&st, 1, Slot::Pop, &Act::CloseWindow(2)), None);
        st.cfg.bar.apps_on = smooth_core::config::AppsOn::Own;
        assert_eq!(reach(&st, 1, bar, &app), Some(Reach::Window(1)));
        let more = What::Widget(Island::Apps);
        assert_eq!(reach(&st, 1, bar, &Act::Toggle(more.clone())), Some(Reach::Panel(more)));
        assert_eq!(reach(&st, 1, Slot::Pop, &app), Some(Reach::Window(1)));
        let share = What::Widget(Island::Share);
        assert_eq!(reach(&st, 1, Slot::Bar(Island::Share), &Act::Toggle(share.clone())), Some(Reach::Panel(share)));
        assert_eq!(reach(&st, 1, Slot::Bar(Island::Mail), &Act::Toggle(What::Widget(Island::Mail))), None);
        assert_eq!(reach(&st, 1, Slot::Bar(Island::Status), &Act::ShowDesktop), Some(Reach::Desktop));
    }

    #[test]
    fn a_drop_goes_to_the_device_under_it_or_waits() {
        use crate::share::Do;
        let row = |what| device(Some(&Act::Share(what)));
        assert_eq!(row(Do::Open("a".into())), Some("a".into()));
        assert_eq!(row(Do::Folder("a".into())), Some("a".into()), "the open part of a row is the same device");
        assert_eq!((row(Do::LetGo), row(Do::Cancel(1)), device(None), device(Some(&Act::Close))), (None, None, None, None));
    }

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn a_key_opens_its_panel_where_the_pointer_is() {
        let (start, home, clips) = (What::Start, What::Home, What::Clips);
        assert_eq!(answer(None, &start, 1, true), Answer::Open);
        assert_eq!(answer(Some((&start, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&start, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&home, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&home, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&start, 1)), &clips, 1, false), Answer::Open);
        assert_eq!(answer(Some((&clips, 1)), &clips, 2, false), Answer::Move);
    }

    #[test]
    fn a_click_beside_the_switcher_closes_it() {
        let switcher = Some(&What::Switcher);
        assert!(beside(switcher, None) && beside(switcher, Some((Slot::Bar(Island::Apps), Some(Place::Chrome(0))))));
        assert!(!beside(switcher, Some((Slot::Pop, None))), "between two windows of the list");
        assert!(!beside(None, None) && !beside(Some(&What::Start), None));
    }
    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
