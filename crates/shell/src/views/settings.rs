use super::bar::{limit, percent, utc};
use super::welcome::mark;
use crate::ask::Outcome;
use crate::reset::reset;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, english, plural, tr, weekday_short};
use smooth_core::knob::Knob;
use smooth_core::pace::Pace;
use smooth_core::release::Version;
use smooth_core::scroll::{file_name, is, Dial};
use smooth_core::stash::Stash;
use smooth_core::tasks::Aside;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use smooth_platform::place::Fix;
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const NAV_ROW: f32 = 40.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;
const SOUGHT: f32 = 0.18;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Wallpaper => (g::PICTURE, tr("Wallpaper")),
        Page::Bar => (g::BAR, tr("Bar")),
        Page::Islands => (g::ISLANDS, tr("Islands")),
        Page::Apps => (g::APPS, tr("Apps and windows")),
        Page::Scroll => (g::MOUSE, tr("Scrolling")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Quick => (g::SLIDERS, tr("Quick settings")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Spaces => (g::WINDOW, tr("Spaces")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Phone => (g::PHONE, tr("Phone")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn seeking(st: &State) -> bool {
    !st.draft(Field::Settings).trim().is_empty()
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let seeking = seeking(ui.st);
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    ui.field(nav.cut_top(34.0), Field::Settings, tr("Search"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let row = (nav.h / Page::ALL.len() as f32).min(NAV_ROW);
    for x in Page::ALL {
        let r = nav.cut_top(row).inset(0.0, 1.5);
        let on = x == p && !seeking;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.offer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if seeking { tr("Search") } else { page(p).1 }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    let h = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true);
        show(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

fn files(st: &State) -> String {
    match (st.index.reading, st.index.files) {
        _ if !st.cfg.search.files => tr("Smooth keeps a list of the files on this PC").into(),
        (Some(l), _) => tr("Reading drive {}, this happens once").replace("{}", &format!("{l}:")),
        (None, 0) => tr("Smooth keeps a list of the files on this PC").into(),
        (None, n) => tr("{} files and folders").replace("{}", &thousands(n)),
    }
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    show(&mut List::new(ui, a, false), p);
}

fn show(l: &mut List, p: Page) {
    if seeking(l.ui.st) {
        found(l);
    } else {
        rows(l, p);
    }
}

struct Entry {
    page: Page,
    at: Setting,
    words: Vec<String>,
}
impl Entry {
    fn score(&self, q: &str) -> Option<i32> {
        let section = (!self.at.title.is_empty()).then_some(self.at.section.as_str());
        let others = self.words.iter().map(String::as_str).chain(section).chain([page(self.page).1]);
        smooth_core::search::among(q, self.name(), others)
    }
    fn name(&self) -> &str {
        if self.at.title.is_empty() {
            &self.at.section
        } else {
            &self.at.title
        }
    }
}

fn entries(ui: &mut Ui) -> Vec<Entry> {
    let mut all = vec![];
    for page in Page::ALL {
        let mut l = List { entries: Some(vec![]), page, ..List::new(ui, rect(0.0, 0.0, W, 1e5), true) };
        rows(&mut l, page);
        all.extend(l.entries.unwrap_or_default());
    }
    all
}

fn found(l: &mut List) {
    let q = l.ui.st.draft(Field::Settings).trim().to_string();
    let mut hits: Vec<(i32, Entry)> = entries(l.ui).into_iter().filter_map(|e| Some((e.score(&q)?, e))).collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    if hits.is_empty() {
        l.note(tr("Nothing found"));
    }
    for (_, e) in hits {
        let mut place = vec![page(e.page).1];
        place.extend(Some(e.at.section.as_str()).filter(|s| !e.at.title.is_empty() && !s.is_empty()));
        let place = place.join(", ");
        let Some(r) = l.card(e.name(), &place, 16.0) else { continue };
        l.ui.p.icon(g::RIGHT, rect(r.right() - ROW_PAD - 12.0, r.y, 12.0, r.h), 11.0, l.ui.c.faint);
        l.ui.spot(r, e.name(), ROW_RADIUS, Act::Setting(e.page, e.at.clone())).detail = place;
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    page: Page,
    section: String,
    entries: Option<Vec<Entry>>,
    warn: bool,
    lost: Option<Vec<Island>>,
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        List { ui, a, dry, page: Page::General, section: String::new(), entries: None, warn: false, lost: None }
    }
    fn enter(&mut self, title: &str, sub: &str) {
        let at = Setting { section: self.section.clone(), title: title.into() };
        if let Some(e) = &mut self.entries {
            let known = [title, sub, &at.section].into_iter().filter_map(english).map(String::from);
            let words = known.chain([sub.to_string()]).collect();
            e.push(Entry { page: self.page, at, words });
        }
    }
    fn also<'x>(&mut self, words: impl Iterator<Item = &'x String>) {
        if let Some(e) = self.entries.as_mut().and_then(|e| e.last_mut()) {
            e.words.extend(words.cloned());
        }
    }
    fn sought(&mut self, title: &str, r: Rect) -> bool {
        let here = self.ui.st.sought.as_ref().is_some_and(|s| s.title == title && s.section == self.section);
        if here {
            self.ui.out.ring = Some((r, ROW_RADIUS));
        }
        here
    }
    fn section(&mut self, s: &str) {
        self.section = s.into();
        self.enter("", "");
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.sought("", r);
        }
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    fn section_with(&mut self, s: &str, label: &str, act: Option<Act>) {
        let r = rect(self.a.x, self.a.y + 8.0, self.a.w, 28.0);
        self.section(s);
        if let Some(act) = act.filter(|_| !self.dry) {
            let w = self.ui.p.measure(label, 13.0, 600) + 28.0;
            self.ui.button(rect(r.right() - w, r.cy() - 14.0, w, 26.0), None, label, Kind::Normal, act).detail = s.into();
        }
    }
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let warn = std::mem::take(&mut self.warn);
        let w = self.a.w - 2.0 * ROW_PAD - ctl - 14.0;
        let more = if self.ui.p.measure(sub, 12.0, 400) > w { self.ui.p.height(sub, 12.0, 400, w) - 16.0 } else { 0.0 };
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 + more }).inset(0.0, 3.0);
        if self.dry {
            self.enter(title, sub);
            return None;
        }
        let c = self.ui.c;
        self.ui.plate(r, ROW_RADIUS, c.card);
        if self.sought(title, r) {
            self.ui.p.fill(r, ROW_RADIUS, c.accent.alpha(SOUGHT));
        }
        let q = r.inset(ROW_PAD, 0.0);
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            let color = if warn { c.warn } else { c.faint };
            if more > 0.0 {
                self.ui.para(sub, rect(q.x, q.y + 30.0, w, 17.0 + more), 12.0, color);
            } else {
                self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, color);
            }
        }
        Some(r)
    }
    fn room(&mut self, i: Island) -> &'static str {
        let ui = &self.ui;
        self.warn = self.entries.is_none() && self.lost.get_or_insert_with(|| crate::layout::no_room(ui.st, ui.p.shared(), ui.ctx)).contains(&i);
        if self.warn {
            tr("Not enough room on this screen")
        } else {
            ""
        }
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let texts = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600) + 26.0);
        let (sum, widest) = texts.fold((0.0, 0.0), |(sum, widest): (f32, f32), w| (sum + w, widest.max(w)));
        let most = (self.a.w - 2.0 * ROW_PAD) * 0.62;
        let even = widest * items.len() as f32;
        let w = if even <= most { even } else { sum.min(most) };
        let q = self.row(title, sub, w);
        self.also(items.iter().map(|i| &i.0));
        let Some(q) = q else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn drop(&mut self, title: &str, sub: &str, label: &str, menu: Menu) {
        let w = (self.ui.p.measure(label, 12.5, 600) + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let c = self.ui.c;
        self.ui.plate(r, 14.0, c.track);
        let mut a = r.inset(14.0, 0.0);
        self.ui.p.icon(g::DOWN, a.cut_right(12.0), 10.0, c.dim);
        self.ui.text(label, a, 12.5, 600, c.text);
        self.ui.spot(r, label, 14.0, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn amount(&mut self, title: &str, label: &str, at: f32, slide: Slide) {
        let Some(q) = self.row(title, "", 250.0) else { return };
        self.ui.slider(rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0), at, None, "", title, slide);
        let color = self.ui.c.text;
        self.ui.right(label, rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn pair(&mut self, title: &str, sub: &str, first: (&str, Act), second: (&str, Act)) {
        let width = |l: &str| self.ui.p.measure(l, 13.0, 600) + 32.0;
        let (a, b) = (width(first.0), width(second.0));
        let Some(q) = self.row(title, sub, a + b + 8.0) else { return };
        for (x, w, (label, act)) in [(q.right() - a - b - 8.0, a, first), (q.right() - b, b, second)] {
            self.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail = title.into();
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn knob(&mut self, title: &str, sub: &str, k: Knob) {
        self.slider(title, sub, k.place(&self.ui.st.cfg.look), Slide::Knob(k));
    }
    fn pace(&mut self, title: &str, p: Pace) {
        let look = &self.ui.st.cfg.look;
        let place = p.place(look);
        let (sub, shown) = match p {
            Pace::Wait(a) => ("", tr("{} ms").replace("{}", &look.wait_of(a).to_string())),
            Pace::Speed(a) if !look.speeds.contains_key(&a) => (tr("Like the general speed"), percent(place)),
            Pace::Speed(_) => (tr("Speed"), percent(place)),
            Pace::All => ("", percent(place)),
        };
        self.bar(title, sub, place, &shown, Slide::Pace(p));
    }
    fn slider(&mut self, title: &str, sub: &str, place: f32, to: Slide) {
        let shown = if matches!(to, Slide::Wheel(_)) { String::new() } else { percent(place) };
        self.bar(title, sub, place, &shown, to);
    }
    fn bar(&mut self, title: &str, sub: &str, place: f32, shown: &str, to: Slide) {
        if let Some(q) = self.row(title, sub, 230.0) {
            self.ui.slider(rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0), place, None, shown, title, to);
        }
    }
    fn reset(&mut self, title: &str, sub: &str, page: Option<Page>) {
        let st = self.ui.st;
        if st.undo.as_ref().is_some_and(|u| u.0 == page) {
            self.button(title, sub, tr("Undo"), Act::Undo);
        } else if reset(page, &st.cfg) != st.cfg {
            self.button(title, sub, tr("Reset"), Act::Reset(page));
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

fn distance(metres: f64) -> String {
    if metres < 1000.0 {
        format!("{:.0} m", (metres / 10.0).ceil() * 10.0)
    } else {
        format!("{:.0} km", (metres / 1000.0).round())
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

mod calls;
mod desktop;
mod launcher;
mod mail;
mod phone;
mod scroll;
mod spaces;
mod wallpaper;
use scroll::scrolling;

const MAIL_PRIVACY: &str = "Mail comes straight from the server of each mailbox. Windows keeps the passwords, and Smooth gives them only to that server.";

fn backgrounds(glass: Glass, transparency: bool) -> Vec<Pick<'static>> {
    let needs = |g: Glass| matches!(g, Glass::Live | Glass::Wallpaper);
    let shown = if needs(glass) && !transparency { Glass::Solid } else { glass };
    [(tr("Live"), Glass::Live), (tr("Wallpaper"), Glass::Wallpaper), (tr("Solid"), Glass::Solid), (tr("Liquid"), Glass::Liquid)]
        .into_iter()
        .filter(|(_, g)| transparency || !needs(*g))
        .map(|(name, g)| (name, g == shown, Rc::new(move |c: &mut Config| c.look.glass = g) as Change))
        .collect()
}
pub fn calendar_name(of: Calendar) -> &'static str {
    match of {
        Calendar::Off => tr("Off"),
        Calendar::Gregorian => tr("Gregorian calendar"),
        Calendar::Persian => tr("Persian calendar"),
        Calendar::Islamic => tr("Islamic calendar"),
        Calendar::Hebrew => tr("Hebrew calendar"),
        Calendar::Chinese => tr("Chinese lunar calendar"),
        Calendar::Vietnamese => tr("Vietnamese lunar calendar"),
        Calendar::Korean => tr("Korean lunar calendar"),
    }
}

pub fn date_name(st: &State, d: DateShows) -> String {
    if d == DateShows::Off {
        tr("Off").into()
    } else {
        st.bar_date(d)
    }
}

pub fn at_rest() -> [(AtRest, &'static str); 6] {
    [
        (AtRest::Greeting, tr("Greeting")),
        (AtRest::Date, tr("Date")),
        (AtRest::Weather, tr("Weather")),
        (AtRest::Words, tr("Your own words")),
        (AtRest::Dot, tr("Only a dot")),
        (AtRest::Nothing, tr("Nothing")),
    ]
}

pub fn details() -> [(Detail, &'static str); 5] {
    [(Detail::Rings, tr("Only rings")), (Detail::Apart, tr("A ring for each account")), (Detail::Numbers, tr("Numbers")), (Detail::Marks, tr("Symbols too")), (Detail::Names, tr("Names too"))]
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Desktops => tr("Virtual desktops"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Alarms => tr("Alarms"),
        Island::Shutdown => tr("Shut down timer"),
        Island::Charge => tr("Device charge"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Spaces => tr("Spaces"),
        Island::Stopwatch => tr("Stopwatch"),
        Island::Calculator => tr("Calculator"),
        Island::Notes => tr("Notes"),
        Island::Habits => tr("Habits"),
        Island::Subscriptions => tr("Subscriptions"),
        Island::Mail => tr("Mail"),
        Island::Share => tr("Send files"),
        Island::Settings => tr("Settings"),
        Island::Mutes => tr("Microphone and sound"),
        Island::Music => tr("Music"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Automatic"), |l| l.name());
            l.drop(tr("Language"), "", label, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, tr("User"));
            let size = st.size.unwrap_or(cfg.general.size);
            l.amount(tr("Size"), &smooth_core::i18n::percent(size), (size - General::SIZE_MIN) / (General::SIZE_MAX - General::SIZE_MIN), Slide::Size);
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            let example = st.date(Date::of(st.now), DateStyle::Weekday);
            l.pick(tr("Date"), "", picks!(cfg.general.date, general.date; &example => DateStyle::Weekday, "DD/MM/YY" => DateStyle::DayMonth, "MM/DD/YY" => DateStyle::MonthDay));
            let [monday, saturday, sunday] = [0, 5, 6].map(|w| capital(weekday_short(w)));
            l.pick(
                tr("First day of the week"),
                "",
                picks!(cfg.general.week, general.week; tr("Automatic") => Week::Auto, &monday => Week::Monday, &saturday => Week::Saturday, &sunday => Week::Sunday),
            );
            l.drop(tr("Calendar"), "", calendar_name(cfg.general.calendar), Menu::Calendar);
            let second = Some(cfg.general.second_calendar).filter(|of| *of != cfg.general.calendar).unwrap_or(Calendar::Off);
            l.drop(tr("Second calendar"), tr("Such as lunar days, below those of the month"), calendar_name(second), Menu::SecondCalendar);
            l.section("Windows");
            if !st.installed {
                l.button(tr("Install Smooth"), tr("Copies it to your programs and adds it to Start and to Installed apps"), tr("Install"), Act::Install);
            }
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            stand_ins(l);
        }
        Page::Look => {
            l.section(tr("Glass"));
            let own = st.contrast.is_none();
            let liquid = own && cfg.look.glass == Glass::Liquid;
            if own {
                l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
                let clear = st.look.transparency;
                l.pick(tr("Background"), tr("What shows through the glass"), &backgrounds(cfg.look.glass, clear));
                if cfg.look.glass == Glass::Live && st.saving() {
                    l.note(tr("Power is being saved, so the glass is made from the wallpaper for now."));
                }
                l.switch(tr("Transparency effects"), tr("A Windows setting for all programs. Live and Wallpaper need it"), clear, Act::Transparency(!clear));
                if !st.solid() {
                    l.slider(tr("Tint"), tr("How strongly the glass is coloured"), cfg.look.tint / Look::THICKEST, Slide::Tint);
                }
                l.slider(tr("Shadows"), "", cfg.look.shadows / 100.0, Slide::Shadows);
            } else {
                l.note(tr("A contrast theme is switched on in Windows, so its colours are used here too."));
            }
            l.slider(tr("Round corners"), "", cfg.look.corners / 100.0, Slide::Corners);
            if liquid {
                l.knob(tr("Blur"), tr("How soft things look behind the text"), Knob::Blur);
                l.knob(tr("Edge"), tr("How strongly the edge bends what is behind it"), Knob::Bend);
                l.knob(tr("Colour fringe"), tr("The thin rainbow at the edge"), Knob::Fringe);
            }
            if own {
                l.pick(tr("Border"), "", picks!(cfg.look.border, look.border; tr("Off") => Border::Off, tr("Normal") => Border::Normal, tr("Clearer") => Border::Clear));
            }
            l.pick(
                tr("Save power"),
                tr("Calmer, with the wallpaper as glass"),
                picks!(cfg.look.saving, look.saving; tr("Like Windows") => Saving::Windows, tr("Always") => Saving::Always, tr("Never") => Saving::Never),
            );
            if own {
                accent(l);
                l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            }
            let font = Some(cfg.look.font.as_str()).filter(|f| !f.is_empty()).unwrap_or(tr("Like Windows"));
            l.drop(tr("Typeface"), "", font, Menu::Fonts);
            l.pick(tr("Look of Alt+Tab"), "", picks!(cfg.look.switcher, look.switcher; tr("Grid") => Switching::Grid, tr("3D cards") => Switching::Cards));
            if cfg.look.switcher == Switching::Cards {
                l.knob(tr("Pull"), tr("How far the cards turn when pulled with the mouse. All the way left is off"), Knob::Pull);
            }
            desktop::rows(l);
            l.section(tr("Motion"));
            l.pick(tr("Animations"), "", picks!(cfg.look.animations, look.animations; tr("Like Windows") => Animations::Windows, tr("On") => Animations::On, tr("Off") => Animations::Off));
            if cfg.look.animations == Animations::Windows && !st.moves() {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pace(tr("Speed"), Pace::All);
            if liquid {
                l.knob(tr("Stretch"), tr("How far the glass stretches when it moves"), Knob::Flex);
            }
            if smooth_platform::util::captures() {
                l.pick(tr("Minimise effect"), "", picks!(cfg.look.minimise, look.minimise; "Windows" => Minimise::Windows, tr("Genie") => Minimise::Genie));
            }
            if crate::app::genies(cfg) {
                l.pace(tr("Genie"), Pace::Speed(Area::Minimise));
            }
            for (title, a) in [
                ("Alt+Tab", Area::AltTab),
                (tr("Start and panels"), Area::Panels),
                (tr("Menus"), Area::Menus),
                (tr("The bar coming and going"), Area::Bar),
                (tr("Notifications and the pill"), Area::Notices),
                (tr("Window previews"), Area::Previews),
            ] {
                l.pace(title, Pace::Speed(a));
            }
            l.pace(tr("Wait before Alt+Tab opens"), Pace::Wait(Area::AltTab));
            l.pace(tr("Wait before the bar hides"), Pace::Wait(Area::Bar));
            l.pace(tr("Wait before previews open"), Pace::Wait(Area::Previews));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
        }
        Page::Bar => bar(l),
        Page::Islands => islands(l),
        Page::Apps => apps(l),
        Page::Quick => quick(l),
        Page::Wallpaper => wallpaper::page(l),
        Page::Scroll => scrolling(l),
        Page::Spaces => spaces::page(l),
        Page::Home => {
            l.section(tr("What the pill opens"));
            let alone = l.ui.st.music_alone();
            if !alone {
                l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            }
            if cfg.home.media || alone {
                l.pick(
                    tr("Player"),
                    "",
                    picks!(cfg.home.player, home.player; tr("Classic") => Player::Classic, tr("Waves") => Player::Waves, tr("Picture") => Player::Picture, tr("Compact") => Player::Compact),
                );
                l.toggle(tr("Lyrics"), tr("Sends title, artist, album and length of the song to lrclib.net"), cfg.home.lyrics, |c| c.home.lyrics ^= true);
            }
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Tools"));
            for i in Island::TOOLS {
                l.switch(island_name(i), "", cfg.home.tools.contains(&i), Act::Set(Rc::new(move |c| c.home.toggle(i))));
            }
            l.section(tr("Music"));
            l.toggle(tr("Show new songs in the pill"), tr("For a moment, also while it shows something else"), cfg.home.new_songs, |c| c.home.new_songs ^= true);
            l.section(tr("Timer and focus"));
            l.toggle(tr("Ring when the time is up"), "", cfg.home.ring, |c| c.home.ring ^= true);
            l.pick(tr("Quick timers"), tr("Minutes"), picks!(cfg.home.timers, home.timers; "3 · 10" => [3, 10], "5 · 15" => [5, 15], "10 · 30" => [10, 30], "20 · 60" => [20, 60]));
            l.pick(tr("Focus"), tr("Minutes"), picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            l.pick(tr("Break after focus"), tr("Starts by itself"), picks!(cfg.home.break_minutes, home.break_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.toggle(tr("Search the web"), tr("The last result opens your words in the browser"), cfg.search.web, |c| c.search.web ^= true);
            if cfg.search.web {
                let name = Engine::KNOWN.iter().find(|k| k.0 == cfg.search.engine).map_or(tr("Another one"), |k| k.1);
                l.drop(tr("Search with"), "", name, Menu::Engine);
                if cfg.search.engine == Engine::Own {
                    let fits = cfg.search.own.is_empty() || site(&cfg.search.own).is_some();
                    l.field(tr("Address of the search"), if fits { tr("With %s where your words go") } else { tr("This is not an address with %s in it") }, Field::Engine, "https://example.com/?q=%s");
                }
            }
            l.toggle(tr("Find files"), &files(l.ui.st), cfg.search.files, |c| c.search.files ^= true);
            if cfg.search.files {
                l.toggle(tr("Filter buttons"), tr("Sort files in Start and narrow them down by type, date, size and drive"), cfg.search.sieve, |c| c.search.sieve ^= true);
                l.note(tr("You can also type it: “type:picture”, “changed:week”, “size:>1gb”, “in:Documents”, “not:backup”, “sort:new”."));
                l.toggle("Everything", tr("While that program is running, it finds the files, on all disks"), cfg.search.everything, |c| c.search.everything ^= true);
            }
            start(l);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Quiet while the screen is shared"), tr("Or recorded, or shown the same by a projector"), cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
            l.toggle(tr("Show new ones"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.drop(tr("Position"), "", super::menu::position(cfg.alerts.position), Menu::Position);
            if cfg.bar.all_screens {
                l.pick(tr("On which screen"), "", picks!(cfg.alerts.screen, alerts.screen; tr("All screens") => TellOn::All, tr("Main screen") => TellOn::Main, tr("The one in use") => TellOn::Used));
            }
            l.drop(tr("For how long"), "", &super::menu::seconds(&cfg.alerts), Menu::Seconds);
            if cfg.alerts.own_time() || st.field == Some(Field::Seconds) {
                l.field(tr("Seconds"), "", Field::Seconds, "");
            }
            l.toggle(tr("Over full screen"), tr("New ones and login codes also show over a video or a game"), cfg.alerts.over_full, |c| c.alerts.over_full ^= true);
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle(tr("Downloads"), tr("A file waits in the pill once it is complete, to be opened or dragged away"), cfg.alerts.downloads, |c| c.alerts.downloads ^= true);
            l.toggle(tr("Low charge"), tr("At 20 and 10 percent"), cfg.alerts.low_charge, |c| c.alerts.low_charge ^= true);
            calls::page(l);
            l.section(tr("Reminders"));
            l.pick(
                tr("Before events"),
                tr("Or per entry, with its bell"),
                picks!(cfg.alerts.remind, alerts.remind; tr("Off") => -1, tr("On time") => 0, "5 min" => 5, "10 min" => 10, "30 min" => 30, "1 h" => 60),
            );
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            if st.found.copilot || cfg.alerts.copilot != Agents::Off {
                l.section("GitHub Copilot");
                l.pick(
                    tr("Agents"),
                    tr("The pill tells, a click opens its window"),
                    picks!(cfg.alerts.copilot, alerts.copilot; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
                );
            }
            if st.found.opencode || cfg.alerts.opencode != Agents::Off {
                l.section("OpenCode");
                l.pick(
                    tr("Agents"),
                    tr("Cannot tell when it asks for permission"),
                    picks!(cfg.alerts.opencode, alerts.opencode; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
                );
            }
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            for id in &cfg.alerts.no_flash {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Ignore when it flashes"), tr("Remove"), Act::Set(Rc::new(move |c| c.alerts.no_flash.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), "", tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if cfg.alerts.in_pill {
                l.toggle(tr("Hide the banners of Windows"), tr("Except for calls, alarms and reminders, which have buttons"), cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
                l.toggle(tr("When a window or a tray icon flashes"), tr("Some messengers do nothing else when somebody writes"), cfg.alerts.flashing, |c| c.alerts.flashing ^= true);
            }
            if !cfg.alerts.in_pill || !cfg.alerts.only_ours {
                l.button(tr("Windows shows its own banners too"), "", tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S, Win+X"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del or Ctrl+W closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            if cfg.general.alt_tab {
                l.toggle(tr("Alt and the key above Tab"), tr("Goes through the windows of the app in front"), cfg.switcher.same_app, |c| c.switcher.same_app ^= true);
            }
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            if cfg.general.win_key {
                l.toggle("Win+S", tr("Opens this search. Switched off, that of Windows"), cfg.general.search_key, |c| c.general.search_key ^= true);
            }
            launcher::section(l);
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + X", tr("System tools")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Alt + 1…9", tr("Open a space")),
                ("Alt + 0", tr("Arrange the windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.plate(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => l.toggle("T3 Code", &accounts(cfg.ai.t3, Some(n)), cfg.ai.t3, |c| c.ai.t3 ^= true),
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if cfg.ai.orca || st.found.orca.is_some() {
                l.toggle("Orca", &accounts(cfg.ai.orca, st.found.orca), cfg.ai.orca, |c| c.ai.orca ^= true);
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| {
                c.ai.codex ^= true;
                c.ai.ask_codex &= c.ai.codex;
            });
            l.toggle(tr("Ask Codex for its limits"), &asked(st.found.asked), cfg.ai.codex && cfg.ai.ask_codex, |c| {
                c.ai.ask_codex = !(c.ai.codex && c.ai.ask_codex);
                c.ai.codex |= c.ai.ask_codex;
            });
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let left = match &p.shown(&cfg.ai, utc(st))[..] {
                        [] => p.balance.as_ref().map_or(String::new(), |b| tr("{} left").replace("{}", &b.text())),
                        [w] => limit(&cfg.ai, w.used),
                        all => all.iter().map(|w| percent(cfg.ai.shown(w.used / 100.0))).collect::<Vec<_>>().join(" · "),
                    };
                    let sub = [&p.maker, &left].into_iter().filter(|s| !s.is_empty() && **s != p.name).cloned().collect::<Vec<_>>().join(", ");
                    let to = |s: Showing| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Showing::Bar), (tr("In the panel"), Showing::Panel), (tr("Hidden"), Showing::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            let label = details().into_iter().find(|d| d.0 == cfg.ai.detail).map_or("", |d| d.1);
            l.drop(tr("How much to show"), tr("A click always shows everything"), label, Menu::Limits);
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.toggle(tr("Colours"), tr("Each app in its own, red when one is nearly used up"), cfg.ai.colours, |c| c.ai.colours ^= true);
            l.toggle(tr("Session and week together"), tr("Each account has a ring of its own, the session around the week"), cfg.ai.both, |c| c.ai.both ^= true);
            if !cfg.ai.both {
                l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            }
            l.toggle(tr("Accounts of one service together"), tr("In short lines, for those who have many"), cfg.ai.grouped, |c| c.ai.grouped ^= true);
            let on = cfg.bar.zone(Island::Ai).is_some();
            let sub = l.room(Island::Ai);
            l.switch(tr("Show this island"), sub, on, Act::Set(Rc::new(move |c| c.bar.put(Island::Ai, (!on).then_some(Zone::Middle)))));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            let w = &cfg.weather;
            let sub = match st.place {
                _ if !w.here => tr("Only a rounded position goes to Open-Meteo").to_string(),
                None => tr("Looking for it…").into(),
                Some(Fix::Here { metres, .. }) => tr("Accurate to about {}").replace("{}", &distance(metres)),
                Some(Fix::Unknown) => tr("Windows does not know it right now").into(),
                Some(Fix::Locked) => tr("A policy of Windows keeps location off on this PC").into(),
                Some(Fix::Off | Fix::Refused) => String::new(),
            };
            l.switch(
                tr("Use my location"),
                &sub,
                w.here,
                Act::Set(Rc::new(|c| {
                    c.weather.here ^= true;
                    c.weather.found = None;
                })),
            );
            if w.here && matches!(st.place, Some(Fix::Off | Fix::Refused)) {
                l.button(tr("Location is off in Windows"), "", tr("Open settings"), Act::Url("ms-settings:privacy-location".into()));
            }
            match &w.town {
                _ if w.found.is_some() => {}
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    if !st.no_towns.is_empty() {
                        l.note(st.no_towns);
                    }
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            if w.here || w.town.is_some() {
                l.toggle(tr("Air quality"), tr("With °C by the European index, with °F by the American one"), w.air, |c| c.weather.air ^= true);
            }
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://… or C:\\…ics");
            l.note(tr("Holidays come the same way: from the .ics address of a calendar with those of your country."));
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
            mail::mailboxes(l);
        }
        Page::Phone => phone::devices(l),
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC. Copied text only leaves it when you send it to another device."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            if cfg.feeds.clipboard {
                l.toggle(tr("Leave out keys and tokens"), tr("Text that looks like an access key or a private key is not remembered"), cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
            }
            l.pick(
                tr("Forget copied things after"),
                tr("What you keep stays"),
                picks!(cfg.feeds.forget_days, feeds.forget_days; tr("Never") => 0, tr("1 day") => 1, tr("1 week") => 7, tr("1 month") => 30),
            );
            l.pick(
                tr("How many copied things are remembered"),
                &tr("And up to {} pictures").replace("{}", &Stash::pictures(cfg.feeds.remember).to_string()),
                picks!(cfg.feeds.remember, feeds.remember; "50" => 50, "150" => 150, "500" => 500),
            );
            l.toggle(tr("Let agents use my to-dos"), tr("They can read, add and tick off, but not delete"), cfg.home.agents, |c| c.home.agents ^= true);
            if cfg.home.agents {
                l.button(tr("Connect an agent"), "", tr("Copy setup"), Act::Copy(smooth_core::mcp::setup(&crate::install::exe().to_string_lossy())));
            }
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo, and Photon to find a town), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.note(tr(MAIL_PRIVACY));
            l.note(tr("Lyrics come from lrclib.net, which gets the title, artist, album and length of the song. Your phone is only reached in your own network. Both only if you switch them on."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
            l.button(tr("Settings in a file"), tr("For another PC or to be safe. The addresses of your calendars are in it too"), tr("Save…"), Act::KeepSettings);
            l.button(tr("Settings from a file"), tr("Takes the place of what is set now"), tr("Load…"), Act::LoadSettings);
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (Stage::Waiting, Some(r)) if cfg.general.updates => {
                    l.button(&title, &tr("Smooth {} installs while you are away").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update))
                }
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Check for updates"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Check for updates"), Act::LookForUpdate),
                (_, None) => l.button(&title, "", tr("Check for updates"), Act::LookForUpdate),
            }
            if u.newer().is_none() && u.release.as_ref().is_some_and(|r| r.version == Version::own()) {
                l.button(tr("What is new"), "", tr("Show"), Act::Open(What::Update));
            }
            l.toggle(tr("Automatic updates"), tr("New versions install while you are away"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
    if st.space.is_some() && p == Page::Spaces {
        return;
    }
    l.a.cut_top(8.0);
    l.reset(tr("Reset this page"), "", Some(p));
    if p == Page::About {
        l.reset(tr("Reset all settings"), tr("Your name, pins, calendars and accounts stay"), None);
    }
}

fn stand_ins(l: &mut List) {
    l.section(tr("Programs"));
    for (t, title) in [(Tool::TaskManager, tr("Task Manager")), (Tool::Files, tr("File manager")), (Tool::Settings, tr("Windows settings"))] {
        match l.ui.st.cfg.tools.chosen(t) {
            Some(p) => l.button(title, p, tr("Reset"), Act::Set(Rc::new(move |c| c.tools.slot(t).clear()))),
            None => l.button(title, tr("The one that comes with Windows"), tr("Choose"), Act::ChooseTool(t)),
        }
    }
}

fn accounts(on: bool, found: Option<usize>) -> String {
    match found.filter(|_| on) {
        Some(n) => format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits")),
        None => tr("Nothing is read").into(),
    }
}
fn asked(o: Outcome) -> String {
    match o {
        Outcome::None | Outcome::Limits => tr("Starts it for a moment now and then. That costs nothing from the limit").into(),
        Outcome::Missing => tr("Codex was not found on this computer").into(),
        Outcome::Silent => tr("{} did not answer. Smooth will try again").replace("{}", "Codex"),
        Outcome::Nothing => tr("It named no limits. Is it up to date and signed in with a plan?").into(),
    }
}

fn only(l: &mut List) -> Option<String> {
    let st = l.ui.st;
    if st.choice().is_empty() {
        return None;
    }
    l.drop(tr("Settings for"), "", st.only().map_or(tr("All screens"), |d| &d.name), Menu::Screens);
    st.only().filter(|_| l.entries.is_none()).map(|d| d.key.clone())
}
fn has_bar(l: &mut List, key: &str) -> bool {
    let st = l.ui.st;
    let all: Vec<String> = st.displays.iter().map(|d| d.key.clone()).collect();
    let bars = st.cfg.bar.bars(&all.iter().map(|k| k.as_str()).collect::<Vec<_>>());
    let on = bars.iter().any(|n| all[*n] == key);
    let screen = key.to_owned();
    let toggle = Act::Set(Rc::new(move |c| c.bar.toggle_screen(&screen, &all.iter().map(|k| k.as_str()).collect::<Vec<_>>())));
    l.switch(tr("Bar on this screen"), if on && bars.len() == 1 { tr("One screen always keeps its bar") } else { "" }, on, toggle);
    on
}
fn hiding(l: &mut List, now: Hide, set: impl Fn(Hide) -> Change) {
    let items = [(tr("Never"), Hide::Never), (tr("When in the way"), Hide::Covered), (tr("Always"), Hide::Always)];
    l.pick(tr("Hide by itself"), tr("Touch the screen edge to bring it back"), &items.map(|(name, h)| (name, now == h, set(h))));
}
fn hiding_note(l: &mut List, now: Hide) {
    match now {
        Hide::Never => {}
        Hide::Covered => l.note(tr("The bar leaves while a window reaches it. Notifications, codes and the volume still show up.")),
        Hide::Always => l.note(tr("Notifications, codes and the volume still show up.")),
    }
}

fn bar(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    if let Some(key) = only(l) {
        if has_bar(l, &key) {
            let (now, all) = (cfg.bar.hide_on(&key), cfg.bar.hide);
            hiding(l, now, |h| {
                let key = key.clone();
                Rc::new(move |c: &mut Config| c.bar.on_screen(&key, |s| s.hide = (h != all).then_some(h)))
            });
            hiding_note(l, now);
        }
        return;
    }
    l.section(tr("Position"));
    l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top, tr("Left") => Edge::Left, tr("Right") => Edge::Right));
    l.amount(tr("Distance from the edge"), &format!("{} px", cfg.bar.distance as u32), cfg.bar.distance / Bar::DISTANCE_MAX, Slide::Distance);
    l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
    if cfg.bar.all_screens {
        l.pick(
            tr("Open apps"),
            tr("On the bar of each screen"),
            picks!(cfg.bar.apps_on, bar.apps_on; tr("Every app") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
        );
    }
    hiding(l, cfg.bar.hide, |h| Rc::new(move |c: &mut Config| c.bar.hide = h));
    if cfg.bar.hide == Hide::Never {
        let ends = if cfg.bar.edge.upright() { tr("Maximised windows end beside it") } else { tr("Maximised windows end above it") };
        l.toggle(tr("Keep space for the bar"), ends, cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
    }
    hiding_note(l, cfg.bar.hide);
    if cfg.bar.hide != Hide::Never || st.choice().iter().any(|d| cfg.bar.hide_on(&d.key) != Hide::Never) {
        l.toggle(tr("Glow at the screen edge"), "", cfg.bar.edge_glow, |c| c.bar.edge_glow ^= true);
        l.toggle(tr("Thin line while hidden"), tr("Shows where the bar comes out, and turns amber when a program wants you"), cfg.bar.line, |c| c.bar.line ^= true);
        l.toggle(tr("Come out when a program wants you"), tr("And stay until you have looked at it"), cfg.bar.on_alert, |c| c.bar.on_alert ^= true);
    }
    l.section(tr("Layout"));
    let now = cfg.bar.arrangement();
    let ways = [(tr("Middle"), Arrangement::Middle), (tr("As in Windows"), Arrangement::Windows)];
    l.pick(tr("Islands"), "", &ways.map(|(name, to)| (name, now == Some(to), Rc::new(move |c: &mut Config| c.bar.arrange(to)) as Change)));
    l.pick(
        tr("Background behind the bar"),
        tr("One strip of glass from side to side"),
        picks!(cfg.bar.backing, bar.backing; tr("Off") => Backing::Off, tr("When maximised") => Backing::Filled, tr("Always") => Backing::Always),
    );
    let how = match cfg.bar.merge {
        Merge::Off => "",
        Merge::Hand => tr("Drop one onto another to join them"),
        Merge::All => tr("One piece, islands still move"),
    };
    l.pick(tr("Merge islands"), how, picks!(cfg.bar.merge, bar.merge; tr("Off") => Merge::Off, tr("By hand") => Merge::Hand, tr("All in one") => Merge::All));
    l.toggle(tr("Lock the layout"), tr("Islands and apps stay where they are"), cfg.bar.locked, |c| c.bar.locked ^= true);
    l.button(tr("Reset the layout"), tr("The islands you see at the start come back to their places"), tr("Reset"), Act::Set(Rc::new(|c| c.bar.reset_layout())));
    if !cfg.bar.edge.upright() {
        l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
    }
    l.pick(tr("Mouse wheel over the bar"), "", picks!(cfg.bar.scrolling, bar.scrolling; tr("Volume") => Scrolling::Volume, tr("Switch desktops") => Scrolling::Desktops));
}

fn islands(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    if let Some(key) = only(l) {
        if !has_bar(l, &key) {
            return;
        }
        l.section(tr("On the bar of this screen"));
        for i in cfg.bar.islands().filter(|i| *i != Island::Pill && (*i != Island::Tray || cfg.bar.has_tray())) {
            let (on, key) = (cfg.bar.is_on(i, &key), key.clone());
            let act = Act::Set(Rc::new(move |c: &mut Config| {
                c.bar.on_screen(&key, |s| {
                    s.without.retain(|x| *x != i);
                    s.without.extend(on.then_some(i));
                })
            }));
            let here = st.only().is_some_and(|d| d.monitor == l.ui.ctx.monitor);
            let sub = if here { l.room(i) } else { "" };
            l.switch(island_name(i), sub, on, act);
        }
        return;
    }
    l.section(tr("On the bar"));
    if !cfg.bar.locked {
        l.note(tr("Drag islands along the bar, or right click one to choose its place."));
    }
    for i in Island::ALL.iter().copied().filter(|i| *i != Island::Tray || cfg.bar.has_tray()) {
        let on = cfg.bar.zone(i).is_some();
        if !i.fixed() && i != Island::Tray {
            let (sub, to) = (l.room(i), (!on).then_some(Zone::Middle));
            l.switch(island_name(i), sub, on, Act::Set(Rc::new(move |c| c.bar.put(i, to))));
        }
        if on {
            about_island(l, i);
        }
    }
    if Island::ALL.iter().any(|i| i.meter() && cfg.bar.zone(*i).is_some()) && !cfg.bar.edge.upright() {
        l.pick(
            tr("Meters"),
            tr("Memory, processor and the like"),
            picks!(cfg.bar.meters, bar.meters; tr("Full") => Meters::Full, tr("Compact") => Meters::Compact, tr("Only the number") => Meters::Number),
        );
    }
    l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
    l.toggle(tr("An arrow for the other tray icons"), tr("Opens them next to the bar instead of in quick settings"), cfg.bar.tray_arrow, |c| {
        c.bar.tray_arrow ^= true;
        c.bar.place_tray();
    });
    for (id, name) in &cfg.bar.hidden_devices {
        let k = id.clone();
        l.button(name, tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| drop(c.bar.hidden_devices.remove(&k)))));
    }
    status(l);
    pill(l);
}

fn about_island(l: &mut List, i: Island) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match i {
        Island::Disk => {
            l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            if st.stats.disks.len() > 1 {
                let name = match cfg.bar.drives(&st.stats.disks, |d| d.letter) {
                    [d] => d.name(),
                    _ => tr("All together").into(),
                };
                l.drop(tr("Drive"), "", &name, Menu::Drive);
            }
        }
        Island::Network => {
            let id = &cfg.bar.adapter;
            let name = match st.adapters.iter().find(|a| a.id == *id) {
                _ if id.is_empty() => tr("Automatic"),
                Some(a) => &a.name,
                None if st.stats.adapter.is_empty() => tr("Not connected"),
                None => &st.stats.adapter,
            };
            l.drop(tr("Network adapter"), "", name, Menu::Adapter);
            let bytes = format!("{}{}", tr("MB"), tr("/s"));
            l.pick(tr("Speeds"), "", picks!(cfg.bar.bits, bar.bits; bytes.as_str() => false, tr("Mbps") => true));
        }
        Island::Gpu => {
            let (cards, card) = (st.cards(), cfg.bar.card.as_str());
            if cards.len() > 1 || !card.is_empty() {
                let name = match card {
                    "" => tr("Automatic"),
                    _ if cards.contains(&card) || cards.is_empty() => card,
                    _ => tr("Not connected"),
                };
                l.drop(tr("Card to show"), "", name, Menu::Card);
            }
            l.warn = cfg.bar.gpu == GpuShows::Temperature && card.is_empty() && st.stats.gpus.first().is_some_and(|g| g.celsius.is_none());
            let sub = if l.warn { tr("This card does not tell its temperature") } else { "" };
            l.pick(
                tr("On the graphics card island"),
                sub,
                picks!(cfg.bar.gpu, bar.gpu; tr("Load") => GpuShows::Load, tr("Video memory") => GpuShows::Memory, tr("Temperature") => GpuShows::Temperature),
            );
        }
        Island::Desktops => l.pick(tr("On the desktops island"), "", picks!(cfg.bar.desktops, bar.desktops; tr("Dots") => Desks::Dots, tr("Numbers") => Desks::Numbers)),
        _ => {}
    }
}

fn pill(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Pill"));
    let label = at_rest().into_iter().find(|r| r.0 == cfg.pill.at_rest).map_or("", |r| r.1);
    let about = if cfg.pill.at_rest == AtRest::Nothing { tr("It comes back for music, timers and notifications") } else { tr("What it shows while nothing is going on") };
    l.drop(tr("The pill at rest"), about, label, Menu::AtRest);
    match cfg.pill.at_rest {
        AtRest::Words => l.field(tr("Your own words"), tr("Without any, it greets you"), Field::Words, &super::bar::greeting(st)),
        AtRest::Weather if cfg.weather.town.is_none() && !cfg.weather.here => {
            l.button(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), tr("Choose"), Act::Open(What::Settings(Page::Feeds)))
        }
        _ => {}
    }
    l.toggle(tr("Music"), tr("What plays is listed below, so that you can leave it out"), cfg.pill.music, |c| c.pill.music ^= true);
    if cfg.pill.music {
        let mut all: Vec<&String> = cfg.pill.quiet.iter().chain(st.players.iter().map(|p| &p.app)).collect();
        all.sort();
        all.dedup();
        for app in all {
            let (on, app) = (!cfg.pill.quiet.contains(app), app.clone());
            let title = tr("Music from {}").replace("{}", &super::player::player_name(st, &app));
            l.switch(&title, "", on, Act::Set(Rc::new(move |c| if on { c.pill.quiet.push(app.clone()) } else { c.pill.quiet.retain(|q| *q != app) })));
        }
        l.toggle(tr("Keys for the music"), tr("Previous, pause and next while you point at the pill"), cfg.pill.keys, |c| c.pill.keys ^= true);
        l.toggle(tr("How far the song is"), tr("A thin line at the bottom of the pill"), cfg.pill.progress, |c| c.pill.progress ^= true);
    }
    if st.bright.is_some() {
        l.toggle(tr("Brightness"), tr("The pill shows it instead of the Windows bubble"), cfg.pill.brightness, |c| c.pill.brightness ^= true);
    }
    l.toggle(tr("Small changes"), tr("Caps Lock, Num Lock and another sound output show for a moment"), cfg.pill.changes, |c| c.pill.changes ^= true);
}

fn start(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Start"));
    let look = |to: StartButton| Act::Set(Rc::new(move |c: &mut Config| c.bar.start_button = to));
    let now = cfg.bar.start_button;
    let mut buttons = vec![
        (smooth_core::APP.to_string(), now == StartButton::Smooth, look(StartButton::Smooth)),
        (tr("Squares").into(), now == StartButton::Squares, look(StartButton::Squares)),
        (tr("Picture…").into(), now == StartButton::Picture, Act::ChooseIcon(super::bar::START.into())),
    ];
    if cfg.general.win_key {
        buttons.push((tr("No button").into(), now == StartButton::Hidden, look(StartButton::Hidden)));
    }
    l.choose(tr("Start button"), if now == StartButton::Hidden && cfg.general.win_key { tr("The Windows key still opens Start") } else { "" }, &buttons);
    l.toggle(tr("Use the Start menu of Windows"), if cfg.general.search_key { tr("Win+S still opens this one") } else { "" }, cfg.search.windows_start, |c| c.search.windows_start ^= true);
    let places = [(tr("At the pill"), StartAt::Pill), (tr("In the middle"), StartAt::Middle), (tr("At its button"), StartAt::Button)];
    let places = &places[cfg.bar.floats() as usize..];
    let now = places.iter().map(|p| p.1).find(|p| *p == cfg.search.start_at).unwrap_or(StartAt::Button);
    let put = |to: StartAt| -> Change { Rc::new(move |c: &mut Config| c.search.start_at = to) };
    l.pick(tr("Where Start opens"), "", &places.iter().map(|(name, to)| (*name, now == *to, put(*to))).collect::<Vec<_>>());
    l.pick(tr("Size of Start"), "", picks!(cfg.search.start_size, search.start_size; tr("Small") => StartSize::Small, tr("Normal") => StartSize::Normal, tr("Large") => StartSize::Large));
    l.toggle(tr("Show pinned apps"), "", cfg.search.pinned, |c| c.search.pinned ^= true);
    if cfg.search.pinned {
        l.button(tr("Pins of the Windows menu"), tr("Adds them to those here, once. What is in a folder comes as single apps"), tr("Take over"), Act::TakePins);
    }
    l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
    l.toggle(tr("Folders beside the power button"), tr("Documents, downloads and pictures"), cfg.search.places, |c| c.search.places ^= true);
    l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
    if !cfg.search.all_apps {
        return;
    }
    l.pick(tr("Arrange all apps"), "", picks!(cfg.search.apps_as, search.apps_as; tr("Grid") => AppsAs::Grid, tr("List") => AppsAs::List));
    if cfg.search.apps_as == AppsAs::List {
        l.toggle(tr("Folders of the Windows menu"), tr("Apps that Windows keeps together stay together"), cfg.search.folders, |c| c.search.folders ^= true);
    }
    for id in &cfg.search.hidden {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Hidden from Start"), tr("Show again"), Act::Set(Rc::new(move |c| c.search.hidden.retain(|x| *x != k))));
    }
}

fn status(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(island_name(Island::Status));
    let symbol = |l: &mut List, name: &str, s: Symbol| {
        let on = cfg.status.shows(s);
        l.switch(name, "", on, Act::Set(Rc::new(move |c| c.status.show(s, !on))));
    };
    let clock = cfg.status.shows(Symbol::Clock);
    symbol(l, tr("Clock"), Symbol::Clock);
    if clock {
        l.toggle(tr("Show seconds"), "", cfg.status.seconds, |c| c.status.seconds ^= true);
    }
    l.drop(tr("Date"), "", &date_name(st, cfg.status.date), Menu::Date);
    if clock && cfg.status.date != DateShows::Off {
        l.toggle(tr("Date below the time"), "", cfg.status.two_lines, |c| c.status.two_lines ^= true);
    }
    l.pick(tr("A click on the clock opens"), "", picks!(cfg.status.calendar, status.calendar; tr("Home") => false, tr("Calendar") => true));
    if cfg.weather.town.is_some() || cfg.weather.here {
        symbol(l, tr("Weather"), Symbol::Weather);
    }
    symbol(l, tr("Network"), Symbol::Network);
    symbol(l, tr("Sound"), Symbol::Sound);
    if st.battery.is_some() {
        symbol(l, tr("Battery"), Symbol::Battery);
        if cfg.status.shows(Symbol::Battery) {
            l.pick(
                tr("Battery percentage"),
                &tr("Low is {} or less").replace("{}", &smooth_core::i18n::percent(Status::LOW)),
                picks!(cfg.status.battery_percent, status.battery_percent; tr("Always") => Percentage::Always, tr("When low") => Percentage::Low, tr("Never") => Percentage::Never),
            );
        }
    }
    if !super::bar::opens_quick(st) {
        l.note(tr("Right-click the bar to open the quick settings."));
    }
    symbol(l, tr("Microphone in use"), Symbol::Microphone);
    symbol(l, tr("Camera in use"), Symbol::Camera);
    l.pick(
        tr("Keyboard language"),
        tr("Automatic: when there is more than one"),
        picks!(cfg.status.keyboard, status.keyboard; tr("Automatic") => Shows::Auto, tr("Always") => Shows::Always, tr("Never") => Shows::Never),
    );
    if cfg.status.keyboard != Shows::Never {
        l.toggle(tr("Name it in the pill"), tr("For a moment, when the language changes"), cfg.status.keyboard_pill, |c| c.status.keyboard_pill ^= true);
    }
}

fn apps(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("On the bar"));
    l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
    l.pick(tr("Several windows of an app"), "", picks!(cfg.bar.several, bar.several; tr("Minimise") => Several::Minimise, tr("Show all") => Several::Show, tr("An icon each") => Several::Apart));
    if cfg.bar.several == Several::Apart && !cfg.bar.edge.upright() {
        l.toggle(tr("Titles next to the icons"), tr("While there is room for them"), cfg.bar.titles, |c| c.bar.titles ^= true);
    }
    l.pick(tr("Scrolling over an app"), "", picks!(cfg.bar.wheel, bar.wheel; tr("Off") => Wheel::Nothing, tr("Its windows") => Wheel::Windows, tr("Volume") => Wheel::Volume));
    let n = cfg.bar.recent;
    l.amount(tr("Recently used apps"), &n.to_string(), n as f32 / Bar::RECENT_MAX as f32, Slide::Recent);
    l.toggle(tr("Recycle Bin"), tr("Behind the apps, to drop files on"), cfg.bar.recycle_bin, |c| c.bar.recycle_bin ^= true);
    l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
    l.toggle(tr("What apps offer in their menu"), tr("Recent folders and the like, on a right click"), cfg.bar.jumps, |c| c.bar.jumps ^= true);
    l.toggle(tr("Show badges on apps"), tr("Such as unread messages, or how far a copy is"), cfg.bar.badges, |c| c.bar.badges ^= true);
    if cfg.bar.several != Several::Apart {
        let which = picks!(cfg.bar.previews, bar.previews; tr("Always") => Previews::Always, tr("Several windows") => Previews::Several, tr("Off") => Previews::Never);
        l.pick(tr("Window previews"), tr("While pointing at an app"), which);
    }
    l.toggle(tr("Peek at windows"), tr("Shows a window while pointing at its preview, and the desktop at its button"), cfg.bar.peek, |c| c.bar.peek ^= true);
    for id in &cfg.bar.hidden_apps {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
    }
    l.section(tr("Icons of the apps"));
    let size = cfg.bar.icon_size;
    l.amount(tr("App icon size"), &format!("{} px", size as u32), (size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), Slide::IconSize);
    l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    if cfg.bar.magnify {
        let v = (cfg.bar.growth - Bar::GROWTH_MIN) / (Bar::GROWTH_MAX - Bar::GROWTH_MIN);
        l.amount(tr("How much they grow"), &smooth_core::i18n::percent((cfg.bar.growth * 100.0).round() as u8), v, Slide::Growth);
    }
    if cfg.look.style == MotionStyle::Springy {
        l.toggle(tr("Let icons hop"), tr("On a click, while an app starts and when it wants attention"), cfg.bar.hop, |c| c.bar.hop ^= true);
    }
    l.toggle(tr("Round off square icons"), "", cfg.bar.round_icons, |c| c.bar.round_icons ^= true);
    l.pick(tr("Marks under open apps"), "", picks!(cfg.bar.marks, bar.marks; tr("Dots") => Marks::Dots, tr("Lines") => Marks::Lines, tr("Off") => Marks::None));
    if cfg.general.alt_tab {
        l.section("Alt+Tab");
        l.pick(tr("Place on the screen"), "", picks!(cfg.switcher.place, switcher.place; tr("Middle") => SwitcherAt::Middle, tr("At the bar") => SwitcherAt::Bar));
        l.toggle(tr("Only windows of this screen"), tr("The one the pointer is on"), cfg.switcher.this_screen, |c| c.switcher.this_screen ^= true);
        l.toggle(tr("Choose only by click"), tr("Pointing at a window does not select it"), cfg.switcher.by_click, |c| c.switcher.by_click ^= true);
    }
    let closed = cfg.bar.always_show.iter().filter(|id| !st.left_out.iter().any(|a| a.0 == **id)).map(|id| (id, None));
    let apps: Vec<_> = st.left_out.iter().map(|(id, why)| (id, Some(*why))).chain(closed).collect();
    if !apps.is_empty() {
        l.section(tr("Always show"));
        l.note(tr("Windows of these apps stay out of the bar and Alt+Tab, as in Windows. Switch on the ones you miss."));
    }
    for (id, why) in apps {
        let (k, on) = (id.clone(), cfg.bar.always_show.contains(id));
        let sub = match why {
            Some(Aside::Asked) => tr("Asks to be left out"),
            Some(Aside::ClickThrough) => tr("Lets clicks through"),
            None => "",
        };
        l.switch(&st.app_name(id), sub, on, Act::Set(Rc::new(move |c| if on { c.bar.always_show.retain(|x| *x != k) } else { c.bar.always_show.push(k.clone()) })));
    }
}

fn quick(l: &mut List) {
    let st = l.ui.st;
    let there = |t: &Tile, wide| t.wide() == wide && super::quick::useful(st, *t);
    for (wide, title) in [(true, tr("Wide tiles")), (false, tr("Small tiles"))] {
        l.section(title);
        let shown: Vec<Tile> = st.cfg.quick.tiles.iter().copied().filter(|t| there(t, wide)).collect();
        for (i, t) in shown.iter().enumerate() {
            tile(l, *t, Some((i > 0, i + 1 < shown.len())));
        }
        for t in Tile::ALL.iter().filter(|t| there(t, wide) && !shown.contains(t)) {
            tile(l, *t, None);
        }
    }
    l.toggle(tr("Sticks and disks to eject"), tr("A line for each one, only while it is plugged in"), st.cfg.quick.drives, |c| c.quick.drives ^= true);
    l.section(tr("Sliders"));
    l.toggle(tr("Show percentages"), "", st.cfg.quick.percent, |c| c.quick.percent ^= true);
    l.toggle(tr("One brightness slider for all screens"), "", st.cfg.quick.all_screens, |c| c.quick.all_screens ^= true);
    l.toggle(tr("Sound after changing the volume"), "", st.cfg.quick.chime, |c| c.quick.chime ^= true);
}

fn tile(l: &mut List, t: Tile, places: Option<(bool, bool)>) {
    let name = super::quick::tile(t).1;
    let detail = if t == Tile::DarkMode { tr("Of Windows and the apps") } else { "" };
    let Some(r) = l.card(name, detail, 120.0) else { return };
    l.ui.toggle(r, ROW_PAD, ROW_RADIUS, places.is_some(), name, Act::Set(Rc::new(move |c| c.quick.toggle(t))));
    let Some((before, after)) = places else { return };
    let mut a = rect(r.right() - ROW_PAD - 122.0, r.cy() - 16.0, 68.0, 32.0);
    for (there, back, glyph, label) in [(before, true, g::UP, tr("Move up")), (after, false, g::DOWN, tr("Move down"))] {
        let b = a.cut_left(34.0).center(32.0, 32.0);
        if there {
            l.ui.icon_button(b, glyph, label, Act::Set(Rc::new(move |c| c.quick.step(t, back)))).detail = name.into();
        }
    }
}

const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 350.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#0091ff", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf", "#ffffff"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 29.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if *hex == "#ffffff" {
            l.ui.p.ring(r.cx(), r.cy(), 9.6, 1.0, 1.0, c.faint, c.faint);
        }
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    match u.split_once("://") {
        Some((_, rest)) => format!("{}/…", rest.split('/').next().unwrap_or(rest)),
        None => u.rsplit('\\').next().unwrap_or(u).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(glass: Glass, transparency: bool) -> (Vec<&'static str>, Vec<&'static str>) {
        let all = backgrounds(glass, transparency);
        (all.iter().map(|p| p.0).collect(), all.iter().filter(|p| p.1).map(|p| p.0).collect())
    }
    #[test]
    fn only_backgrounds_that_work_are_offered() {
        for (glass, name) in [(Glass::Live, "Live"), (Glass::Wallpaper, "Wallpaper"), (Glass::Solid, "Solid"), (Glass::Liquid, "Liquid")] {
            assert_eq!(names(glass, true), (vec!["Live", "Wallpaper", "Solid", "Liquid"], vec![name]));
            let drawn = if glass == Glass::Liquid { "Liquid" } else { "Solid" };
            assert_eq!(names(glass, false), (vec!["Solid", "Liquid"], vec![drawn]));
        }
    }
}
