use super::home::ago;
use super::tools::{EMPTY, FIELD, HEAD, PAD};
use super::widgets::title;
use crate::mail::{Do, Opened};
use crate::state::*;
use crate::ui::*;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{long_date, tr};
use smooth_core::mail::{provider_of, Mail};
use smooth_core::{rect, Rect};
use smooth_platform::mail::Status;
use smooth_platform::util::to_local;

const W: f32 = 440.0;
const H: f32 = 540.0;
const ROW: f32 = 78.0;
const WARNING: f32 = 58.0;
const DOT: f32 = 34.0;
const SUBJECT: f32 = 17.0;
const SUBJECT_MOST: f32 = 48.0;
const TEXT: f32 = 13.5;
const EDGE: f32 = 14.0;
const MANY: usize = 99;

pub fn size(st: &State) -> (f32, f32) {
    if st.mail.open.is_some() {
        return (W, H);
    }
    (W, (PAD * 2.0 + HEAD + rows_height(st) + if st.cfg.mail.accounts.is_empty() { FIELD } else { 0.0 }).min(H))
}
pub fn brief(st: &State) -> Option<String> {
    match st.mail.unread() {
        0 => None,
        n if n > MANY => Some(format!("{MANY}+")),
        n => Some(n.to_string()),
    }
}
pub fn status(s: Status) -> &'static str {
    match s {
        Status::Connecting => tr("Connecting…"),
        Status::Here => tr("Connected"),
        Status::Away => tr("Not connected"),
        Status::Refused => tr("The password was not accepted"),
        Status::Stranger => tr("Stopped: the server could not prove that it is the right one"),
    }
}
fn troubled(st: &State) -> impl Iterator<Item = (&String, Status)> {
    st.mail.boxes.iter().map(|(a, b)| (a, b.status)).filter(|b| !matches!(b.1, Status::Connecting | Status::Here))
}
fn rows_height(st: &State) -> f32 {
    let n = st.mail.boxes.values().map(|b| b.mails.len()).sum::<usize>();
    troubled(st).count() as f32 * WARNING + if n > 0 { n as f32 * ROW } else { EMPTY }
}
fn subject(m: &Mail) -> &str {
    if m.subject.is_empty() {
        tr("No subject")
    } else {
        &m.subject
    }
}
fn key(ui: &mut Ui, top: &mut Rect, glyph: char, name: &str, act: Act) {
    ui.icon_button(top.cut_right(34.0).center(30.0, 30.0), glyph, name, act).tip = Some(name.into());
}
fn browser(ui: &mut Ui, top: &mut Rect, address: &str) {
    if let Some(p) = web(ui.st, address) {
        key(ui, top, g::GLOBE, tr("Open in the browser"), Act::Url(p.into()));
    }
}
fn web(st: &State, address: &str) -> Option<&'static str> {
    let known = st.cfg.mail.accounts.iter().find(|a| a.address == address).and_then(|a| a.provider());
    known.or_else(|| provider_of(address)).map(|p| p.web)
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    if let Some(o) = &st.mail.open {
        return mail(ui, a, o);
    }
    let mut top = rect(a.x, a.y - 4.0, a.w, 32.0);
    if let [one] = &st.cfg.mail.accounts[..] {
        browser(ui, &mut top, &one.address);
    }
    title(ui, &mut a, tr("Mail"), "");
    if st.cfg.mail.accounts.is_empty() {
        let foot = a.cut_bottom(FIELD);
        ui.empty(a, g::MAIL, tr("No mailbox"));
        ui.button(foot.center(180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    ui.out.body = Some((a, rows_height(st)));
}

fn mail(ui: &mut Ui, mut a: Rect, o: &Opened) {
    let (c, m) = (ui.c, &o.mail);
    let mut top = a.cut_top(30.0);
    ui.icon_button(top.cut_left(34.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Mail(Do::Back));
    browser(ui, &mut top, &o.key.0);
    let (glyph, name) = if m.seen { (g::MAIL, tr("Mark as unread")) } else { (g::MAIL_READ, tr("Mark as read")) };
    key(ui, &mut top, glyph, name, Act::Mail(Do::Seen(o.key.clone(), !m.seen)));
    ui.text(&o.key.0, top.inset(8.0, 0.0), 12.0, 400, c.dim);
    a.cut_top(8.0);
    let h = ui.p.height(subject(m), SUBJECT, 600, a.w).min(SUBJECT_MOST);
    let style = smooth_compose::TextStyle { size: SUBJECT, weight: 600, align: smooth_compose::Align::Left, color: c.text, wrap: true };
    ui.p.text(subject(m), a.cut_top(h + 6.0), style);
    ui.text(&m.from, a.cut_top(20.0), 13.0, 600, c.text);
    let at = to_local(m.at);
    let mut line = a.cut_top(18.0);
    let when = format!("{}, {}", long_date(Date::of(at)), ui.st.clock(minutes(at)));
    let w = ui.p.measure(&when, 12.0, 400).ceil() + 4.0;
    ui.right(&when, line.cut_right(w), 12.0, 400, c.dim);
    if m.address != m.from {
        ui.text(&m.address, line, 12.0, 400, c.dim);
    }
    a.cut_top(10.0);
    ui.card(a);
    ui.out.body = Some((a, (ui.p.height(said(o), TEXT, 400, a.w - EDGE * 2.0) + EDGE * 2.0).max(a.h)));
}
fn said(o: &Opened) -> &str {
    match &o.text {
        None => tr("Fetching the mail…"),
        Some(None) => tr("The mail could not be fetched"),
        Some(Some(t)) if t.is_empty() => tr("This mail has no text"),
        Some(Some(t)) => t,
    }
}

pub fn body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if let Some(o) = &st.mail.open {
        let ink = if matches!(&o.text, Some(Some(t)) if !t.is_empty()) { c.text } else { c.dim };
        ui.para(said(o), a.inset(EDGE, EDGE), TEXT, ink);
        return;
    }
    for (address, s) in troubled(st) {
        let r = a.cut_top(WARNING).inset(0.0, 3.0);
        ui.card(r);
        let mut q = r.inset(EDGE, 0.0);
        ui.p.icon(g::INFO, q.cut_left(18.0), 15.0, c.warn);
        q.cut_left(10.0);
        ui.text(address, rect(q.x, q.cy() - 18.0, q.w, 18.0), 13.0, 600, c.text);
        ui.text(status(s), rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
        ui.spot(r, &format!("{address}: {}", status(s)), 16.0, Act::Open(What::Settings(Page::Feeds)));
    }
    let all = st.mail.all();
    if all.is_empty() {
        let waits = st.mail.boxes.values().any(|b| b.status == Status::Connecting);
        return ui.empty(a, g::MAIL, if waits { tr("Connecting…") } else { tr("No mail") });
    }
    let several = st.cfg.mail.accounts.len() > 1;
    for (address, m) in all {
        let r = a.cut_top(ROW).inset(0.0, 3.0);
        if !ui.p.sees(r) {
            row_spots(ui, r, address, m);
            continue;
        }
        ui.card(r);
        row_spots(ui, r, address, m);
        let dot = rect(r.x, r.y, DOT, r.h);
        if m.seen {
            ui.p.ring(dot.cx(), dot.cy(), 4.0, 1.4, 1.0, c.faint, c.faint);
        } else {
            ui.p.circle(dot.cx(), dot.cy(), 4.5, c.accent);
        }
        let q = rect(r.x + DOT, r.y + 8.0, r.w - DOT - EDGE, r.h - 16.0);
        let bold = if m.seen { 400 } else { 600 };
        let time = ago(st, m.at);
        let w = ui.p.measure(&time, 11.5, 400).ceil() + 2.0;
        ui.right(&time, rect(q.right() - w, q.y, w, 18.0), 11.5, 400, c.dim);
        ui.text(&m.from, rect(q.x, q.y, q.w - w - 8.0, 18.0), 13.0, bold, c.text);
        ui.text(subject(m), rect(q.x, q.y + 19.0, q.w, 18.0), 12.5, bold, c.text);
        let mut line = rect(q.x, q.y + 38.0, q.w, 16.0);
        if several {
            let w = (ui.p.measure(address, 11.5, 400).ceil() + 2.0).min(q.w * 0.45);
            ui.right(address, line.cut_right(w), 11.5, 400, c.faint);
            line.cut_right(8.0);
        }
        ui.text(&m.words, line, 11.5, 400, c.dim);
    }
}
fn row_spots(ui: &mut Ui, r: Rect, address: &str, m: &Mail) {
    let key = (address.to_string(), m.uid);
    ui.spot(r, &format!("{}: {}", m.from, subject(m)), 16.0, Act::Mail(Do::Open(key.clone())));
    let name = if m.seen { tr("Mark as unread") } else { tr("Mark as read") };
    ui.spot(rect(r.x, r.y, DOT, r.h).center(28.0, 28.0), name, 14.0, Act::Mail(Do::Seen(key, !m.seen))).tip = Some(name.into());
}
