use crate::ask::Audience;
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{floats, in_the_middle, movable, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::share::ShareField;
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::tempo::Tempo;
use crate::ui::g;
use crate::update::{Answer, Trouble};
use crate::views::{self, bar, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::genie::Way;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::blink::{self, Blinks};
use smooth_core::charge::{Charge, Kind, Warner};
use smooth_core::color::Color;
use smooth_core::config::{
    Again, Agents, AppsAs, AppsOn, Area, Backing, Config, DiskShows, Edge, Feel, Glass, GpuShows, Hide, Island, LaunchKey, Minimise, Scrolling, Showing, Shows, StartButton, Symbol, TellOn, Theme,
    Tile,
};
use smooth_core::edit::TextBox;
use smooth_core::feeds::Town;
use smooth_core::i18n::{pair, tr};
use smooth_core::jumps::{has_recent, Group};
use smooth_core::pace::Redress;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::charge::{self, Need};
use smooth_platform::place::Fix;
use smooth_platform::{audio, badges, index, keyboard, keys, media, net, nightlight, notify, power, scroll, stats, taskbar, tray, util, vault, wins};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{Error, Result};
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

mod charging;
mod desk;
mod place;
mod session;
mod spaces;
mod tiling;
mod updates;
mod wheel;
use charging::Charging;
use spaces::Seating;
use tiling::Tiler;
use updates::{Updating, RETRY};

fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Later,
    Ring,
    Watch,
    Clock,
    Stats,
    Pill,
    Song,
    Windows,
    Look,
    Cover,
    Rooms,
    Peek,
    Tip,
    Keys,
    StartGroup,
    StartScroll,
    Landed,
    Unhover,
    Passing,
    Paste,
    Land,
    Banner,
    Level,
    Rested,
    Blinks,
    Drives,
    Reveal,
    Guest,
    Hold,
    Haul,
    Hop,
    Switcher,
    Apps,
    Files,
    Index,
    Towns,
    Rescan,
    Share,
    Lyrics,
    Line,
    Weather,
    Place,
    Calendars,
    Github,
    Limits,
    Agents,
    Reread,
    Update,
    Install,
    Clean,
    Wheel,
    Pointer,
    Settle,
    Remember,
    Save,
    Restyle,
    Settled,
    Display,
    Trim,
    TrayClick,
    TrayMenu,
    Start,
    Answer,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

const PAINT_AGAIN: u32 = 8;
const GIVE_BACK: u32 = 3;
const GIVE_UP: Duration = Duration::from_secs(4);
const REST: u64 = 150;
const ASK: i64 = 600;
const ASK_OPEN: i64 = 60;
const TOLD: Duration = Duration::from_millis(3500);
const LOOK: u64 = 6 * 60 * 60_000;
const LOOKS: (u64, u64) = (50, 400);

const CONFIG: &str = "config.toml";
const TODOS: &str = "todos.json";
const OWN: &str = "events.json";
const STASH: &str = "stash.json";
const SCREEN: &str = "screen.json";
const CHOICES: &str = "choices.json";

#[derive(Default)]
struct AgentsOf {
    at: Vec<Option<(u64, SystemTime)>>,
    files: Vec<PathBuf>,
    looked: Option<Instant>,
    known: bool,
}

#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub alarms: bool,
    pub stash: bool,
    pub screen: bool,
    pub commands: bool,
    pub session: bool,
    pub notes: bool,
    pub habits: bool,
    pub subs: bool,
    pub watch: bool,
    pub choices: bool,
}

struct Passing {
    holder: isize,
    before: isize,
    known: Vec<isize>,
}

fn replace_pictures(have: &mut HashMap<isize, Rc<Bitmap>>, new: Vec<(isize, os::image::Pixels)>) -> bool {
    let same = new.len() == have.len() && new.iter().all(|(id, p)| have.get(id).is_some_and(|b| (b.w, b.h) == (p.w, p.h) && b.bgra == p.bgra));
    if !same {
        *have = new.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
    }
    !same
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Option<Sender<notify::Cmd>>,
    pub phone: Option<smooth_platform::phone::Service>,
    pub share: Option<smooth_platform::share::Service>,
    pub mail: crate::mail::Posts,
    pub badges: Option<Sender<notify::Cmd>>,
    pub keyboard: Option<Sender<keyboard::Ask>>,
    pub desks: Option<os::desks::Watch>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<stats::Ask>>,
    pub charge: Sender<charge::Cmd>,
    pub clips: Sender<()>,
    pub loader: Loader,
    pub index: smooth_platform::index::Index,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Run {
    pub trial: bool,
    pub hands_off: bool,
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Tempo,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u64,
    pub switched: u32,
    watched: (net::Watch, bool),
    timers: Vec<(Tick, Instant)>,
    next_track: Option<media::Track>,
    pub unsaved: Unsaved,
    writer: store::Writer,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    used_up: HashMap<(String, String, i64), f32>,
    still: HashSet<isize>,
    charging: Charging,
    seating: Seating,
    tiler: Tiler,
    keeper: Option<smooth_core::session::Keeper>,
    pub away: HashSet<u32>,
    sources: Vec<(String, Option<os::files::Watch>)>,
    agents: [AgentsOf; Maker::ALL.len()],
    pub unanswered: Option<(String, isize)>,
    blinks: Blinks<(isize, u32)>,
    pub hover: Option<(isize, Slot, Option<Place>)>,
    pub dropping: bool,
    pub edge: Option<(isize, Slot)>,
    pub peeked: Option<isize>,
    pub pointer: Option<(isize, f32, f32)>,
    worn: Option<desk::Worn>,
    pub last: (i32, i32),
    pub beat: Option<(crate::take::Beat, bool)>,
    pub late: Option<(isize, i32, i32)>,
    pub guest: Option<(i32, i32)>,
    pub switch_cursor: Option<(i32, i32)>,
    pub opened: Option<((i32, i32), Instant)>,
    pub switch_on: isize,
    pub finger: Option<crate::input::Touching>,
    pub touched: Option<((i32, i32), Instant)>,
    pub keyboard: Option<isize>,
    pub turned: i32,
    pub steps: smooth_core::wheel::Steps,
    pub flipped: Option<(isize, Instant)>,
    pub landing: Vec<crate::surface::DragIcon>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    pub focus_name: String,
    pub renamed_from: Option<(isize, Slot, Place)>,
    pub key_used: bool,
    pub soft: bool,
    pub within: bool,
    finding: bool,
    pub trying: Option<Feel>,
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    pub revealed: Option<isize>,
    left: Option<Instant>,
    pub game: bool,
    pub visible: bool,
    xbox: bool,
    explorer: isize,
    rooms: taskbar::Rooms,
    looks: u32,
    listening: Option<String>,
    mixing: bool,
    used: (String, i64),
    said: (String, Instant),
    failed: u32,
    unpainted: u32,
    blank: Option<Instant>,
    broken: Option<Error>,
    told: Option<String>,
    pub tray_click: Option<(usize, Instant)>,
    pub tray_hover: tray::Hover,
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    pub recent: Vec<isize>,
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    pub theirs: crate::start::Theirs,
    bubble: (isize, smooth_core::bubble::Bubble),
    output: String,
    banner: smooth_core::banner::Banner,
    pub sketch: Option<u64>,
    pub taking: Option<crate::clips::Taking>,
    pub reveal: bool,
    pub written: Option<usize>,
    apps_at: Option<Instant>,
    apps_again: Vec<u64>,
    config_at: Option<SystemTime>,
    memory: Memory,
    updating: Updating,
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

pub fn genies(c: &Config) -> bool {
    c.look.minimise == Minimise::Genie && util::captures()
}
fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let config_at = written(&file(CONFIG));
        let cfg = Config::load(&file(CONFIG));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file(TODOS));
        st.own = store::load(&file(OWN));
        st.alarms = store::load(&file("alarms.json"));
        st.tools.load(file);
        st.stash = store::load_with(&file(STASH), vault::unseal);
        st.stash.most = Some(st.cfg.feeds.remember);
        st.commands = store::load(&file("commands.json"));
        st.screen = store::load(&file(SCREEN));
        st.choices = store::load(&file(CHOICES));
        st.contrast = util::contrast();
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        st.installed = crate::install::installed();
        media::quiet(&st.cfg.pill.quiet);
        let to = Services {
            audio: audio::start(link.post(Msg::Sound), link.post(Msg::AppVolume)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), link.post(|()| Msg::Device)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            phone: st.cfg.phone.on.then(|| crate::phone::start(&link)),
            share: st.cfg.share.on.then(|| crate::share::start(&link, &st.cfg.share)),
            mail: Default::default(),
            badges: st.cfg.bar.badges.then(|| badges::start(link.post(Msg::Numbers))),
            keyboard: None,
            desks: None,
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            charge: charge::start(link.post(Msg::Charges)),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            index: smooth_platform::index::start(link.post(Msg::Index)),
        };
        let writer = {
            let link = link.clone();
            store::Writer::new(move |p| link.send(Msg::NotSaved(p.to_path_buf())))
        };
        let mut a = App {
            gfx,
            st,
            motion: Tempo::new(&Default::default(), false, false),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            switched: 0,
            watched: Default::default(),
            timers: vec![],
            next_track: None,
            unsaved: Unsaved::default(),
            writer,
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            still: HashSet::new(),
            charging: Charging::default(),
            seating: Seating::default(),
            tiler: Tiler::default(),
            keeper: None,
            away: HashSet::new(),
            sources: vec![],
            agents: Default::default(),
            unanswered: None,
            blinks: Default::default(),
            hover: None,
            edge: None,
            dropping: false,
            peeked: None,
            pointer: None,
            worn: None,
            last: (0, 0),
            beat: None,
            late: None,
            guest: None,
            switch_cursor: None,
            opened: None,
            switch_on: 0,
            finger: None,
            touched: None,
            keyboard: None,
            key_used: false,
            turned: 0,
            steps: Default::default(),
            flipped: None,
            landing: vec![],
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            renamed_from: None,
            soft: false,
            within: false,
            finding: false,
            trying: None,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            left: None,
            game: false,
            xbox: false,
            explorer: taskbar::main_bar(),
            rooms: taskbar::Rooms::now(),
            visible: true,
            looks: 0,
            listening: None,
            mixing: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            unpainted: 0,
            blank: Some(Instant::now()),
            broken: None,
            told: None,
            tray_click: None,
            tray_hover: Default::default(),
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            theirs: Default::default(),
            bubble: Default::default(),
            output: String::new(),
            banner: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            written: None,
            apps_at: None,
            apps_again: vec![],
            config_at,
            memory: store::load(&crate::update::memory_file()),
            updating: Updating::default(),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        a.banners();
        wins::watch(a.link.post(Msg::Windows));
        a.call_start();
        wins::watch_xbox(a.link.post(Msg::Xbox));
        os::privacy::watch(a.link.post(Msg::InUse));
        if a.st.cfg.alerts.downloads {
            os::downloads::watch(a.link.post(Msg::Downloaded));
        }
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        let link = a.link.clone();
        std::mem::forget(os::files::watch(&util::data_dir(), move || link.send(Msg::DataChanged)));
        a.watch_sources();
        a.refresh_apps();
        os::wallpaper::watch(a.link.post(|()| Msg::DesktopChanged));
        a.wallpaper();
        a.power();
        a.mail_switched();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.after(Tick::Index, 8000);
        a.keep_windows();
        a.look_at_keyboard();
        a.look_for_drives();
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    fn settle(&mut self) -> Option<Instant> {
        let waits = if matches!(self.grab, crate::input::Grab::Sheet(_)) { topic::STATS | topic::APPS | topic::ICONS | topic::TRAY } else { 0 };
        if self.dirty & !waits != 0 {
            if self.dirty & topic::TRAY != 0 {
                self.check_tray();
            }
            self.tell();
            self.aside();
            let dirty = self.dirty & !waits;
            self.dirty &= waits;
            self.refresh(dirty);
            if self.renew_tip() {
                self.refresh(topic::VIEW);
            }
        }
        if self.peeked.is_some_and(|h| !self.looks_at(h)) {
            self.end_peek();
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.fetch();
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn tell(&mut self) {
        let news = self.st.cfg.bar.edge.upright().then(|| self.st.pill_news()).flatten();
        if news != self.told {
            self.st.told_until = news.is_some().then(|| Instant::now() + TOLD);
            self.told = news;
        }
    }

    fn paint(&mut self, dirty: u64) -> Option<Error> {
        let mut failed = None;
        for s in &mut self.screens {
            failed = s.refresh(&self.st, self.motion, &self.shown, dirty).err().or(failed);
        }
        failed
    }
    fn refresh(&mut self, dirty: u64) {
        let mut whole = dirty == topic::ALL;
        let mut failed = self.paint(dirty);
        if failed.is_some() && self.gfx.recover() {
            self.restyle();
            (failed, whole) = (self.paint(topic::ALL), true);
        }
        self.blank = self.blank.filter(|_| failed.is_some() && self.screens.iter().all(|s| s.bar.is_empty()));
        match failed {
            None if whole => self.unpainted = 0,
            Some(e) if self.blank.is_some_and(|since| since.elapsed() > GIVE_UP) => {
                self.broken = Some(e);
                self.quit();
            }
            Some(_) if self.blank.is_some() => self.after(Tick::Restyle, 250),
            Some(_) if self.unpainted < PAINT_AGAIN => {
                self.after(Tick::Restyle, 250 << self.unpainted);
                self.unpainted += 1;
            }
            _ => {}
        }
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.each(cx, |cx, p, w| p.reveal(cx, w)));
            }
        }
        if let Some(i) = self.written.take().and_then(|k| self.st.agenda(self.st.day).iter().position(|e| e.4 == Some(k))) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal_event(cx, &what, i)
                });
            }
        }
        self.check_focus();
        self.demand();
        self.aim();
        crate::uia::publish(self);
    }

    fn fetch(&mut self) {
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
    }

    fn shows(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && s.bar.iter().any(|b| which(b.0)))
    }
    fn demand(&mut self) {
        self.media_keys();
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        if let Some(ms) = measure_every(self.shows(Island::meter), widget.is_some_and(Island::meter), self.game, self.looks) {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            if std::mem::take(&mut self.looks) > 0 {
                let _ = self.to.stats.send(None);
            }
        }
        if !(self.st.cfg.status.seconds && self.st.cfg.status.shows(Symbol::Clock) && self.shows(|i| i == Island::Status)) {
            self.cancel(Tick::Clock);
        } else if !self.waiting(Tick::Clock) {
            self.after(Tick::Clock, 0);
        }
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        self.ask_charge(bar);
        self.watch(widget == Some(Island::Stopwatch), bar);
        self.phone_look();
        self.share_look();
        let mixing = match self.panel() {
            Some(What::Quick(Quick::Sound) | What::Widget(Island::Music)) => true,
            Some(What::Quick(Quick::Main)) => self.st.mixer,
            Some(What::Home) => self.st.cfg.home.media && self.st.track.is_some(),
            _ => false,
        };
        if mixing != std::mem::replace(&mut self.mixing, mixing) {
            let _ = self.to.audio.send(audio::Cmd::Watch(mixing));
        }
        if self.st.cfg.bar.zone(Island::Desktops).is_none() && self.st.cfg.bar.scrolling != Scrolling::Desktops {
            self.to.desks = None;
        } else if self.to.desks.is_none() {
            self.to.desks = os::desks::watch(self.link.post(Msg::Desks));
        }
        let card = self.music_card();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64;
            self.after(Tick::Second, if ms > 988 || left.is_zero() { 1 } else { ms + 2 });
        } else if (card || self.progress()) && playing {
            self.after(Tick::Second, 1000);
        }
        self.call_clock();
        self.lyrics_look();
        self.schedule();
        let light = self.tells_brightness();
        smooth_platform::indicator::replace(light, || self.link.post(Msg::Brightness));
        let now = Instant::now();
        let st = &self.st;
        let ends = [
            st.volume_until,
            st.keyboard_until,
            st.song_until,
            st.told_until,
            st.light.map(|l| l.1),
            st.hint.as_ref().map(|h| h.until),
            st.toast.as_ref().and_then(|t| t.until),
            st.code.as_ref().map(|c| c.until),
            st.code_grows_old(),
            st.shot.map(|s| s.until),
            st.talk.as_ref().map(|t| t.news),
            st.gives_way(),
        ];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let wave = self.st.keys.is_some() || self.screens.iter().any(|s| s.has_wave());
        let dance = self.visible && playing && !self.motion.reduced && !self.st.saving() && wave;
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen::<os::audio::Bars>(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Landed => self.landing.clear(),
            Tick::StartScroll => self.scroll_pins(),
            Tick::StartGroup => self.arm_start_group(),
            Tick::Minute => {
                let was = std::mem::replace(&mut self.st.now, util::local_now());
                let was_day = was.div_euclid(86_400);
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.ring_what_is_due();
                if self.st.now.div_euclid(86_400) != was_day {
                    self.dirty |= topic::GITHUB;
                    if !self.st.cfg.feeds.github.is_empty() {
                        self.later(Tick::Github, 0);
                    }
                }
                self.power();
                self.look_at_keyboard();
                self.screen_time();
                crate::live::keep(&self.st.cfg, None);
                self.expire_clips();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Later => self.plan_tick(),
            Tick::Ring => self.ring_tick(),
            Tick::Watch => self.dirty |= topic::TOOLS,
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECOND;
                let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
                self.after(Tick::Clock, 1005 - into as u64);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.over()) {
                    self.timer_done();
                }
                let song = self.progress() || self.music_card();
                self.dirty |= topic::TIMER | if song { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let (disk, gpu) = (self.shows(|i| i == Island::Disk), self.shows(|i| i == Island::Gpu));
                let (disks, card) = (widget == Some(Island::Disk), widget == Some(Island::Gpu));
                let ask = stats::Ask {
                    disks: disks || disk,
                    disk_activity: disks || disk && self.st.cfg.bar.disk == DiskShows::Activity,
                    adapter: self.st.cfg.bar.adapter.clone(),
                    gpu: card || gpu,
                    card: self.st.cfg.bar.card.clone(),
                    celsius: card || gpu && self.st.cfg.bar.gpu == GpuShows::Temperature,
                    top: match widget {
                        Some(Island::Memory) => Some(stats::By::Memory),
                        Some(Island::Cpu) => Some(stats::By::Cpu),
                        Some(Island::Gpu) => Some(stats::By::Gpu),
                        _ => None,
                    }
                    .map(|by| (by, self.st.wins.iter().map(|w| w.pid).collect())),
                };
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Song => {
                let t = self.next_track.take();
                self.track(t);
            }
            Tick::Pill => {
                let now = Instant::now();
                let held = matches!(self.hover, Some((_, Slot::Notice, _)));
                if let Some(t) = self.st.toast.as_mut().filter(|t| held && t.over(now)) {
                    t.until = Some(now + crate::clips::LINGER);
                }
                if self.st.toast.as_ref().is_some_and(|t| t.over(now)) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Banner => {
                if self.banner.missed() {
                    wins::let_banner();
                }
            }
            Tick::Level => self.level(),
            Tick::Rested => crate::uia::publish(self),
            Tick::Windows => {
                self.windows();
                self.look_around();
                self.launch_key();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.panel().is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                let own = self.screens.len() > 1 && self.st.cfg.bar.apps_on != AppsOn::Everywhere;
                if own && self.st.wins.iter().any(|w| wins::monitor_of(w.hwnd) != w.monitor) {
                    self.windows();
                }
                self.look_around();
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                if self.to.keyboard.is_some() {
                    self.look_at_keyboard();
                }
                self.after(Tick::Look, self.pause());
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Keys if !matches!(self.grab, crate::input::Grab::None) => self.after(Tick::Keys, 140),
            Tick::Keys => {
                if let Some((monitor, width)) = self.over_music() {
                    self.st.keys = Some(Keys { monitor, width, hold: false });
                    self.dirty |= topic::PILL;
                }
            }
            Tick::Unhover => {
                if self.preview_menu() {
                    self.close_menu();
                } else if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                self.look_around();
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Guest => {
                self.guest = None;
                win::guest_left();
                for n in 0..self.screens.len() {
                    self.point(n, None);
                }
                self.look_around();
            }
            Tick::Hold => self.finger_held(),
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                if let Some(q) = self.st.files_wanted() {
                    if self.st.cfg.search.everything && !self.st.sifts() {
                        jobs::files(&self.link, q, Some(self.to.index.clone()));
                    } else {
                        self.to.index.find(q);
                    }
                }
            }
            Tick::Index if self.st.cfg.search.files => self.to.index.send(index::Cmd::Start),
            Tick::Index => self.to.index.send(index::Cmd::Stop),
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                } else {
                    self.forget_towns();
                }
            }
            Tick::Share => self.share_tick(),
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                let w = &self.st.cfg.weather;
                if w.here || w.town.is_some() {
                    self.after(Tick::Weather, 30 * 60_000);
                }
                self.ask_weather();
                if self.st.cfg.weather.here && self.st.place != Some(Fix::Refused) {
                    self.find_me(false);
                }
            }
            Tick::Lyrics => self.lyrics_ask(),
            Tick::Line => self.dirty |= topic::MEDIA,
            Tick::Place => self.look_for_place(),
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    let minutes = if self.st.cfg.bar.zone(Island::Github).is_some() { 15 } else { 60 };
                    self.after(Tick::Github, minutes * 60_000);
                }
            }
            Tick::Limits => {
                let open = self.panel() == Some(&What::Widget(Island::Ai));
                let by = match self.panel() {
                    Some(What::Widget(Island::Ai) | What::Settings(Page::Ai)) => Audience::Panel,
                    _ if self.shows(|i| i == Island::Ai) => Audience::Bar,
                    _ => Audience::Nobody,
                };
                jobs::limits(&self.link, &self.st.cfg.ai, by);
                let on_bar = self.st.cfg.bar.zone(Island::Ai).is_some();
                if self.st.cfg.ai.claude && self.st.claude_ready && (open || on_bar) {
                    jobs::ask_claude(&self.link, &self.st.cfg.ai, if open { ASK_OPEN } else { ASK });
                }
                self.after(Tick::Limits, if on_bar { 60_000 } else { 600_000 });
            }
            Tick::Agents => {
                Maker::ALL.into_iter().for_each(|by| self.look_at_agents(by));
                if self.st.cfg.alerts.any_agents() {
                    self.after(Tick::Agents, self.pause());
                }
            }
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        crate::update::look(&self.link);
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Install => self.install_when_undisturbed(),
            Tick::Clean if self.st.update.busy() || self.updating.holds() => {}
            Tick::Clean => crate::update::clean(&crate::install::exe()),
            Tick::Wheel => self.watch_wheel(),
            Tick::Settle => self.settle_windows(),
            Tick::Remember => self.remember(),
            Tick::Save => self.save(),
            Tick::Reread => self.reread(),
            Tick::Restyle => self.restyle(),
            Tick::Settled if matches!(self.grab, crate::input::Grab::Slide(..)) => self.after(Tick::Settled, 300),
            Tick::Settled => {
                if let Some(size) = self.st.size.take() {
                    self.set(|c| c.general.size = size);
                }
                self.reserve();
                self.look_around();
            }
            Tick::Display => self.rebuild(),
            Tick::Pointer => self.wear_pointer(),
            Tick::Rooms if !taskbar::calm(Duration::from_millis(100)) => self.after(Tick::Rooms, 100),
            Tick::Rooms => self.rooms.follow(),
            Tick::Drives => self.look_for_drives(),
            Tick::Trim => {
                if self.panel().is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_) | What::Widget(Island::Tray))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Start => self.replace_start(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.bring_any(&id);
                }
            }
            Tick::Blinks => {
                if self.blinks.rest(Instant::now()) {
                    self.after(Tick::Blinks, blink::REST.as_millis() as u64);
                }
                let blinks = &self.blinks;
                self.st.blinking.retain(|_, i| blinks.on(&(i.hwnd, i.uid)));
                self.dirty |= topic::APPS;
            }
        }
    }

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                if on || self.screens.iter().any(|s| s.input != h && s.input == wins::foreground()) {
                    return;
                }
                if self.tray_click.is_some() {
                    return;
                }
                if !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.what != What::Switcher) {
                    self.close(false);
                } else {
                    self.close_menu();
                }
                if self.shown.panel.is_none() && matches!(self.window(), Some(What::Settings(_) | What::Storage)) {
                    self.set_field(None);
                    self.show_focus(None);
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                if what == 0x14 {
                    self.wallpaper();
                }
                if what == SPI_SETCURSORS.0 {
                    self.wear_again();
                }
                if what == 0x2F && !self.run.trial {
                    self.later(Tick::Rooms, 200);
                }
                let dark = util::all_dark();
                if std::mem::replace(&mut self.st.all_dark, dark) != dark {
                    self.dirty |= topic::POWER;
                }
                let (look, contrast) = (util::system_look(), util::contrast());
                if (look, contrast) != (self.st.look, self.st.contrast) {
                    (self.st.look, self.st.contrast) = (look, contrast);
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.region();
                self.look_at_keyboard();
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Plugged => self.after(Tick::Drives, 500),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                self.plan_wakes();
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.phone_announce();
                self.share_announce();
                self.mail_wake();
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.look_at_keyboard();
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.any_agents() {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Saver(bit, on) => {
                let was = self.st.saving();
                self.st.saver = self.st.saver & !bit | if on { bit } else { 0 };
                if self.st.saving() != was {
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
            }
            Ev::Plan => {
                let _ = self.to.power.send(power::Pick::Refresh);
            }
            Ev::Brightness(v) => {
                let was = self.st.bright.replace(v);
                smooth_platform::indicator::told(v, was.is_some_and(|b| b != v));
                if matches!(self.panel(), Some(What::Quick(_))) && !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if was.is_none() {
                    self.dirty |= topic::VIEW;
                }
            }
            Ev::Explorer => {
                let now = taskbar::main_bar();
                if now != 0 && std::mem::replace(&mut self.explorer, now) != now {
                    smooth_platform::indicator::wake();
                    if !self.run.trial {
                        taskbar::cover_again();
                    }
                    for s in &mut self.screens {
                        s.forget_strip();
                    }
                    self.reserve();
                }
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save_now();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Wallpaper) => self.wallpaper(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Todo(c) => self.todo_told(&c),
            Ev::Drop(h, load, at, files, pictures, text) => self.dropped(h, load, at, files, pictures, text),
            Ev::Drag(h, load, at) => self.dragged(h, load, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        const LANGUAGE: u32 = 8;
        if code == LANGUAGE {
            return self.look_at_keyboard();
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&self.st.icon_of(&id, h), Poke::Hop(LEAP));
                    self.flashes(&id);
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            let full = wins::fullscreen(wins::foreground());
            for s in self.screens.iter().filter(|s| full != Some(s.m.id)) {
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.stir();
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    fn look_for_drives(&self) {
        if self.st.cfg.quick.drives {
            jobs::drives(&self.link);
        }
    }
    pub fn look_at_keyboard(&mut self) {
        let on = self.st.cfg.status.keyboard != Shows::Never && self.st.cfg.status.names_keyboard(&keyboard::ids());
        let seen = on && self.visible && !self.game;
        let two_ways = self.st.keyboard.layouts.iter().any(|l| smooth_core::keyboard::writes_two_ways(l.id));
        keys::LANGUAGE.store(seen as u8 + (seen && two_ways) as u8, Relaxed);
        if !on {
            if self.to.keyboard.take().is_some() {
                self.st.keyboard = Default::default();
                self.dirty |= topic::KEYBOARD;
            }
            return;
        }
        if seen {
            let window = if self.shown.menu.is_some() && self.before != 0 { self.before } else { wins::foreground() };
            self.ask_keyboard(keyboard::Ask::Look(window));
        }
    }
    fn ask_keyboard(&mut self, a: keyboard::Ask) {
        let to = self.to.keyboard.get_or_insert_with(|| keyboard::start(self.link.post(Msg::Keyboard)));
        let _ = to.send(a);
    }
    pub fn type_with(&mut self, window: isize, id: isize) {
        self.ask_keyboard(keyboard::Ask::Choose(window, id));
    }
    pub fn next_layout(&mut self, by: i32) {
        self.ask_keyboard(keyboard::Ask::Next(wins::foreground(), by));
    }
    fn typed_with(&mut self, now: keyboard::Now) {
        let was = std::mem::replace(&mut self.st.keyboard, now);
        let now = &self.st.keyboard;
        if self.st.cfg.status.keyboard_pill && was.id != 0 && was.id != now.id && was.window == now.window {
            let name = now.layout().map_or(String::new(), |l| l.name.clone());
            self.st.hush();
            self.st.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
            crate::uia::announce(self, &name);
        }
        if self.st.keyboard.refused {
            self.say(tr("Keyboard language"), tr("That did not work"));
        }
        self.dirty |= topic::KEYBOARD;
    }
    fn stir(&mut self) {
        self.screens.iter_mut().for_each(|s| s.stir());
    }
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    pub fn unfold(&mut self, h: isize) {
        let out = wins::minimized(h) && wins::place_of(util::hwnd(h)).is_some_and(|seen| self.genie(h, seen, Way::Out));
        if !out {
            wins::activate(h);
        }
    }
    pub fn pull_up(&mut self, h: isize) {
        let out = self.behind(h) && wins::place_of(util::hwnd(h)).is_some_and(|seen| self.genie(h, seen, Way::Out));
        if !out {
            self.unfold(h);
        }
    }
    fn behind(&self, h: isize) -> bool {
        let place = |h: isize| wins::place_of(util::hwnd(h));
        let Some(a) = place(h).filter(|_| h != self.st.active && !wins::minimized(h)) else { return false };
        let over = |b: Rect| a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
        self.st.wins.iter().take_while(|w| w.hwnd != h).any(|w| !w.minimized && place(w.hwnd).is_some_and(over))
    }
    pub fn genie(&mut self, h: isize, seen: Rect, way: Way) -> bool {
        if !genies(&self.st.cfg) || self.game {
            return false;
        }
        let Some(app) = self.st.owner.get(&h) else { return false };
        let time = self.motion.area(Area::Minimise).genie();
        let on = util::monitor_at(seen.cx() as i32, seen.cy() as i32);
        self.screens.iter_mut().find(|s| s.m.id == on).is_some_and(|s| s.genie(&self.st, time, h, seen, app, way))
    }
    fn aim(&self) {
        let to_icon = !genies(&self.st.cfg);
        let ours = to_icon && self.st.cfg.general.replace_taskbar && !self.run.trial && self.visible && !self.game;
        let at = |w: &wins::Win| {
            let monitor = if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main };
            let icon = self.screens.iter().find(|s| s.m.id == monitor)?.icon(self.st.owner.get(&w.hwnd)?)?;
            Some((w.hwnd, icon))
        };
        win::aim(self.st.wins.iter().filter(|_| ours).filter_map(at).collect());
    }
    pub fn poke(&mut self, id: &str, p: Poke) {
        let p = if self.st.cfg.bar.hop { p } else { Poke::Up };
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.pages().try_for_each(|page| page.poke(cx, id, p)));
        }
    }
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    fn activated(&mut self) {
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            if let Some(id) = self.st.owner.get(&h) {
                self.st.blinking.remove(id);
            }
            self.dirty |= topic::APPS;
            self.keep_look();
        }
        self.used.0 = self.st.owner.get(&h).map(|id| self.st.profile(id).map_or(id, |p| &p.app).clone()).unwrap_or_default();
    }

    fn track(&mut self, t: Option<media::Track>) {
        let st = &mut self.st;
        match t.as_ref().and_then(|t| t.cover.as_ref()) {
            Some(p) if st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, p)) => {}
            Some(p) => {
                let tint = smooth_core::color::tones(&p.rgba());
                st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
            }
            None => st.cover = None,
        }
        if let Some(d) = st.song_news(t.as_ref()).filter(|_| st.keys.is_none()) {
            st.song_until = Some(Instant::now() + d);
            for s in &self.screens {
                s.land(self.motion.area(Area::Notices));
            }
        }
        st.silent = t.as_ref().filter(|t| !t.playing).map(|_| st.silent.unwrap_or_else(Instant::now));
        st.track = t;
        self.dirty |= topic::MEDIA;
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                if st.between_songs(t.as_ref(), self.shown.panel.is_some() || st.keys.is_some()) {
                    self.next_track = t;
                    self.after(Tick::Song, 350);
                } else {
                    self.cancel(Tick::Song);
                    self.track(t);
                }
            }
            Msg::Lyrics(song, lines) => self.lyrics_came(song, lines),
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    smooth_platform::indicator::volume_ends(s.volume <= 0.0 || s.volume >= 1.0);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    let there = std::mem::replace(&mut self.output, self.st.sound.device.clone());
                    if let Some(d) = self.st.sound.devices.iter().find(|d| !there.is_empty() && d.id != there && d.id == self.st.sound.device) {
                        let (glyph, name) = (if d.headphones { g::HEADPHONES } else { g::SPEAKER }, d.name.clone());
                        self.hint(glyph, &name, "");
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Desktop(c) => self.desktop_clicked(c),
            Msg::DesktopDone(true) => {}
            Msg::DesktopDone(false) => self.say(tr("Desktop"), tr("That did not work")),
            Msg::AppVolume(v) => {
                self.volume_shown();
                self.st.volume_of = Some(v);
            }
            Msg::Device => {
                if self.waiting(Tick::Rescan) {
                    self.after(Tick::Rescan, 1500);
                }
            }
            Msg::Brightness(v) => {
                if self.tells_brightness() {
                    self.brightness_shown(v);
                }
            }
            Msg::Net(mut n) => {
                if n.switched != self.switched {
                    n.keep_switches(&st.net);
                }
                if st.net != n {
                    let moved = n.online && (st.net.online, &st.net.name) != (true, &n.name);
                    st.net = n;
                    self.dirty |= topic::NET;
                    if moved {
                        self.phone_announce();
                        self.share_announce();
                        self.mail_wake();
                    }
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Charges(v) => self.charged(v),
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
                self.call_look();
            }
            Msg::Xbox(on) => {
                if self.xbox != on {
                    self.xbox = on;
                    self.reserve();
                    self.look_around();
                }
            }
            Msg::Keyboard(now) if self.to.keyboard.is_some() => self.typed_with(now),
            Msg::Keyboard(_) => {}
            Msg::Desks(d) => {
                self.st.desks = d;
                self.dirty |= topic::APPS;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Phone(e) => self.phone(e),
            Msg::Mail(n, address, e) => self.mail(n, address, e),
            Msg::ForPhone(id, path) => self.phone_file(id, path),
            Msg::Share(e) => self.share(e),
            Msg::ToShare(to, monitor, load) => self.share_give(to, monitor, load),
            Msg::Tray(e) => self.tray(e),
            Msg::Numbers(n) => {
                st.numbers = n;
                self.dirty |= topic::APPS;
            }
            Msg::NotSaved(p) => self.not_saved(&p),
            Msg::Windows(wins::Change::List) => {
                self.stir();
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Gone(h, seen)) => {
                self.genie(h, seen, Way::In);
                self.stir();
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Dropped(h)) => {
                self.dropped_window(h);
                self.stir();
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Foreground) => {
                self.launch_key();
                self.tray_foreground(false);
                self.replace_start();
                self.look_at_keyboard();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => {
                self.stir();
                if self.st.cfg.bar.hide == Hide::Covered {
                    self.after(Tick::Look, 60);
                }
            }
            Msg::Windows(wins::Change::Banner) => {
                self.to.notes(notify::Cmd::Look);
                if self.banner.shown(Instant::now()) {
                    wins::let_banner();
                }
                self.later(Tick::Banner, 2500);
            }
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                st.gpu.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= if matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_))) {
                    topic::STATS
                } else {
                    views::bar::meters(st).iter().zip(&was).filter(|(now, was)| now != was).fold(views::bar::curves(st), |all, (m, _)| all | m.0)
                };
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Pictures(all, text) => self.pictures(all, text),
            Msg::Downloaded(d) => self.downloaded(d),
            Msg::Dragged => self.drag_on(),
            Msg::Beat => self.beat(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::Dropped(all, after) => self.pin_dropped(&all, after.as_deref()),
            Msg::Icon(k, p) => {
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::StartPins(v) => {
                let v = v.unwrap_or_default();
                if v.is_empty() {
                    return self.say(tr("That did not work"), tr("Windows does not tell what is pinned there"));
                }
                let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                let shared = shared(&st.apps);
                let ids: Vec<String> = v.iter().map(|p| smooth_core::tasks::mend_pin(&p.id, &v, &apps, &shared)).collect();
                self.set(|c| {
                    let pins = c.bar.start_pins.get_or_insert_default();
                    ids.iter().for_each(|id| pins.set_pin(id, true));
                });
                self.say(tr("The pins are in Start now"), "");
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                crate::views::start::prepare(&self.st);
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::DataChanged => self.after(Tick::Reread, 300),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&pair(tr("That did not work"), name), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let bar = st.pins().contains(&id).then(|| st.pins().to_vec());
                if st.cfg.bar.start_pins.as_ref().is_some_and(|v| v.contains(&id)) || bar.is_some() {
                    self.set(|c| {
                        if let Some(start) = &mut c.bar.start_pins {
                            start.set_pin(&id, false);
                        }
                        if let Some(mut pins) = bar {
                            pins.retain(|p| *p != id);
                            c.bar.pins = Some(pins);
                        }
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                if !st.taskbar_pins.is_empty() {
                    st.cfg.bar.migrate_start(&st.taskbar_pins);
                }
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Programs(v) => {
                st.programs = v;
                self.refresh_search();
                self.dirty |= topic::SEARCH;
            }
            Msg::Stuck(what) => self.say(&what, tr("That did not work")),
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Documents(turn, files) => {
                if jobs::DOCUMENTS.counts(turn) && self.shown.menu.is_some() && !files.is_empty() {
                    st.jumps.insert(0, Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) });
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Files(q, v) => {
                if st.query() == q {
                    st.seeking = false;
                    st.files_found = v.len();
                    crate::search::put_files(st, v.iter().map(crate::search::file_hit).collect());
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Index(e) => self.indexed(e),
            Msg::Recycled(path, done) => self.recycled(&path, done),
            Msg::Reads(yes) => {
                st.reads = Some(yes);
                self.dirty |= topic::LISTS;
            }
            Msg::Words(found) => self.words(found),
            Msg::Weather(t, _) if st.cfg.weather.spot() != Some(&t) => {}
            Msg::Events(turn, _) if !jobs::CALENDARS.counts(turn) => {}
            Msg::Github(turn, _) if !jobs::GITHUB.counts(turn) => {}
            Msg::Weather(_, w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(q, v) => self.towns(q, v),
            Msg::Place(p) => self.placed(p),
            Msg::Events(_, v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(_, v) => {
                if st.github != v {
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::MoreLimits => self.after(Tick::Limits, 1000),
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                self.updating.drop();
                self.not_updated(e);
            }
            Msg::Brought(v, done) => self.brought(v, done),
            Msg::Agents(by, now, files) => {
                if st.cfg.alerts.of(by) != Agents::Off {
                    self.agents[by as usize].files = files;
                    self.agents(by, now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                let other = replace_pictures(&mut st.desktops, small);
                let glass = replace_pictures(&mut self.walls, blurred);
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                if other {
                    self.dirty |= topic::WALL;
                }
            }
            Msg::DesktopChanged => self.wallpaper(),
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
                if id == crate::views::bar::START {
                    c.bar.start_button = StartButton::Picture;
                }
            }),
            Msg::ChosenTool(t, path) => self.set(move |c| *c.tools.slot(t) = path.clone()),
            Msg::Kept(Ok(())) => self.say(tr("The settings are saved"), ""),
            Msg::Kept(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Loaded(None) => self.say(tr("That did not work"), tr("This file does not hold settings of Smooth")),
            Msg::Loaded(Some(new)) => {
                self.set(|c| c.take_from(*new));
                self.say(tr("The settings are loaded"), "");
            }
            Msg::Zapret(old, Ok(Some(path))) if old.as_ref() != Some(&path) => {
                let mut saved = false;
                self.set(|c| saved = c.bar.save_zapret(old.as_deref(), path));
                if !saved {
                    self.say("Zapret", tr("Could not save this shortcut. Check the list for duplicates."));
                }
            }
            Msg::Zapret(_, Ok(_)) => {}
            Msg::Zapret(_, Err(message)) => self.say("Zapret", message),
            Msg::Picked(p) => self.picked(p),
            Msg::Drives(d) => {
                if self.st.drives != d {
                    self.st.drives = d;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ejected(d, done) => {
                self.st.ejecting.retain(|n| *n != d.number);
                self.dirty |= topic::POWER;
                if done {
                    self.st.drives.retain(|x| x.number != d.number);
                    self.say(tr("Safe to remove"), &d.name());
                } else {
                    self.say(tr("Could not be ejected"), &tr("Something on {} may still be open").replace("{}", &d.name()));
                }
                self.after(Tick::Drives, 500);
            }
            Msg::Binned(what) => self.say(tr("Moved to the Recycle Bin"), &what),
        }
    }

    fn region(&mut self) {
        if std::mem::replace(&mut self.st.week, util::first_day()) != self.st.week {
            self.dirty |= topic::ALL;
        }
    }
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        self.region();
        let cfg = &self.st.cfg;
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c).map(|c| if dark { smooth_core::color::readable(c) } else { c }),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Tempo::new(&cfg.look, self.st.saving(), !self.st.moves());
        let round = cfg.bar.round_icons;
        self.st.colour(dark, accent);
        let dark = self.st.pal.dark;
        if self.st.cfg.look.pointer != smooth_core::config::Pointer::Windows || self.worn.is_some() {
            self.later(Tick::Pointer, 150);
        }
        if (crate::icons::LIGHT.swap(!dark, Relaxed) == dark) | (crate::icons::ROUND.swap(round, Relaxed) != round) {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.tray_pictures();
    }
    fn pictured(&self) -> bool {
        match self.st.cfg.look.glass {
            Glass::Wallpaper | Glass::Liquid => true,
            Glass::Live => !util::live_glass() || self.st.saving(),
            Glass::Solid => false,
        }
    }
    pub fn restyle(&mut self) {
        let (solid, pictured) = (self.st.solid(), self.pictured());
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| pictured);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let glass = self.pictured();
        let n = if glass || self.st.cfg.bar.zone(Island::Wallpaper).is_some() { self.screens.len() } else { 1 };
        let v = self.screens.iter().take(n).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect();
        jobs::wallpaper(&self.link, v, glass.then_some(self.st.cfg.look.glass == Glass::Liquid), crate::live::picture(&self.st.cfg));
    }

    fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let displays = Display::list(&all, &util::monitor_names());
        if self.st.displays != displays {
            self.st.displays = displays;
            self.dirty = topic::ALL;
        }
        match self.run.screens {
            0 => self.with_bar(&self.st.cfg).into_iter().map(|n| all[n].clone()).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn with_bar(&self, c: &Config) -> Vec<usize> {
        c.bar.bars(&self.st.displays.iter().map(|d| d.key.as_str()).collect::<Vec<_>>())
    }
    fn build(&mut self) -> Result<()> {
        self.st.hertz = smooth_platform::backdrop::hertz();
        self.screens.clear();
        let full = wins::fullscreen(wins::foreground());
        for m in self.monitors() {
            let game = self.game && taken(full.as_slice(), m.id);
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m, full == Some(m.id), game)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.st.bars = self.screens.iter().map(|s| s.m.id).collect();
        self.st.told_on = None;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    fn rebuild(&mut self) {
        self.st.hertz = smooth_platform::backdrop::hertz();
        let now = self.monitors();
        let same = now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| a.same_screen(&b.m));
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            for (s, m) in self.screens.iter_mut().zip(now) {
                s.m = m;
                s.check_strip(&self.st);
                s.settle(&self.st);
            }
            return;
        }
        self.start_over();
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        self.end_peek();
        let (window, shift) = (self.shown.window.take(), self.shown.shift);
        self.shown = Shown { window, shift, ..Shown::default() };
        (self.hover, self.edge, self.pointer, self.focus, self.switch_cursor) = (None, None, None, None, None);
        self.st.keys = None;
        self.grab = crate::input::Grab::None;
        self.st.pin_drag = None;
        self.st.start_folder = None;
        self.cancel(Tick::StartGroup);
        self.st.tray_drag = None;
        self.gfx.recover();
        let built = self.build().is_ok();
        if let Some(w) = self.shown.window.as_mut().filter(|w| !self.screens.iter().any(|s| s.m.id == w.monitor)) {
            w.monitor = self.st.monitor;
        }
        if built {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
        self.wear_again();
    }

    fn music_card(&self) -> bool {
        self.panel().is_some_and(views::has_player)
    }
    fn sees_music(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side.shows(Island::Pill) && self.st.pill(s.m.id) == Pill::Media)
    }
    fn progress(&self) -> bool {
        self.st.cfg.pill.progress && self.sees_music()
    }
    fn over_music(&self) -> Option<(isize, f32)> {
        let (win, slot @ Slot::Bar(Island::Pill), _) = self.hover? else { return None };
        let s = self.screens.iter().find(|s| s.input == win)?;
        let f = s.surface(slot).filter(|f| f.what == What::Island(Island::Pill))?;
        let what = self.st.pill(s.m.id);
        if s.edge.upright() {
            return matches!(what, Pill::Media | Pill::Timer | Pill::Next(..) | Pill::Agents).then(|| (s.m.id, bar::pill_width(&self.st, &self.gfx.shared, s.ctx)));
        }
        (self.st.cfg.pill.keys && what == Pill::Media).then_some((s.m.id, f.rect.w))
    }
    pub fn media_keys(&mut self) {
        match (self.over_music(), self.st.keys) {
            (Some(o), Some(k)) if o.0 == k.monitor => {}
            (None, None) => self.cancel(Tick::Keys),
            (_, Some(_)) => {
                self.st.keys = None;
                self.dirty |= topic::PILL;
            }
            (Some(_), None) if !self.waiting(Tick::Keys) => self.after(Tick::Keys, 140),
            _ => {}
        }
    }
    pub fn hint(&mut self, glyph: char, what: &str, how: &'static str) {
        if self.st.cfg.pill.changes {
            self.st.hush();
            self.st.hint = Some(Hint { glyph, what: what.into(), how, until: Instant::now() + Duration::from_millis(1800) });
            self.dirty |= topic::PILL;
        }
    }
    fn tells_brightness(&self) -> bool {
        self.st.cfg.pill.brightness && self.st.bright.is_some() && self.visible && !self.game && !self.run.trial && !self.screens.is_empty()
    }
    fn instead_of_bubble(&mut self) {
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn launch_key(&self) {
        let c = &self.st.cfg.search;
        let front = wins::foreground();
        let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
        let busy = c.launcher == LaunchKey::CtrlSpace && c.launcher_except.iter().any(|a| exe.rsplit('\\').next() == Some(&a.to_lowercase()));
        let key = match c.launcher {
            _ if self.run.trial || self.game || busy || self.is_game(&exe) => 0,
            LaunchKey::Off => 0,
            LaunchKey::CtrlSpace => keys::CTRL,
            LaunchKey::AltSpace => keys::ALT,
        };
        keys::LAUNCH.store(key, Relaxed);
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        self.launch_key();
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::THEIR_START.store(self.st.cfg.search.windows_start, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::SAME_APP.store(alt_tab && self.st.cfg.switcher.same_app, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::SEARCH.store(g.search_key, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let (spaces, tile, locks) = (self.st.cfg.spaces.keys(), self.st.cfg.tiling.key, self.st.cfg.pill.changes);
        keys::SPACES.store(if on { spaces } else { 0 }, Relaxed);
        keys::TILE.store(on && tile, Relaxed);
        keys::LOCKS.store(on && locks, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips || locks || tile || spaces != 0 || self.st.cfg.search.launcher != LaunchKey::Off) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            self.tray_hover.end();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            self.st.badges.clear();
            self.st.progress.clear();
        }
        self.glide();
        self.heed_desktop();
        self.reserve();
    }
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        let follow = |h: Hide| h == Hide::Covered || h == Hide::Always && matches!(c.bar.edge, Edge::Top | Edge::Right);
        let followed = self.screens.iter().any(|s| follow(self.st.hide_on(s.m.id)));
        wins::FOLLOW.store(followed || c.bar.backing == Backing::Filled || c.look.glass == Glass::Liquid || genies(c), Relaxed);
        let on = c.bar.reserve_space && c.general.replace_taskbar && !self.run.trial && !self.xbox;
        for s in &mut self.screens {
            s.reserve(&self.st, on && self.st.hide_on(s.m.id) == Hide::Never);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            let search = &self.st.cfg.search;
            jobs::apps(&self.link, search.folders && search.apps_as == AppsAs::List);
        }
    }
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    pub fn searches(&self) -> bool {
        matches!(self.panel(), Some(What::Start | What::Launcher))
    }
    fn refresh_search(&mut self) {
        if !self.searches() {
            return;
        }
        let q = self.st.query();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let bar = st.cfg.bar.pins.as_deref().map(mend);
        let mut start = st.cfg.bar.start_pins.clone();
        if let Some(pins) = &mut start {
            pins.mend(|id| smooth_core::tasks::mend_pin(id, &st.shortcuts, &apps, &shared));
        }
        let mut spaces = st.cfg.spaces.clone();
        for a in spaces.list.iter_mut().flat_map(|s| &mut s.apps) {
            a.app = mend(std::slice::from_ref(&a.app)).remove(0);
        }
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins, c.spaces) = (bar, start, spaces));
    }

    fn still(&mut self) {
        let on = genies(&self.st.cfg) && !self.run.hands_off;
        let now: HashSet<isize> = self.st.wins.iter().filter(|_| on).map(|w| w.hwnd).collect();
        now.difference(&self.still).for_each(|h| wins::animates(*h, false));
        self.still.difference(&now).for_each(|h| wins::animates(*h, true));
        self.still = now;
        let wins = &self.st.wins;
        for s in &mut self.screens {
            s.kept.retain(|h, _| on && wins.iter().any(|w| w.hwnd == *h && w.minimized));
        }
        self.keep_look();
    }
    fn keep_look(&mut self) {
        let front = self.st.wins.iter().find(|w| w.hwnd == self.st.active && !w.minimized);
        let front = front.filter(|_| genies(&self.st.cfg) && !self.game).map(|w| (w.hwnd, w.monitor));
        for s in &mut self.screens {
            s.watch(front.filter(|f| f.1 == s.m.id).map(|f| f.0));
        }
    }
    fn pin_dropped(&mut self, all: &[smooth_core::tasks::Shortcut], after: Option<&str>) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mut ids: Vec<String> = vec![];
        for id in all.iter().map(|s| smooth_core::tasks::stands_for(s, &apps, &shared)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        smooth_core::tasks::put(&mut st.order, &ids, after);
        let pins = st.order.iter().filter(|o| ids.contains(o) || st.pins().contains(o)).cloned().collect();
        self.set(|c| {
            c.bar.pins = Some(pins);
            c.bar.hidden_apps.retain(|h| !ids.contains(h));
        });
    }

    pub fn windows(&mut self) {
        let (on_bar, in_switcher) = wins::all_desktops();
        let all = self.lister.list(on_bar || in_switcher);
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for (w, _) in &all {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let mut profile = |app: &str| {
                if smooth_core::tasks::is_profile(&w.aumid, app) && !st.profiles.contains_key(&w.aumid) {
                    st.profiles.extend(wins::profile(w.hwnd, app).map(|p| (w.aumid.clone(), p)));
                }
                st.profiles.contains_key(&w.aumid)
            };
            let id = own.unwrap_or_else(|| {
                let app = match smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared) {
                    Some(i) if profile(apps[i].0) => &w.aumid,
                    Some(i) => apps[i].0,
                    None if !w.exe.is_empty() => &w.exe,
                    None => &w.aumid,
                };
                smooth_core::tasks::pinned_as(app, &pins, &st.shortcuts).to_string()
            });
            owner.insert(w.hwnd, id);
        }
        let left_out = smooth_core::tasks::left_out(all.iter().map(|(w, aside)| (owner[&w.hwnd].as_str(), *aside)));
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        let list: Vec<wins::Win> = all.into_iter().filter(|(w, aside)| smooth_core::tasks::shown(&owner[&w.hwnd], *aside, &st.cfg.bar.always_show)).map(|w| w.0).collect();
        owner.retain(|h, _| list.iter().any(|w| w.hwnd == *h));
        st.away = list.iter().map(|w| w.hwnd).filter(|h| !on_bar && wins::elsewhere(*h)).collect();
        let pairs: Vec<(isize, String)> = list.iter().filter(|w| !st.away.contains(&w.hwnd)).map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let mut tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        if st.cfg.bar.recent > 0 {
            for t in smooth_core::tasks::opened(&tasks, &st.tasks) {
                st.closed.retain(|c| *c != t.id);
                st.closed.insert(0, t.id.clone());
            }
            let known = |id: &&str| st.apps.iter().any(|a| a.id == **id) && !st.cfg.bar.hidden_apps.iter().any(|h| h == *id);
            let lately = st.closed.iter().map(String::as_str).chain(st.screen.lately()).filter(known);
            tasks.extend(smooth_core::tasks::recent(&tasks, lately, st.cfg.bar.recent.into()));
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        if left_out != st.left_out {
            st.left_out = left_out;
            self.dirty |= topic::VIEW;
        }
        st.attention.retain(|h| owner.contains_key(h));
        st.badges.retain(|h, _| wins::exists(*h));
        st.opened.retain(|h| owner.contains_key(h));
        let new: Vec<isize> = list.iter().rev().map(|w| w.hwnd).filter(|h| !st.opened.contains(h)).collect();
        st.opened.extend(&new);
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.keep_places(&new);
        self.recent.retain(|h| wins::exists(*h));
        self.activated();
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if self.panel() == Some(&What::Widget(Island::Apps)) {
            let sh = &self.gfx.shared;
            if self.screens.iter().any(|s| s.m.id == self.st.monitor && !crate::layout::more_apps(&self.st, sh, s.ctx)) {
                self.close(!self.soft);
            }
        }
        if let Some(p) = &self.passing {
            let asks = |w: &&wins::Win| if w.minimized { wins::is_consent(w.hwnd) } else { !p.known.contains(&w.hwnd) };
            let h = self.st.wins.iter().find(asks).map(|w| w.hwnd);
            if let Some(h) = h {
                self.pass_to(h);
            }
        }
        self.seat_new();
        self.tile_new();
        self.windows_changed();
        self.still();
    }
    fn is_game(&self, exe: &str) -> bool {
        exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(exe)
    }

    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        let behind = wins::behind_desktop();
        let scaled = wins::scaled();
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide_on(s.m.id) == Hide::Covered && in_sight(&self.st.wins, &behind).any(reaches) {
                self.reached.push(s.m.id);
            }
            let top = in_sight(&self.st.wins, &behind).find(|w| w.monitor == s.m.id).map(|w| w.hwnd);
            if self.xbox
                || scaled.contains(&s.m.id)
                || [Some(front).filter(|h| !behind.contains(h)), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id) && !wins::lies_over(h, s.input))
            {
                covered.push(s.m.id);
            }
        }
        for s in &mut self.screens {
            let filled = self.st.cfg.bar.backing == Backing::Filled && !covered.contains(&s.m.id) && self.st.wins.iter().any(|w| !w.minimized && wins::fills(w.hwnd, s.m.id));
            if std::mem::replace(&mut s.filled, filled) != filled {
                self.dirty |= topic::VIEW;
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let large = || wins::fullscreen(front).is_some() || scaled.contains(&wins::monitor_of(front));
            self.xbox || self.is_game(&exe) && large() || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        let changed = game != self.game;
        if changed {
            self.game = game;
            if game {
                self.close(false);
                self.shut(false);
                self.take_keys();
                scroll::stop();
                self.heed_desktop();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        for s in &mut self.screens {
            let there = matches!(s.edge, Edge::Top | Edge::Right) && self.st.hide_on(s.m.id) != Hide::Never;
            let on = there && self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.corner()));
            s.spare(&self.st, on);
        }
        if let Some(m) = self.revealed {
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            let wait = self.st.cfg.look.wait_of(Area::Bar) as u64;
            let again = wait.clamp(LOOKS.0, LOOKS.1);
            if near || busy {
                self.left = None;
                self.after(Tick::Look, again);
            } else {
                let gone = self.left.get_or_insert_with(Instant::now).elapsed().as_millis() as u64;
                match wait.saturating_sub(again + gone) {
                    0 => (self.revealed, self.left) = (None, None),
                    more => self.after(Tick::Look, more.min(again)),
                }
            }
        }
        let moved = std::mem::replace(&mut self.covered, covered) != self.covered;
        if self.game || changed || moved {
            self.leave_to_game();
        }
        let covers = |p: &Panel| matches!(p.what, What::Settings(_) | What::Storage) && self.covered.contains(&p.monitor) && wins::fullscreen(front) == Some(p.monitor);
        if self.shown.window.as_ref().is_some_and(covers) {
            self.shut(false);
        }
        self.aside();
    }
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = if self.game { taken(&self.covered, id) } else { self.covered.contains(&id) };
            let over = self.st.cfg.alerts.over_full;
            let told = self.st.notice(id).filter(|p| !full || matches!(p, Pill::Ring | Pill::Call | Pill::Later) || over && matches!(p, Pill::Toast | Pill::Code));
            if self.screens[n].told != told {
                self.screens[n].told = told;
                self.dirty |= topic::PILL;
            }
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::CLOCK;
            }
            let s = &self.screens[n];
            let away = full || self.st.hide_on(id) == Hide::Always || self.reached.contains(&id);
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, (self.st.cfg.look.wait_of(Area::Bar) as u64).clamp(LOOKS.0, LOOKS.1));
            }
            let called = away && !full && self.st.cfg.bar.on_alert && self.st.alerts(id) && !self.quiet();
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what) || self.st.apart() && matches!(p.what, What::Shot | What::Code));
            let window = self.shown.window.as_ref().is_some_and(|p| p.monitor == id);
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            let shot = panel == Some(false) && self.panel() == Some(&What::Shot);
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: called || panel == Some(false) && !shot || panel.is_none() && !window && menu,
                middle: self.screens[n].told.is_some() || panel == Some(true) || window || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(id, full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    fn news(&self, monitor: isize, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let shot = st.shot.is_some_and(|s| s.until > now);
        let song = st.music().is_some() && st.song_until.is_some_and(|t| t > now);
        let hint = st.hint.as_ref().is_some_and(|h| h.until > now);
        let level = [st.volume_until, st.keyboard_until, st.light.map(|l| l.1)].into_iter().flatten().any(|t| t > now);
        let note = (!full || st.cfg.alerts.over_full) && st.tells(monitor) && (st.toast.as_ref().is_some_and(|t| !t.over(now)) || st.code_is_new());
        let told = || st.urgent() || note || !full && (shot || st.back.is_some() || st.talk.as_ref().is_some_and(|t| t.news > now));
        level || !full && (song || hint) || !st.apart() && told()
    }
    pub fn pointer(&self) -> (i32, i32) {
        match self.touched {
            _ if self.run.hands_off => self.last,
            Some((at, when)) if when.elapsed() < crate::input::RESTS => at,
            _ => self.guest.unwrap_or_else(util::cursor),
        }
    }
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.off_edge((x, y)))
    }
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.along((x, y)))
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0)) && !s.spares(self.pointer())
    }
    fn near(&self, s: &Overlay) -> bool {
        let on_it = s.edge.upright() && matches!(self.hover, Some((w, Slot::Bar(_), _)) if w == s.input);
        on_it || self.depth(s).is_some_and(|d| (d as f32) < (72.0 + self.st.cfg.bar.distance) * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    pub fn front_panel(&self) -> Option<&Panel> {
        self.shown.panel.as_ref().or(self.shown.window.as_ref())
    }
    pub fn panel(&self) -> Option<&What> {
        self.front_panel().map(|p| &p.what)
    }
    pub fn window(&self) -> Option<&What> {
        self.shown.window.as_ref().map(|p| &p.what)
    }
    fn begin(&mut self) {
        if self.shown.panel.is_none() {
            self.within = self.shown.window.is_some() && self.screens.iter().any(|s| s.input == wins::foreground());
        }
    }
    pub fn take_keyboard(&mut self, h: isize) {
        let front = wins::foreground();
        if self.run.hands_off {
            return;
        }
        if front == h {
            if self.before == 0 {
                self.before = self.st.active;
            }
            return;
        }
        if !self.screens.iter().any(|s| s.input == front) {
            self.before = front;
        }
        win::focus(h);
    }
    pub fn here(&self) -> isize {
        let (x, y) = self.guest.unwrap_or_else(util::cursor);
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        if what != What::Start {
            self.st.start_folder = None;
        }
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        let stays = movable(&what);
        let own = if stays { self.shown.window.clone() } else { self.shown.panel.clone() };
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &own {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(Island::Charge) if self.st.charges.iter().all(|d| d.percent.is_none()) || self.st.cfg.bar.zone(Island::Charge).is_none() => Island::Status,
            What::Widget(i) => *i,
            What::Weather | What::Calendar | What::Quick(_) => Island::Status,
            What::Start if floats(&self.st, &what) => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !floats(&self.st, &what) {
                return Some(s.resting(&self.st, island).or_else(|| s.resting(&self.st, Island::Pill)).unwrap_or_else(|| s.anchor(&self.st)));
            }
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let Some(bar) = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill))) else { return Some(s.anchor(&self.st)) };
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = own.is_none_or(|p| p.what != what);
        if fresh {
            self.st.undo = None;
        }
        if let What::Windows(id) = &what {
            self.st.look_at(id, monitor);
        }
        let was = std::mem::take(&mut self.soft);
        self.begin();
        let p = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        if stays {
            (self.shown.panel, self.shown.window, self.within) = (None, p, false);
        } else {
            self.shown.panel = p;
        }
        self.cover();
        self.leave_to_game();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        self.st.drafts.remove(&Field::Settings);
        self.st.sought = None;
        if fresh {
            if what == What::Start {
                self.theirs.opened();
            }
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was || matches!(what, What::Settings(_)) {
            self.prepare(&what);
        }
        if what == What::Settings(Page::Feeds) {
            self.later(Tick::Place, 0);
        }
        self.dirty |= topic::VIEW;
        let switcher = what == What::Switcher;
        if !switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined() {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                self.take_keyboard(h);
                if switcher && !self.run.hands_off && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.begin();
        if let What::Windows(id) = &what {
            self.st.look_at(id, monitor);
        }
        self.shown.panel = Some(Panel { what, monitor, from });
        self.st.undo = None;
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    fn watch_tiles(&mut self, panel: Option<&What>) {
        let main = matches!(panel, Some(What::Quick(Quick::Main)));
        let has = |t| main && self.st.cfg.quick.tiles.contains(&t);
        let net = net::Watch { hotspot: has(Tile::Hotspot), vpn: has(Tile::Vpn) || matches!(panel, Some(What::Quick(Quick::Vpn))) };
        let devices = matches!(panel, Some(What::Quick(Quick::Bluetooth)));
        let was = std::mem::replace(&mut self.watched, (net, devices));
        if was.0 != net {
            let _ = self.to.net.send(net::Cmd::Watch(net));
        }
        if was.1 != devices {
            let _ = self.to.net.send(net::Cmd::WatchDevices(devices));
        }
    }
    fn prepare(&mut self, w: &What) {
        self.watch_tiles(Some(w));
        self.st.mixer = false;
        if self.st.reads.is_none() && matches!(w, What::Clips | What::Shot | What::Home) {
            jobs::reads(&self.link);
        }
        if matches!(w, What::Quick(Quick::Main | Quick::Tray) | What::Widget(Island::Tray)) {
            tray::ask_again();
        }
        if self.window() != Some(&What::Storage) {
            self.leave_storage();
        }
        match w {
            What::Storage => self.open_storage(),
            What::Start | What::Launcher => {
                self.st.start_folder = None;
                self.st.launcher = *w == What::Launcher;
                if self.st.cfg.search.files {
                    self.to.index.send(index::Cmd::Look);
                }
                self.st.files_found = 0;
                self.st.sieve = Default::default();
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.st.can_hibernate = util::session::can_hibernate();
                self.st.open_folders.clear();
                self.st.user_picture = util::account_picture();
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.launcher {
                    jobs::programs(&self.link);
                } else if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Calendar => {
                self.st.day = self.st.today();
                self.st.unfolded = None;
                self.st.now = util::local_now();
                (self.st.travel, self.st.bell) = (None, None);
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                self.st.night = nightlight::on();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        self.look_for_drives();
                        self.st.all_dark = util::all_dark();
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        let _ = self.to.net.send(net::Cmd::Devices);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Weather => self.st.forecast = 0,
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::Alarms) => self.st.alarm_open = None,
            What::Widget(i) if Island::TOOLS.contains(i) => self.prepare_tool(*i),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i) if i.meter() => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.set_field(None);
                self.forget_password();
                let c = &self.st.cfg;
                let seconds = c.alerts.brief().as_secs().to_string();
                for (f, t) in [
                    (Field::Name, &c.general.name),
                    (Field::Share(ShareField::Name), &c.share.name),
                    (Field::Words, &c.pill.words),
                    (Field::Engine, &c.search.own),
                    (Field::Github, &c.feeds.github),
                    (Field::Seconds, &seconds),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.space = None;
                self.st.monitors = util::monitors().into_iter().map(|m| m.name).collect();
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    pub fn close(&mut self, back: bool) {
        self.end_peek();
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.cover();
        match p.what {
            What::Switcher => self.clear_switch(),
            What::Start => self.theirs.closed(),
            _ => {}
        }
        self.st.undo = None;
        self.st.start_folder = None;
        if !std::mem::take(&mut self.soft) {
            self.stop_typing();
        }
        self.watch_tiles(None);
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let within = std::mem::take(&mut self.within);
        self.hand_back(back && !within);
        self.leave_to_game();
    }
    pub fn shut(&mut self, back: bool) {
        if self.shown.panel.is_some() {
            return self.close(back);
        }
        self.close(back);
        let Some(p) = self.shown.window.take() else { return };
        self.leave_storage();
        (self.st.undo, self.st.only) = (None, None);
        self.stop_typing();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        self.hand_back(back);
        self.leave_to_game();
    }
    fn cover(&mut self) {
        let on = self.panel() == Some(&What::Switcher);
        for s in &mut self.screens {
            s.cover(&self.st, on);
        }
    }
    fn leave_to_game(&self) {
        for s in &self.screens {
            let on = |p: &Option<Panel>| p.as_ref().is_some_and(|p| p.monitor == s.m.id);
            let called = !self.soft && on(&self.shown.panel) || on(&self.shown.window);
            s.vanish(self.game && !called && taken(&self.covered, s.m.id));
        }
    }
    fn stop_typing(&mut self) {
        self.set_field(None);
        self.forget_password();
        self.show_focus(None);
    }
    fn hand_back(&mut self, back: bool) {
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd) && !wins::elsewhere(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        if self.shown.window.is_none() {
            self.before = 0;
        }
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open, self.st.wifi_forget) = (None, None, None);
        self.st.wifi_show = false;
        self.st.drafts.retain(|f, _| !f.secret());
    }
    pub fn preview_menu(&self) -> bool {
        matches!(self.shown.menu.as_ref().map(|p| &p.what), Some(What::Windows(_)))
    }
    pub fn close_menu(&mut self) {
        self.st.preview_popup = false;
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
            self.dirty |= topic::VIEW;
        }
    }
    pub fn leave_menu(&mut self) {
        self.close_menu();
        if self.shown.window.is_none() && (self.shown.panel.is_none() || self.soft) {
            self.hand_back(true);
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, from: Rect) {
        self.clear_tray_menu();
        jobs::DOCUMENTS.next();
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.jumps = if self.st.cfg.bar.jumps { smooth_platform::jumps::read(id) } else { vec![] };
            if self.st.cfg.bar.jumps && !has_recent(&self.st.jumps) && self.st.app(id).is_some() && smooth_platform::apps::opens_files(id) {
                jobs::documents(&self.link, id.clone());
            }
        }
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.in_tray = self.windows_behind(id).is_empty() && self.icon_behind(id).is_some();
        }
        if what == What::Menu(Menu::Fonts) {
            self.st.fonts = self.gfx.shared.families();
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        match what {
            What::Menu(Menu::Power) => self.st.can_hibernate = util::session::can_hibernate(),
            What::Menu(Menu::Adapter) => self.st.adapters = stats::adapters(),
            _ => {}
        }
        self.shown.menu = Some(Panel { what, monitor, from });
        self.dirty |= topic::VIEW;
        if let Some(h) = self.screen(monitor).map(|s| s.input) {
            self.take_keyboard(h);
        }
    }
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        let open = if movable(w) { &self.shown.window } else { &self.shown.panel };
        open.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)) | (What::Settings(_), What::Settings(_)))))
    }

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(mut v, new) => {
                self.away.retain(|id| v.iter().any(|n| n.id == *id));
                v.retain(|n| !self.away.contains(&n.id));
                self.st.phone.mix(&mut v);
                if !std::mem::take(&mut self.st.notes_denied) && v == self.st.notes {
                    return;
                }
                self.st.notes = v;
                self.dirty |= topic::TURN;
                if !new.is_empty() {
                    self.banner.told(Instant::now());
                }
                if self.st.notes.iter().any(|n| n.asks && new.contains(&n.id)) && !wins::let_banner() {
                    self.banner.asked(Instant::now());
                }
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.mutes(n)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    fn banners(&self) {
        let off = self.st.cfg.hides_banners() && !self.st.notes_denied && !self.run.trial && !self.run.hands_off;
        if wins::NO_BANNERS.swap(off, Relaxed) && !off {
            wins::let_banner();
        }
    }
    pub fn shared(&self) -> bool {
        self.st.cfg.alerts.quiet_shared && os::privacy::shared()
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) || self.shared()
    }
    pub fn toast(&mut self, n: notify::Note) {
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        if again && n.tray.is_some() && self.st.toast.as_ref().is_some_and(|t| self.st.same_message(&n, &t.note)) {
            self.st.toast.as_mut().unwrap().note.tray = n.tray.clone();
        }
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        if [Maker::T3, Maker::Copilot].iter().any(|m| self.st.cfg.alerts.of(*m) != Agents::Off && self.st.app_by(*m).is_some_and(|a| a.id == self.st.sender(&n))) {
            return;
        }
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                if self.shared() {
                    return;
                }
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.st.told_on = self.teller();
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: self.st.cfg.alerts.time().map(|t| Instant::now() + t), to: To::Sender });
            self.st.told_on = self.teller();
            self.dirty |= topic::NOTES;
        }
    }
    fn flashes(&mut self, id: &str) {
        let told = self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id);
        let alerts = &self.st.cfg.alerts;
        if alerts.flashing && !told && !alerts.muted.iter().chain(&alerts.no_flash).any(|m| m == id) {
            let app = self.st.app_name(id);
            let body = tr("Wants your attention").into();
            self.toast(notify::Note { id: 0, app: app.clone(), aumid: id.into(), title: app, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false });
            if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.aumid == id) {
                t.to = To::Flash;
            }
        }
    }
    fn blank(&mut self, i: tray::Icon) {
        self.after(Tick::Blinks, blink::REST.as_millis() as u64);
        if !self.blinks.blank((i.hwnd, i.uid), Instant::now()) {
            return;
        }
        let id = self.app_behind(&i);
        if id.is_empty() || self.st.owner.get(&self.st.active) == Some(&id) {
            return;
        }
        self.poke(&id, Poke::Hop(LEAP));
        self.flashes(&id);
        self.st.blinking.insert(id, i);
        self.dirty |= topic::APPS;
    }
    fn app_behind(&self, i: &tray::Icon) -> String {
        self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default())
    }
    pub fn icon_behind(&self, id: &str) -> Option<tray::Icon> {
        let mut all = self.st.tray.iter().filter(|i| i.available() && self.app_behind(i) == id);
        all.next().filter(|_| all.next().is_none()).cloned()
    }
    fn teller(&self) -> Option<isize> {
        let on = match self.st.cfg.alerts.screen {
            TellOn::All => return None,
            TellOn::Main => self.st.main,
            TellOn::Used => {
                let front = wins::foreground();
                let window = self.st.wins.iter().any(|w| w.hwnd == front) || self.screens.iter().any(|s| s.input == front);
                let at = self.pointer();
                if window {
                    wins::monitor_of(front)
                } else {
                    util::monitor_at(at.0, at.1)
                }
            }
        };
        self.screens.iter().any(|s| s.m.id == on).then_some(on)
    }
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        self.st.toast = Some(Toast { note: n, until: Some(Instant::now() + self.st.cfg.alerts.brief()), to: To::Sender });
        self.st.told_on = self.teller();
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    fn tray_in_panel(&self) -> bool {
        matches!(self.panel(), Some(What::Quick(Quick::Main) | What::Widget(Island::Tray)))
    }
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        self.make_way(0);
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
        self.make_way(0);
    }
    fn make_way(&mut self, front: isize) {
        let menu = self.tray_menu.as_ref().filter(|m| m.focus == MenuFocus::App && !wins::stays(front));
        for s in &mut self.screens {
            s.make_way(if menu.is_some_and(|m| m.input == s.input) { front } else { 0 });
        }
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
                self.make_way(front);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray_pictures(&self) {
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with("tray:"));
        for (i, t) in self.st.tray.iter().enumerate() {
            let b = t.image.as_ref().map(|p| {
                let lit = if self.st.pal.dark { os::image::for_dark(p) } else { os::image::for_light(p) };
                Bitmap::new(p.w, p.h, lit.map_or_else(|| p.bgra.clone(), |l| l.bgra))
            });
            icons.insert(format!("tray:{i}"), b);
        }
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    i.tip = self.st.app_name(&self.app_behind(i));
                }
                let blank = |i: &tray::Icon| i.image.as_ref().is_some_and(|p| p.bgra.iter().all(|b| *b == 0));
                let seen = |i: &tray::Icon| self.st.tray.iter().any(|o| (o.hwnd, o.uid) == (i.hwnd, i.uid) && !blank(o));
                let gone: Vec<_> = v.iter().filter(|i| i.available() && blank(i) && seen(i)).cloned().collect();
                self.st.tray = v;
                gone.into_iter().for_each(|i| self.blank(i));
                self.tray_pictures();
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, icon } => {
                let id = self.st.app_of(util::process_path(tray::window_pid(hwnd)).unwrap_or_default());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: icon, asks: false });
                }
            }
        }
    }
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Showing::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&pair(name, tr("limit nearly used up")), &pair(&what, format!("{}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now)))))
                    }
                    Turn::NearlyOut => self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used))),
                    Turn::Fresh => self.say(&pair(name, tr("limit is back")), &what),
                }
            }
        }
    }
    fn look_at_agents(&mut self, by: Maker) {
        const AGAIN: Duration = Duration::from_secs(15);
        let of = &mut self.agents[by as usize];
        if self.st.cfg.alerts.of(by) == Agents::Off {
            if of.looked.is_some() {
                *of = Default::default();
                self.agents(by, None);
            }
            return;
        }
        let at = match by {
            Maker::T3 => vec![os::agents::root().and_then(|r| os::agents::stamp(&r))],
            Maker::Copilot => os::copilot::stamp(&of.files),
            Maker::OpenCode => vec![os::opencode::database().and_then(|f| os::opencode::stamp(&f))],
        };
        if at != of.at || of.looked.is_none_or(|t| by != Maker::T3 && t.elapsed() > AGAIN) {
            (of.at, of.looked) = (at, Some(Instant::now()));
            jobs::agents(&self.link, by);
        }
    }
    fn agents(&mut self, by: Maker, now: Option<Vec<Agent>>) {
        let known = std::mem::replace(&mut self.agents[by as usize].known, now.is_some());
        let now = now.unwrap_or_default();
        let all = self.st.agents.get_or_insert_default();
        let was: Vec<Agent> = all.extract_if(.., |a| a.by == by).collect();
        all.extend(now.iter().cloned());
        all.sort_by_key(|a| a.by as u8);
        if was == now {
            return;
        }
        self.dirty |= topic::APPS | topic::PILL;
        if !known {
            return;
        }
        let mut news = smooth_core::agents::news(&was, &now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.of(by)));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.program(&a).map_or(String::new(), |a| a.id.clone());
        let looking = match a.within[..] {
            [] => !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app),
            _ => self.st.window(&a).is_some_and(|w| w.hwnd == self.st.active),
        };
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = (by.name().into(), app, To::Thread(a.id));
            t.until = self.st.cfg.alerts.time().and(t.until);
        }
    }

    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                let mut timer = Timer { total: t.total, ends: Instant::now(), paused: Some(left), focus: t.focus };
                if !t.paused {
                    timer.go_on();
                }
                self.st.timer = Some(timer);
            } else {
                let _ = std::fs::remove_file(kept);
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        let silent = std::mem::take(&mut self.memory.silent);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) if silent => {}
            Some(News::Failed(v)) if silent => self.st.update.stage = Stage::Failed(tr("Smooth {} did not start").replace("{}", &v)),
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until = t.until.map(|u| u + Duration::from_secs(6));
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
        if self.st.cfg.general.updates {
            self.later(Tick::Update, LOOK);
        }
    }
    fn newest(&mut self, a: Answer) {
        let silence = matches!(a, Answer::Silence);
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let was = std::mem::take(&mut u.stage);
        let asked = was == Stage::Looking;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, RETRY);
            }
        }
        self.dirty |= topic::UPDATE;
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        if self.already_brought(v) || silence {
            return;
        }
        if self.memory.skips(v) {
            if !asked {
                let e = tr("The new version does not start on this computer");
                self.st.update.stage = if matches!(was, Stage::Failed(_)) { was } else { Stage::Failed(e.into()) };
                return;
            }
        } else if self.st.cfg.general.updates && !self.run.trial {
            self.bring_silently();
            return;
        }
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    pub fn timer_changed(&mut self) {
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        let kept = file("timer.json");
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&kept, &t);
        } else {
            let _ = std::fs::remove_file(kept);
        }
    }

    fn say_long(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = to;
            t.until = self.st.cfg.alerts.time().map(|s| Instant::now() + s.max(Duration::from_secs(20)));
        }
    }
    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        if self.st.cfg.home.ring {
            audio::ring(true);
        } else {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        }
        let rest = if t.focus { self.st.cfg.home.break_minutes * 60 } else { 0 };
        let mut body = smooth_core::i18n::exact(t.total);
        if rest > 0 {
            self.st.timer = Some(Timer::new(rest, false));
            body = pair(tr("Break"), smooth_core::i18n::exact(rest));
        }
        let since = util::now() - t.total;
        let missed = self.st.notes.iter().filter(|n| t.focus && n.at >= since && !self.st.mutes(n));
        let missed = smooth_core::toast::callers(&missed.map(|n| n.app.as_str()).collect::<Vec<_>>());
        if !missed.is_empty() {
            body = tr("Meanwhile: {}").replace("{}", &missed);
            self.st.tab = Tab::Notes;
        }
        self.say_long(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &body, To::Timer(t.focus));
        self.timer_changed();
    }

    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.changed(was);
    }
    fn changed(&mut self, was: Config) {
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.st.undo = None;
        self.unsaved.config = true;
        self.after(Tick::Save, if was.live.picture == now.live.picture { 400 } else { 0 });
        if was.search.files != now.search.files {
            self.later(Tick::Index, 0);
        }
        let other = was.general.language != now.general.language || was.bar.round_icons != now.bar.round_icons;
        if was.look != now.look || other {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.minimise != now.look.minimise {
                self.reserve();
                self.still();
            }
            if (was.look.glass, was.look.saving) != (now.look.glass, now.look.saving) {
                self.wallpaper();
            }
            match was.look.redress(&now.look) {
                _ if other => self.after(Tick::Restyle, 25),
                Redress::Never => {}
                Redress::AtRest => self.later(Tick::Restyle, REST),
                Redress::Now => self.after(Tick::Restyle, 25),
            }
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || self.with_bar(&was) != self.with_bar(&now) {
            let open = self.shown.panel.clone();
            self.start_over();
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            let hides: Vec<Hide> = self.st.displays.iter().map(|d| c.bar.hide_on(&d.key)).collect();
            (
                (hides, c.bar.hide, c.bar.backing, c.bar.reserve_space, g.replace_taskbar),
                (g.win_key, c.search.windows_start, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, g.search_key, c.home.notifications),
                (c.spaces.keys(), c.tiling.key, c.search.launcher),
            )
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.pill.changes != now.pill.changes {
            self.take_keys();
        }
        if was.search.launcher_except != now.search.launcher_except {
            self.launch_key();
        }
        if was.reopen.mode != now.reopen.mode {
            self.keep_windows();
            if now.reopen.mode == Again::Off {
                self.forget_windows();
            }
        }
        if was.tiling != now.tiling {
            self.tiler = Tiler::default();
            self.after(Tick::Windows, 0);
        }
        if was.alerts.position != now.alerts.position {
            self.say(tr("Notifications appear here"), "");
        }
        if was.scroll != now.scroll {
            self.glide();
        }
        if was.look.desktop_menu != now.look.desktop_menu {
            self.heed_desktop();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        self.weather_changed(&was, &now);
        if was.pill.quiet != now.pill.quiet {
            media::quiet(&now.pill.quiet);
            let _ = self.to.media.send(media::Cmd::Sessions);
        }
        if was.alerts.downloads != now.alerts.downloads {
            os::downloads::stop();
            if now.alerts.downloads {
                os::downloads::watch(self.link.post(Msg::Downloaded));
            }
        }
        self.st.stash.most = Some(now.feeds.remember);
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            jobs::CALENDARS.next();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.retain(|n| crate::phone::is_ours(n.id));
            self.st.notes_denied = false;
        }
        self.phone_switched();
        self.share_switched(&was.share);
        if (was.alerts.calls, &was.alerts.call_apps) != (now.alerts.calls, &now.alerts.call_apps) {
            self.call_look();
        }
        if was.mail.accounts != now.mail.accounts {
            self.mail_switched();
        }
        self.banners();
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| badges::start(self.link.post(Msg::Numbers)));
            self.st.numbers.clear();
        }
        if was.status.keyboard != now.status.keyboard {
            self.look_at_keyboard();
        }
        if (was.search.folders, was.search.apps_as) != (now.search.folders, now.search.apps_as) {
            self.apps_at = None;
            self.refresh_apps();
        }
        if Maker::ALL.iter().any(|m| was.alerts.of(*m) != now.alerts.of(*m)) {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.watch_sources();
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
            self.later(Tick::Update, LOOK);
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            jobs::GITHUB.next();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.bar.always_show != now.bar.always_show || was.bar.recent != now.bar.recent {
            self.windows();
        }
        if was.bar.hidden_devices != now.bar.hidden_devices {
            self.show_charges();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.adapter != now.bar.adapter {
            self.st.traffic.clear();
            self.later(Tick::Stats, 0);
        }
        let shows = |c: &Config, i| c.bar.zone(i).map(|_| (c.bar.disk, c.bar.gpu, c.bar.card.clone()));
        if [Island::Disk, Island::Gpu].into_iter().any(|i| shows(&now, i).is_some() && shows(&now, i) != shows(&was, i)) {
            self.looks = 0;
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify {
            self.after(Tick::Restyle, 0);
        } else if (was.bar.icon_size, was.bar.growth) != (now.bar.icon_size, now.bar.growth) {
            self.later(Tick::Restyle, REST);
        }
        if now.bar.zone(Island::Wallpaper).is_some() && was.bar.zone(Island::Wallpaper).is_none() {
            self.wallpaper();
        }
        let slid = was.look != now.look && was.look.redress(&now.look) != Redress::Now && was == (Config { look: was.look.clone(), ..now });
        self.dirty |= if slid { topic::VIEW } else { topic::ALL };
    }

    fn watch_sources(&mut self) {
        let files: Vec<&String> = self.st.cfg.ai.sources.iter().filter(|s| !s.starts_with("https://")).collect();
        self.sources.retain(|w| files.contains(&&w.0));
        for f in files {
            if !self.sources.iter().any(|w| w.0 == *f) {
                self.sources.push((f.clone(), jobs::watch_source(&self.link, f)));
            }
        }
    }
    fn reread(&mut self) {
        let path = file(CONFIG);
        if self.unsaved.config || written(&path) == self.config_at {
            return;
        }
        self.writer.finish();
        let at = written(&path);
        if at.is_none() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return self.after(Tick::Reread, 1000) };
        self.config_at = at;
        if let Some(c) = Config::changed(&text) {
            self.set(|now| *now = c);
            self.unsaved.config = false;
            crate::live::keep(&self.st.cfg, Some(&self.writer));
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let (st, to) = (&self.st, &self.writer);
        let mut ok = true;
        if u.config {
            ok &= st.cfg.text().and_then(|t| to.write(file(CONFIG), t.into_bytes(), |b| b)).is_ok();
            crate::live::keep(&st.cfg, Some(to));
        }
        if u.todos {
            ok &= to.save(file(TODOS), &st.todos).is_ok();
        }
        if u.own {
            ok &= to.save(file(OWN), &st.own).is_ok();
        }
        if u.alarms {
            ok &= store::save(&file("alarms.json"), &st.alarms).is_ok();
        }
        if u.stash {
            ok &= serde_json::to_vec(&st.stash).is_ok_and(|b| to.write(file(STASH), b, vault::seal).is_ok());
        }
        if u.commands {
            ok &= store::save(&file("commands.json"), &st.commands).is_ok();
        }
        if u.screen {
            ok &= to.save(file(SCREEN), &st.screen).is_ok();
        }
        if u.choices {
            ok &= to.save(file(CHOICES), &st.choices).is_ok();
        }
        if let Some(kept) = self.kept().filter(|_| u.session) {
            ok &= store::save(&file(smooth_core::session::FILE), kept).is_ok();
        }
        ok &= st.tools.save(&u, file);
        if !ok {
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }
    fn not_saved(&mut self, path: &Path) {
        let u = &mut self.unsaved;
        match path.file_name().and_then(|n| n.to_str()) {
            Some(CONFIG) => u.config = true,
            Some(TODOS) => u.todos = true,
            Some(OWN) => u.own = true,
            Some(STASH) => u.stash = true,
            Some(SCREEN) => u.screen = true,
            Some(CHOICES) => u.choices = true,
            _ => return,
        }
        self.after(Tick::Save, 30_000);
    }
    pub fn save_now(&mut self) {
        self.save();
        self.writer.finish();
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.still.drain().for_each(|h| wins::animates(h, true));
        self.end_peek();
        wins::let_banner();
        win::destroy(self.host);
        self.screen_time();
        self.save_now();
        audio::stop_listening();
        keys::stop();
        scroll::stop();
        smooth_platform::desktop::stop();
        tray::stop();
        smooth_platform::indicator::stop();
        self.tray_hover.end();
        self.screens.clear();
        if !self.run.trial {
            crate::guard::give_back(Duration::from_secs(2));
            self.rooms.clone().follow_soon();
        }
    }

    pub fn link_host(&self) -> isize {
        self.host
    }
    pub fn before(&self) -> isize {
        self.before
    }
}

fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

fn taken(covered: &[isize], screen: isize) -> bool {
    covered.is_empty() || covered.contains(&screen)
}

pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    let mut a = App::new(run)?;
    a.main_loop();
    a.broken.map_or(Ok(()), Err)
}

fn in_sight<'a>(wins: &'a [wins::Win], behind: &'a [isize]) -> impl Iterator<Item = &'a wins::Win> {
    wins.iter().filter(|w| !w.minimized && !behind.contains(&w.hwnd) && !wins::elsewhere(w.hwnd))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn every_screen_has_its_own_wallpaper() {
        let picture = |c: u8| os::image::Pixels { w: 1, h: 1, bgra: vec![c, c, c, 255] };
        let mut have = HashMap::new();
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 20));
        assert!(!replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]), "nothing to draw again");
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(30))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 30));
        assert!(replace_pictures(&mut have, vec![(1, picture(10))]) && !have.contains_key(&2));
    }

    #[test]
    fn a_game_behind_the_desktop_covers_nothing() {
        let win = |hwnd, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 1 };
        let all = [win(1, true), win(2, false), win(3, false)];
        let seen = |behind: &[isize]| in_sight(&all, behind).map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((seen(&[]), seen(&[2])), (vec![2, 3], vec![3]));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        assert!(step_aside_game(true, false, true, true, false));
        assert!(step_aside_game(true, true, true, false, true));
        assert!(step_aside_game(true, true, false, false, true));
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn a_game_has_only_the_screens_it_covers() {
        assert!(taken(&[1], 1) && !taken(&[1], 2));
        assert!(taken(&[], 1) && taken(&[], 2));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
