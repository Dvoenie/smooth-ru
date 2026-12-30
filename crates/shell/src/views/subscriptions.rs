use super::tools::{EMPTY, FIELD, HEAD, PAD};
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::date::Date;
use smooth_core::i18n::{long_date, plural, tr};
use smooth_core::subs::{per_month, show, Sub};
use smooth_core::{rect, Rect};
use smooth_platform::util::decimal_comma;

const W: f32 = 420.0;
const ROW: f32 = 58.0;
const MORE: f32 = 172.0;
const SUM: f32 = 24.0;
const REMIND: [Option<i64>; 5] = [None, Some(0), Some(1), Some(3), Some(7)];

fn money(cents: i64, currency: &str) -> String {
    format!("{} {currency}", show(cents, decimal_comma()))
}
fn total(st: &State) -> f32 {
    match st.tools.subs.len() {
        0 => EMPTY,
        n => n as f32 * ROW + if st.tools.open_sub().is_some() { MORE } else { 0.0 },
    }
}
fn sums(st: &State) -> f32 {
    match per_month(&st.tools.subs).len() {
        0 => 0.0,
        n => n as f32 * SUM + 16.0 + 8.0,
    }
}
pub fn size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + HEAD + sums(st) + total(st) + 8.0 + FIELD)
}
pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Subscriptions"), "");
    let foot = a.cut_bottom(FIELD);
    a.cut_bottom(8.0);
    ui.field(foot, Field::Tool(ToolField::Sub), tr("Add: Music 9.99 EUR"), Some(g::ADD), 13.0);
    if st.tools.subs.is_empty() {
        return ui.empty(a, g::CARD, tr("No subscriptions"));
    }
    let mut sum = a.cut_top(sums(st) - 8.0);
    a.cut_top(8.0);
    ui.card(sum);
    sum = sum.inset(14.0, 8.0);
    ui.text(tr("Per month"), rect(sum.x, sum.y, sum.w, SUM), 13.0, 400, c.dim);
    for (currency, cents) in per_month(&st.tools.subs) {
        ui.right(&money(cents, currency), sum.cut_top(SUM), 15.0, 600, c.text);
    }
    ui.out.body = Some((a, total(st)));
}
pub fn rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = Date::of(st.now);
    let mut all: Vec<(Date, &Sub)> = st.tools.subs.iter().map(|s| (s.renews(today), s)).collect();
    all.sort_by_key(|x| (x.0, x.1.id));
    for (day, s) in all {
        let open = st.tools.sub == Some(s.id);
        let r = a.cut_top(ROW + if open { MORE } else { 0.0 }).inset(0.0, 3.0);
        ui.card(r);
        let (price, often) = (money(s.cents, &s.currency), if s.yearly { tr("Yearly") } else { tr("Monthly") });
        let due = match day.days() - today.days() {
            0 => tr("Today").into(),
            1 => tr("Tomorrow").into(),
            _ => long_date(day),
        };
        ui.spot(r, &format!("{}, {price}, {often}, {due}", s.name), 16.0, Act::Tool(ToolAct::SubOpen(s.id))).role = Role::Toggle(open);
        let mut q = rect(r.x + 14.0, r.y, r.w - 28.0, ROW - 6.0);
        let w = ui.p.measure(&price, 13.0, 600).max(ui.p.measure(often, 11.5, 400)).min(q.w * 0.5) + 10.0;
        let side = q.cut_right(w);
        ui.right(&price, rect(side.x, side.cy() - 18.0, side.w, 18.0), 13.0, 600, c.text);
        ui.right(often, rect(side.x, side.cy() + 1.0, side.w, 16.0), 11.5, 400, c.dim);
        ui.text(&s.name, rect(q.x, q.cy() - 18.0, q.w, 18.0), 13.0, 600, c.text);
        let mut line = rect(q.x, q.cy() + 1.0, q.w, 16.0);
        if s.remind.is_some() {
            ui.p.icon(g::BELL, line.cut_left(13.0), 11.0, c.accent);
            line.cut_left(5.0);
        }
        ui.text(&due, line, 11.5, 400, c.dim);
        if open {
            form(ui, rect(r.x + 10.0, r.y + ROW - 6.0, r.w - 20.0, MORE - 10.0), s);
        }
    }
}
fn form(ui: &mut Ui, mut a: Rect, s: &Sub) {
    let mut top = a.cut_top(36.0);
    ui.icon_button(top.cut_right(36.0).center(30.0, 30.0), g::DELETE, tr("Delete"), Act::Tool(ToolAct::SubDelete(s.id))).tip = Some(tr("Delete").into());
    ui.field(top, Field::Tool(ToolField::SubName), tr("Name"), None, 13.0);
    a.cut_top(6.0);
    let fields = [(ToolField::SubPrice, tr("Price")), (ToolField::SubCurrency, tr("Currency")), (ToolField::SubDay, tr("Renews on"))];
    for ((f, name), r) in fields.into_iter().zip(a.cut_top(36.0).columns(fields.len(), 6.0)) {
        ui.field(r, Field::Tool(f), name, None, 13.0);
        ui.out.spots.last_mut().unwrap().tip = Some(name.into());
    }
    a.cut_top(6.0);
    let often = [(tr("Monthly"), false), (tr("Yearly"), true)].map(|(l, y)| (l.to_string(), s.yearly == y, Act::Tool(ToolAct::SubYearly(s.id, y))));
    ui.segments(a.cut_top(34.0), &often);
    a.cut_top(6.0);
    let mut line = a.cut_top(34.0);
    ui.p.icon(g::BELL, line.cut_left(30.0), 14.0, ui.c.dim);
    let remind = REMIND.map(|d| {
        let label = match d {
            None => tr("Off").to_string(),
            Some(0) => tr("Same day").into(),
            Some(n) => plural(n as u64, "day", "days"),
        };
        (label, s.remind == d, Act::Tool(ToolAct::SubRemind(s.id, d)))
    });
    ui.segments(line, &remind);
}
