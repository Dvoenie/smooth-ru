use super::{calculator, habits, mail, notes, share, stopwatch, subscriptions};
use crate::state::*;
use crate::tools::millis;
use crate::ui::*;
use smooth_core::config::Island;
use smooth_core::date::{countdown, Date};
use smooth_core::Rect;

pub const PAD: f32 = 18.0;
pub const HEAD: f32 = 30.0;
pub const FIELD: f32 = 40.0;
pub const EMPTY: f32 = 116.0;

pub fn glyph(i: Island) -> char {
    match i {
        Island::Stopwatch => g::TIMER,
        Island::Calculator => g::CALC,
        Island::Notes => g::NOTE,
        Island::Habits => g::CHECK,
        Island::Mail => g::MAIL,
        Island::Share => g::SEND,
        _ => g::CARD,
    }
}
pub fn brief(st: &State, i: Island) -> Option<String> {
    match i {
        Island::Stopwatch => st.tools.watch.used().then(|| countdown(st.tools.watch.total(millis()) / 1000)),
        Island::Habits => Some(smooth_core::habits::left(&st.tools.habits, Date::of(st.now))).filter(|n| *n > 0).map(|n| n.to_string()),
        Island::Mail => mail::brief(st),
        _ => None,
    }
}

pub fn size(st: &State, max: f32, i: Island) -> (f32, f32) {
    let (w, h) = match i {
        Island::Stopwatch => stopwatch::size(st),
        Island::Calculator => calculator::size(st),
        Island::Notes => notes::SIZE,
        Island::Habits => habits::size(st),
        Island::Mail => mail::size(st),
        Island::Share => share::size(st),
        _ => subscriptions::size(st),
    };
    (w, h.min(max))
}
pub fn draw(ui: &mut Ui, a: Rect, i: Island) {
    match i {
        Island::Stopwatch => stopwatch::draw(ui, a),
        Island::Calculator => calculator::draw(ui, a),
        Island::Notes => notes::draw(ui, a),
        Island::Habits => habits::draw(ui, a),
        Island::Mail => mail::draw(ui, a),
        Island::Share => share::draw(ui, a),
        _ => subscriptions::draw(ui, a),
    }
}
pub fn body(ui: &mut Ui, i: Island) {
    let a = ui.p.area();
    match i {
        Island::Stopwatch => stopwatch::laps(ui, a),
        Island::Calculator => calculator::history(ui, a),
        Island::Notes => notes::body(ui, a),
        Island::Habits => habits::rows(ui, a),
        Island::Mail => mail::body(ui, a),
        Island::Share => share::body(ui, a),
        _ => subscriptions::rows(ui, a),
    }
}
