use super::alarms::week;
use super::tools::{EMPTY, FIELD, HEAD, PAD};
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::date::Date;
use smooth_core::i18n::{long_date, plural, tr, weekday, weekday_short};
use smooth_core::{rect, Rect};

const W: f32 = 400.0;
const ROW: f32 = 58.0;
const MORE: f32 = 88.0;
const DAYS: i64 = 7;
const DOT: f32 = 26.0;

fn total(st: &State) -> f32 {
    let t = &st.tools;
    if t.habits.is_empty() {
        return EMPTY;
    }
    t.habits.len() as f32 * ROW + if t.habits.iter().any(|h| Some(h.id) == t.habit) { MORE } else { 0.0 }
}
pub fn size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + HEAD + total(st) + 8.0 + FIELD)
}
pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    title(ui, &mut a, tr("Habits"), "");
    let foot = a.cut_bottom(FIELD);
    a.cut_bottom(8.0);
    ui.field(foot, Field::Tool(ToolField::Habit), tr("Add a habit"), Some(g::ADD), 13.0);
    if st.tools.habits.is_empty() {
        ui.empty(a, g::CHECK, tr("No habits"));
    } else {
        ui.out.body = Some((a, total(st)));
    }
}
pub fn rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = Date::of(st.now);
    for h in &st.tools.habits {
        let open = st.tools.habit == Some(h.id);
        let all = a.cut_top(ROW + if open { MORE } else { 0.0 }).inset(0.0, 3.0);
        ui.card(all);
        let streak = plural(h.streak(today) as u64, "day in a row", "days in a row");
        ui.spot(all, &format!("{}, {streak}", h.name), 16.0, Act::Tool(ToolAct::HabitOpen(h.id))).role = Role::Toggle(open);
        let mut r = rect(all.x + 14.0, all.y, all.w - 24.0, ROW - 6.0);
        for back in 0..DAYS {
            let day = today.add(-back);
            let (q, done, planned) = (r.cut_right(DOT).center(DOT - 4.0, DOT - 4.0), h.done.contains(&day), h.planned(day));
            ui.p.fill(
                q,
                q.h / 2.0,
                if done {
                    c.accent
                } else if planned {
                    c.track
                } else {
                    c.well
                },
            );
            if done {
                ui.p.icon(g::CHECK, q, 11.0, c.on_accent);
            } else {
                let letter: String = weekday_short(day.weekday()).chars().take(1).collect();
                ui.center(&letter, q, 10.0, if back == 0 { 600 } else { 400 }, if back == 0 { c.text } else { c.faint });
            }
            let s = ui.spot(q, &format!("{}, {}", h.name, long_date(day)), q.h / 2.0, Act::Tool(ToolAct::HabitTick(h.id, day)));
            (s.role, s.tip) = (Role::Toggle(done), Some(long_date(day)));
        }
        r.cut_right(8.0);
        ui.text(&h.name, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, c.text);
        ui.text(&streak, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
        if open {
            let mut more = rect(all.x + 10.0, all.y + ROW - 6.0, all.w - 20.0, MORE - 8.0);
            let mut top = more.cut_top(36.0);
            ui.icon_button(top.cut_right(36.0).center(30.0, 30.0), g::DELETE, tr("Delete"), Act::Tool(ToolAct::HabitDelete(h.id))).tip = Some(tr("Delete").into());
            ui.field(top, Field::Tool(ToolField::HabitName), tr("Name"), None, 13.0);
            more.cut_top(6.0);
            for (d, r) in week(st.first_day()).zip(more.cut_top(32.0).columns(DAYS as usize, 4.0)) {
                let on = h.days >> d & 1 == 1;
                ui.plate(r, 11.0, if on { c.accent } else { c.track });
                ui.center(weekday_short(d).trim_end_matches('.'), r, 11.0, 600, if on { c.on_accent } else { c.dim });
                ui.spot(r, weekday(d), 11.0, Act::Tool(ToolAct::HabitDay(h.id, d as u8))).role = Role::Toggle(on);
            }
        }
    }
}
