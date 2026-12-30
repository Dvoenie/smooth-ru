use crate::ask::{self, Audience, Outcome};
use smooth_core::agents::{Agent, Maker};
use smooth_core::color::Color;
use smooth_core::config::{Ai, Config, Tool};
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, read_text, Picture, StashKind};
use smooth_core::store::write_atomic;
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub struct Turn(AtomicU64);
impl Turn {
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, SeqCst) + 1
    }
    pub fn counts(&self, turn: u64) -> bool {
        self.0.load(SeqCst) == turn
    }
}
pub static CALENDARS: Turn = Turn(AtomicU64::new(0));
pub static GITHUB: Turn = Turn(AtomicU64::new(0));
pub static DOCUMENTS: Turn = Turn(AtomicU64::new(0));

pub enum Msg {
    Programs(std::collections::HashMap<String, String>),
    Stuck(String),
    StartPins(Option<Vec<smooth_core::tasks::Shortcut>>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Lyrics(smooth_core::lyrics::Song, Option<Vec<smooth_core::lyrics::Line>>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    AppVolume((String, f32)),
    Brightness(u8),
    Net(os::net::Net),
    Desktop(os::desktop::Click),
    DesktopDone(bool),
    Device,
    Screens(Vec<os::power::Screen>),
    Charges(Vec<smooth_core::charge::Charge>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    Xbox(bool),
    Keyboard(os::keyboard::Now),
    Desks(os::desks::Desks),
    Notes(os::notify::Event),
    Phone(os::phone::Event),
    Mail(u64, String, os::mail::Event),
    ForPhone(String, String),
    Share(os::share::Event),
    ToShare(Option<String>, isize, os::share::Load),
    Tray(os::tray::Event),
    Numbers(os::badges::Numbers),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    Pictures(Vec<Copied>, Option<String>),
    Downloaded(os::downloads::Download),
    Reads(bool),
    Words(Result<String, String>),
    Dragged,
    Beat,
    Taken(bool),
    Unheard(String),
    NotOpened(String),
    Dropped(Vec<smooth_core::tasks::Shortcut>, Option<String>),
    NotSaved(PathBuf),
    Icon(String, Option<Pixels>),
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    AppsChanged,
    DataChanged,
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Documents(u64, Vec<String>),
    Files(String, Vec<os::files::Hit>),
    Index(os::index::Event),
    Recycled(String, Result<bool, String>),
    Weather(Town, Option<Weather>),
    Towns(String, Option<Vec<Town>>),
    Place(os::place::Fix),
    Events(u64, Vec<Event>),
    Github(u64, Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    MoreLimits,
    Release(crate::update::Answer),
    Fetched(f32),
    Brought(smooth_core::release::Version, Result<(), crate::update::Trouble>),
    Updated(Result<(), String>),
    Agents(Maker, Option<Vec<Agent>>, Vec<PathBuf>),
    Wallpaper(Vec<(isize, Pixels)>, Option<Color>, Vec<(isize, Pixels)>),
    DesktopChanged,
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    Drives(Vec<os::drives::Drive>),
    Ejected(os::drives::Drive, bool),
    Binned(String),
    ChosenTool(Tool, String),
    Kept(Result<(), String>),
    Loaded(Option<Box<Config>>),
    Zapret(Option<String>, Result<Option<String>, &'static str>),
    Picked(Option<(Color, i32, i32, bool)>),
}

#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    pub small: Option<Pixels>,
}

pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let (reader, mut sequence) = (os::clipboard::reader(), 0);
        while rx.recv().is_ok() {
            std::thread::sleep(Duration::from_millis(20));
            while rx.try_recv().is_ok() {}
            if os::clipboard::owner() == link.host {
                continue;
            }
            let from = os::clipboard::owner_program().unwrap_or_default();
            let shot = || is_shot(&from, os::keys::since_snip());
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(reader, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot()),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot()),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
pub fn bring(link: &Link, pictures: Vec<Vec<u8>>, text: Option<String>) {
    let link = link.clone();
    thread("bring", move || link.send(Msg::Pictures(decoded(&pictures), text)));
}
pub fn decoded(pictures: &[Vec<u8>]) -> Vec<Copied> {
    let one = |b: &Vec<u8>| {
        let png = b.starts_with(b"\x89PNG").then_some(&b[..]);
        keep_picture(&os::image::decode(b, 0).ok()?, png, false)
    };
    pictures.iter().filter_map(one).collect()
}
pub const BIG: u32 = 720;
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let dir = data_dir().join("stash");
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = Some(old).filter(|o| o.exists()).or_else(there).unwrap_or_else(|| {
        let what = if shot { tr("Screenshot") } else { tr("Picture") };
        own.join(format!("{what} {}.png", date::stamp(os::util::local_now())))
    });
    let bytes = match os::vault::read(&path) {
        Ok(b) => b.len(),
        Err(_) => {
            let b = png.map_or_else(|| os::image::png(p), |b| Ok(b.to_vec())).ok()?;
            let n = b.len();
            smooth_core::store::write_atomic(&path, &os::vault::seal(b)).ok()?;
            n
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: bytes as u64, shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

pub fn reads(link: &Link) {
    let link = link.clone();
    thread("reads", move || link.send(Msg::Reads(os::ocr::ready())));
}
pub fn words(link: &Link, path: String) {
    let link = link.clone();
    thread("words", move || link.send(Msg::Words(os::ocr::read(&path).map(|l| read_text(&l)).map_err(|e| e.message()))));
}

pub fn stats(link: &Link) -> Sender<Option<os::stats::Ask>> {
    let (tx, rx) = channel::<Option<os::stats::Ask>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let Some(ask) = ask else {
                s.rest();
                continue;
            };
            let now = s.sample(&ask);
            let list = match &ask.top {
                Some((by, windows)) => Some(s.top(6, *by, windows)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link, folders: bool) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        if folders {
            os::apps::sort_into_folders(&mut v);
        }
        let games = os::apps::steam();
        fn key(a: &os::apps::App) -> (&str, &str) {
            (&a.id, &a.name)
        }
        let shortcuts = smooth_core::tasks::steam_shortcuts(v.iter().map(key), games.iter().map(key));
        for (g, shortcut) in games.into_iter().zip(shortcuts) {
            if let Some(i) = shortcut {
                let a = &mut v[i];
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_cached_key(|a| smooth_core::search::plain(&a.name));
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
pub fn drives(link: &Link) {
    let link = link.clone();
    thread("drives", move || link.send(Msg::Drives(os::drives::list())));
}
pub fn eject(link: &Link, d: os::drives::Drive) {
    let link = link.clone();
    thread("eject", move || {
        let done = os::drives::eject(&d);
        link.send(Msg::Ejected(d, done));
    });
}
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn start_pins(link: &Link) {
    let link = link.clone();
    thread("start-pins", move || link.send(Msg::StartPins(os::apps::start_pins())));
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn programs(link: &Link) {
    let link = link.clone();
    thread("programs", move || link.send(Msg::Programs(os::util::programs())));
}
pub fn documents(link: &Link, id: String) {
    let (link, turn) = (link.clone(), DOCUMENTS.next());
    thread("documents", move || link.send(Msg::Documents(turn, os::jumps::recent(&id))));
}
pub fn forget_recent(link: &Link, path: String) {
    let link = link.clone();
    thread("recent", move || {
        os::apps::forget_recent(&path);
        link.send(Msg::Recent(os::apps::recent(6)))
    });
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String, everything: Option<os::index::Index>) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        let current = || QUERY.load(SeqCst) == turn;
        if let Some(index) = everything {
            match os::files::everything(&query, MAX) {
                _ if !current() => {}
                Some(hits) => link.send(Msg::Files(query, hits)),
                None => index.find(query),
            }
            return;
        }
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if !hits.is_empty() && current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            hits.extend(os::files::elsewhere(&query, MAX - hits.len()));
            if current() {
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn recycle(link: &Link, path: String) {
    let link = link.clone();
    thread("recycle", move || {
        let done = os::files::recycle(&path).map_err(|e| e.message());
        link.send(Msg::Recycled(path, done));
    });
}

pub fn weather(link: &Link, t: &Town, air: bool) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let air = air.then(|| format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.3}&longitude={:.3}&current=european_aqi,us_aqi", t.lat, t.lon));
    let (link, t) = (link.clone(), t.clone());
    thread("weather", move || {
        let mut w = os::web::get(&url).ok().and_then(|j| feeds::weather(&j));
        if let (Some(w), Some(air)) = (&mut w, air) {
            w.air = os::web::get(&air).ok().and_then(|j| feeds::air(&j));
        }
        link.send(Msg::Weather(t, w))
    });
}
const WHOLE: usize = 3;
pub fn towns(link: &Link, name: &str) {
    let code = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let (link, name) = (link.clone(), name.to_string());
    thread("towns", move || {
        let q = smooth_core::search::encode(&name);
        let known = os::web::get(&format!("https://geocoding-api.open-meteo.com/v1/search?count=30&language={code}&name={q}")).ok().map(|j| feeds::towns(&j, &name));
        let more = if known.as_deref().is_some_and(feeds::sure) || name.chars().count() < WHOLE {
            None
        } else {
            let lang = if ["en", "de", "fr"].contains(&code) { code } else { "default" };
            os::web::get(&format!("https://photon.komoot.io/api/?limit=15&lang={lang}&layer=city&layer=district&layer=county&q={q}")).ok().map(|j| feeds::places(&j))
        };
        let answered = known.is_some() || more.is_some();
        let all = known.into_iter().chain(more).flatten().collect();
        link.send(Msg::Towns(name, answered.then(|| feeds::best(all))));
    });
}
pub fn place(link: &Link, ask: bool) {
    let link = link.clone();
    thread("place", move || link.send(Msg::Place(os::place::find(ask))));
}
pub fn calendars(link: &Link, urls: Vec<String>) {
    const LARGEST: usize = 32 << 20;
    let (link, turn) = (link.clone(), CALENDARS.next());
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let local = std::path::Path::new(u).is_file();
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = if local {
                ics::read_file(std::path::Path::new(u), LARGEST).unwrap_or_default()
            } else {
                match os::web::get_up_to(u, LARGEST) {
                    Ok(t) if ics::whole(&t) => {
                        let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                        t
                    }
                    _ => std::fs::read_to_string(&copy).unwrap_or_default(),
                }
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(turn, all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let (link, turn) = (link.clone(), GITHUB.next());
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(turn, feeds::contributions(&t)));
        }
    });
}

pub fn claude_file(account: &str) -> PathBuf {
    data_dir().join(if account.is_empty() { "claude.json".into() } else { format!("claude-{account}.json") })
}
fn age(p: &Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub codex_since: Option<i64>,
    pub t3: Option<usize>,
    pub orca: Option<usize>,
    pub claude: bool,
    pub own: Vec<usize>,
    pub copilot: bool,
    pub opencode: bool,
    pub asked: Outcome,
}

pub fn agents(link: &Link, by: Maker) {
    let link = link.clone();
    thread("agents", move || {
        let (all, files) = match by {
            Maker::T3 => (os::agents::root().and_then(|r| os::agents::read(&r)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::OpenCode => (os::opencode::database().and_then(|f| os::opencode::read(&f)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::Copilot => os::copilot::root().map(|r| os::copilot::read(&r)).map_or((None, vec![]), |(all, files)| (Some(all), files)),
        };
        link.send(Msg::Agents(by, all, files));
    });
}
pub fn ask_claude(link: &Link, cfg: &Ai, patience: i64) {
    static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
    let young = age(&claude_file("")).is_some_and(|t| os::util::now() - t < patience);
    let mut asked = ASKED.lock().unwrap();
    if young || asked.is_some_and(|t| (t.elapsed().as_secs() as i64) < patience) {
        return;
    }
    *asked = Some(Instant::now());
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("claude", move || {
        let mut c = std::process::Command::new(os::util::system("cmd.exe"));
        c.args(["/c", "claude", "-p", "/usage", "--safe-mode", "--no-session-persistence"]).current_dir(data_dir());
        let out = c.stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).output();
        let told = out.ok().and_then(|o| usage::told(&String::from_utf8_lossy(&o.stdout), os::util::now(), &to_local));
        if told.is_some_and(|t| write_atomic(&claude_file(""), t.as_bytes()).is_ok()) {
            limits(&link, &cfg, Audience::Nobody);
        }
    });
}
pub fn limits(link: &Link, cfg: &Ai, by: Audience) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let Some((all, found)) = read_limits(&cfg) else { return };
        let seen = all.iter().find(|p| p.id == "codex").map(|p| p.seen);
        link.send(Msg::Limits(all, found));
        if !(cfg.codex && cfg.ask_codex) {
            ask::forget();
        } else if ask::ask(seen, by) {
            link.send(Msg::MoreLimits);
        }
    });
}
fn read_limits(cfg: &Ai) -> Option<(Vec<Plan>, Found)> {
    let app = claude_app_file();
    let claude = app.is_some();
    let mut all = vec![];
    if cfg.claude {
        let recent = os::util::now() - 30 * 86400;
        let told = smooth_core::store::claude_files(&data_dir()).into_iter().filter_map(|(account, f)| usage::claude_of(&account, &os::util::read(&f)?, age(&f)?));
        all.extend(told.filter(|p| p.id == "claude" || p.seen > recent));
        all.extend(app.and_then(claude_app));
    }
    let home = cfg.codex.then(codex_home).flatten();
    let since = || age(&home.as_ref()?.join("auth.json"));
    let codex_since = since();
    if let Some(home) = &home {
        all.extend(codex(home.join("sessions"), codex_since));
        let (asked, _) = ask::known();
        if asked.as_ref().is_some_and(|p| codex_since.is_some_and(|t| p.seen < t)) {
            ask::forget();
        } else {
            all.extend(asked.filter(|_| cfg.ask_codex));
        }
    }
    let files = os::agents::limits(cfg.t3);
    let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|t| usage::t3(t)).collect();
    let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
    t3.retain(|p| p.seen > newest - 86400);
    let orca = orca_file().map(|f| if cfg.orca { orca(f) } else { vec![] });
    let mut found = Found {
        codex_since,
        t3: files.map(|_| t3.len()),
        orca: orca.as_ref().map(Vec::len),
        claude,
        own: vec![],
        copilot: os::copilot::root().is_some(),
        opencode: os::opencode::database().is_some(),
        asked: ask::known().1,
    };
    all.extend(t3);
    all.extend(orca.into_iter().flatten());
    for s in &cfg.sources {
        let own = match s.starts_with("https://") {
            true => usage::own(&fetched(s), s, os::util::now()),
            false => os::util::read(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
        };
        found.own.push(own.len());
        all.extend(own);
    }
    (since() == codex_since).then(|| (usage::in_order(usage::merge(all)), found))
}
pub fn watch_source(link: &Link, path: &str) -> Option<os::files::Watch> {
    let (link, path) = (link.clone(), PathBuf::from(path));
    let dir = path.parent()?.to_path_buf();
    let written = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let mut last = written(&path);
    os::files::watch(&dir, move || {
        let now = written(&path);
        if now != std::mem::replace(&mut last, now) {
            link.send(Msg::MoreLimits);
        }
    })
}
struct Page {
    url: String,
    text: String,
    at: Option<Instant>,
}
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<Page>> = Mutex::new(vec![]);
    kept(&KEPT, url, || os::web::get(url).unwrap_or_default())
}
fn kept(pages: &Mutex<Vec<Page>>, url: &str, get: impl FnOnce() -> String) -> String {
    {
        let mut pages = pages.lock().unwrap();
        match pages.iter_mut().find(|p| p.url == url) {
            Some(p) if p.at.is_none_or(|t| t.elapsed().as_secs() < 290) => return p.text.clone(),
            Some(p) => p.at = None,
            None => pages.push(Page { url: url.into(), text: String::new(), at: None }),
        }
    }
    let text = get();
    if let Some(p) = pages.lock().unwrap().iter_mut().find(|p| p.url == url) {
        (p.text, p.at) = (text.clone(), Some(Instant::now()));
    }
    text
}
type Dated = (std::time::SystemTime, PathBuf);
fn orca_file() -> Option<Dated> {
    let f = PathBuf::from(std::env::var_os("APPDATA")?).join(r"orca\orca-usage-readings.json");
    Some((f.metadata().ok()?.modified().ok()?, f))
}
fn orca(f: Dated) -> Vec<Plan> {
    static KEPT: Mutex<Option<(Dated, Vec<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    match &*kept {
        Some((of, plans)) if *of == f => plans.clone(),
        _ => {
            let plans = os::util::read(&f.1).map(|t| usage::orca(&t)).unwrap_or_default();
            kept.insert((f, plans)).1.clone()
        }
    }
}
fn claude_app_file() -> Option<Dated> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    claude_app_file_in(dir("LOCALAPPDATA").as_deref(), dir("APPDATA").as_deref())
}
fn claude_app_file_in(local: Option<&Path>, roaming: Option<&Path>) -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let editions = local.into_iter().flat_map(|d| std::fs::read_dir(d.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path()));
    let msix = local.into_iter().flat_map(|d| {
        std::fs::read_dir(d.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("claude_"))
            .map(|e| e.path().join(r"LocalCache\Roaming\Claude"))
    });
    let files = editions.chain(msix).chain(roaming.map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = os::util::read(&f.1)?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(12);
    type Seen = (Option<i64>, Vec<(PathBuf, u64)>);
    static KEPT: Mutex<Option<(Seen, Option<Plan>)>> = Mutex::new(None);
    let seen = (since, files.iter().map(|(_, f)| (f.clone(), f.metadata().map_or(0, |m| m.len()))).collect());
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, plan)) = kept.as_ref().filter(|k| k.0 == seen) {
        return plan.clone();
    }
    let plan = usage::newest_codex(&files, since, |f| {
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.take(512 << 10).read_to_end(&mut b).ok()?;
        Some(b)
    });
    *kept = Some((seen, plan.clone()));
    plan
}

pub fn transparency(on: bool) {
    thread("transparency", move || {
        let _ = os::util::set_transparency(on);
    });
}

static LOOK: AtomicU64 = AtomicU64::new(0);
const SMALL: f32 = 480.0;
pub fn wallpaper(link: &Link, screens: Vec<(isize, i32, i32, i32, i32)>, glass: Option<bool>, live: Option<String>) {
    let link = link.clone();
    let turn = LOOK.fetch_add(1, SeqCst) + 1;
    thread("wallpaper", move || {
        let (mut small, mut accent, mut blurred) = (vec![], None, vec![]);
        for (id, x, y, w, h) in screens {
            let now = live.clone().map_or_else(|| os::wallpaper::current(x + w / 2, y + h / 2), os::wallpaper::Picture::File);
            let k = SMALL / w.max(h).max(1) as f32;
            let p = os::wallpaper::pixels(&now, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            if small.is_empty() {
                accent = smooth_core::color::accent(&p.rgba());
            }
            small.push((id, p));
            if let Some(clear) = glass {
                let (part, blur) = if clear { (3, 1) } else { (8, 9) };
                let mut p = os::wallpaper::pixels(&now, (w / part).max(1) as u32, (h / part).max(1) as u32);
                p.blur(blur);
                blurred.push((id, p));
            }
        }
        if LOOK.load(SeqCst) == turn {
            link.send(Msg::Wallpaper(small, accent, blurred));
        }
    });
}

pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::picture() {
            link.send(os::image::load(&p, 16).map_or_else(|e| Msg::Kept(Err(e.message())), |_| Msg::ChosenIcon(id, p)));
        }
    });
}

pub fn choose_tool(link: &Link, t: Tool) {
    let link = link.clone();
    thread("tool", move || {
        if let Some(p) = crate::pick::program() {
            link.send(Msg::ChosenTool(t, p));
        }
    });
}

pub fn keep_settings(link: &Link, cfg: Config) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(true) {
            link.send(Msg::Kept(cfg.save(Path::new(&p)).map_err(|e| e.to_string())));
        }
    });
}
pub fn load_settings(link: &Link) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(false) {
            link.send(Msg::Loaded(std::fs::read_to_string(p).ok().and_then(|t| Config::given(&t)).map(Box::new)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_app_file_finds_msix_and_picks_newest() {
        let base = std::env::temp_dir().join(format!("smooth-claude-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let local = base.join("Local");
        let roaming = base.join("Roaming");
        let old = roaming.join("Claude");
        let msix = local.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming").join("Claude");
        let other = local.join("Packages").join("Other_abc").join("LocalCache").join("Roaming").join("Claude");
        for d in [&old, &msix, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(old.join("plan-usage-history.json"), "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let expected = msix.join("plan-usage-history.json");
        std::fs::write(&expected, "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(other.join("plan-usage-history.json"), "{}").unwrap();

        let found = claude_app_file_in(Some(&local), Some(&roaming)).map(|(_, p)| p);
        assert_eq!(found, Some(expected));

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn looks_at_orca_again_when_it_wrote_something() {
        let f = std::env::temp_dir().join(format!("smooth-orca-{}.json", std::process::id()));
        let used = |used: i64, secs: u64| {
            std::fs::write(&f, format!(r#"{{"series":{{"local|codex|default|weekly":{{"points":[[100,{used},500]]}}}}}}"#)).unwrap();
            orca((std::time::UNIX_EPOCH + Duration::from_secs(secs), f.clone()))[0].windows[0].used
        };
        assert_eq!((used(15, 1), used(20, 1), used(20, 2)), (15.0, 15.0, 20.0));
        let _ = std::fs::remove_file(f);
    }
    #[test]
    fn a_slow_server_holds_up_nobody_else() {
        let pages = Mutex::new(vec![]);
        kept(&pages, "slow", || {
            assert_eq!(kept(&pages, "quick", || "b".into()), "b");
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "");
            "a".into()
        });
        for (url, text) in [("slow", "a"), ("quick", "b")] {
            assert_eq!(kept(&pages, url, || unreachable!("asked for again too soon")), text);
        }
        pages.lock().unwrap()[0].at = Instant::now().checked_sub(std::time::Duration::from_secs(300));
        let text = kept(&pages, "slow", || {
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "a");
            "c".into()
        });
        assert_eq!(text, "c");
    }
}

pub fn zapret(link: &Link, saved: Option<String>, run: bool) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let link = link.clone();
    thread("zapret", move || {
        if BUSY.swap(true, SeqCst) {
            return;
        }
        let result = batch_action(saved.clone(), run, |path| std::path::Path::new(path).is_file(), crate::pick::batch, os::util::open);
        link.send(Msg::Zapret(saved, result));
        BUSY.store(false, SeqCst);
    });
}

/// A re-selection only changes the shortcut. A cancelled dialog leaves it untouched.
fn batch_action(saved: Option<String>, run: bool, exists: impl Fn(&str) -> bool, choose: impl FnOnce(bool) -> Option<String>, open: impl FnOnce(&str) -> bool) -> Result<Option<String>, &'static str> {
    let valid = |s: &str| {
        let p = std::path::Path::new(s);
        p.is_absolute() && !s.contains('\0') && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("bat")) && exists(s)
    };
    let path = match saved {
        Some(path) if run && valid(&path) => path,
        _ => match choose(run) {
            None => return Ok(None),
            Some(path) if valid(&path) => path,
            _ => return Err(tr("Select an existing .bat file")),
        },
    };
    // Hand the path to ShellExecute as a file, with its own working directory and no command string.
    if run && !open(&path) {
        return Err(tr("Could not start Zapret. Right-click its button to choose another .bat file."));
    }
    Ok(Some(path))
}

#[cfg(test)]
mod zapret_tests {
    use super::*;
    const OLD: &str = r"D:\Программы\Zapret\general (ALT).bat";
    const NEW: &str = r"D:\Zapret 2\general.BAT";

    #[test]
    fn first_click_selects_and_runs_then_reuses_the_saved_path() {
        let picked = batch_action(
            None,
            true,
            |_| true,
            |run| {
                assert!(run);
                Some(OLD.into())
            },
            |p| p == OLD,
        )
        .unwrap();
        assert_eq!(picked.as_deref(), Some(OLD));
        assert_eq!(batch_action(picked, true, |_| true, |_| panic!(), |p| p == OLD).unwrap().as_deref(), Some(OLD));
    }

    #[test]
    fn changing_does_not_run_and_cancel_does_not_replace() {
        assert_eq!(
            batch_action(
                Some(OLD.into()),
                false,
                |_| true,
                |run| {
                    assert!(!run);
                    Some(NEW.into())
                },
                |_| panic!()
            )
            .unwrap()
            .as_deref(),
            Some(NEW)
        );
        assert_eq!(batch_action(Some(OLD.into()), false, |_| true, |_| None, |_| panic!()), Ok(None));
        assert_eq!(batch_action(None, true, |_| true, |_| None, |_| panic!()), Ok(None));
    }

    #[test]
    fn missing_path_reopens_picker_and_invalid_files_are_never_launched() {
        assert_eq!(batch_action(Some(OLD.into()), true, |p| p == NEW, |_| Some(NEW.into()), |p| p == NEW).unwrap().as_deref(), Some(NEW));
        for file in ["relative.bat", r"C:\test.bat.exe", r"C:\missing.bat", r"C:\run.cmd"] {
            assert!(batch_action(None, true, |p| !p.contains("missing"), |_| Some(file.into()), |_| panic!()).is_err());
        }
        assert!(batch_action(None, true, |_| true, |_| Some(NEW.into()), |_| false).is_err());
    }
}
