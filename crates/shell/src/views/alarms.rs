use super::bar::{ringed, Flow, GAUGE};
use super::tools;
use super::widgets::title;
use crate::alarms::{session_name, MORE};
use crate::state::*;
use crate::ui::*;
use smooth_core::alarm::{Alarm, WEEK, WEEKEND, WORKDAYS};
use smooth_core::config::Island;
use smooth_core::date::{countdown, minutes, span, Date, DAY};
use smooth_core::i18n::{tr, weekday, weekday_short};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const W: f32 = 348.0;
const HEAD: f32 = 30.0;
const FIELD: f32 = 40.0;
const ROW: f32 = 58.0;
const DAYS: f32 = 42.0;
const NAME: f32 = 42.0;
const NONE: f32 = 116.0;
const CARD: f32 = 92.0;
const STEP: f32 = 34.0;
const PRESETS: [i64; 4] = [15, 30, 60, 120];
const SOON: i64 = DAY;

fn total(st: &State) -> f32 {
    let n = st.alarms.list.len();
    if n == 0 {
        return NONE;
    }
    n as f32 * ROW + if st.alarm_open.is_some_and(|i| i < n) { NAME + DAYS } else { 0.0 }
}
pub fn size(st: &State, max: f32) -> (f32, f32) {
    (W, (PAD * 2.0 + HEAD + total(st) + 8.0 + FIELD).min(max))
}
pub fn plan_size() -> (f32, f32) {
    (W, PAD * 2.0 + HEAD + 36.0 + 10.0 + CARD + 10.0 + STEP + 10.0 + FIELD)
}

fn days(a: &Alarm, first: usize) -> String {
    match a.days & WEEK {
        0 => tr("Once").into(),
        WEEK => tr("Every day").into(),
        WORKDAYS => tr("Weekdays").into(),
        WEEKEND => tr("Weekends").into(),
        d => week(first).filter(|i| d >> i & 1 == 1).map(|i| weekday_short(i).trim_end_matches('.')).collect::<Vec<_>>().join(", "),
    }
}
pub fn week(first: usize) -> impl Iterator<Item = usize> {
    (0..7).map(move |i| (first + i) % 7)
}

pub fn when(st: &State) -> Option<String> {
    if let Some(r) = &st.snoozed {
        return Some(st.clock(minutes(r.at)));
    }
    let (at, _) = st.alarms.next(st.now)?;
    let time = st.clock(minutes(at));
    Some(if at - st.now < SOON { time } else { format!("{} {time}", weekday_short(Date::of(at).weekday()).trim_end_matches('.')) })
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let next = match (&st.snoozed, st.alarms.next(st.now)) {
        (Some(r), _) => tr("Snoozed until {}").replace("{}", &st.clock(minutes(r.at))),
        (_, Some((at, _))) => tr("in {}").replace("{}", &span(at - st.now)),
        _ => String::new(),
    };
    title(ui, &mut a, tr("Alarms"), &next);
    let foot = a.cut_bottom(FIELD);
    a.cut_bottom(8.0);
    ui.field(foot, Field::Alarm, tr("Add: 7:30 weekdays gym"), Some(g::ADD), 13.0);
    if st.alarms.list.is_empty() {
        ui.empty(a, g::BELL, tr("No alarms"));
    } else if total(st) <= a.h + 0.5 {
        rows(ui, a);
    } else {
        ui.out.body = Some((a, total(st)));
    }
}
pub fn rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let first = st.first_day();
    for (i, x) in st.alarms.list.iter().enumerate() {
        let open = st.alarm_open == Some(i);
        let all = a.cut_top(ROW + if open { NAME + DAYS } else { 0.0 }).inset(0.0, 3.0);
        ui.card(all);
        let time = st.clock(x.minutes);
        let days = days(x, first);
        ui.spot(all, &format!("{time}, {days}. {}", x.label), 16.0, Act::AlarmOpen(i)).role = Role::Toggle(open);
        let mut r = rect(all.x + 14.0, all.y, all.w - 20.0, ROW - 6.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::AlarmDelete(i));
        let switch = r.cut_right(54.0);
        ui.toggle(rect(switch.x, switch.cy() - 15.0, 50.0, 30.0), 4.0, 12.0, x.on, &time, Act::AlarmToggle(i));
        let w = ui.p.measure(&time, 20.0, 600) + 14.0;
        ui.text(&time, r.cut_left(w), 20.0, 600, if x.on { c.text } else { c.faint });
        if x.label.is_empty() {
            ui.text(&days, r, 12.5, 400, c.dim);
        } else {
            ui.text(&x.label, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, if x.on { c.text } else { c.dim });
            ui.text(&days, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
        }
        if open {
            let mut line = rect(all.x + 10.0, all.y + ROW - 6.0, all.w - 20.0, NAME + 32.0);
            ui.field(line.cut_top(36.0), Field::AlarmName, tr("Name"), None, 13.0);
            line.cut_top(4.0);
            for (d, r) in week(first).zip(line.columns(7, 4.0)) {
                let (q, on) = (r.center(34.0, 30.0), x.days >> d & 1 == 1);
                ui.plate(q, 11.0, if on { c.accent } else { c.track });
                ui.center(weekday_short(d).trim_end_matches('.'), q, 11.0, 600, if on { c.on_accent } else { c.dim });
                ui.spot(q, weekday(d), 11.0, Act::AlarmDay(i, d as u8)).role = Role::Toggle(on);
            }
        }
    }
}

fn short(mins: i64) -> String {
    match mins {
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{m} min"),
    }
}
pub fn plan(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Shut down timer"), "");
    let kinds = [Session::ShutDown, Session::Restart, Session::Sleep].map(|s| (session_name(s).to_string(), st.later_act == s, Act::LaterKind(s)));
    ui.segments(a.cut_top(36.0), &kinds);
    a.cut_top(10.0);
    let card = a.cut_top(CARD);
    a.cut_top(10.0);
    let steps = a.cut_top(STEP);
    a.cut_top(10.0);
    ui.card(card);
    let mut q = card.inset(16.0, 0.0);
    let ring = q.cut_left(58.0);
    q.cut_left(16.0);
    let left = st.later.as_ref().map(|l| l.secs());
    let share = st.later.as_ref().zip(left).map_or(0.0, |(l, s)| s as f32 / l.total.max(1) as f32);
    ui.p.ring(ring.cx(), ring.cy(), 26.0, 5.0, share, if st.urgent() { c.warn } else { c.accent }, c.track);
    ui.p.icon(glyph(st.later_act), ring, 18.0, if left.is_some() { c.text } else { c.faint });
    match left {
        Some(s) => {
            let at = format!("{} {}", tr("at"), st.clock(minutes(smooth_platform::util::local_now() + s)));
            ui.text(&countdown(s), rect(q.x, q.cy() - 26.0, q.w, 32.0), 27.0, 600, c.text);
            ui.text(&at, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
        }
        None => ui.text(tr("Not planned"), rect(q.x, q.cy() - 16.0, q.w, 32.0), 17.0, 600, c.text),
    }
    if left.is_some() {
        let [more, stop] = steps.columns(2, 8.0)[..] else { return };
        ui.button(more, None, &format!("+{MORE} min"), Kind::Normal, Act::LaterMore);
        ui.button(stop, None, tr("Cancel"), Kind::Primary, Act::LaterStop);
    } else {
        for (m, r) in PRESETS.into_iter().zip(steps.columns(PRESETS.len(), 8.0)) {
            ui.button(r, None, &short(m), Kind::Normal, Act::Later(m * 60));
        }
    }
    ui.field(a.cut_top(FIELD), Field::Later, tr("Or type: 1h 30m, 23:30"), Some(g::CLOCK), 13.0);
}
pub fn glyph(s: Session) -> char {
    match s {
        Session::Restart => g::RESTART,
        Session::Sleep => g::MOON,
        _ => g::POWER,
    }
}

pub(super) fn clocks(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    if let Some(v) = st.share.progress().filter(|_| i == Island::Share) {
        let edge = (f.h - GAUGE) / 2.0;
        f.gap(edge);
        ringed(f, v, c.accent, g::SEND);
        return f.gap(edge);
    }
    let (glyph, text, busy) = match i {
        Island::Alarms => (g::BELL, when(st), st.ring.is_some()),
        Island::Shutdown => (glyph(st.later_act), st.later.as_ref().map(|l| span(l.secs())), st.later.as_ref().is_some_and(|l| l.warned)),
        Island::Share => (g::SEND, None, !st.share.asks.is_empty()),
        i => (tools::glyph(i), tools::brief(st, i), false),
    };
    let ink = if busy { c.warn } else { c.dim };
    let edge = (f.h - 17.0) / 2.0;
    f.gap(edge);
    f.icon(glyph, 15.0, ink);
    match text {
        Some(t) => {
            f.step(7.0);
            f.text(&t, 13.0, 600, c.text);
            f.gap(if f.down { 9.0 } else { 14.0 });
        }
        None => f.gap(edge),
    }
}
pub struct Call {
    pub title: String,
    pub sub: String,
    pub(super) widest: String,
    pub buttons: [(String, Act); 2],
}
pub fn call(st: &State) -> Option<Call> {
    if let Some(r) = &st.ring {
        let title = if r.label.is_empty() { tr("Alarm").to_string() } else { r.label.clone() };
        let at = st.clock(minutes(r.at));
        return Some(Call { title, sub: at.clone(), widest: at, buttons: [(tr("Snooze").into(), Act::RingSnooze), (tr("Stop").into(), Act::RingStop)] });
    }
    if let Some(x) = super::phone::call(st).or_else(|| super::share::call(st)) {
        return Some(x);
    }
    let Some(l) = st.later.as_ref().filter(|l| l.warned) else {
        let apps = st.back.clone()?;
        return Some(Call { title: tr("Open your apps again?").into(), sub: apps.clone(), widest: apps, buttons: [(tr("No").into(), Act::Again(false)), (tr("Yes").into(), Act::Again(true))] });
    };
    let title = match st.later_act {
        Session::Restart => tr("Restarting soon"),
        Session::Sleep => tr("Going to sleep soon"),
        _ => tr("Shutting down soon"),
    };
    let sub = |s: i64| tr("in {}").replace("{}", &countdown(s));
    let left = l.secs();
    let more = format!("+{} min", crate::alarms::MORE);
    Some(Call { title: title.into(), sub: sub(left), widest: sub(600), buttons: [(more, Act::LaterMore), (tr("Cancel").into(), Act::LaterStop)] })
}
pub fn call_mark(ui: &mut Ui, r: Rect) {
    let (st, c, q) = (ui.st, ui.c, r.center(34.0, 34.0));
    if st.ring.is_some() {
        ui.p.fill(q, 17.0, c.accent);
        ui.p.icon(g::BELL, q, 16.0, c.on_accent);
    } else if st.phone.call.is_some() {
        ui.p.fill(q, 17.0, c.good);
        ui.p.icon(g::PHONE, q, 16.0, c.on_accent);
    } else if let Some(o) = st.share.ask() {
        ui.p.fill(q, 17.0, c.accent);
        ui.p.icon(super::share::glyph(&o.from.kind), q, 16.0, c.on_accent);
    } else if let Some(l) = st.later.as_ref().filter(|l| l.warned) {
        let share = l.left().as_secs_f32() / crate::alarms::NOTICE.as_secs_f32();
        ui.p.ring(q.cx(), q.cy(), 15.0, 3.0, share, c.warn, c.track);
        ui.p.icon(glyph(st.later_act), q, 13.0, c.text);
    } else {
        ui.p.icon(g::RESTART, q, 18.0, c.accent);
    }
}
pub(super) fn urgent(f: &mut Flow, x: Call) {
    let c = f.c;
    f.gap(15.0);
    f.add(34.0, call_mark);
    f.gap(13.0);
    let w = f.sh.measure(&x.title, 13.5, 600, None).0.max(f.sh.measure(&x.widest, 12.5, 400, None).0).clamp(70.0, 240.0).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(&x.title, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
        ui.text(&x.sub, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
    });
    f.gap(16.0);
    for ((label, act), kind) in x.buttons.into_iter().zip([Kind::Normal, Kind::Primary]) {
        let w = f.sh.measure(&label, 13.0, 600, None).0.ceil() + 28.0;
        f.add(w, |ui, r| {
            ui.button(r.center(w, 34.0), None, &label, kind, act);
        });
        f.gap(8.0);
    }
    f.gap(6.0);
}
