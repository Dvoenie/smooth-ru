use super::tools::{HEAD, PAD};
use super::widgets::title;
use crate::state::*;
use crate::tools::millis;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::stopwatch::tenths;
use smooth_core::{rect, Rect};

const W: f32 = 300.0;
const TIME: f32 = 72.0;
const KEYS: f32 = 38.0;
const LAP: f32 = 30.0;
const SEEN: usize = 6;

pub fn size(st: &State) -> (f32, f32) {
    let n = st.tools.watch.laps.len().min(SEEN) as f32;
    (W, PAD * 2.0 + HEAD + TIME + KEYS + if n > 0.0 { 10.0 + n * LAP } else { 0.0 })
}
pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let w = &st.tools.watch;
    title(ui, &mut a, tr("Stopwatch"), "");
    ui.center(&tenths(w.total(millis())), a.cut_top(TIME), 40.0, 600, c.text);
    let keys = a.cut_top(KEYS).columns(2, 8.0);
    let on = w.since.is_some();
    if on {
        ui.button(keys[0], None, tr("Lap"), Kind::Normal, Act::Tool(ToolAct::WatchLap));
    } else {
        ui.button(keys[0], None, tr("Reset"), if w.used() { Kind::Normal } else { Kind::Quiet }, Act::Tool(ToolAct::WatchReset));
    }
    let (glyph, name) = if on { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Resume")) };
    ui.button(keys[1], Some(glyph), "", Kind::Primary, Act::Tool(ToolAct::WatchToggle)).label = name.into();
    if !w.laps.is_empty() {
        a.cut_top(10.0);
        ui.out.body = Some((a, w.laps.len() as f32 * LAP));
    }
}
pub fn laps(ui: &mut Ui, mut a: Rect) {
    let (w, c) = (&ui.st.tools.watch, ui.c);
    for i in (0..w.laps.len()).rev() {
        let r = a.cut_top(LAP).inset(6.0, 0.0);
        let third = r.w / 3.0;
        ui.text(&(i + 1).to_string(), r, 13.0, 400, c.dim);
        ui.right(&tenths(w.lap_time(i)), rect(r.x, r.y, third * 2.0, r.h), 13.0, 600, c.text);
        ui.right(&tenths(w.laps[i]), r, 13.0, 400, c.dim);
    }
}
