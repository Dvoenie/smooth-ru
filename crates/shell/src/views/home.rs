//! The pill's main panel: music, timer, things kept, the day.
use super::alarms::{call, call_mark, Call};
use super::bar::{greeting, level_glyph, music_color, music_wash};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::alarm::Remind;
use smooth_core::config::Island;
use smooth_core::date::{clock, countdown, minutes, Date};
use smooth_core::i18n::{capital, long_date, month, plural, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
const SHORT_LIST: f32 = 96.0;
const MORE: f32 = 34.0;
const WEEKS: usize = 6;
const EVENTS: usize = 4;
const EVENT: f32 = 40.0;
const PAGE: i32 = 12;
const TICK: f32 = 32.0;
const RENAME_PAD: f32 = 8.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if st.month || st.travel.is_some() {
        WEEKS
    } else {
        1
    }
}
fn agenda_height(st: &State) -> f32 {
    let list = st.agenda(st.day);
    let bell = list.iter().take(EVENTS).any(|e| e.4.is_some() && e.4 == st.bell);
    (list.len().clamp(1, EVENTS) + bell as usize) as f32 * EVENT
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, height(st).min(ctx.h - 24.0))
}
fn height(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + LIST + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let list_height = (LIST - (height(st) - ui.p.area().h).max(0.0)).max(SHORT_LIST);
    let head = a.cut_top(50.0);
    a.cut_top(12.0);
    match call(st) {
        Some(x) => alert(ui, head, x),
        None => header(ui, head),
    }

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        let mut top = a.cut_top(36.0);
        clear(ui, top.cut_right(36.0), on);
        top.cut_right(8.0);
        ui.tabs(top, &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(list_height);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let parts = parts(st, on);
        let total = parts.iter().map(|p| p.1).sum();
        ui.out.rows = Some(Rows { list: on, parts });
        if rows(st, on) == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet")),
                Tab::Todo => ui.empty(list, g::TODO, tr("No to-dos")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications")),
            }
        } else {
            ui.out.body = Some((list, total));
        }
    }
    if h.calendar {
        calendar(ui, a);
    }
}

fn clear(ui: &mut Ui, r: Rect, t: Tab) {
    let (st, c) = (ui.st, ui.c);
    let (any, label, act) = match t {
        Tab::Stash => (st.stash.items.iter().any(|i| !i.pinned), tr("Clear everything"), Act::StashClear),
        Tab::Todo => (st.todos.iter().any(|t| t.done), tr("Clear what is done"), Act::TodoClear),
        Tab::Notes => (!st.notes.is_empty(), tr("Clear everything"), Act::NotesClear),
    };
    ui.p.fill(r, 12.0, c.well);
    ui.p.icon(g::DELETE, r, 14.0, if any { c.dim } else { c.faint.alpha(c.faint.a * 0.5) });
    if any {
        ui.spot(r, label, 12.0, act).tip = Some(label.into());
    }
}

fn header(ui: &mut Ui, mut head: Rect) {
    let (st, c) = (ui.st, ui.c);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.offer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);
}
fn alert(ui: &mut Ui, mut r: Rect, x: Call) {
    let c = ui.c;
    call_mark(ui, r.cut_left(34.0));
    r.cut_left(13.0);
    for ((label, act), kind) in x.buttons.into_iter().zip([Kind::Normal, Kind::Primary]).rev() {
        let w = ui.p.measure(&label, 13.0, 600).ceil() + 28.0;
        ui.button(r.cut_right(w).center(w, 36.0), None, &label, kind, act);
        r.cut_right(8.0);
    }
    ui.text(&x.title, rect(r.x, r.y + 3.0, r.w, 24.0), 16.0, 600, c.text);
    ui.text(&x.sub, rect(r.x, r.y + 27.0, r.w, 18.0), 12.5, 400, c.dim);
}
fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let open = player_target(st, &t.app);
    let tint = music_color(st, &c);
    let wash = music_wash(st, &c);
    let last = (wash.len() - 1).max(1) as f32;
    let stops: Vec<_> = wash.into_iter().enumerate().map(|(i, c)| (i as f32 / last, c)).collect();
    ui.p.fill_gradient(r, 18.0, &stops, true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let end = countdown(t.duration as i64);
        let w = ui.p.measure(&end, 11.5, 400) + 10.0;
        let mut line = rect(a.x, a.y + 2.0, a.w, 16.0);
        ui.text(&countdown(now as i64), line.cut_left(w), 11.5, 400, c.dim);
        ui.right(&end, line.cut_right(w), 11.5, 400, c.dim);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    let m = keys.cut_left(128.0).offset(if t.can_prev { -8.0 } else { -48.0 }, 0.0);
    volume(ui, keys.cut_right(138.0), tint);
    use smooth_platform::media::Cmd;
    transport_keys(ui, m, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn volume(ui: &mut Ui, mut r: Rect, tint: smooth_core::color::Color) {
    let (st, c) = (ui.st, ui.c);
    let (label, level, muted, mute, slide) = match st.player() {
        Some(s) => (tr("Volume of {}").replace("{}", &st.app_name(st.track.as_ref().map_or("", |t| &t.app))), s.volume, s.muted, Act::MuteApp(s.exe.clone(), !s.muted), Slide::App(s.exe.clone())),
        None => (tr("Volume").to_string(), st.sound.volume, st.sound.muted, Act::Mute, Slide::Volume),
    };
    let button = r.cut_left(28.0).center(28.0, 28.0);
    ui.icon_button(button, level_glyph(level, muted), if muted { tr("Unmute") } else { tr("Mute") }, mute);
    r.cut_left(8.0);
    let v = if muted { 0.0 } else { level.clamp(0.0, 1.0) };
    let line = rect(r.x, r.cy() - 8.0, r.w - 5.0, 16.0);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
    let s = ui.spot(line, &label, 0.0, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
    s.tip = Some(label.clone());
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
pub fn empty(st: &State) -> bool {
    tab(st).is_none_or(|t| rows(st, t) == 0)
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
fn parts(st: &State, t: Tab) -> Vec<(u64, f32)> {
    let h = row_height(t);
    match t {
        Tab::Stash if st.stash.items.is_empty() => vec![],
        Tab::Stash => st.stash.items.iter().map(|i| (i.id, h)).chain([(u64::MAX, MORE)]).collect(),
        Tab::Todo => st.todos.iter().map(|t| (t.id, h)).collect(),
        Tab::Notes => st.notes.iter().map(|n| (n.id as u64, h)).collect(),
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            ui.button(a.center(170.0, 28.0), None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let field = Field::Rename(t.id);
                let renaming = st.field == Some(field);
                let s = ui.spot(if renaming { rect(hit.x, hit.y, TICK, hit.h) } else { hit }, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                let delete = r.cut_right(30.0).center(26.0, 26.0);
                if renaming {
                    let a = rect(r.x - RENAME_PAD, hit.y + 2.0, r.w + RENAME_PAD - 4.0, hit.h - 4.0);
                    ui.p.fill(a, 9.0, c.raised);
                    let s = ui.spot(a, tr("Rename"), 9.0, Act::Field(field));
                    s.role = Role::Field;
                    s.glow = None;
                    ui.edit(a.inset(RENAME_PAD, 0.0), field, "", 13.0);
                } else {
                    let s = ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::EDIT, tr("Rename"), Act::TodoRename(i));
                    s.tip = Some(format!("{} (F2)", tr("Rename")));
                    ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
                }
                ui.icon_button(delete, g::CLOSE, tr("Delete"), Act::TodoDelete(i));
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

fn shifted(day: Date, months: i32) -> Date {
    Some(day.add_months(months)).filter(|d| (1..=9999).contains(&d.y)).unwrap_or(day)
}
fn step(st: &State, n: i32) -> Date {
    match st.travel {
        Some(Travel::Years) => shifted(st.day, n * PAGE * 12),
        Some(Travel::Months) => shifted(st.day, n * 12),
        None if st.month => shifted(st.day, n),
        None => st.day.add(n as i64 * 7),
    }
}
fn first_year(y: i32) -> i32 {
    y - y.rem_euclid(PAGE)
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut head = a.cut_top(34.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), Act::Day(step(st, 1)));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), Act::Day(step(st, -1)));
    let bell = head.cut_right(32.0).center(28.0, 28.0);
    ui.p.icon(g::BELL, bell, 14.0, c.dim);
    if st.alarms.next(st.now).is_some() || st.snoozed.is_some() {
        ui.p.circle(bell.right() - 6.0, bell.y + 6.0, 3.0, c.accent);
    }
    ui.spot(bell, tr("Alarms"), 14.0, Act::Open(What::Widget(Island::Alarms))).tip = Some(tr("Alarms").into());
    if st.day != today {
        let to = if st.travel.is_some() { Act::Travel(None, today) } else { Act::Day(today) };
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, to);
    }
    let (title, next) = match st.travel {
        None => (smooth_core::i18n::month_year(st.day), Some(Travel::Months)),
        Some(Travel::Months) => (st.day.y.to_string(), Some(Travel::Years)),
        Some(Travel::Years) => {
            let y = first_year(st.day.y);
            (tr("{} to {}").replacen("{}", &y.to_string(), 1).replacen("{}", &(y + PAGE - 1).to_string(), 1), Some(Travel::Months))
        }
    };
    let w = ui.p.measure(&title, 14.0, 600) + 10.0;
    let t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Choose a month or year"), 9.0, Act::Travel(next, st.day)).tip = Some(tr("Choose a month or year").into());
    ui.text(&title, t, 14.0, 600, c.text);
    head.cut_left(4.0);
    let fold = head.cut_left(26.0).center(26.0, 26.0);
    ui.p.icon(g::DOWN, fold, 10.0, c.dim);
    ui.spot(fold, tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);

    let grid = a.cut_top(22.0 + weeks(st) as f32 * 40.0);
    match st.travel {
        Some(t) => travel(ui, grid.inset(0.0, 4.0), t),
        None => days(ui, grid),
    }
    a.cut_top(8.0);
    events(ui, &mut a);
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

fn travel(ui: &mut Ui, mut a: Rect, t: Travel) {
    let (st, c, today) = (ui.st, ui.c, ui.st.today());
    let row = a.h / 4.0;
    for line in 0..4 {
        for (i, r) in a.cut_top(row).columns(3, 8.0).into_iter().enumerate() {
            let n = line * 3 + i as i32;
            let (label, day, now, to) = match t {
                Travel::Months => {
                    let d = shifted(st.day, n + 1 - st.day.m as i32);
                    (capital(month(d.m)), d, (d.y, d.m) == (today.y, today.m), None)
                }
                Travel::Years => {
                    let y = first_year(st.day.y) + n;
                    (y.to_string(), shifted(st.day, (y - st.day.y) * 12), y == today.y, Some(Travel::Months))
                }
            };
            let on = if t == Travel::Months { day.m == st.day.m } else { day.y == st.day.y };
            let q = r.center(r.w, 44.0);
            if on {
                ui.p.fill(q, 14.0, c.accent);
            } else {
                ui.p.fill(q, 14.0, c.card);
                if now {
                    ui.p.stroke(q, 14.0, 1.5, c.accent);
                }
            }
            ui.center(&label, q, 13.5, 600, if on { c.on_accent } else { c.text });
            ui.spot(q, &label, 14.0, Act::Travel(to, day)).role = Role::Radio(on);
        }
    }
}

fn days(ui: &mut Ui, mut a: Rect) {
    let (st, c, today) = (ui.st, ui.c, ui.st.today());
    let first = if st.month { Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(st.cfg.general.week_starts_monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            let n = st.agenda(d).len().min(3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
}

fn before(st: &State, m: i64) -> String {
    match m {
        ..0 => st.clock(-m),
        0 => tr("On time").into(),
        1..60 => format!("{m} {}", tr("min")),
        60..1440 => format!("{} {}", m / 60, tr("h")),
        _ => plural((m / 1440).max(1) as u64, "day", "days"),
    }
}
fn choices(st: &State, all_day: bool) -> Vec<(String, Remind)> {
    let mut v = vec![(tr("None").to_string(), Remind::Never)];
    if all_day {
        v.extend([(st.clock(540), Remind::Before(-540)), (tr("The day before").to_string(), Remind::Before(900))]);
    } else {
        v.extend([0, 5, 10, 30, 60, 1440].map(|m| (before(st, m), Remind::Before(m))));
    }
    v
}

fn events(ui: &mut Ui, a: &mut Rect) {
    let (st, c, today) = (ui.st, ui.c, ui.st.today());
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(EVENT).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(EVENTS).enumerate() {
        let open = own.is_some() && *own == st.bell;
        let card = a.cut_top(if open { EVENT * 2.0 } else { EVENT }).inset(0.0, 2.0);
        ui.p.fill(card, 11.0, c.card);
        let mut r = rect(card.x, card.y, card.w, EVENT - 4.0);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(e) = own.and_then(|k| st.own.get(k)) {
            let k = own.unwrap_or(0);
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(k));
            let on = e.remind.before(e.start, st.cfg.alerts.remind);
            let text = match on {
                Some(900) if all_day => tr("The day before").to_string(),
                Some(m) => before(st, m),
                None => String::new(),
            };
            let w = if text.is_empty() { 0.0 } else { ui.p.measure(&text, 11.5, 400) + 4.0 };
            let q = r.cut_right(26.0 + w).inset(0.0, 5.0);
            ui.p.icon(g::BELL, rect(q.x, q.y, 26.0, q.h), 13.0, if on.is_some() { c.accent } else { c.faint });
            ui.text(&text, rect(q.x + 24.0, q.y, w, q.h), 11.5, 400, c.dim);
            ui.spot(q, tr("Remind me"), 9.0, Act::EventBell(k)).tip = Some(tr("Remind me").into());
            r.cut_right(6.0);
            if open {
                let line = rect(card.x + 8.0, card.y + EVENT - 3.0, card.w - 16.0, 32.0);
                let items: Vec<_> = choices(st, all_day).into_iter().map(|(label, v)| (label, v.before(e.start, -1) == on, Act::EventRemind(k, v))).collect();
                ui.segments(line, &items);
            }
        }
        if i == EVENTS - 1 && list.len() > EVENTS {
            ui.right(&format!("+{}", list.len() - EVENTS), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}
