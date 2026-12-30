use super::alarms::{call, call_mark, clocks, urgent};
use super::charge::{charge_rings, charges};
use crate::alarms::session_name;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Painter, Shared};
use smooth_compose::Align;
use smooth_core::agents::{Maker, Phase};
use smooth_core::bluetooth::DeviceKind;
use smooth_core::charge::Charge;
use smooth_core::color::{vivid, washed, Color, Palette};
use smooth_core::config::{Ai, AtRest, Bar, Count, DateShows, Desks, Detail, DiskShows, Edge, GpuShows, Island, Marks, Meters, Percentage, Several, Showing, StartButton, Status, Symbol};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::{Sky, Weather};
use smooth_core::i18n::{pair, plural, span, tr};
use smooth_core::stash::StashKind;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Cmd, Track};
use smooth_platform::stats::{Disk, Gpu};
use smooth_platform::tray::Pace;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
pub const START: &str = "start:";
pub const BIN: &str = "shell:RecycleBinFolder";
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
const WORDS_W: f32 = 320.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

pub(super) struct Flow<'u, 'a, 'p> {
    pub(super) ui: Option<&'u mut Ui<'a, 'p>>,
    pub(super) sh: &'u Shared,
    pub(super) c: Palette,
    pub(super) x: f32,
    pub(super) h: f32,
    pub(super) down: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn new<'u>(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, st: &State, ctx: Ctx, i: Island) -> Flow<'u, 'a, 'p> {
        let down = st.cfg.bar.edge.upright() && (i != Island::Pill || !st.pill_lies(ctx.monitor));
        let h = match i {
            Island::Pill if down => PILL_H,
            Island::Pill => pill_height(st, ctx.monitor),
            _ => H,
        };
        Flow { ui, sh, c: st.pal, x: 0.0, h, down }
    }
    fn size(&self) -> (f32, f32) {
        if self.down {
            (self.h, self.x.ceil())
        } else {
            (self.x.ceil(), self.h)
        }
    }
    fn since(&self, from: f32, side: f32) -> Rect {
        if self.down {
            rect(side, from, self.h - 2.0 * side, self.x - from)
        } else {
            rect(from, side, self.x - from, self.h - 2.0 * side)
        }
    }
    pub(super) fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(0.0, self.x, self.h, w) } else { rect(self.x, 0.0, w, self.h) };
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub(super) fn gap(&mut self, w: f32) {
        self.x += w;
    }
    pub(super) fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    pub(super) fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        if self.down {
            let fit = (self.h - 7.0) / self.wide(s, size, weight).max(self.wide(like, size, weight)).max(1.0);
            return self.add((size * 1.2).ceil(), |ui, r| ui.center(s, r, (size * fit.min(1.0) * 4.0).floor().max(32.0) / 4.0, weight, col));
        }
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight)).ceil() + 1.0;
        let sh = self.sh;
        self.add(w, |ui, r| {
            let up = if size < 14.0 { sh.baseline(s, size, weight) - sh.baseline("0", 13.0, 400) } else { 0.0 };
            ui.text(s, r.offset(0.0, -up), size, weight, col)
        });
    }
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.sh.measure(s, size, weight, None).0
    }
    pub(super) fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
    pub(super) fn step(&mut self, w: f32) {
        self.x += if self.down { 2.0 } else { w };
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let mut f = Flow::new(None, sh, st, ctx, i);
    island(&mut f, st, ctx, i);
    f.size()
}
pub fn notice_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(p) = st.notice(ctx.monitor) else { return (0.0, PILL_H) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: height(&p), down: false };
    says(&mut f, st, ctx, p, 0.0);
    f.size()
}
pub fn notice(ui: &mut Ui) {
    let (st, ctx, c, a) = (ui.st, ui.ctx, ui.c, ui.p.area());
    let sh = ui.p.shared();
    let Some(p) = st.notice(ctx.monitor) else { return };
    if let Some((label, act)) = tells(st, &p) {
        let s = ui.spot(a, &label, super::radius(st, &What::Notice, (a.w, a.h)), act);
        s.take = taken(st, &p);
        s.alt = about(st, &p).unwrap_or(Act::None);
    }
    says(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h: a.h, down: false }, st, ctx, p, 0.0);
}
fn taken(st: &State, p: &Pill) -> Option<u64> {
    match p {
        Pill::Shot => st.shot.map(|s| s.id),
        Pill::Toast => offered(st),
        _ => None,
    }
}
fn about(st: &State, p: &Pill) -> Option<Act> {
    let t = st.toast.as_ref().filter(|_| *p == Pill::Toast)?;
    super::note::about(st, &t.note, t.to == To::Flash)
}
pub fn pill_slot(st: &State, sh: &Shared) -> f32 {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H, down: true };
    brief(&mut f, st, st.pill_rest());
    f.x.ceil()
}
pub fn pill_width(st: &State, sh: &Shared, ctx: Ctx) -> f32 {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H, down: false };
    pill(&mut f, st, ctx);
    f.x.ceil()
}
pub fn pill_height(st: &State, monitor: isize) -> f32 {
    height(&st.pill(monitor))
}
fn height(p: &Pill) -> f32 {
    match p {
        Pill::Toast | Pill::Ring | Pill::Call | Pill::Later | Pill::Back => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx) = (ui.st, ui.ctx);
    let (sh, upright) = (ui.p.shared(), st.cfg.bar.edge.upright());
    if let Some(whole) = whole(st, i, ctx.monitor) {
        let a = ui.p.area();
        let now = (i == Island::Pill).then(|| st.pill(ctx.monitor));
        let s = ui.spot(a, &whole.0, super::radius(st, &What::Island(i), (a.w, a.h)), whole.1);
        s.alt = now.as_ref().and_then(|p| about(st, p)).unwrap_or(Act::Open(What::Menu(Menu::Bar(Some(i)))));
        s.detail = detail(st, i, ctx.monitor);
        s.take = now.as_ref().and_then(|p| taken(st, p));
        s.tip = match i {
            Island::Ai => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            Island::ShowDesktop | Island::Spaces | Island::Settings => Some(s.label.clone()),
            i if i.meter() && (upright || st.cfg.bar.meters != Meters::Full) => Some(format!("{} · {}", s.label, s.detail)),
            Island::ScreenTime | Island::Github | Island::Charge if upright => Some([s.label.as_str(), &s.detail].join(" · ").trim_end_matches(" · ").into()),
            Island::Pill if now != Some(Pill::Idle) => None,
            Island::Pill if st.cfg.pill.at_rest == AtRest::Dot => Some(s.label.clone()),
            Island::Pill if upright => Some(s.detail.clone()),
            _ if upright && i != Island::Wallpaper => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow::new(Some(ui), sh, st, ctx, i), st, ctx, i);
}

pub fn meters(st: &State) -> [(u64, String); 5] {
    use super::topic::*;
    [(MEMORY, Island::Memory), (CPU, Island::Cpu), (GPU, Island::Gpu), (DISKS, Island::Disk), (TRAFFIC, Island::Network)].map(|(t, i)| (t, detail(st, i, 0)))
}
pub fn curves(st: &State) -> u64 {
    use super::topic::*;
    match st.cfg.bar.meters {
        _ if st.cfg.bar.edge.upright() => 0,
        Meters::Full if gpu(st).1 == GpuShows::Load => CPU | GPU,
        Meters::Full => CPU,
        _ => 0,
    }
}
const ALL: char = '*';
fn disk(st: &State) -> Option<Disk> {
    let mut all = st.cfg.bar.drives(&st.stats.disks, |d| d.letter).iter().cloned();
    let one = all.next()?;
    Some(all.fold(one, |a, d| Disk { letter: ALL, free: a.free + d.free, total: a.total + d.total, busy: a.busy.max(d.busy), ..a }))
}
fn gpu(st: &State) -> (Option<&Gpu>, GpuShows) {
    let g = st.stats.gpus.first();
    (g, if g.is_some_and(|g| g.celsius.is_none()) && st.cfg.bar.gpu == GpuShows::Temperature { GpuShows::Load } else { st.cfg.bar.gpu })
}
pub fn offered(st: &State) -> Option<u64> {
    let To::File(p) = &st.toast.as_ref()?.to else { return None };
    st.stash.items.iter().find(|i| matches!(&i.kind, StashKind::Files(f) if f[..] == [p.clone()])).map(|i| i.id)
}

fn detail(st: &State, i: Island, monitor: isize) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(part(s.mem_used, s.mem_total)), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => match gpu(st) {
            (None, _) => String::new(),
            (Some(g), GpuShows::Load) => percent(g.load),
            (Some(g), GpuShows::Memory) => format!("{}, {}", percent(part(g.used, g.total)), bytes(g.used)),
            (Some(g), GpuShows::Temperature) => g.celsius.map(|t| temperature(st, t)).unwrap_or_default(),
        },
        Island::Disk => disk(st).map_or(String::new(), |d| {
            let which = if d.letter == ALL { String::new() } else { format!("{}: ", d.letter) };
            which
                + &match st.cfg.bar.disk {
                    DiskShows::Free => tr("{} free").replace("{}", &bytes(d.free)),
                    DiskShows::Activity => tr("{} active").replace("{}", &percent(d.busy)),
                }
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(&st.cfg.bar, s.down), tr("Upload"), speed(&st.cfg.bar, s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st)
                .flat_map(|(p, all)| {
                    let b = p.balance.as_ref().filter(|_| all.is_empty()).map(|b| pair(&p.name, tr("{} left").replace("{}", &b.text())));
                    all.into_iter().map(|w| pair(format!("{} {}", p.name, super::widgets::window_name(&w)), limit(&st.cfg.ai, w.used))).chain(b)
                })
                .collect();
            all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Charge => charges(st.charges.iter().filter_map(Charge::level)),
        Island::Pill if st.pill(monitor) == Pill::Idle => match &st.weather {
            Some(w) if st.cfg.pill.at_rest == AtRest::Weather => format!("{}, {}", degrees(st, w.temp), super::widgets::sky_name(w.sky)),
            _ => resting(st),
        },
        _ => String::new(),
    }
}

fn whole(st: &State, i: Island, monitor: isize) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => tells(st, &st.pill(monitor)),
        Island::Music => Some((song_name(st)?, Act::Toggle(What::Widget(i)))),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("Graphics card"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Alarms => w("Alarms"),
        Island::Shutdown => w("Shut down timer"),
        Island::Charge => w("Device charge"),
        Island::Spaces => w("Spaces"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Settings => Some((super::settings::island_name(i).into(), Act::Toggle(What::Settings(Page::General)))),
        Island::Stopwatch | Island::Calculator | Island::Notes | Island::Habits | Island::Subscriptions | Island::Mail | Island::Share => {
            Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i))))
        }
        Island::Status | Island::Apps | Island::Tray | Island::Mutes | Island::Desktops => None,
    }
}

fn song_name(st: &State) -> Option<String> {
    st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))
}
fn tells(st: &State, p: &Pill) -> Option<(String, Act)> {
    Some(match p {
        Pill::Toast => super::note::whole(st.toast.as_ref()?),
        Pill::Agents => match st.busy_agents()[..] {
            [a] => (pair(&a.title, doing(a.phase)), Act::Agent(a.id.clone())),
            [a, ..] if a.by != Maker::T3 => (a.by.name().into(), Act::Agent(a.id.clone())),
            _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
        },
        Pill::Ring => (tr("Alarm").into(), Act::Open(What::Widget(Island::Alarms))),
        Pill::Call => match st.share.ask().filter(|_| st.phone.call.is_none()) {
            Some(o) => (pair(&o.from.name, super::share::wants(o)), Act::Open(What::Widget(Island::Share))),
            None => (tr("Calls on the phone").into(), Act::None),
        },
        Pill::Talk => (format!("{}, {}", st.app_name(&st.talker(&st.talk.as_ref()?.app)), tr("In a call")), Act::Toggle(What::Home)),
        Pill::Later => (session_name(st.later_act).into(), Act::Open(What::Widget(Island::Shutdown))),
        Pill::Back => (tr("Open your apps again?").into(), Act::Open(What::Settings(Page::Spaces))),
        Pill::Hint => (st.hint.as_ref().map(|h| format!("{} {}", h.what, h.how).trim().into())?, Act::Toggle(What::Home)),
        Pill::Shot => (tr("Screenshot copied").into(), Act::Open(What::Shot)),
        Pill::Code => (pair(tr("Copy"), &st.code.as_ref()?.digits), Act::CopyCode),
        Pill::Media => (song_name(st)?, Act::Toggle(What::Home)),
        _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
    })
}

fn on_bar(st: &State) -> impl Iterator<Item = (&Plan, Vec<Window>)> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 == Showing::Bar).map(|(p, _)| (p, p.shown(&st.cfg.ai, utc(st))))
}
fn limit_rings(ui: &Ui, r: Rect, all: &[(Option<Color>, Window)], radius: f32, width: f32, quiet: bool) {
    for (i, (own, w)) in all.iter().enumerate() {
        let v = w.used / 100.0;
        let u = usage(&ui.c, *own, v);
        ui.p.ring(r.cx(), r.cy(), radius - (width + 1.4) * i as f32, width, ui.st.cfg.ai.shown(v), if quiet { u.ring } else { u.fill }, u.track);
    }
}

pub fn part(used: u64, total: u64) -> f32 {
    used as f32 / total.max(1) as f32
}
pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
const CALL_TIME: &str = "0:00:00";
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
pub fn words(ai: &Ai) -> &'static str {
    if ai.count == Count::Left {
        tr("{} left")
    } else {
        tr("{} used")
    }
}
pub fn limit(ai: &Ai, used: f32) -> String {
    words(ai).replace("{}", &percent(ai.shown(used / 100.0)))
}
pub fn speed(bar: &Bar, v: f64) -> String {
    if !bar.bits {
        return format!("{}{}", bytes(v as u64), tr("/s"));
    }
    let (v, unit) = match v * 8.0 {
        v if v >= 1e9 => (v / 1e9, tr("Gbps")),
        v if v >= 1e6 => (v / 1e6, tr("Mbps")),
        v => (v / 1e3, tr("Kbps")),
    };
    let v = if v >= 100.0 || unit == tr("Kbps") { format!("{v:.0}") } else { tenths(v) };
    format!("{v} {unit}")
}
fn wide_speed(bar: &Bar) -> String {
    speed(bar, if bar.bits { 11.1e6 } else { 93.1e6 })
}

pub(super) const GAUGE: f32 = 24.0;
pub(super) const GAUGE_GAP: f32 = 7.0;
const CARD: char = '\0';
fn sign(ui: &Ui, glyph: char, r: Rect, size: f32, col: Color) {
    if glyph != CARD {
        return ui.p.icon(glyph, r, size, col);
    }
    let k = size / 15.0;
    let (w, line) = (1.2 * k.max(0.8), |x, y, w, h| rect(r.cx() + x * k, r.cy() + y * k, w * k, h * k));
    ui.p.stroke(line(-7.5, -5.0, 15.0, 9.5), 1.8 * k, w, col);
    for x in [-5.7, 0.7] {
        ui.p.stroke(line(x, -2.8, 5.0, 5.0), 2.5 * k, w, col);
    }
    ui.p.fill(line(-5.0, 5.3, 6.5, 1.6), 0.5 * k, col);
}
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let fill = load_color(&f.c, v);
    ringed(f, v, fill, glyph);
}
pub(super) fn ringed(f: &mut Flow, v: f32, fill: Color, glyph: char) {
    let c = f.c;
    f.add(GAUGE, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, fill, c.track);
        sign(ui, glyph, r, 10.0, c.dim);
    });
}
pub fn curve(ui: &Ui, r: Rect, loads: &std::collections::VecDeque<f32>, n: usize, width: f32) {
    let last = loads.back().copied().unwrap_or(0.0);
    let all: Vec<f32> = std::iter::repeat_n(0.0, n.saturating_sub(loads.len())).chain(loads.iter().skip(loads.len().saturating_sub(n)).copied()).collect();
    ui.p.chart(r, &all, width, load_color(&ui.c, last), true);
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
fn outside(f: &mut Flow, w: &Weather, size: f32) {
    let c = f.c;
    let long = if f.down { (size * 1.2).ceil() } else { f.wide(sky_glyph(w.sky, w.day), size, 400).ceil() + 1.0 };
    f.add(long, |ui, r| sky(ui.p, &c, w.sky, w.day, r, size, Align::Center));
}
fn in_units(st: &State, t: f32) -> (i32, &'static str) {
    let (t, unit) = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { (t * 1.8 + 32.0, "°F") } else { (t, "°C") };
    (t.round() as i32, unit)
}
pub fn degrees(st: &State, t: f32) -> String {
    format!("{}°", in_units(st, t).0)
}
pub fn temperature(st: &State, t: f32) -> String {
    let (t, unit) = in_units(st, t);
    format!("{t} {unit}")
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
    } else if b.saver {
        g::SAVER[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub fn battery_color(b: &smooth_platform::power::Battery, c: &Palette, rest: Color) -> Color {
    if b.percent <= 10 && !b.plugged {
        c.bad
    } else if b.saver {
        c.warn
    } else if b.charging {
        c.good
    } else {
        rest
    }
}

pub fn device_glyph(k: DeviceKind) -> char {
    match k {
        DeviceKind::Other => g::BLUETOOTH,
        DeviceKind::Headphones => g::HEADPHONES,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Keyboard => g::KEYBOARD,
        DeviceKind::Mouse => g::MOUSE,
        DeviceKind::Gamepad => g::GAMEPAD,
        DeviceKind::Phone => g::PHONE,
    }
}
pub fn device_color(percent: u8, c: &Palette) -> Color {
    match percent {
        0..=10 => c.bad,
        11..=Status::LOW => c.warn,
        _ => c.dim,
    }
}

fn symbols(st: &State) -> Vec<Symbol> {
    let all = [
        (Symbol::Microphone, !st.in_use.microphone.is_empty()),
        (Symbol::Camera, !st.in_use.camera.is_empty()),
        (Symbol::Network, true),
        (Symbol::Sound, true),
        (Symbol::Battery, st.battery.is_some()),
    ];
    all.into_iter().filter(|(s, there)| *there && st.cfg.status.shows(*s)).map(|(s, _)| s).collect()
}
pub fn opens_quick(st: &State) -> bool {
    symbols(st).iter().any(|s| !matches!(s, Symbol::Microphone | Symbol::Camera))
}
pub fn status(st: &State) -> Vec<String> {
    let words = |s: &Symbol| match s {
        Symbol::Microphone => Some(tr("{} is listening").replace("{}", &st.app_name(st.in_use.microphone.first()?))),
        Symbol::Camera => Some(pair(tr("Camera in use"), st.app_name(st.in_use.camera.first()?))),
        Symbol::Network if st.net.flight => Some([tr("Airplane mode"), &st.net.name].join(" ").trim_end().to_string()),
        Symbol::Network if st.net.name.is_empty() => Some(tr("Not connected").to_string()),
        Symbol::Network => Some(st.net.name.clone()),
        Symbol::Sound if st.sound.muted => Some(tr("Muted").to_string()),
        Symbol::Sound => Some(format!("{} {}", tr("Volume"), percent(st.sound.volume))),
        Symbol::Battery => st.battery.as_ref().map(|b| format!("{}, {}", smooth_core::i18n::percent(b.percent), super::quick::battery(b))),
        _ => None,
    };
    symbols(st).iter().filter_map(words).collect()
}

fn pinned_tray(st: &State, ctx: Ctx) -> (Vec<usize>, usize) {
    let (pins, slots) = (st.tray_pins(), ((st.cfg.bar.edge.turn((ctx.w, ctx.h)).0 * 0.18 / 32.0) as usize).max(2));
    let visible = if pins.len() > slots && !st.cfg.bar.tray_arrow { slots - 1 } else { pins.len().min(slots) };
    (pins, visible)
}
pub fn other_tray(st: &State, ctx: Ctx) -> Vec<usize> {
    let (pins, visible) = pinned_tray(st, ctx);
    let mut all = if st.cfg.bar.tray_arrow { st.tray_icons() } else { vec![] };
    all.retain(|i| !pins[..visible].contains(i));
    all
}

fn cell(slot: Rect, edge: Edge, long: f32, deep: f32) -> Rect {
    let (w, h) = edge.turn((long, deep));
    slot.center(w, h)
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let ((pins, visible), arrow) = (pinned_tray(st, ctx), st.cfg.bar.tray_arrow);
    let others = !other_tray(st, ctx).is_empty();
    if pins.is_empty() && !others {
        return;
    }
    let edge = st.cfg.bar.edge;
    f.gap(5.0);
    if others {
        f.add(28.0, |ui, r| {
            let q = cell(r, edge, 28.0, 32.0);
            let way = match edge {
                Edge::Bottom => g::UP,
                Edge::Top => g::DOWN,
                Edge::Left => g::RIGHT,
                Edge::Right => g::LEFT,
            };
            ui.p.icon(way, q, 11.0, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Widget(Island::Tray))).alt = Act::Open(What::Quick(Quick::Tray));
        });
    }
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() && !arrow {
        f.add(36.0, |ui, r| {
            let q = cell(r, edge, 36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn mutes(f: &mut Flow, st: &State) {
    let c = f.c;
    let mic = st.sound.deaf.map(|off| (g::MIC, off, if off { tr("Unmute the microphone in Windows") } else { tr("Mute the microphone in Windows") }, Act::Deafen(!off)));
    let off = st.sound.muted;
    let sound = (g::HEADPHONES, off, if off { tr("Unmute the sound") } else { tr("Mute the sound") }, Act::Mute);
    f.gap(5.0);
    for (k, (glyph, off, label, act)) in mic.into_iter().chain([sound]).enumerate() {
        f.gap(if k > 0 { 6.0 } else { 0.0 });
        f.add(30.0, |ui, r| {
            let r = r.center(30.0, 30.0);
            let ink = if off { c.bad } else { c.text };
            ui.plate(r, 15.0, if off { c.bad.alpha(0.2) } else { c.track });
            ui.p.icon(glyph, r, 15.0, ink);
            if off {
                let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                ui.p.trace(&[(x - 7.5, y - 7.5), (x + 7.5, y + 7.5)], false, 1.6, ink);
            }
            let s = ui.spot(r, label, 15.0, act);
            s.tip = Some(label.into());
            s.alt = Act::Open(What::Menu(Menu::Bar(Some(Island::Mutes))));
        });
    }
    f.gap(5.0);
}

const KEY: f32 = 30.0;
const COVER: f32 = 48.0;

fn cover(f: &mut Flow, st: &State, t: &Track) {
    f.gap(8.0);
    f.add(30.0, |ui, r| {
        let r = r.center(30.0, 30.0);
        match &st.cover {
            Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
            None => ui.picture(&IconRef::App(t.app.clone()), r),
        }
    });
}
fn passed(ui: &Ui, st: &State, t: &Track, line: Rect) {
    ui.p.fill(line, 1.0, ui.c.track);
    ui.p.fill(rect(line.x, line.y, (line.w * (t.now() / t.duration) as f32).max(2.0), line.h), 1.0, music_color(st, &ui.c));
}
fn title(ui: &mut Ui, st: &State, t: &Track, r: Rect) {
    let (c, top) = (ui.c, ((r.h - 34.0) / 2.0).floor());
    let full = ui.p.measure(&t.title, 13.0, 600);
    let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, top, r.w, 18.0), Some(rect(r.x, top + 17.0, r.w, 16.0))) };
    let style = Ui::style(13.0, 600, c.text, Align::Left);
    if full > r.w && st.cfg.look.marquee && st.moves() && !st.saving() {
        ui.out.marquee = Some((title, t.title.clone(), style));
    } else {
        ui.p.text(&t.title, title, style);
    }
    if let Some(a) = artist {
        ui.text(&t.artist, a, 11.5, 400, c.dim);
    }
}
fn song(f: &mut Flow, st: &State, keys: Option<f32>) {
    let c = f.c;
    let Some(t) = &st.track else { return };
    cover(f, st, t);
    f.gap(10.0);
    let Some(width) = keys else {
        let w = f.wide(&t.title, 13.0, 600).max(f.wide(&t.artist, 11.5, 400)).ceil() + 2.0;
        f.add(w.clamp(60.0, 210.0), |ui, r| title(ui, st, t, r));
        f.gap(14.0);
        let (wide, bars) = super::player::looks(st.cfg.home.player).wave;
        f.add(wide, |ui, r| ui.out.wave = Some((r.center(wide, 20.0), music_color(st, &ui.c), bars)));
        return f.gap(16.0);
    };
    let room = width - COVER;
    let left = room - 3.0 * KEY - 14.0;
    let step = if left >= 84.0 {
        f.add(left, |ui, r| title(ui, st, t, r));
        f.gap(6.0);
        KEY
    } else {
        let step = ((room - 8.0) / 3.0).clamp(KEY, KEY + 10.0);
        f.gap(((room - 8.0 - 3.0 * step) / 2.0).max(0.0));
        step
    };
    let play = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    for (can, glyph, label, cmd) in [(t.can_prev, g::PREV, tr("Previous"), Cmd::Prev), (true, play.0, play.1, Cmd::Toggle), (t.can_next, g::NEXT, tr("Next"), Cmd::Next)] {
        f.add(step, |ui, r| {
            let r = r.center(30.0, 30.0);
            if can {
                ui.icon_button(r, glyph, label, Act::Media(cmd));
            } else {
                ui.p.icon(glyph, r, 15.0, c.faint);
                ui.spot(r, label, 0.0, Act::None).glow = None;
            }
        });
    }
    f.x = width;
}
fn short_song(f: &mut Flow, st: &State, progress: bool) {
    let Some(t) = &st.track else { return };
    cover(f, st, t);
    if progress && t.duration > 0.0 {
        f.gap(5.0);
        f.add(2.0, |ui, r| passed(ui, st, t, r.center(26.0, 2.0)));
    }
    f.gap(6.0);
    let (wide, bars) = super::player::SMALL_WAVE;
    f.add(18.0, |ui, r| ui.out.wave = Some((r.center(wide, 18.0), music_color(st, &ui.c), bars)));
    f.gap(9.0);
}
pub fn desk_name(st: &State, n: usize) -> String {
    match st.desks.all.get(n).map_or("", |d| &d.name) {
        "" => tr("Desktop {}").replace("{}", &(n + 1).to_string()),
        name => format!("{} · {name}", n + 1),
    }
}
fn desks(f: &mut Flow, st: &State) {
    let (c, edge) = (f.c, st.cfg.bar.edge);
    f.gap(8.0);
    for (n, d) in st.desks.all.iter().enumerate() {
        let on = n == st.desks.shown;
        let w = if st.cfg.bar.desktops == Desks::Numbers || on { 26.0 } else { 18.0 };
        f.add(w, |ui, r| {
            let name = desk_name(st, n);
            let s = ui.spot(cell(r, edge, w, 30.0), &name, 10.0, Act::Desk(n));
            s.alt = Act::Open(What::Menu(Menu::Desktops));
            s.role = Role::Radio(on);
            s.tip = Some(name);
            if st.cfg.bar.desktops == Desks::Dots {
                let (w, col) = if on { (20.0, c.accent) } else { (7.0, c.faint) };
                return ui.out.sprites.push(Sprite { key: format!("desk:{}", d.id), r: cell(r, edge, w, 7.0), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
            if on {
                ui.p.fill(r.center(22.0, 22.0), 11.0, c.accent);
            }
            ui.center(&(n + 1).to_string(), r, 12.0, 600, if on { c.on_accent } else { c.dim });
        });
    }
    f.gap(8.0);
}

fn short(f: &mut Flow, form: Meters, glyph: char, v: f32, says: &str, like: &str) {
    let c = f.c;
    if form == Meters::Number {
        let w = f.wide(says, 13.0, 600).max(f.wide(like, 13.0, 600)).ceil() + 1.0;
        return f.add(w, |ui, r| ui.center(says, r, 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text }));
    }
    gauge(f, v, glyph);
    f.step(6.0);
    f.sized(says, like, 13.0, 600, c.text);
}
fn filled(f: &mut Flow, form: Meters, glyph: char, used: u64, total: u64) {
    let (c, v) = (f.c, part(used, total));
    if form != Meters::Full {
        return short(f, form, glyph, v, &percent(v), &percent(1.0));
    }
    gauge(f, v, glyph);
    f.gap(8.0);
    f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
    f.gap(6.0);
    const GB: u64 = 1 << 30;
    f.sized(&bytes(used), &bytes(total / GB * GB + GB * 4 / 5), 12.5, 400, c.dim);
}
fn busy(f: &mut Flow, form: Meters, glyph: char, load: Option<f32>, lately: &std::collections::VecDeque<f32>) {
    let (c, says) = (f.c, load.map_or("–".into(), percent));
    if form != Meters::Full {
        return short(f, form, glyph, load.unwrap_or(0.0), &says, &percent(1.0));
    }
    f.add(17.0, |ui, r| sign(ui, glyph, r, 15.0, c.dim));
    f.gap(7.0);
    f.sized(&says, &percent(1.0), 13.0, 600, c.text);
    f.gap(8.0);
    f.add(52.0, |ui, r| curve(ui, rect(r.x, 11.0, r.w, r.h - 22.0), lately, 30, 1.6));
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill if f.down => return brief(f, st, st.pill(ctx.monitor)),
        Island::Pill => return pill(f, st, ctx),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Charge => return charge_rings(f, st),
        Island::Mutes => return mutes(f, st),
        Island::Music if f.down => return short_song(f, st, false),
        Island::Music => return song(f, st, None),
        Island::Desktops => return desks(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Spaces => return f.add(H, |ui, r| ui.p.icon(g::WINDOW, r, 17.0, c.text)),
        Island::Settings => return f.add(H, |ui, r| ui.p.icon(g::SETTINGS, r, 17.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, tip: Option<String>, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                let side = if f.down { 7.0 } else { 9.0 };
                f.gap(side);
                draw(f);
                f.gap(side);
                let r = f.since(from, 4.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar(Some(Island::Status))));
                    s.detail = detail;
                    s.tip = tip;
                }
            };
            if let Some(w) = st.weather.as_ref().filter(|_| st.cfg.status.shows(Symbol::Weather)) {
                chunk(f, tr("Weather"), degrees(st, w.temp), None, Act::Toggle(What::Weather), &mut |f| {
                    outside(f, w, 14.0);
                    f.step(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if let Some(l) = st.keyboard.layout() {
                chunk(f, tr("Keyboard language"), l.name.clone(), Some(l.name.clone()), Act::Open(What::Menu(Menu::Keyboard)), &mut |f| {
                    let widest = st.keyboard.layouts.iter().map(|l| l.short.as_str()).max_by(|a, b| f.wide(a, 12.5, 600).total_cmp(&f.wide(b, 12.5, 600)));
                    f.sized(st.keyboard.sign.unwrap_or(&l.short), widest.unwrap_or(""), 12.5, 600, c.dim);
                });
            }
            let shown = symbols(st);
            if !shown.is_empty() {
                let words = status(st);
                chunk(f, tr("Quick settings"), words.join(", "), Some(words.join(" · ")), Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                    for (n, s) in shown.iter().enumerate() {
                        if n > 0 {
                            f.gap(if matches!(shown[n - 1], Symbol::Microphone | Symbol::Camera) { 7.0 } else { 8.0 });
                        }
                        match (s, &st.battery) {
                            (Symbol::Microphone, _) => f.icon(g::MIC, 13.0, c.warn),
                            (Symbol::Camera, _) => f.icon(g::CAMERA, 13.0, c.good),
                            (Symbol::Network, _) if st.net.flight => f.icon(g::AIRPLANE, 15.0, c.text),
                            (Symbol::Network, _) => f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim }),
                            (Symbol::Sound, _) => f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text }),
                            (Symbol::Battery, Some(b)) => {
                                f.icon(battery_glyph(b), 17.0, battery_color(b, &c, c.text));
                                let low = b.percent <= Status::LOW && !b.plugged;
                                let number = match st.cfg.status.battery_percent {
                                    Percentage::Always => true,
                                    Percentage::Low => low,
                                    Percentage::Never => false,
                                };
                                if number {
                                    f.step(3.0);
                                    f.sized(&smooth_core::i18n::percent(b.percent), &percent(1.0), if f.down { 11.0 } else { 12.5 }, 400, c.dim);
                                }
                            }
                            _ => {}
                        }
                    }
                });
            }
            let date = st.bar_date(if f.down && st.cfg.status.date != DateShows::Off { DateShows::Day } else { st.cfg.status.date });
            let clock = st.cfg.status.shows(Symbol::Clock) || date.is_empty() && f.x == 6.0;
            if !clock && date.is_empty() {
                f.gap(6.0);
                return;
            }
            let long = st.long_date(day) + &st.second(day).map_or(String::new(), |d| format!(" · {}", d.full));
            let (name, opens) = if st.cfg.status.calendar { ("Calendar", What::Calendar) } else { ("Home", What::Home) };
            chunk(f, tr(name), format!("{long}, {}", st.clock(minutes(st.now))), Some(smooth_core::i18n::capital(&long)), Act::Toggle(opens), &mut |f| {
                let (time, like) = (st.bar_clock(st.now), st.bar_clock(20 * 3600));
                if f.down {
                    return lines(f, if clock { &time } else { "" }, &date);
                }
                if !clock {
                    return f.text(&date, 13.0, 400, c.dim);
                }
                if st.cfg.status.two_lines && !date.is_empty() {
                    let w = f.wide(&date, 11.0, 400).max(f.wide(&time, 12.5, 600)).max(f.wide(&like, 12.5, 600)).ceil() + 1.0;
                    return f.add(w, |ui, r| {
                        ui.center(&time, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.5, 600, c.text);
                        ui.center(&date, rect(r.x, r.cy() + 1.0, r.w, 14.0), 11.0, 400, c.dim);
                    });
                }
                if !date.is_empty() {
                    f.text(&date, 13.0, 400, c.dim);
                    f.gap(7.0);
                }
                f.sized(&time, &like, 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        Island::Alarms | Island::Shutdown | Island::Stopwatch | Island::Calculator | Island::Notes | Island::Habits | Island::Subscriptions | Island::Mail | Island::Share => return clocks(f, st, i),
        _ => {}
    }
    let form = match i.meter() {
        true if f.down => Meters::Compact,
        true => st.cfg.bar.meters,
        false => Meters::Full,
    };
    let (before, after) = match form {
        _ if f.down => (8.0, 9.0),
        Meters::Full => (10.0, 14.0),
        Meters::Compact if i != Island::Network => (8.0, 11.0),
        _ => (12.0, 12.0),
    };
    f.gap(before);
    match i {
        Island::Memory => filled(f, form, g::MEMORY, st.stats.mem_used, st.stats.mem_total),
        Island::Cpu => busy(f, form, g::CPU, Some(st.stats.cpu), &st.cpu),
        Island::Gpu => match gpu(st) {
            (Some(g), GpuShows::Memory) => filled(f, form, CARD, g.used, g.total),
            (Some(Gpu { celsius: Some(t), .. }), GpuShows::Temperature) => {
                if form != Meters::Number {
                    f.gap(12.0 - before);
                    f.add(17.0, |ui, r| sign(ui, CARD, r, 15.0, c.dim));
                    f.step(7.0);
                }
                f.sized(&temperature(st, *t), &temperature(st, 88.0), 13.0, 600, c.text);
            }
            (g, _) => busy(f, form, CARD, g.map(|g| g.load), st.gpu.of(g.map_or(0, |g| g.id))),
        },
        Island::Disk => {
            let d = disk(st).unwrap_or_default();
            let v = if d.total > 0 { 1.0 - part(d.free, d.total) } else { 0.0 };
            match st.cfg.bar.disk {
                DiskShows::Free if form != Meters::Full => short(f, form, g::DISK, v, &bytes(d.free), ""),
                DiskShows::Activity if form != Meters::Full => short(f, form, g::DISK, d.busy, &percent(d.busy), &percent(1.0)),
                DiskShows::Free => {
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), &percent(1.0), 13.0, 600, c.text);
                }
            }
        }
        Island::Network if f.down => {
            for (way, v) in [('↑', st.stats.up), ('↓', st.stats.down)] {
                let says = speed(&st.cfg.bar, v);
                let (n, unit) = says.rsplit_once(' ').unwrap_or((&says, ""));
                let w = f.wide(n, 12.0, 600).ceil() + 1.0;
                f.gap(if way == '↓' { 4.0 } else { 1.0 });
                f.add(14.0, |ui, r| {
                    let mut l = r.center(w + 9.0, r.h);
                    ui.text(&way.to_string(), l.cut_left(9.0), 11.0, 600, c.accent);
                    ui.text(n, l, 12.0, 600, c.text);
                });
                f.text(unit, 10.0, 400, c.dim);
            }
        }
        Island::Network if form != Meters::Full => {
            let lines = [('↑', st.stats.up, -14.5), ('↓', st.stats.down, 0.5)].map(|(way, v, y)| (way.to_string(), speed(&st.cfg.bar, v), y));
            let w = lines.iter().map(|l| f.wide(&l.1, 11.5, 400)).fold(f.wide(&wide_speed(&st.cfg.bar), 11.5, 400), f32::max).ceil() + 1.0;
            f.add(13.0 + w, |ui, r| {
                for (way, v, y) in &lines {
                    let l = rect(r.x, r.cy() + y, r.w, 14.0);
                    ui.text(way, l, 11.5, 600, c.accent);
                    ui.text(v, rect(l.x + 13.0, l.y, w, l.h), 11.5, 400, c.text);
                }
            });
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.written());
                f.gap(4.0);
                f.sized(&speed(&st.cfg.bar, v), &wide_speed(&st.cfg.bar), 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            let quiet = matches!(cfg.detail, Detail::Rings | Detail::Apart);
            let marks = matches!(cfg.detail, Detail::Apart | Detail::Marks);
            let (size, width, mark) = match (marks, cfg.both) {
                (true, true) => (29.0, 2.2, 11.0),
                (true, false) => (26.0, 2.3, 13.0),
                (false, both) if quiet || both => (23.5, 2.3, 0.0),
                _ => (20.0, 3.0, 0.0),
            };
            let mut all: Vec<_> =
                on_bar(st).filter(|(p, w)| !w.is_empty() || p.balance.is_some()).map(|(p, w)| (Some(p), w.into_iter().map(|w| (own_color(st, &c, p), w)).collect::<Vec<_>>())).collect();
            if cfg.detail == Detail::Rings && !cfg.both {
                let first: Vec<_> = all.iter().filter_map(|x| x.1.first().cloned()).take(3).collect();
                all.retain(|x| x.1.is_empty());
                if !first.is_empty() {
                    all.insert(0, (None, first));
                }
            }
            if all.is_empty() {
                f.x = (f.h - GAUGE) / 2.0;
                f.add(GAUGE, |ui, r| ui.p.ring(r.cx(), r.cy(), 10.6, 2.3, 0.0, c.dim, c.track));
                f.x += (f.h - GAUGE) / 2.0;
                return;
            }
            let edge = (f.h - size) / 2.0;
            for (i, (p, windows)) in all.iter().enumerate() {
                let ringed = !windows.is_empty();
                match i {
                    0 if quiet && ringed => f.x = edge,
                    0 => f.gap(if f.down { 3.0 } else { 0.0 }),
                    _ => f.gap(if quiet && ringed { 8.0 } else { 12.0 }),
                }
                let mark = if ringed { mark } else { 16.0 };
                if ringed || marks {
                    f.add(if ringed { size } else { mark }, |ui, r| {
                        limit_rings(ui, r, windows, (size - width) / 2.0, width, quiet);
                        if let Some(p) = p.filter(|_| marks) {
                            super::marks::draw(ui.p, &p.maker, r.center(mark, mark), c.text);
                        }
                    });
                }
                let Some(p) = p.filter(|_| !(quiet && ringed)) else { continue };
                f.step(if ringed || marks { 7.0 } else { 0.0 });
                if cfg.detail == Detail::Names && !f.down {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                for (i, (own, w)) in windows.iter().enumerate() {
                    f.step(if i > 0 { 6.0 } else { 0.0 });
                    let v = w.used / 100.0;
                    let ink = usage(&c, *own, v).ink;
                    f.sized(&percent(cfg.shown(v)), "", 13.0, 600, if i > 0 && ink == c.text { c.dim } else { ink });
                }
                if let Some(b) = p.balance.as_ref().filter(|_| !ringed) {
                    f.text(&b.text(), 13.0, 600, if b.amount > 0.0 { c.text } else { c.bad });
                }
            }
            if quiet && all.last().is_some_and(|x| !x.1.is_empty()) {
                f.x += edge;
                return;
            }
        }
        Island::Github if f.down => {
            let (today, week) = week(st, day);
            f.gap(3.0);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(2.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(4.0);
            f.add(10.0, |ui, r| {
                for (i, level) in week.into_iter().enumerate() {
                    ui.p.fill(rect(r.cx() - 16.5 + 5.0 * i as f32, r.y, 3.0, r.h), 1.5, level_color(&c, level));
                }
            });
            f.gap(4.0);
        }
        Island::Github => {
            let (today, week) = week(st, day);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for (i, level) in week.into_iter().enumerate() {
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i < 6 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime if f.down => {
            for (id, _) in st.screen.top(day, 1) {
                f.add(24.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(2.0);
            }
            for part in span(st.screen.total(day)).split(' ') {
                f.text(part, 12.5, 600, c.text);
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
            let down = f.down;
            f.add(if down { 30.0 } else { 74.0 }, |ui, r| {
                let r = if down { r.inset(5.0, 0.0) } else { r.inset(0.0, 5.0) };
                match st.desktops.get(&ctx.monitor) {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(after);
}

fn week(st: &State, day: Date) -> (u32, [u8; 7]) {
    let on = |d: Date| st.github.iter().find(|x| x.0 == d);
    (on(day).map_or(0, |d| d.2), std::array::from_fn(|i| on(day.add(i as i64 - 6)).map_or(0, |d| d.1)))
}

pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn place(r: Rect, icon: f32, edge: Edge) -> Rect {
    let (x, y) = edge.inward(1.0);
    rect(r.cx() - icon / 2.0 + x, r.cy() - icon / 2.0 + y, icon, icon)
}
fn mark(r: Rect, edge: Edge, from: f32, len: f32) -> Rect {
    match edge {
        Edge::Bottom => rect(from, r.bottom() - 6.0, len, 3.4),
        Edge::Top => rect(from, r.y + 2.6, len, 3.4),
        Edge::Left => rect(r.x + 2.6, from, 3.4, len),
        Edge::Right => rect(r.right() - 6.0, from, 3.4, len),
    }
}

pub struct AppButton {
    pub name: String,
    pub act: Act,
    pub menu: Act,
    key: String,
}
pub fn button(st: &State, t: &smooth_core::tasks::Task) -> AppButton {
    let id = t.id.clone();
    match st.one(t) {
        Some(w) => AppButton { name: w.title.clone(), act: Act::One(id.clone(), w.hwnd), key: st.icon_of(&id, w.hwnd), menu: Act::Open(What::Menu(Menu::One(id, w.hwnd))) },
        None => AppButton { name: st.app_name(&id), act: Act::App(id.clone()), key: id.clone(), menu: Act::Open(What::Menu(Menu::App(id))) },
    }
}

pub fn titles(st: &State, ctx: Ctx) -> (f32, f32) {
    if !st.cfg.bar.titles || st.cfg.bar.several != Several::Apart || st.cfg.bar.edge.upright() {
        return (0.0, 0.0);
    }
    let all = st.tasks_on(ctx.monitor);
    let n = all.iter().filter(|t| !t.windows.is_empty()).count() as f32;
    let each = ((ctx.w * 0.42 - all.len() as f32 * SLOT) / n.max(1.0)).min(130.0).floor();
    if each < 44.0 {
        (0.0, 0.0)
    } else {
        (each, each * n)
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, edge) = (f.c, st.cfg.bar.edge);
    let icon = st.cfg.bar.icon_size;
    let title = titles(st, ctx).0;
    f.gap(5.0);
    let tasks = st.tasks_on(ctx.monitor);
    let start = st.cfg.bar.start_button;
    if start != StartButton::Hidden || !st.cfg.general.win_key || tasks.is_empty() {
        f.add(SLOT, |ui, r| {
            let a = cell(r, edge, 36.0, 32.0);
            let draw = match start {
                StartButton::Squares => Drawn::Squares,
                StartButton::Picture => st.cfg.bar.icons.get(START).and_then(|p| st.icon(p)).map_or(Drawn::Mark, |b| Drawn::Icon(b, 1.0)),
                _ => Drawn::Mark,
            };
            ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw, badge: None, magnify: true });
            let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
            s.alt = Act::Open(What::Menu(Menu::System));
            s.pic = Some(START.into());
        });
    }
    let n = tasks.len().min(ctx.apps);
    for (i, t) in tasks[..n].iter().enumerate() {
        let title = if t.windows.is_empty() { 0.0 } else { title };
        f.add(SLOT + title, |ui, all| {
            let r = rect(all.x, all.y, all.w - title, all.h);
            let AppButton { name, act, menu, key } = button(st, t);
            let on = t.windows.contains(&st.active);
            let recent = |t: &smooth_core::tasks::Task| t.windows.is_empty() && !t.pinned;
            if recent(t) && (i == 0 || !recent(&tasks[i - 1])) {
                let line = if edge.upright() { rect(all.cx() - 9.0, all.y - 0.5, 18.0, 1.0) } else { rect(all.x - 0.5, all.cy() - 9.0, 1.0, 18.0) };
                ui.p.fill(line, 0.5, c.track);
            }
            if title > 0.0 {
                ui.text(&name, rect(r.right() - 2.0, r.y, title - 6.0, r.h), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            }
            let alert = st.alert(t);
            let open = if t.windows.is_empty() || key != t.id { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(cell(all, edge, SLOT + title - 4.0, 34.0), &format!("{name}{open}"), 11.0, act);
            s.alt = menu;
            let progress = st.progress(t);
            let far = progress.map(|p| smooth_core::i18n::percent(p.percent));
            s.tip = st.cfg.bar.labels.then(|| far.as_ref().map_or(name.clone(), |p| format!("{name} · {p}")));
            s.drag = Some(key.clone());
            s.pic = s.drag.clone();
            let badge = st.badge(t);
            s.detail = match (far, &badge) {
                (Some(p), _) => p,
                (_, Some(Badge::Number(n))) => n.clone(),
                _ if alert => tr("Wants your attention").into(),
                _ => String::new(),
            };
            let icon = place(r, icon, edge);
            let draw = match st.app_icon(&t.id) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: key.clone(), r: icon, draw, badge, magnify: true });
            if alert {
                ui.p.fill(cell(r, edge, 36.0, 34.0), 11.0, c.warn.alpha(0.22));
            }
            if let Some(p) = progress {
                let col = match p.pace {
                    Pace::Going => c.accent,
                    Pace::Paused => c.warn,
                    Pace::Failed => c.bad,
                };
                let mut line = |key: String, w, col| {
                    let from = if edge.upright() { icon.bottom() - w } else { icon.x };
                    ui.out.sprites.push(Sprite { key, r: mark(r, edge, from, w), draw: Drawn::Dot(col), badge: None, magnify: false })
                };
                line(format!("dot:{key}"), (icon.w * p.percent as f32 / 100.0).max(4.0), col);
                line(format!("line:{key}"), icon.w, c.faint.alpha(c.faint.a * 0.6));
            } else if !t.windows.is_empty() && (alert || st.cfg.bar.marks != Marks::None) {
                let lines = st.cfg.bar.marks == Marks::Lines;
                let w = match t.windows.len() {
                    _ if lines => icon.w * if on || alert { 1.0 } else { 0.6 },
                    _ if on || alert => 16.0,
                    1 => 4.0,
                    _ => 9.0,
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{key}"), r: mark(r, edge, edge.turn(r.center_point()).0 - w / 2.0, w), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t) || st.badge(t).is_some());
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(cell(r, edge, 36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    if st.cfg.bar.recycle_bin {
        f.add(SLOT, |ui, r| {
            ui.p.icon(g::DELETE, r, 18.0, c.dim);
            let s = ui.spot(cell(r, edge, 38.0, 34.0), tr("Recycle Bin"), 11.0, Act::Url(BIN.into()));
            s.alt = Act::Open(What::Menu(Menu::RecycleBin));
            s.tip = st.cfg.bar.labels.then(|| tr("Recycle Bin").into());
        });
    }
    f.gap(5.0);
}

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
pub fn music_color(st: &State, pal: &Palette) -> Color {
    match &st.cover {
        Some(c) if st.cfg.look.album_colour && pal.edge.is_none() => c.2.first().map_or(pal.text.mix(pal.dim, 0.35), |t| vivid(*t)),
        _ => pal.accent,
    }
}
pub fn music_wash(st: &State, pal: &Palette) -> Vec<Color> {
    match &st.cover {
        Some(c) if st.cfg.look.album_colour && pal.edge.is_none() => washed(&c.2, pal.dark),
        _ => vec![pal.accent.alpha(0.26), pal.accent.alpha(0.07)],
    }
}
fn resting(st: &State) -> String {
    match st.cfg.pill.at_rest {
        AtRest::Date | AtRest::Weather => smooth_core::i18n::capital(&st.long_date(Date::of(st.now))),
        AtRest::Words if !st.cfg.pill.words.trim().is_empty() => st.cfg.pill.words.trim().into(),
        _ => greeting(st),
    }
}

pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn agent(ui: &Ui, by: Maker, r: Rect) {
    match ui.st.app_by(by) {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
        None if by != Maker::T3 => super::marks::draw(ui.p, by.name(), r.center(20.0, 20.0), ui.c.text),
        None => ui.p.icon(g::CODE, r, 16.0, ui.c.dim),
    }
}
fn mic(f: &mut Flow, st: &State) {
    let (c, muted) = (f.c, st.in_use.muted);
    f.add(30.0, |ui, r| {
        let r = r.center(30.0, 30.0);
        let (glyph, label, ink) = if muted { (g::MIC_OFF, tr("Unmute the microphone in Windows"), c.bad) } else { (g::MIC, tr("Mute the microphone in Windows"), c.dim) };
        ui.p.icon(glyph, r, 15.0, ink);
        ui.spot(r, label, 15.0, Act::Microphone(!muted)).tip = Some(label.into());
    });
}
fn pill(f: &mut Flow, st: &State, ctx: Ctx) {
    let now = st.pill(ctx.monitor);
    let wide = if matches!(now, Pill::Volume | Pill::Light | Pill::Keyboard | Pill::Hint) {
        let mut below = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h, down: false };
        says(&mut below, st, ctx, st.pill_below(ctx.monitor), 0.0);
        below.x.ceil()
    } else {
        0.0
    };
    says(f, st, ctx, now, wide);
}
fn says(f: &mut Flow, st: &State, ctx: Ctx, what: Pill, wide: f32) {
    let c = f.c;
    match what {
        Pill::Idle => match (st.cfg.pill.at_rest, &st.weather) {
            (AtRest::Dot, _) => f.add(PILL_H, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent)),
            (AtRest::Weather, Some(w)) => {
                f.gap(16.0);
                outside(f, w, 16.0);
                f.gap(8.0);
                f.text(&degrees(st, w.temp), 13.5, 600, c.text);
                f.gap(8.0);
                f.text(super::widgets::sky_name(w.sky), 12.5, 400, c.dim);
                f.gap(18.0);
            }
            _ => {
                let words = resting(st);
                let w = f.wide(&words, 13.5, 600).ceil() + 1.0;
                f.gap(20.0);
                f.add(w.min(WORDS_W), |ui, r| ui.text(&words, r, 13.5, 600, c.text));
                f.gap(20.0);
            }
        },
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| agent(ui, a.by, r));
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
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
            if let Some(t) = st.track.as_ref().filter(|t| st.cfg.pill.progress && t.duration > 0.0) {
                f.add(0.0, |ui, _| {
                    let a = ui.p.area();
                    passed(ui, st, t, rect(a.h / 2.0, a.h - 4.5, a.w - a.h, 2.0));
                });
            }
            song(f, st, st.keys.filter(|k| k.monitor == ctx.monitor && st.cfg.pill.keys).map(|k| k.width));
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&time, &countdown(t.total), 15.0, 600, c.text);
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
        Pill::Talk => {
            let Some(t) = &st.talk else { return };
            let app = st.talker(&t.app);
            let (name, time) = (st.app_name(&app), countdown(t.since.elapsed().as_secs() as i64));
            f.gap(10.0);
            f.add(28.0, |ui, r| ui.picture(&IconRef::App(app), r.center(28.0, 28.0)));
            f.gap(10.0);
            let w = f.sh.measure(&name, 13.0, 600, None).0.max(f.sh.measure(CALL_TIME, 11.5, 400, None).0).clamp(40.0, 180.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(&name, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&time, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(10.0);
            mic(f, st);
            f.gap(8.0);
        }
        Pill::Ring | Pill::Call | Pill::Later | Pill::Back => {
            if let Some(x) = call(st) {
                urgent(f, x);
            }
        }
        Pill::Toast => {
            let Some(t @ Toast { note: n, to, .. }) = &st.toast else { return };
            let file = if let To::File(p) = to { Some(p) } else { None };
            f.gap(16.0);
            f.add(32.0, |ui, r| super::note::face(ui, t, r));
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let site = n.source.as_ref().map_or(0.0, |s| (f.sh.measure(s, 11.5, 400, None).0 + 10.0).min(165.0));
            let w = (f.sh.measure(&n.title, 13.5, 600, None).0 + site).max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(r.x, 11.0, r.w, 20.0), 13.5);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            if let Some(p) = file {
                f.add(30.0, |ui, r| {
                    ui.icon_button(r.center(28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
                });
            }
            if let Some((label, name, act, w)) = super::note::extra(f.sh, t) {
                f.add(w, |ui, r| ui.button(r.center(w, 28.0), None, &label, Kind::Normal, act).label = name.into());
                f.gap(6.0);
            }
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
            let v = match &st.volume_of {
                Some((app, level)) => {
                    f.gap(12.0);
                    f.add(24.0, |ui, r| ui.picture(&IconRef::App(app.clone()), r.center(24.0, 24.0)));
                    *level
                }
                None => {
                    f.gap(16.0);
                    f.icon(volume_glyph(st), 16.0, c.text);
                    if st.sound.muted {
                        0.0
                    } else {
                        st.sound.volume
                    }
                }
            };
            f.gap(12.0);
            level(f, v, wide);
        }
        Pill::Light => {
            let Some((v, _)) = st.light else { return };
            f.gap(16.0);
            f.icon(g::SUN, 16.0, c.text);
            f.gap(12.0);
            level(f, v, wide);
        }
        Pill::Keyboard => {
            let Some(l) = st.keyboard.layout() else { return };
            hint(f, g::KEYBOARD, &l.name, "", wide);
        }
        Pill::Hint => {
            let Some(Hint { glyph, what, how, .. }) = &st.hint else { return };
            hint(f, *glyph, what, how, wide);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            if let Some(link) = st.call(start) {
                let w = f.sh.measure(tr("Join"), 13.0, 600, None).0.ceil() + 24.0;
                f.gap(10.0);
                f.add(w, |ui, r| {
                    ui.button(r.center(w, 28.0), None, tr("Join"), Kind::Primary, Act::Join(link.clone()));
                });
                f.gap(8.0);
            } else {
                f.gap(18.0);
            }
        }
    }
}

fn brief(f: &mut Flow, st: &State, what: Pill) {
    let c = f.c;
    let level = |f: &mut Flow, glyph: char, v: f32| {
        f.add(PILL_H, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 16.0, 2.6, v, c.accent, c.track);
            ui.p.icon(glyph, r, 15.0, c.text);
        })
    };
    let sign = |f: &mut Flow, glyph: char| f.add(PILL_H, |ui, r| ui.p.icon(glyph, r, 17.0, c.dim));
    match what {
        Pill::Idle => match (st.cfg.pill.at_rest, &st.weather) {
            (AtRest::Weather, Some(w)) => {
                f.gap(8.0);
                outside(f, w, 16.0);
                f.gap(1.0);
                f.text(&degrees(st, w.temp), 13.5, 600, c.text);
                f.gap(9.0);
            }
            (AtRest::Weather | AtRest::Date, _) => {
                let day = Date::of(st.now);
                f.gap(8.0);
                f.text(smooth_core::i18n::weekday_short(day.weekday()), 11.0, 400, c.dim);
                f.text(&st.day_number(day), 17.0, 600, c.text);
                f.gap(9.0);
            }
            _ => f.add(PILL_H, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent)),
        },
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(10.0);
            f.add(26.0, |ui, r| agent(ui, a.by, r));
            f.gap(3.0);
            f.text(&list.len().to_string(), 13.0, 600, if waits { c.warn } else { c.text });
            f.gap(8.0);
        }
        Pill::Media => short_song(f, st, st.cfg.pill.progress),
        Pill::Talk => {
            let Some(t) = &st.talk else { return };
            let app = st.talker(&t.app);
            f.gap(9.0);
            f.add(28.0, |ui, r| ui.picture(&IconRef::App(app), r.center(28.0, 28.0)));
            f.gap(3.0);
            f.sized(&countdown(t.since.elapsed().as_secs() as i64), CALL_TIME, 11.0, 400, c.dim);
            f.gap(2.0);
            mic(f, st);
            f.gap(8.0);
        }
        Pill::Ring | Pill::Call | Pill::Later | Pill::Back => f.add(PILL_H, call_mark),
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.gap(9.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, full, c.accent, c.track);
                ui.p.icon(
                    if t.paused.is_some() {
                        g::PAUSE
                    } else if t.focus {
                        g::FOCUS
                    } else {
                        g::TIMER
                    },
                    r,
                    11.0,
                    c.dim,
                );
            });
            f.gap(2.0);
            f.sized(&time, &time.replace(|c: char| c.is_ascii_digit(), "0"), 12.5, 600, c.text);
            f.gap(9.0);
        }
        Pill::Next(start, _) => {
            let min = (start - st.now + 59) / 60;
            f.gap(10.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(2.0);
            f.text(&if min > 0 { min.to_string() } else { tr("now").to_string() }, 13.0, 600, c.text);
            f.text(if min > 0 { tr("min") } else { "" }, 10.5, 400, c.dim);
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(t) = &st.toast else { return };
            f.add(PILL_H, |ui, r| super::note::face(ui, t, r));
        }
        Pill::Volume => level(f, volume_glyph(st), st.volume_of.as_ref().map_or(if st.sound.muted { 0.0 } else { st.sound.volume }, |l| l.1)),
        Pill::Light => level(f, g::SUN, st.light.map_or(0.0, |l| l.0)),
        Pill::Keyboard => {
            let l = st.keyboard.layout().map_or("", |l| &l.short);
            f.add(PILL_H, |ui, r| ui.center(l, r, 14.0, 600, c.text));
        }
        Pill::Hint => sign(f, st.hint.as_ref().map_or(g::BELL, |h| h.glyph)),
        Pill::Shot => sign(f, g::CAMERA),
        Pill::Code => sign(f, g::KEY),
    }
}
fn lines(f: &mut Flow, time: &str, date: &str) {
    let c = f.c;
    let numbers = time.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty());
    for (i, n) in numbers.enumerate() {
        if i < 2 {
            f.text(n, 17.0, 600, c.text);
        } else {
            f.text(n, 12.0, 400, c.dim);
        }
    }
    let half: String = time.chars().filter(|c| c.is_alphabetic() || *c == '.').collect();
    for part in [half.as_str(), date].into_iter().filter(|p| !p.is_empty()) {
        f.text(part, 11.0, 400, c.dim);
    }
}

fn hint(f: &mut Flow, glyph: char, what: &str, how: &str, wide: f32) {
    let c = f.c;
    let w = f.wide(what, 13.5, 600).min(230.0).ceil() + 1.0;
    let more = if how.is_empty() { 0.0 } else { 9.0 + f.wide(how, 12.5, 400).ceil() };
    let side = ((wide - 63.0 - w - more) / 2.0).max(0.0);
    f.gap(16.0 + side);
    f.icon(glyph, 16.0, c.dim);
    f.gap(11.0);
    f.add(w, |ui, r| ui.text(what, r, 13.5, 600, c.text));
    if more > 0.0 {
        f.gap(8.0);
        f.text(how, 12.5, 400, c.dim);
    }
    f.gap(18.0 + side);
}
fn level(f: &mut Flow, v: f32, wide: f32) {
    let c = f.c;
    let room = wide - f.x - 29.0 - f.wide(&percent(1.0), 13.0, 600).ceil();
    f.add(if room < 80.0 { 130.0 } else { room }, |ui, r| ui.meter(rect(r.x, r.cy() - 3.0, r.w, 6.0), v, c.accent));
    f.gap(12.0);
    f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
    f.gap(16.0);
}

pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.plate(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    fn plain() -> smooth_platform::util::SystemLook {
        smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None }
    }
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
    fn buttons_without_a_panel_of_their_own() {
        use super::*;
        let st = State::new(Default::default(), plain());
        assert!(matches!(whole(&st, Island::ShowDesktop, 0), Some((_, Act::ShowDesktop))));
        assert!(matches!(whole(&st, Island::Settings, 0), Some((_, Act::Toggle(What::Settings(_))))));
    }

    #[test]
    fn the_pill_keeps_its_width_while_the_volume_is_turned() {
        use super::*;
        let gfx = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        let wide = |st: &State| size(st, &gfx, crate::ui::tests::screen(1080.0), Island::Pill).0;
        for name in ["Ada", "A name that takes a good deal more room"] {
            st.cfg.pill.words = name.into();
            st.cfg.pill.at_rest = AtRest::Words;
            let rest = wide(&st);
            st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            assert!(wide(&st) >= rest - 0.5, "{name}");
            if rest > 200.0 {
                assert!((wide(&st) - rest).abs() <= 1.0, "{} is not {rest}", wide(&st));
            }
            st.volume_until = None;
        }
    }
    #[test]
    fn the_island_of_the_desktops_stays_as_wide_whichever_is_shown() {
        use super::*;
        use smooth_platform::desks;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        st.desks.all = ["", "Work", ""].iter().enumerate().map(|(n, name)| desks::Desk { id: n.to_string(), name: name.to_string() }).collect();
        for look in [Desks::Dots, Desks::Numbers] {
            st.cfg.bar.desktops = look;
            let w = [0, 1, 2].map(|n| {
                st.desks.shown = n;
                size(&st, &sh, Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0, flat: true }, Island::Desktops).0
            });
            assert!(w[0] == w[1] && w[1] == w[2], "{w:?}");
        }
        assert_eq!((desk_name(&st, 0), desk_name(&st, 1)), ("Desktop 1".into(), "2 · Work".into()));
    }

    #[test]
    fn temperatures_follow_the_chosen_units() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        assert_eq!((degrees(&st, 20.4), temperature(&st, 51.6)), ("20°".into(), "52 °C".into()));
        st.cfg.weather.units = smooth_core::config::Units::Fahrenheit;
        assert_eq!((degrees(&st, 20.0), temperature(&st, 52.0)), ("68°".into(), "126 °F".into()));
    }
    #[test]
    fn a_limit_says_whether_it_is_used_or_left() {
        use super::*;
        let says = |count| limit(&Ai { count, ..Default::default() }, 62.0);
        assert_eq!((says(Count::Used), says(Count::Left)), ("62% used".into(), "38% left".into()));
    }

    #[test]
    fn a_meter_is_painted_again_only_when_it_says_something_else() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.stats.mem_total, st.stats.mem_used) = (32 << 30, 8 << 30);
        let was = meters(&st);
        st.stats.mem_used += 1000;
        assert_eq!(meters(&st), was);
        st.stats.mem_used += 1 << 30;
        let now = meters(&st);
        assert_ne!(now[0], was[0]);
        assert_eq!(now[1..], was[1..]);
    }

    #[test]
    fn the_disk_island_is_about_the_drive_that_was_chosen() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        let one = |letter, free: u64, busy| Disk { letter, free: free << 30, total: 500 << 30, busy, ..Default::default() };
        st.stats.disks = vec![one('A', 4, 0.5), one('D', 60, 0.25)];
        let mut says = |drive: &str| {
            st.cfg.bar.drive = drive.into();
            DiskShows::ALL.iter().map(|shows| (st.cfg.bar.disk = *shows, detail(&st, Island::Disk, 0)).1).collect::<Vec<_>>()
        };
        assert_eq!(says(""), ["A: 4 GB free", "A: 50% active"]);
        assert_eq!(says("D"), ["D: 60 GB free", "D: 25% active"]);
        assert_eq!(says("all"), ["64 GB free", "50% active"]);
    }

    #[test]
    fn a_connection_in_bits_is_what_it_was_sold_as() {
        use smooth_core::config::Bar;
        let says = |bits| {
            let bar = Bar { bits, ..Default::default() };
            [0.0, 9e4, 1.4e6, 125e6 / 8.0, 312.5e6].map(|v| super::speed(&bar, v))
        };
        assert_eq!(says(false), ["0 KB/s", "88 KB/s", "1.3 MB/s", "14.9 MB/s", "298 MB/s"]);
        assert_eq!(says(true), ["0 Kbps", "720 Kbps", "11.2 Mbps", "125 Mbps", "2.5 Gbps"]);
        assert_eq!([false, true].map(|bits| super::wide_speed(&Bar { bits, ..Default::default() })), ["88.8 MB/s", "88.8 Mbps"]);
    }

    #[test]
    fn the_recycle_bin_stays_when_the_apps_are_many() {
        use super::*;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut st = State::new(Default::default(), plain());
        st.cfg.bar.recycle_bin = true;
        st.tasks = (0..40).map(|i| smooth_core::tasks::Task { id: i.to_string(), ..Default::default() }).collect();
        let mut ctx = Ctx { apps: 0, monitor: 1, w: 900.0, h: 600.0, flat: true };
        let all = crate::layout::islands(&st, &sh, &mut ctx, None);
        assert!((4..40).contains(&ctx.apps) && all.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= ctx.w), "{} in {all:?}", ctx.apps);
        let wide = size(&st, &sh, ctx, Island::Apps).0;
        st.cfg.bar.recycle_bin = false;
        assert_eq!(wide - size(&st, &sh, ctx, Island::Apps).0, SLOT);
    }

    #[test]
    fn less_to_say_takes_less_room() {
        use super::*;
        use smooth_core::config::GpuShows;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0, flat: true };
        let mut st = State::new(Default::default(), plain());
        st.stats.gpus = vec![Gpu { celsius: Some(50.0), total: 8 << 30, ..Default::default() }];
        for shows in GpuShows::ALL {
            st.cfg.bar.gpu = *shows;
            for i in Island::ALL.iter().copied().filter(|i| i.meter()) {
                let mut width = |form| {
                    st.cfg.bar.meters = form;
                    size(&st, &sh, ctx, i).0
                };
                let [full, compact, number] = [Meters::Full, Meters::Compact, Meters::Number].map(&mut width);
                assert!(compact < full || *shows == GpuShows::Temperature && i == Island::Gpu, "{i:?} {compact} {full}");
                assert!(number < compact || i == Island::Network, "{i:?} {number} {compact}");
            }
        }
    }

    #[test]
    fn nothing_on_an_upright_bar_is_wider_than_the_bar() {
        use super::*;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0, flat: true };
        let mut st = State::new(Default::default(), plain());
        st.cfg.status.seconds = true;
        st.battery = Some(smooth_platform::power::Battery { percent: 100, charging: false, plugged: true, saver: false, minutes: None });
        st.track = Some(crate::state::tests::track("player", true));
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            st.keys = None;
            for i in Island::ALL.iter().copied() {
                let (w, h) = size(&st, &sh, ctx, i);
                assert_eq!(w, if i == Island::Pill { PILL_H } else { H }, "{i:?}");
                assert!(h > 0.0 || matches!(i, Island::Tray | Island::Charge), "{i:?}");
            }
            assert_eq!(size(&st, &sh, ctx, Island::Pill).1, pill_slot(&st, &sh));
            st.keys = Some(Keys { monitor: 0, width: pill_width(&st, &sh, ctx), hold: false });
            let told = size(&st, &sh, ctx, Island::Pill);
            st.cfg.bar.edge = Edge::Bottom;
            assert_eq!(told, size(&st, &sh, ctx, Island::Pill));
        }
    }

    #[test]
    fn a_magnified_icon_leaves_its_dot_free() {
        use super::*;
        use smooth_core::config::Bar;
        for size in [Bar::ICON_SIZE_MIN, 26.0, Bar::ICON_SIZE_MAX] {
            let big = size * Bar::GROWTH_MAX;
            for edge in Edge::ALL.iter().copied() {
                let on = edge.turn((SLOT, PILL_H));
                let slot = rect(0.0, 0.0, on.0, on.1);
                let (icon, dot) = (place(slot, size, edge), mark(slot, edge, 10.0, 16.0));
                let (icon, dot) = (edge.seat(on, icon), edge.seat(on, dot));
                assert!(dot.off > 0.0 && dot.far() <= icon.off + 0.01, "{edge:?} {size}: {dot:?} {icon:?}");
                assert!(icon.off + big > icon.far(), "it grows away from the edge");
            }
        }
    }

    #[test]
    fn the_island_says_only_what_it_shows() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        st.sound.volume = 0.4;
        let says = |st: &State| status(st).join(" · ");
        assert_eq!(says(&st), "Not connected · Volume 40%");
        st.battery = Some(smooth_platform::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(125) });
        assert_eq!(says(&st), "Not connected · Volume 40% · 78%, 2h 5m left");
        (st.battery, st.sound.muted) = (None, true);
        assert_eq!(says(&st), "Not connected · Muted");
        st.net.name = "Lighthouse".into();
        st.cfg.status.show(Symbol::Sound, false);
        assert_eq!((says(&st), opens_quick(&st)), ("Lighthouse".into(), true));
        st.net.flight = true;
        assert_eq!(says(&st), "Airplane mode Lighthouse");
        st.cfg.status.show(Symbol::Network, false);
        st.in_use.microphone = vec!["C:\\Recorder.exe".into()];
        assert_eq!((symbols(&st), opens_quick(&st)), (vec![Symbol::Microphone], false), "a program that listens does not do so for ever");
        assert_eq!(says(&st), "Recorder is listening");
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0, flat: true };
        st.cfg.status.date = smooth_core::config::DateShows::Off;
        st.cfg.status.hidden = vec![Symbol::Clock];
        let whole = size(&st, &sh, ctx, Island::Status).0;
        st.cfg.status.hidden = Symbol::ALL.to_vec();
        let time = size(&st, &sh, ctx, Island::Status).0;
        assert!(time > 40.0 && time < whole, "{time} {whole}");
    }
    #[test]
    fn a_battery_stands_out_when_something_is_up() {
        use super::*;
        let c = State::new(Default::default(), plain()).pal;
        let look = |percent, charging, plugged, saver| {
            let b = smooth_platform::power::Battery { percent, charging, plugged, saver, minutes: None };
            (battery_glyph(&b), battery_color(&b, &c, c.text))
        };
        assert_eq!(look(48, false, false, false), (g::BATTERY[5], c.text));
        assert_eq!(look(62, true, true, false), (g::CHARGING[6], c.good));
        assert_eq!(look(100, false, true, false), (g::CHARGING[10], c.text), "full and plugged in all day is no news");
        assert_eq!(look(18, false, false, true), (g::SAVER[2], c.warn));
        assert_eq!(look(8, false, false, true), (g::SAVER[1], c.bad), "nearly empty counts for more");
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
