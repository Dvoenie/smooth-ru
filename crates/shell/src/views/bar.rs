//! The bar: the islands and the pill at rest.
use crate::alarms::session_name;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Painter, Shared};
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{vivid, washed, Color, Palette};
use smooth_core::config::{Ai, Count, Detail, Island};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
const ICON: f32 = 26.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { height(&st.pill()) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn notice_size(st: &State, sh: &Shared) -> (f32, f32) {
    let Some(p) = st.notice() else { return (0.0, PILL_H) };
    let h = height(&p);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    pill(&mut f, st, p);
    (f.x.ceil(), h)
}
pub fn notice(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let sh = ui.p.shared();
    let Some(p) = st.notice() else { return };
    if let Some((label, act)) = tells(st, &p) {
        ui.spot(a, &label, a.h / 2.0, act).take = shot(st, &p);
    }
    pill(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h: a.h }, st, p);
}
fn shot(st: &State, p: &Pill) -> Option<u64> {
    st.shot.map(|s| s.id).filter(|_| *p == Pill::Shot)
}
fn height(p: &Pill) -> f32 {
    match p {
        Pill::Toast | Pill::Ring | Pill::Later => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = shot(st, &st.pill()).filter(|_| i == Island::Pill);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.cfg.ai.detail == Detail::Rings).then(|| s.detail.clone());
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| format!("{}: {} {}", d.letter, bytes(d.free), tr("free"))),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => tells(st, &st.pill()),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Alarms => w("Alarms"),
        Island::Shutdown => w("Shut down timer"),
        Island::Status | Island::Apps => None,
    }
}

fn tells(st: &State, p: &Pill) -> Option<(String, Act)> {
    Some(match p {
        Pill::Toast => {
            let t = st.toast.as_ref()?;
            (
                format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                match &t.to {
                    To::Sender => Act::NoteOpen(t.note.id),
                    To::Thread(id) => Act::Agent(id.clone()),
                    To::Update => Act::Open(What::Update),
                    To::Day(d) => Act::ShowDay(*d),
                },
            )
        }
        Pill::Agents => match st.busy_agents()[..] {
            [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
            _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
        },
        Pill::Ring => (tr("Alarm").into(), Act::Open(What::Widget(Island::Alarms))),
        Pill::Later => (session_name(st.later_act).into(), Act::Open(What::Widget(Island::Shutdown))),
        Pill::Shot => (tr("Screenshot copied").into(), Act::Open(What::Shot)),
        Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
        Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
        _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
    })
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
const LOAD: (f32, f32) = (0.8, 0.92);
const NEARLY: f32 = 0.85;

fn step(v: f32, at: (f32, f32), colors: [Color; 3]) -> Color {
    colors[usize::from(v > at.0) + usize::from(v > at.1)]
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    step(v, LOAD, [c.accent, c.warn, c.bad])
}
pub struct Usage {
    pub fill: Color,
    pub ring: Color,
    /// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
    pub track: Color,
    pub ink: Color,
}
pub fn own_color(st: &State, c: &Palette, p: &smooth_core::usage::Plan) -> Option<Color> {
    let before = || st.accounts.iter().take_while(|x| x.id != p.id).filter(|x| x.maker == p.maker).count().min(2);
    let brand = smooth_core::usage::brand(&p.maker);
    let own = if c.dark { brand.dark } else { brand.light };
    st.cfg.ai.colours.then(|| own.mix(c.text, 0.35 * before() as f32))
}
pub fn usage(c: &Palette, own: Option<Color>, used: f32) -> Usage {
    if let Some(fill) = own {
        let low = used > NEARLY;
        return Usage { fill, ring: fill, track: if low { c.bad.alpha(0.45) } else { c.track }, ink: if low { c.bad } else { c.text } };
    }
    let (fill, calm) = (load_color(c, used), used <= LOAD.0);
    Usage { fill, ring: if calm { c.dim } else { fill }, track: if calm { c.track } else { fill.alpha(0.3) }, ink: if calm { c.text } else { fill } }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy | Sky::Fog => "☁️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
const CLOUD: f32 = 0.86;
const LIFT: f32 = 0.2;
const MIST: [(f32, f32, f32); 2] = [(0.16, 0.76, 0.34), (0.3, 0.9, 0.54)];
const MIST_THICK: f32 = 0.1;

pub fn sky(p: &Painter, c: &Palette, s: Sky, day: bool, r: Rect, size: f32, align: Align) {
    let glyph = sky_glyph(s, day);
    if s != Sky::Fog {
        return p.text(glyph, r, Ui::style(size, 400, c.text, align));
    }
    let w = p.measure(glyph, size, 400);
    let x = if matches!(align, Align::Center) { r.cx() - w / 2.0 } else { r.x };
    p.text(glyph, rect(x, r.y - size * LIFT, w, r.h), Ui::style(size * CLOUD, 400, c.text, Align::Center));
    let thick = (size * MIST_THICK).max(1.4);
    for (from, to, down) in MIST {
        p.fill(rect(x + w * from, r.cy() + size * down - thick / 2.0, w * (to - from), thick), thick / 2.0, c.dim);
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    level_glyph(st.sound.volume, st.sound.muted)
}
pub fn level_glyph(level: f32, muted: bool) -> char {
    match (level * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, st.pill()),
        Island::Apps => return apps(f, st, ctx),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    let wide = f.sh.measure(sky_glyph(w.sky, w.day), 14.0, 400, None).0.ceil() + 1.0;
                    f.add(wide, |ui, r| sky(ui.p, &c, w.sky, w.day, r, 14.0, Align::Left));
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&st.date(day, st.cfg.general.date), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        Island::Alarms | Island::Shutdown => return clocks(f, st, i),
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, v, g::DISK);
            f.gap(8.0);
            f.text(&bytes(d.free), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("free"), 12.5, 400, c.dim);
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.written());
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            let none = on_bar(st).next().is_none();
            if cfg.detail == Detail::Rings || none {
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    if none {
                        ui.p.ring(r.cx(), r.cy(), 10.6, 2.3, 0.0, c.dim, c.track);
                    }
                    for (i, (p, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        let u = usage(&c, own_color(st, &c, p), v);
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), u.ring, u.track);
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                let u = usage(&c, own_color(st, &c, p), v);
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, u.fill, u.track));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, u.ink);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(ICON, ICON), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let n = st.tasks.len().min(ctx.apps);
    for t in &st.tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - ICON / 2.0, r.cy() - ICON / 2.0 - 1.0, ICON, ICON);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            let draw = match st.badge(t) {
                Some(b) => Drawn::Badged(Box::new(draw), b.clone()),
                None => draw,
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < st.tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = st.tasks[n..].iter().any(|t| st.alert(t) || st.badge(t).is_some());
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { tr("User") } else { &st.cfg.general.name };
    format!("{hello}, {name}")
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State, pal: &Palette) -> Color {
    match &st.cover {
        Some(c) if st.cfg.look.album_colour => c.2.first().map_or(pal.text.mix(pal.dim, 0.35), |t| vivid(*t)),
        _ => pal.accent,
    }
}
pub fn music_wash(st: &State, pal: &Palette) -> Vec<Color> {
    match &st.cover {
        Some(c) if st.cfg.look.album_colour => washed(&c.2, pal.dark),
        _ => vec![pal.accent.alpha(0.26), pal.accent.alpha(0.07)],
    }
}

fn clocks(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    let (glyph, text, busy) = match i {
        Island::Alarms => (g::BELL, super::alarms::when(st), st.ring.is_some()),
        _ => (super::alarms::glyph(st.later_act), st.later.as_ref().map(|l| span(l.left().as_secs_f32().ceil() as i64)), st.later.as_ref().is_some_and(|l| l.warned)),
    };
    let ink = if busy { c.warn } else { c.dim };
    let edge = (f.h - 17.0) / 2.0;
    f.gap(edge);
    f.icon(glyph, 15.0, ink);
    match text {
        Some(t) => {
            f.gap(7.0);
            f.text(&t, 13.0, 600, c.text);
            f.gap(14.0);
        }
        None => f.gap(edge),
    }
}
pub struct Call {
    pub title: String,
    pub sub: String,
    widest: String,
    pub buttons: [(String, Act); 2],
}
pub fn call(st: &State) -> Option<Call> {
    if let Some(r) = &st.ring {
        let title = if r.label.is_empty() { tr("Alarm").to_string() } else { r.label.clone() };
        let at = st.clock(minutes(r.at));
        return Some(Call { title, sub: at.clone(), widest: at, buttons: [(tr("Snooze").into(), Act::RingSnooze), (tr("Stop").into(), Act::RingStop)] });
    }
    let l = st.later.as_ref().filter(|l| l.warned)?;
    let title = match l.act {
        Session::Restart => tr("Restarting soon"),
        Session::Sleep => tr("Going to sleep soon"),
        _ => tr("Shutting down soon"),
    };
    let sub = |s: i64| format!("{} {}", tr("in"), countdown(s));
    let left = l.left().as_secs_f32().ceil() as i64;
    let more = format!("+{} {}", crate::alarms::MORE, tr("min"));
    Some(Call { title: title.into(), sub: sub(left), widest: sub(600), buttons: [(more, Act::LaterMore), (tr("Cancel").into(), Act::LaterStop)] })
}
pub fn call_mark(ui: &mut Ui, r: Rect) {
    let (st, c, q) = (ui.st, ui.c, r.center(34.0, 34.0));
    if st.ring.is_some() {
        ui.p.fill(q, 17.0, c.accent);
        ui.p.icon(g::BELL, q, 16.0, c.on_accent);
    } else if let Some(l) = &st.later {
        let share = l.left().as_secs_f32() / crate::alarms::NOTICE.as_secs_f32();
        ui.p.ring(q.cx(), q.cy(), 15.0, 3.0, share, c.warn, c.track);
        ui.p.icon(super::alarms::glyph(l.act), q, 13.0, c.text);
    }
}
fn urgent(f: &mut Flow, x: Call) {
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

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State, what: Pill) {
    let c = f.c;
    match what {
        Pill::Idle => {
            f.gap(20.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st, &ui.c))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Ring | Pill::Later => {
            if let Some(x) = call(st) {
                urgent(f, x);
            }
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot copied"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                ui.meter(rect(r.x, r.cy() - 3.0, r.w, 6.0), v, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} {}", tr("in"), tr("min")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_keeps_its_own_colour_and_warns_in_red() {
        for dark in [true, false] {
            let c = super::Palette::liquid(dark, super::Color::WHITE, 0.6);
            let own = Some(smooth_core::usage::brand("Claude").dark);
            let of = |v: f32| super::usage(&c, own, v);
            assert_eq!([0.3, 0.7, 0.9].map(|v| Some(of(v).fill)), [own; 3]);
            assert_eq!([0.3, 0.7, 0.9].map(|v| of(v).ink), [c.text, c.text, c.bad]);
            assert_eq!([of(0.7).track, of(1.0).track], [c.track, c.bad.alpha(0.45)]);
            assert_eq!([0.0, 0.8, 0.81, 0.92, 0.93, 1.0].map(|v| super::usage(&c, None, v).fill), [c.accent, c.accent, c.warn, c.warn, c.bad, c.bad]);
            assert_eq!([0.3, 0.7, 0.9].map(|v| super::usage(&c, None, v).ring), [c.dim, c.dim, c.warn]);
        }
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
