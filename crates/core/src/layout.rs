use crate::config::Edge;
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seat {
    pub at: f32,
    pub len: f32,
    pub off: f32,
    pub deep: f32,
}
impl Seat {
    pub fn end(self) -> f32 {
        self.at + self.len
    }
    pub fn middle(self) -> f32 {
        self.at + self.len / 2.0
    }
    pub fn far(self) -> f32 {
        self.off + self.deep
    }
}

impl Edge {
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    fn last(self) -> bool {
        matches!(self, Edge::Bottom | Edge::Right)
    }
    pub fn turn(self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.upright() {
            (y, x)
        } else {
            (x, y)
        }
    }
    pub fn inward(self, by: f32) -> (f32, f32) {
        self.turn((0.0, if self.last() { -by } else { by }))
    }
    pub fn slide(self, r: Rect, at: f32) -> Rect {
        let (x, y) = self.turn((at, self.turn((r.x, r.y)).1));
        rect(x, y, r.w, r.h)
    }
    pub fn anchor(self) -> (f32, f32) {
        self.turn((0.5, if self.last() { 1.0 } else { 0.0 }))
    }
    pub fn seat(self, screen: (f32, f32), r: Rect) -> Seat {
        let ((at, y), (len, deep)) = (self.turn((r.x, r.y)), self.turn((r.w, r.h)));
        Seat { at, len, off: if self.last() { self.turn(screen).1 - y - deep } else { y }, deep }
    }
    pub fn place(self, screen: (f32, f32), s: Seat) -> Rect {
        let y = if self.last() { self.turn(screen).1 - s.off - s.deep } else { s.off };
        let ((x, y), (w, h)) = (self.turn((s.at, y)), self.turn((s.len, s.deep)));
        rect(x, y, w, h)
    }
}

pub type Sides = [i32; 4];

pub fn follow_room(window: Sides, old: Sides, new: Sides, most: i32) -> Option<Sides> {
    let beyond = [old[0] - window[0], old[1] - window[1], window[2] - old[2], window[3] - old[3]];
    let (least, largest) = (*beyond.iter().min()?, *beyond.iter().max()?);
    (old != new && least >= 0 && largest <= most && largest - least <= 2).then(|| std::array::from_fn(|i| window[i] + new[i] - old[i]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

pub fn rows<K: Copy>(parts: [&[Item<K>]; 3], width: f32, gap: impl Fn(K, K) -> f32, margin: f32) -> Vec<Placed<K>> {
    let all: Vec<K> = parts.iter().flat_map(|v| v.iter().map(|i| i.kind)).collect();
    let behind: Vec<f32> = (0..all.len()).map(|n| all.get(n + 1).map_or(0.0, |next| gap(all[n], *next))).collect();
    let (one, two) = (parts[0].len(), parts[0].len() + parts[1].len());
    let sum = |v: &[Item<K>], b: &[f32]| v.iter().map(|i| i.w).sum::<f32>() + b.iter().sum::<f32>();
    let (left, middle, right) = (sum(parts[0], &behind[..one]), sum(parts[1], &behind[one..two]), sum(parts[2], &behind[two..]));
    let last = if parts[2].is_empty() { 0.0 } else { two.checked_sub(1).map_or(0.0, |n| behind[n]) };
    let centred = |w: f32| ((width - w) / 2.0).round();
    let (from, to) = (margin + left, (width - margin - right).floor());
    let starts = if from + middle <= to {
        [margin, centred(middle - last).min(to - middle).max(from), to]
    } else {
        let x = centred(left + middle + right);
        [x, x + left, x + left + middle]
    };
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for (v, mut x) in parts.into_iter().zip(starts) {
        for i in v {
            let behind = behind[out.len()];
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + behind;
        }
    }
    out
}

pub fn drop_at<K: Copy>(parts: [Option<&[Item<K>]>; 3], held: Item<K>, x: f32, now: (usize, usize), width: f32, gap: impl Fn(K, K) -> f32 + Copy, margin: f32) -> (usize, usize) {
    let away = |(z, n): (usize, usize)| {
        let mut all = parts.map(|p| p.unwrap_or_default().to_vec());
        all[z].insert(n, held);
        let before: usize = all[..z].iter().map(Vec::len).sum();
        let p = rows([&all[0], &all[1], &all[2]], width, gap, margin)[before + n];
        (p.x + p.w / 2.0 - x).abs()
    };
    let places = (0..3).filter_map(|z| Some((z, parts[z]?.len()))).flat_map(|(z, last)| (0..=last).map(move |n| (z, n)));
    let least = |p: &(usize, usize)| away(*p) - if *p == now { 1.0 } else { 0.0 };
    places.min_by(|a, b| least(a).total_cmp(&least(b))).unwrap_or(now)
}

pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: impl Fn(K, K) -> f32, margin: f32) -> Vec<Placed<K>> {
    let Some(p) = row.iter().find(|p| p.kind == who) else { return row.to_vec() };
    let last = (width - margin - w).max(margin);
    make_room(row, Placed { x: (p.x + (p.w - w) * hold).round().clamp(margin, last), w, ..*p }, width, gap, margin)
}

pub fn make_room<K: Copy + PartialEq>(row: &[Placed<K>], new: Placed<K>, width: f32, gap: impl Fn(K, K) -> f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == new.kind) else { return row.to_vec() };
    let mut out = vec![new];
    let mut x = new.x;
    for (k, p) in row[..at].iter().enumerate().rev() {
        x = (x - gap(p.kind, row[k + 1].kind) - p.w).min(p.x);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w;
    for pair in row[at..].windows(2) {
        let p = &pair[1];
        x = (x + gap(pair[0].kind, p.kind)).max(p.x);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w;
    }
    out
}

pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn reorder(all: &[String], now: &[String]) -> Vec<String> {
    let mut next = now.iter();
    let mut out: Vec<String> = all.iter().filter_map(|k| if now.contains(k) { next.next() } else { Some(k) }).cloned().collect();
    out.extend(next.cloned());
    out
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

pub fn show_height(now: i32, rest: Option<i32>, full: i32, still: bool) -> i32 {
    let want = rest.map_or(full, |r| r.clamp(1, full.max(1)));
    if want > now || still {
        want
    } else {
        now
    }
}

pub fn above_keyboard(screen: (i32, i32, i32, i32), keyboard: (i32, i32, i32, i32)) -> i32 {
    let (left, top, right, bottom) = screen;
    let whole = bottom - top;
    let across = keyboard.2.min(right) - keyboard.0.max(left);
    let docked = keyboard.1 > top && keyboard.1 < bottom && keyboard.3 >= bottom - 8 && across * 2 > right - left;
    if docked {
        (keyboard.1 - top).max(whole / 3)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EVEN: fn(char, char) -> f32 = |_, _| 8.0;
    #[test]
    fn a_place_is_the_same_seen_from_every_edge() {
        let screen = (1920.0, 1080.0);
        let seat = Seat { at: 100.0, len: 42.0, off: 8.0, deep: 46.0 };
        for (edge, r, anchor, inward) in [
            (Edge::Bottom, rect(100.0, 1026.0, 42.0, 46.0), (0.5, 1.0), (0.0, -3.0)),
            (Edge::Top, rect(100.0, 8.0, 42.0, 46.0), (0.5, 0.0), (0.0, 3.0)),
            (Edge::Left, rect(8.0, 100.0, 46.0, 42.0), (0.0, 0.5), (3.0, 0.0)),
            (Edge::Right, rect(1866.0, 100.0, 46.0, 42.0), (1.0, 0.5), (-3.0, 0.0)),
        ] {
            assert_eq!((edge.place(screen, seat), edge.seat(screen, r)), (r, seat), "{edge:?}");
            assert_eq!((edge.anchor(), edge.inward(3.0)), (anchor, inward), "{edge:?}");
            assert_eq!(edge.turn(edge.turn((3.0, 4.0))), (3.0, 4.0));
            assert_eq!(edge.slide(r, 7.0), edge.place(screen, Seat { at: 7.0, ..seat }));
        }
        assert_eq!((seat.end(), seat.middle(), seat.far()), (142.0, 121.0, 54.0));
    }
    #[test]
    fn a_docked_keyboard_takes_room_and_a_floating_one_does_not() {
        let screen = (0, 0, 2880, 1920);
        assert_eq!(above_keyboard(screen, (0, 1100, 2880, 1920)), 1100);
        assert_eq!(above_keyboard(screen, (1800, 1300, 2700, 1800)), 1920);
        assert_eq!(above_keyboard(screen, (0, 200, 2880, 1920)), 640);
        assert_eq!(above_keyboard(screen, (0, 1920, 2880, 2700)), 1920);
        assert_eq!(above_keyboard(screen, (2880, 1100, 5760, 1920)), 1920);
        assert_eq!(above_keyboard((-1920, -200, 0, 880), (-1920, 500, 0, 880)), 700);
    }
    #[test]
    fn a_maximised_window_follows_the_room() {
        let (all, taskbar, bar) = ([0, 0, 2560, 1440], [0, 0, 2560, 1392], [0, 0, 2560, 1382]);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, all, 20), Some([-8, -8, 2568, 1448]));
        assert_eq!(follow_room([-8, -8, 2568, 1448], all, bar, 20), Some([-8, -8, 2568, 1390]));
        assert_eq!(follow_room([0, 0, 2560, 1392], taskbar, bar, 20), Some(bar), "without a border");
        assert_eq!(follow_room([-1928, 352, 8, 1390], [-1920, 360, 0, 1382], [-1920, 418, 0, 1440], 20), Some([-1928, 410, 8, 1448]));
        assert_eq!(follow_room([-8, -8, 2568, 1400], bar, taskbar, 20), None);
        assert_eq!(follow_room([100, 100, 900, 700], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 1288, 1400], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, taskbar, 20), None);
    }
    #[test]
    fn who_is_away_keeps_the_place() {
        let s = |v: &str| v.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(reorder(&s("axbyc"), &s("cab")), s("cxayb"));
        assert_eq!(reorder(&s("ax"), &s("nam")), s("nxam"));
        assert_eq!(reorder(&[], &s("ab")), s("ab"));
    }
    #[test]
    fn the_drawing_window_is_no_larger_than_the_bar_at_rest() {
        assert_eq!(show_height(1080, Some(94), 1080, true), 94);
        assert_eq!(show_height(94, None, 1080, false), 1080);
        assert_eq!(show_height(1080, Some(94), 1080, false), 1080);
        assert_eq!(show_height(94, Some(110), 1080, false), 110);
        assert_eq!(show_height(94, Some(2000), 1080, true), 1080);
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    fn row(items: &[Item<char>], width: f32) -> Vec<Placed<char>> {
        rows([&[], items, &[]], width, EVEN, 8.0)
    }
    #[test]
    fn those_that_share_a_capsule_touch() {
        let gap = |a, b| if (a, b) == ('m', 'c') { 0.0 } else { 8.0 };
        let p = rows([&[], &[it('p', 200.0), it('m', 100.0), it('c', 100.0)], &[it('s', 100.0)]], 1000.0, gap, 8.0);
        assert_eq!(p.iter().map(|p| p.x).collect::<Vec<_>>(), [296.0, 504.0, 604.0, 892.0]);
        let p = grow(&p, 'p', 300.0, 0.0, 1000.0, gap, 8.0);
        assert_eq!(p.iter().map(|p| p.x).collect::<Vec<_>>(), [296.0, 604.0, 704.0, 892.0]);
    }
    fn names(p: &[Placed<char>]) -> String {
        p.iter().map(|p| p.kind).collect()
    }
    #[test]
    fn the_middle_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            for w in [1920.0, 400.0] {
                let p = row(&items, w);
                let last = p.last().unwrap();
                assert!(even(&p) && p.len() == items.len(), "{p:?}");
                assert!((p[0].x - (w - last.x - last.w)).abs() <= 1.0, "{p:?}");
            }
        }
    }
    #[test]
    fn the_rows_at_the_ends_stay_there() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('t', 60.0), it('s', 140.0)]);
        let p = rows([&l, &m, &r], 1920.4, EVEN, 8.0);
        assert_eq!((names(&p).as_str(), p[0].x, p[1].x, p[4].x + p[4].w), ("dpats", 8.0, 706.0, 1912.0));
        let p = rows([&l, &m, &r], 900.0, EVEN, 8.0);
        assert_eq!((p[0].x, p[1].x, p[3].x, p[2].x + p[2].w), (8.0, 168.0, 684.0, 676.0));
        for w in (300..2000).step_by(7) {
            for parts in [[&l[..], &m, &r], [&l, &m, &[]], [&[], &m, &r], [&m, &[], &l], [&[], &[], &m]] {
                let p = rows(parts, w as f32, EVEN, 8.0);
                assert!(p.windows(2).all(|w| w[1].x - w[0].x - w[0].w >= 8.0), "{p:?} on {w}");
                let all: f32 = p.iter().map(|p| p.w + 8.0).sum::<f32>() + 8.0;
                assert!(all > w as f32 || p[0].x >= 8.0 && p.iter().all(|p| p.x + p.w <= w as f32 - 8.0), "{p:?} on {w}");
            }
        }
    }
    #[test]
    fn a_dragged_island_takes_the_place_closest_to_the_hand() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('s', 140.0)]);
        let at = |held, parts: [&[Item<char>]; 3], x, now| drop_at(parts.map(Some), held, x, now, 1920.0, EVEN, 8.0);
        let c = |x| at(it('c', 120.0), [&l, &m, &r], x, (1, 2));
        let mut way: Vec<_> = (0..1920).map(|x| c(x as f32)).collect();
        way.dedup();
        assert_eq!(way, [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1)]);
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 350.0, (1, 0)), (0, 0));
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 600.0, (1, 0)), (1, 0));
        let wide = |x, now| drop_at([&[], &[it('s', 230.0), it('p', 230.0)][..], &[]].map(Some), it('a', 700.0), x, now, 1366.0, EVEN, 8.0);
        assert_eq!((wide(445.0, (1, 0)), wide(370.0, (1, 0)), wide(1000.0, (1, 0))), ((1, 0), (0, 0), (2, 0)));
        let full = |now| drop_at([&[it('d', 400.0)][..], &[it('p', 392.0)], &[]].map(Some), it('c', 176.0), 504.0, now, 1000.0, EVEN, 8.0);
        assert_eq!((full((0, 1)), full((1, 0))), ((0, 1), (1, 0)));
        let one = |x| drop_at([Some(&m[..]), None, None], it('c', 120.0), x, (0, 1), 1920.0, EVEN, 8.0);
        assert_eq!([0.0, 260.0, 1000.0, 1900.0].map(one), [(0, 0), (0, 1), (0, 2), (0, 2)], "a bar in one piece keeps what is dragged");
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, EVEN, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, EVEN, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn a_panel_at_one_end_leaves_the_others_alone_until_it_touches_them() {
        let r = rows([&[it('d', 100.0)], &[it('p', 200.0)], &[it('t', 60.0), it('s', 140.0)]], 1920.0, EVEN, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1920.0, EVEN, 8.0);
        assert_eq!((&p[..2], p[2].x, p[3].x), (&r[..2], 1444.0, 1512.0));
        let p = grow(&r, 'd', 1000.0, 0.0, 1920.0, EVEN, 8.0);
        assert_eq!((p[0].x, p[1].x, &p[2..]), (8.0, 1016.0, &r[2..]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, EVEN, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(names(&p), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
