use crate::config::Pointer;

pub const GRID: f32 = 32.0;
pub const FRAMES: usize = 20;
const TICKS: u32 = 3;
const SWEEP: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Arrow,
    Hand,
    Text,
    Busy,
    Working,
    Cross,
    No,
    Move,
    Across,
    Upright,
    Falling,
    Rising,
}
impl Kind {
    pub const ALL: [Kind; 12] = [Kind::Arrow, Kind::Hand, Kind::Text, Kind::Busy, Kind::Working, Kind::Cross, Kind::No, Kind::Move, Kind::Across, Kind::Upright, Kind::Falling, Kind::Rising];
    pub fn id(self) -> u32 {
        match self {
            Kind::Arrow => 32512,
            Kind::Text => 32513,
            Kind::Busy => 32514,
            Kind::Cross => 32515,
            Kind::Falling => 32642,
            Kind::Rising => 32643,
            Kind::Across => 32644,
            Kind::Upright => 32645,
            Kind::Move => 32646,
            Kind::No => 32648,
            Kind::Hand => 32649,
            Kind::Working => 32650,
        }
    }
    pub fn frames(self) -> usize {
        if matches!(self, Kind::Busy | Kind::Working) {
            FRAMES
        } else {
            1
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Body,
    Accent,
    Faint,
}
type Spot = (f32, f32);
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Area(Vec<Spot>, f32),
    Line(Vec<Spot>, f32),
    Dot(Spot, f32),
    Arc(Spot, f32, f32, f32, f32),
}
pub struct Drawing {
    pub hot: Spot,
    pub marks: Vec<(Mark, Tone)>,
}

struct Set {
    line: f32,
    arrow: &'static [Spot],
    soft: f32,
    tone: Tone,
    ring: bool,
}
fn set(p: Pointer) -> Set {
    match p {
        Pointer::Blade => Set { line: 2.0, arrow: &[(3.0, 3.0), (25.0, 12.0), (14.5, 14.5), (12.0, 25.0)], soft: 0.6, tone: Tone::Accent, ring: false },
        Pointer::Ring => Set { line: 2.0, arrow: &[], soft: 1.0, tone: Tone::Body, ring: true },
        Pointer::Windows | Pointer::Round => Set { line: 3.0, arrow: &[(5.0, 4.5), (5.0, 22.0), (10.3, 17.8), (18.5, 17.5)], soft: 3.6, tone: Tone::Body, ring: false },
    }
}

const MIDDLE: Spot = (GRID / 2.0, GRID / 2.0);

fn both_ways(turn: f32, w: f32, wide: f32) -> Vec<(Mark, Tone)> {
    let (s, c) = turn.to_radians().sin_cos();
    let at = |x: f32, y: f32| (MIDDLE.0 + x * c - y * s, MIDDLE.1 + x * s + y * c);
    let head = |d: f32| (Mark::Line(vec![at((11.0 - wide) * d, -wide), at(11.0 * d, 0.0), at((11.0 - wide) * d, wide)], w), Tone::Body);
    vec![(Mark::Line(vec![at(-11.0, 0.0), at(11.0, 0.0)], w), Tone::Body), head(1.0), head(-1.0)]
}
fn spinner(at: Spot, r: f32, w: f32, t: f32) -> Vec<(Mark, Tone)> {
    vec![(Mark::Arc(at, r, w, 0.0, 1.0), Tone::Faint), (Mark::Arc(at, r, w, t, t + SWEEP), Tone::Accent)]
}

pub fn draw(p: Pointer, k: Kind, t: f32) -> Drawing {
    let s = set(p);
    let w = s.line;
    let body = |m| (m, Tone::Body);
    let line = |a: Spot, b: Spot| body(Mark::Line(vec![a, b], w));
    let arrow = || match s.ring {
        true => vec![body(Mark::Arc(MIDDLE, 8.0, w, 0.0, 1.0)), (Mark::Dot(MIDDLE, 2.6), Tone::Accent)],
        false => vec![(Mark::Area(s.arrow.to_vec(), s.soft), s.tone)],
    };
    let tip = if s.ring { MIDDLE } else { (s.arrow[0].0 - s.soft * 0.4, s.arrow[0].1 - s.soft * 0.4) };
    match k {
        Kind::Arrow => Drawing { hot: tip, marks: arrow() },
        Kind::Working => {
            let mut marks = arrow();
            marks.extend(if s.ring { spinner(MIDDLE, 12.5, w, t) } else { spinner((24.0, 24.0), 4.8, 2.4, t) });
            Drawing { hot: tip, marks }
        }
        Kind::Busy => Drawing { hot: MIDDLE, marks: spinner(MIDDLE, 9.5, w + 0.6, t) },
        Kind::Hand if s.ring => Drawing { hot: MIDDLE, marks: vec![(Mark::Arc(MIDDLE, 10.0, w, 0.0, 1.0), Tone::Accent), (Mark::Dot(MIDDLE, 5.0), Tone::Accent)] },
        Kind::Hand => {
            let f = w + 1.0;
            let finger = |x: f32, top: f32| body(Mark::Line(vec![(x, top), (x, 20.0)], f));
            Drawing {
                hot: (12.0, 4.5),
                marks: vec![
                    finger(12.0, 6.5),
                    finger(16.0, 13.0),
                    finger(19.8, 14.0),
                    finger(23.4, 15.5),
                    body(Mark::Line(vec![(7.0, 17.0), (12.0, 22.5)], f)),
                    body(Mark::Area(vec![(12.0, 18.0), (23.4, 18.0), (22.5, 25.5), (14.0, 25.5)], f)),
                    (Mark::Dot((12.0, 6.5), f * 0.36), Tone::Accent),
                ],
            }
        }
        Kind::Text => {
            let end = |y: f32, d: f32| body(Mark::Line(vec![(12.0, y), (14.5, y), (16.0, y + d), (17.5, y), (20.0, y)], w * 0.7));
            Drawing { hot: MIDDLE, marks: vec![body(Mark::Line(vec![(16.0, 7.0), (16.0, 25.0)], w * 0.7)), end(6.0, 1.5), end(26.0, -1.5)] }
        }
        Kind::Cross => {
            let arm = |x: f32, y: f32| line((16.0 + x * 4.5, 16.0 + y * 4.5), (16.0 + x * 11.0, 16.0 + y * 11.0));
            Drawing { hot: MIDDLE, marks: vec![arm(1.0, 0.0), arm(-1.0, 0.0), arm(0.0, 1.0), arm(0.0, -1.0), (Mark::Dot(MIDDLE, 1.6), Tone::Accent)] }
        }
        Kind::No => Drawing { hot: MIDDLE, marks: vec![body(Mark::Arc(MIDDLE, 9.5, w, 0.0, 1.0)), line((9.6, 9.6), (22.4, 22.4))] },
        Kind::Move => Drawing { hot: MIDDLE, marks: [both_ways(0.0, w * 0.7, 2.8), both_ways(90.0, w * 0.7, 2.8)].concat() },
        Kind::Across => Drawing { hot: MIDDLE, marks: both_ways(0.0, w, 4.5) },
        Kind::Upright => Drawing { hot: MIDDLE, marks: both_ways(90.0, w, 4.5) },
        Kind::Falling => Drawing { hot: MIDDLE, marks: both_ways(45.0, w, 4.5) },
        Kind::Rising => Drawing { hot: MIDDLE, marks: both_ways(-45.0, w, 4.5) },
    }
}

pub struct Frame {
    pub size: u32,
    pub hot: (u16, u16),
    pub bgra: Vec<u8>,
}
impl Frame {
    fn picture(&self) -> Vec<u8> {
        let (n, mask) = (self.size as usize, (self.size as usize).div_ceil(32) * 4 * self.size as usize);
        let mut v = Vec::with_capacity(40 + n * n * 4 + mask);
        for x in [40, self.size, self.size * 2, 1 | 32 << 16, 0, (n * n * 4 + mask) as u32, 0, 0, 0, 0] {
            v.extend(x.to_le_bytes());
        }
        for row in self.bgra.chunks_exact(n * 4).rev() {
            for p in row.as_chunks::<4>().0 {
                let whole = |c: u8| if p[3] == 0 { 0 } else { (c as u32 * 255 / p[3] as u32).min(255) as u8 };
                v.extend([whole(p[0]), whole(p[1]), whole(p[2]), p[3]]);
            }
        }
        v.resize(v.len() + mask, 0);
        v
    }
    fn file(&self) -> Vec<u8> {
        let side = if self.size > 255 { 0 } else { self.size as u8 };
        let picture = self.picture();
        let mut v = vec![0, 0, 2, 0, 1, 0, side, side, 0, 0];
        v.extend(self.hot.0.to_le_bytes());
        v.extend(self.hot.1.to_le_bytes());
        v.extend((picture.len() as u32).to_le_bytes());
        v.extend(22u32.to_le_bytes());
        v.extend(picture);
        v
    }
}
pub fn still(f: &Frame) -> Vec<u8> {
    [&f.hot.0.to_le_bytes()[..], &f.hot.1.to_le_bytes(), &f.picture()].concat()
}
fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = [&name[..], &(data.len() as u32).to_le_bytes(), data].concat();
    v.resize(v.len().next_multiple_of(2), 0);
    v
}
pub fn turning(frames: &[Frame], ticks: u32) -> Vec<u8> {
    let n = frames.len() as u32;
    let head: Vec<u8> = [36, n, n, 0, 0, 0, 0, ticks, 1].iter().flat_map(|x: &u32| x.to_le_bytes()).collect();
    let pictures: Vec<u8> = frames.iter().flat_map(|f| chunk(b"icon", &f.file())).collect();
    chunk(b"RIFF", &[&b"ACON"[..], &chunk(b"anih", &head), &chunk(b"LIST", &[&b"fram"[..], &pictures].concat())].concat())
}
pub fn data(frames: &[Frame]) -> Vec<u8> {
    match frames {
        [one] => still(one),
        all => turning(all, TICKS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cursor_points_from_inside_its_picture() {
        for p in Pointer::ALL {
            for k in Kind::ALL {
                let d = draw(*p, k, 0.0);
                assert!(!d.marks.is_empty());
                assert!([d.hot.0, d.hot.1].iter().all(|v| (0.0..GRID).contains(v)), "{p:?} {k:?}");
            }
        }
    }
}
