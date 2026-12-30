use crate::config::Layout;
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};
use std::time::Instant;

pub type Part = [f32; 4];
pub const WHOLE: Part = [0.0, 0.0, 1.0, 1.0];
const MAIN: f32 = 0.6;
const LEAST: f32 = 0.05;
const FINE: f32 = 10_000.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    pub app: String,
    pub screen: String,
    pub part: Part,
    pub maximized: bool,
}
impl Default for Stand {
    fn default() -> Self {
        Self { app: String::new(), screen: String::new(), part: WHOLE, maximized: false }
    }
}
impl Stand {
    pub fn repair(&mut self) {
        if !self.part.iter().all(|v| v.is_finite()) {
            self.part = WHOLE;
        }
        let [x, y, w, h] = self.part;
        let (w, h) = (w.clamp(LEAST, 1.0), h.clamp(LEAST, 1.0));
        self.part = [x.clamp(0.0, 1.0 - w), y.clamp(0.0, 1.0 - h), w, h];
    }
}

pub fn cells(layout: Layout, n: usize, tall: bool) -> Vec<Part> {
    let columns: &[(f32, usize)] = match (layout, n) {
        (Layout::Saved, _) | (_, 0) => &[],
        (_, 1) => &[(1.0, 1)],
        (Layout::MainAndTwo, 2) => &[(MAIN, 1), (1.0 - MAIN, 1)],
        (Layout::MainAndTwo, _) => &[(MAIN, 1), (1.0 - MAIN, 2)],
        (Layout::Halves, _) | (_, 2) => &[(0.5, 1), (0.5, 1)],
        (Layout::Thirds, _) => &[(1.0 / 3.0, 1); 3],
        (Layout::Quarters, 3) => &[(0.5, 1), (0.5, 2)],
        (Layout::Quarters, _) => &[(0.5, 2), (0.5, 2)],
    };
    let mut at = 0.0;
    let mut out = vec![];
    for (w, rows) in columns {
        let h = 1.0 / *rows as f32;
        out.extend((0..*rows).map(|i| if tall { [i as f32 * h, at, h, *w] } else { [at, i as f32 * h, *w, h] }));
        at += w;
    }
    out
}

pub fn fit([x, y, w, h]: Part, work: Rect, gap: f32) -> Rect {
    let a = work.inset(gap / 2.0, gap / 2.0);
    let (l, t) = ((a.x + x * a.w + gap / 2.0).round(), (a.y + y * a.h + gap / 2.0).round());
    let (r, b) = ((a.x + (x + w) * a.w - gap / 2.0).round(), (a.y + (y + h) * a.h - gap / 2.0).round());
    rect(l, t, (r - l).max(1.0), (b - t).max(1.0))
}

pub fn part_of(seen: Rect, work: Rect) -> Part {
    let fine = |v: f32| (v * FINE).round() / FINE;
    let (w, h) = (work.w.max(1.0), work.h.max(1.0));
    let mut s = Stand { part: [(seen.x - work.x) / w, (seen.y - work.y) / h, seen.w / w, seen.h / h].map(fine), ..Default::default() };
    s.repair();
    s.part
}

pub fn deal(wanted: &[&str], open: &[(isize, &str)]) -> Vec<Option<isize>> {
    let mut left = open.to_vec();
    wanted.iter().map(|app| left.iter().position(|o| o.1 == *app).map(|i| left.remove(i).0)).collect()
}

pub fn to_start<'a>(wanted: &[&'a str], got: &[Option<isize>], each: bool) -> Vec<&'a str> {
    let mut out: Vec<&str> = vec![];
    for (app, _) in wanted.iter().zip(got).filter(|(_, g)| g.is_none()) {
        let there = wanted.iter().zip(got).any(|(a, g)| a == app && g.is_some());
        if each || !there && !out.contains(app) {
            out.push(app);
        }
    }
    out
}

#[derive(Debug)]
struct Guest<T> {
    app: String,
    seat: T,
    window: Option<isize>,
}

#[derive(Debug)]
pub struct Waiting<T> {
    guests: Vec<Guest<T>>,
    known: Vec<isize>,
    until: Instant,
}
impl<T: Clone> Waiting<T> {
    pub fn new(guests: Vec<(String, T)>, known: Vec<isize>, until: Instant) -> Self {
        Self { guests: guests.into_iter().map(|(app, seat)| Guest { app, seat, window: None }).collect(), known, until }
    }
    pub fn over(&self, now: Instant) -> bool {
        now >= self.until || self.guests.is_empty()
    }
    pub fn expects(&self, app: &str) -> bool {
        self.guests.iter().any(|g| g.app == app && g.window.is_none())
    }
    pub fn claim(&mut self, open: &[(isize, &str)]) -> Vec<(isize, T)> {
        let mut out = vec![];
        for g in &mut self.guests {
            g.window = g.window.filter(|w| open.iter().any(|o| o.0 == *w));
        }
        for i in 0..self.guests.len() {
            let taken = |w: isize| self.known.contains(&w) || self.guests.iter().any(|g| g.window == Some(w));
            let g = &self.guests[i];
            if g.window.is_some() {
                continue;
            }
            if let Some(w) = open.iter().find(|o| o.1 == g.app && !taken(o.0)).map(|o| o.0) {
                out.push((w, g.seat.clone()));
                self.guests[i].window = Some(w);
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tiles {
    pub order: Vec<isize>,
}
impl Tiles {
    pub fn follow(&mut self, now: &[isize]) -> bool {
        let before = self.order.clone();
        self.order.retain(|w| now.contains(w));
        for w in now {
            if !self.order.contains(w) {
                self.order.push(*w);
            }
        }
        before != self.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn every_layout_fills_the_screen_without_overlap() {
        for work in [rect(0.0, 0.0, 2560.0, 1400.0), rect(-1080.0, 200.0, 1080.0, 1877.0), rect(1921.0, 0.0, 1367.0, 727.0)] {
            for layout in Layout::ALL.iter().copied().filter(|l| *l != Layout::Saved) {
                for n in 1..7 {
                    let all: Vec<Rect> = cells(layout, n, work.h > work.w).into_iter().map(|p| fit(p, work, 0.0)).collect();
                    assert!(!all.is_empty() && all.len() <= n);
                    assert_eq!(all.iter().map(|r| r.w * r.h).sum::<f32>(), work.w * work.h, "{layout:?} {n}");
                    for (i, a) in all.iter().enumerate() {
                        assert!(a.x >= work.x && a.y >= work.y && a.right() <= work.right() && a.bottom() <= work.bottom());
                        assert!(all[i + 1..].iter().all(|b| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y));
                    }
                }
            }
        }
        assert!(cells(Layout::Halves, 0, false).is_empty());
    }
    #[test]
    fn the_gap_is_the_same_between_windows_and_at_the_edge() {
        let work = rect(100.0, 0.0, 1920.0, 1040.0);
        let all: Vec<Rect> = cells(Layout::Halves, 2, false).into_iter().map(|p| fit(p, work, 12.0)).collect();
        assert_eq!((all[0].x - work.x, all[1].x - all[0].right(), work.right() - all[1].right()), (12.0, 12.0, 12.0));
        assert_eq!((all[0].y, work.bottom() - all[0].bottom()), (12.0, 12.0));
    }
    #[test]
    fn a_place_survives_another_resolution() {
        let (old, new) = (rect(1920.0, 0.0, 1920.0, 1080.0), rect(0.0, 0.0, 3840.0, 2160.0));
        let seen = rect(2400.0, 270.0, 960.0, 540.0);
        assert_eq!(fit(part_of(seen, old), old, 0.0), seen);
        assert_eq!(fit(part_of(seen, old), new, 0.0), rect(960.0, 540.0, 1920.0, 1080.0));
        let out = part_of(rect(5000.0, -900.0, 9000.0, 10.0), old);
        assert!(out[0] >= 0.0 && out[1] >= 0.0 && out[0] + out[2] <= 1.0 && out[1] + out[3] <= 1.0, "{out:?}");
    }
    #[test]
    fn a_broken_place_is_the_whole_screen() {
        let mut s = Stand { part: [f32::NAN, 0.0, 1.0, 1.0], ..Default::default() };
        s.repair();
        assert_eq!(s.part, WHOLE);
    }
    #[test]
    fn each_window_is_used_once() {
        let open = [(1, "mail"), (2, "code"), (3, "code")];
        let wanted = ["code", "code", "code", "chat", "mail"];
        let got = deal(&wanted, &open);
        assert_eq!(got, [Some(2), Some(3), None, None, Some(1)]);
        assert_eq!(to_start(&wanted, &got, true), ["code", "chat"]);
        assert_eq!(to_start(&wanted, &got, false), ["chat"]);
        let none = [None; 2];
        assert_eq!(to_start(&["chat", "chat"], &none, false), ["chat"]);
        assert_eq!(to_start(&["chat", "chat"], &none, true), ["chat", "chat"]);
    }
    #[test]
    fn new_windows_take_the_seats_kept_for_them() {
        let end = Instant::now() + Duration::from_secs(30);
        let guest = |app: &str, seat| (app.to_string(), seat);
        let mut w = Waiting::new(vec![guest("code", 'a'), guest("code", 'b'), guest("mail", 'c')], vec![1], end);
        assert_eq!(w.claim(&[(1, "code"), (9, "other")]), []);
        assert_eq!(w.claim(&[(1, "code"), (2, "code")]), [(2, 'a')]);
        assert_eq!(w.claim(&[(1, "code"), (2, "code")]), []);
        assert_eq!(w.claim(&[(3, "code"), (4, "mail")]), [(3, 'a'), (4, 'c')]);
        assert_eq!(w.claim(&[(3, "code"), (4, "mail"), (5, "code")]), [(5, 'b')]);
        assert!(!w.over(end - Duration::from_secs(1)) && w.over(end));
    }
    #[test]
    fn tiles_keep_their_cells_when_the_focus_moves() {
        let mut t = Tiles::default();
        assert!(t.follow(&[1, 2]));
        assert!(!t.follow(&[2, 1]));
        assert!(t.follow(&[3, 2, 1]));
        assert_eq!(t.order, [1, 2, 3]);
        assert!(t.follow(&[3, 2]));
        assert_eq!(t.order, [2, 3]);
    }
}
