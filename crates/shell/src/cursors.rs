use smooth_compose::{Gfx, Painter};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Pointer;
use smooth_core::pointer::{self, Drawing, Frame, Kind, Mark, Tone, GRID};
use smooth_platform::pointer::Cursor;
use windows::core::Result;

const EDGE: f32 = 1.5;
const FAINT: f32 = 0.35;

fn paint(p: &Painter, d: &Drawing, at: (f32, f32), k: f32, pal: &Palette) {
    let (dark, light) = (Color { r: 0.07, g: 0.07, b: 0.085, a: 1.0 }, Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
    let (body, edge) = if pal.dark { (dark, light) } else { (light, dark) };
    let on = |s: &(f32, f32)| (at.0 + s.0 * k, at.1 + s.1 * k);
    let one = |m: &Mark, more: f32, c: Color| match m {
        Mark::Area(v, w) => p.trace(&v.iter().map(on).collect::<Vec<_>>(), true, (w + more) * k, c),
        Mark::Line(v, w) => p.trace(&v.iter().map(on).collect::<Vec<_>>(), false, (w + more) * k, c),
        Mark::Dot(s, r) => p.circle(on(s).0, on(s).1, (r + more / 2.0) * k, c),
        Mark::Arc(s, r, w, from, to) => p.arc(on(s).0, on(s).1, r * k, (w + more) * k, *from, *to, c),
    };
    d.marks.iter().for_each(|(m, _)| one(m, 2.0 * EDGE, edge));
    for (m, tone) in &d.marks {
        let c = match tone {
            Tone::Body => body,
            Tone::Accent => pal.accent,
            Tone::Faint => body.mix(edge, FAINT),
        };
        one(m, 0.0, c);
    }
}
pub fn show(p: &Painter, set: Pointer, kind: Kind, at: (f32, f32), size: f32, pal: &Palette) {
    paint(p, &pointer::draw(set, kind, 0.0), at, size / GRID, pal);
}

pub fn make(gfx: &Gfx, set: Pointer, px: u32, pal: &Palette) -> Result<Vec<Cursor>> {
    let k = px as f32 / GRID;
    let frame = |kind: Kind, n: usize| -> Result<Frame> {
        let d = pointer::draw(set, kind, n as f32 / kind.frames() as f32);
        let bgra = gfx.offscreen(px, px, 1.0, |p| paint(p, &d, (0.0, 0.0), k, pal))?;
        Ok(Frame { size: px, hot: ((d.hot.0 * k) as u16, (d.hot.1 * k) as u16), bgra })
    };
    Kind::ALL
        .into_iter()
        .map(|kind| {
            let frames = (0..kind.frames()).map(|n| frame(kind, n)).collect::<Result<Vec<_>>>()?;
            Ok(Cursor { id: kind.id(), data: pointer::data(&frames) })
        })
        .collect()
}
