use crate::agents::Maker;
use crate::color::Color;
use crate::feeds::Town;
use crate::mail::Account;
use crate::spaces::Stand;
use crate::stash::Stash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top, Left, Right });
choice!(AppsOn { Everywhere, MainAndOwn, Own });
choice!(Several { Minimise, Show, Apart });
choice!(Previews { Always, Several, Never });
choice!(Marks { Dots, Lines, None });
choice!(Wheel { Nothing, Windows, Volume });
choice!(Zone { Middle, Left, Right });
choice!(Arrangement { Middle, Windows });
choice!(Backing { Off, Filled, Always });
choice!(Merge { Off, Hand, All });
choice!(SwitcherAt { Middle, Bar });
choice!(Hide { Never, Covered, Always });
choice!(TellOn { All, Main, Used });
choice!(Number { Fullest, Session, Week });
choice!(Count { Left, Used });
choice!(Detail { Rings, Apart, Numbers, Marks, Names });
choice!(Agents { Off, Needed, All });
choice!(Showing { Bar, Panel, Hidden });
choice!(Position { Bar, TopLeft, Top, TopRight, BottomLeft, Bottom, BottomRight });
choice!(DiskShows { Free, Activity });
choice!(Player { Classic, Waves, Picture, Compact });
choice!(GpuShows { Load, Memory, Temperature });
choice!(Meters { Full, Compact, Number });
choice!(AtRest { Greeting, Date, Weather, Words, Dot, Nothing });
choice!(Desks { Dots, Numbers });
choice!(Scrolling { Volume, Desktops });
choice!(Shows { Auto, Always, Never });
choice!(Symbol { Clock, Weather, Network, Sound, Battery, Microphone, Camera });
choice!(Percentage { Always, Low, Never });
choice!(DateShows { Day, Windows, Full, Off });
choice!(Glass { Live, Wallpaper, Solid, Liquid });
choice!(Border { Normal, Clear, Off });
choice!(Theme { Dark, Light, Auto });
choice!(Animations { Windows, On, Off });
choice!(MotionStyle { Springy, Calm });
choice!(Switching { Grid, Cards });
choice!(Area { AltTab, Panels, Menus, Bar, Notices, Previews, Minimise });
choice!(Minimise { Windows, Genie });
choice!(Pointer { Windows, Round, Blade, Ring });
choice!(Saving { Windows, Always, Never });
choice!(Clock { Auto, H24, H12 });
choice!(DateStyle { Weekday, DayMonth, MonthDay });
choice!(Reach { Listed, Others });
choice!(Week { Auto, Monday, Saturday, Sunday });
choice!(Calendar { Off, Gregorian, Persian, Islamic, Hebrew, Chinese, Vietnamese, Korean });
impl Calendar {
    pub const MAIN: [Self; 4] = [Self::Gregorian, Self::Persian, Self::Islamic, Self::Hebrew];
}
choice!(Units { Celsius, Fahrenheit });
choice!(Layout { Saved, Halves, Thirds, MainAndTwo, Quarters });
choice!(Again { Off, Ask, Always });
choice!(Badge { Apps, Work, Code, Web, Write, Music, Play, Home });
choice!(AppsAs { Grid, List });
choice!(StartAt { Pill, Middle, Button });
choice!(StartButton { Smooth, Squares, Picture, Hidden });
choice!(StartSize { Small, Normal, Large });
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Qwant, Startpage, Ecosia, Kagi, Own });

impl Position {
    pub fn place(self) -> Option<(Edge, f32)> {
        Some(match self {
            Position::Bar => return None,
            Position::TopLeft => (Edge::Top, 0.0),
            Position::Top => (Edge::Top, 0.5),
            Position::TopRight => (Edge::Top, 1.0),
            Position::BottomLeft => (Edge::Bottom, 0.0),
            Position::Bottom => (Edge::Bottom, 0.5),
            Position::BottomRight => (Edge::Bottom, 1.0),
        })
    }
}
impl Engine {
    pub const KNOWN: [(Engine, &str, &str); 8] = [
        (Engine::Google, "Google", "https://www.google.com/search?q=%s"),
        (Engine::DuckDuckGo, "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
        (Engine::Bing, "Bing", "https://www.bing.com/search?q=%s"),
        (Engine::Brave, "Brave", "https://search.brave.com/search?q=%s"),
        (Engine::Qwant, "Qwant", "https://www.qwant.com/?q=%s"),
        (Engine::Startpage, "Startpage", "https://www.startpage.com/do/search?q=%s"),
        (Engine::Ecosia, "Ecosia", "https://www.ecosia.org/search?q=%s"),
        (Engine::Kagi, "Kagi", "https://kagi.com/search?q=%s"),
    ];
}

pub fn site(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let plain = |s: &str| !s.contains(|c: char| c.is_whitespace() || c.is_control());
    (!host.is_empty() && !host.contains(['%', '@']) && path.contains("%s") && plain(rest)).then(|| host.strip_prefix("www.").unwrap_or(host))
}

impl SearchCfg {
    pub fn web(&self, q: &str) -> (&str, String) {
        let known = Engine::KNOWN.iter().find(|k| k.0 == self.engine).map(|k| (k.1, k.2));
        let own = || site(&self.own).map(|name| (name, self.own.as_str()));
        let (name, address) = known.or_else(own).unwrap_or((Engine::KNOWN[0].1, Engine::KNOWN[0].2));
        (name, address.replace("%s", &crate::search::encode(q)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Alarms,
    Shutdown,
    Tray,
    Charge,
    Desktops,
    ShowDesktop,
    Spaces,
    Stopwatch,
    Calculator,
    Notes,
    Habits,
    Subscriptions,
    Mail,
    Share,
    Settings,
    Mutes,
    Music,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Music,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Alarms,
        Island::Shutdown,
        Island::Tray,
        Island::Charge,
        Island::Desktops,
        Island::ShowDesktop,
        Island::Spaces,
        Island::Stopwatch,
        Island::Calculator,
        Island::Notes,
        Island::Habits,
        Island::Subscriptions,
        Island::Mail,
        Island::Share,
        Island::Settings,
        Island::Mutes,
    ];
    pub const TOOLS: [Island; 7] = [Island::Stopwatch, Island::Calculator, Island::Notes, Island::Habits, Island::Subscriptions, Island::Mail, Island::Share];
    pub fn meter(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tile {
    Network,
    Bluetooth,
    Sound,
    Power,
    Vpn,
    Quiet,
    Focus,
    Theme,
    Screenshot,
    #[serde(alias = "picker")]
    ColourPicker,
    NightLight,
    DarkMode,
    Airplane,
    Hotspot,
    BatterySaver,
    Microphones,
    Cast,
    Project,
    Accessibility,
    Recording,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[
        Tile::Network,
        Tile::Bluetooth,
        Tile::Sound,
        Tile::Power,
        Tile::Vpn,
        Tile::Quiet,
        Tile::Focus,
        Tile::Theme,
        Tile::Screenshot,
        Tile::ColourPicker,
        Tile::NightLight,
        Tile::DarkMode,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::BatterySaver,
        Tile::Microphones,
        Tile::Cast,
        Tile::Project,
        Tile::Accessibility,
        Tile::Recording,
    ];
    pub fn wide(self) -> bool {
        matches!(self, Tile::Network | Tile::Bluetooth | Tile::Sound | Tile::Power | Tile::Vpn)
    }
}

fn known<'a, D: Deserializer<'a>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<toml::Value>::deserialize(d)?.into_iter().filter_map(|v| v.try_into().ok()).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub switcher: Switcher,
    pub quick: QuickCfg,
    pub status: Status,
    pub pill: PillCfg,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub scroll: Scroll,
    pub phone: Phone,
    pub share: Share,
    pub mail: Mail,
    pub spaces: Spaces,
    pub reopen: Reopen,
    pub tiling: Tiling,
    pub live: LiveCfg,
    pub tools: Tools,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spaces {
    #[serde(deserialize_with = "known")]
    pub list: Vec<Space>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Space {
    pub name: String,
    pub icon: Badge,
    pub layout: Layout,
    pub key: u8,
    pub apps: Vec<Stand>,
}
impl Spaces {
    pub const KEYS: u8 = 9;
    pub fn give_key(&mut self, space: usize, key: u8) {
        for (i, s) in self.list.iter_mut().enumerate() {
            if i == space {
                s.key = key;
            } else if s.key == key {
                s.key = 0;
            }
        }
    }
    pub fn free_key(&self) -> u8 {
        (1..=Self::KEYS).find(|k| self.list.iter().all(|s| s.key != *k)).unwrap_or(0)
    }
    pub fn keys(&self) -> u32 {
        self.list.iter().filter(|s| s.key > 0).fold(0, |all, s| all | 1 << (s.key - 1))
    }
    fn repair(&mut self) {
        let mut used = std::collections::HashSet::new();
        for s in &mut self.list {
            if s.key > Self::KEYS || !used.insert(s.key) {
                s.key = 0;
            }
            s.apps.iter_mut().for_each(Stand::repair);
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reopen {
    pub mode: Again,
    pub except: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tiling {
    pub key: bool,
    pub auto: bool,
    pub layout: Layout,
    pub gap: u32,
    pub not_on: Vec<String>,
    pub except: Vec<String>,
}
impl Tiling {
    pub const GAPS: [u32; 4] = [0, 8, 16, 24];
}
impl Default for Tiling {
    fn default() -> Self {
        Self { key: false, auto: false, layout: Layout::MainAndTwo, gap: Self::GAPS[1], not_on: vec![], except: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveCfg {
    pub picture: String,
    pub rate: u32,
    pub on_battery: bool,
    pub mouse: bool,
    pub music: bool,
}
impl LiveCfg {
    pub const SLOWEST: u32 = 10;
    const USUAL: [u32; 3] = [30, 60, 120];
    pub fn rate_on(&self, hertz: u32) -> u32 {
        if self.rate == 0 {
            hertz
        } else {
            self.rate.clamp(Self::SLOWEST, hertz.max(Self::SLOWEST))
        }
    }
    pub fn place(&self, hertz: u32) -> f32 {
        (self.rate_on(hertz) - Self::SLOWEST) as f32 / hertz.saturating_sub(Self::SLOWEST).max(1) as f32
    }
    pub fn turn(&mut self, place: f32, hertz: u32) {
        let n = Self::SLOWEST + (hertz.saturating_sub(Self::SLOWEST) as f32 * place).round() as u32;
        let near = Self::USUAL.into_iter().find(|k| k.abs_diff(n) < 2).unwrap_or(n);
        self.rate = if place >= 1.0 || near >= hertz { 0 } else { near };
    }
}
impl Default for LiveCfg {
    fn default() -> Self {
        Self { picture: String::new(), rate: 60, on_battery: false, mouse: false, music: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    TaskManager,
    Files,
    Settings,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub task_manager: String,
    pub file_manager: String,
    pub settings: String,
}
impl Tools {
    pub fn slot(&mut self, t: Tool) -> &mut String {
        match t {
            Tool::TaskManager => &mut self.task_manager,
            Tool::Files => &mut self.file_manager,
            Tool::Settings => &mut self.settings,
        }
    }
    pub fn chosen(&self, t: Tool) -> Option<&str> {
        let p = match t {
            Tool::TaskManager => &self.task_manager,
            Tool::Files => &self.file_manager,
            Tool::Settings => &self.settings,
        };
        Some(p.trim().trim_matches('"').trim()).filter(|p| !p.is_empty())
    }
}
impl Tool {
    pub fn of(target: &str, folder: bool) -> Option<(Tool, String)> {
        let low = target.to_lowercase();
        if low.starts_with("ms-settings:") {
            return Some((Tool::Settings, target.to_owned()));
        }
        match low.rsplit('\\').next() {
            Some("taskmgr.exe") => Some((Tool::TaskManager, String::new())),
            Some("explorer.exe") => Some((Tool::Files, String::new())),
            _ if folder => Some((Tool::Files, format!("\"{target}{}\"", if target.ends_with('\\') { "\\" } else { "" }))),
            _ => None,
        }
    }
}

fn percent<'a, D: serde::Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(f32),
        Name(String),
    }
    Ok(match Size::deserialize(d)? {
        Size::Number(n) => n,
        Size::Name(n) if n == "small" => 88.0,
        Size::Name(n) if n == "large" => 114.0,
        Size::Name(n) if n == "larger" => 130.0,
        Size::Name(_) => 100.0,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: String,
    pub name: String,
    #[serde(deserialize_with = "percent")]
    pub size: f32,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    pub clips_key: bool,
    pub search_key: bool,
    pub clock: Clock,
    pub date: DateStyle,
    pub week: Week,
    pub calendar: Calendar,
    pub second_calendar: Calendar,
    pub welcomed: bool,
    pub updates: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub place: SwitcherAt,
    pub by_click: bool,
    pub this_screen: bool,
    pub same_app: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    pub tint: f32,
    pub blur: f32,
    pub bend: f32,
    pub fringe: f32,
    pub flex: f32,
    pub shadows: f32,
    pub corners: f32,
    pub border: Border,
    pub accent: String,
    pub font: String,
    pub switcher: Switching,
    pub minimise: Minimise,
    pub pull: f32,
    pub animations: Animations,
    pub style: MotionStyle,
    #[serde(deserialize_with = "crate::pace::read")]
    pub speed: f32,
    pub speeds: BTreeMap<Area, f32>,
    pub waits: BTreeMap<Area, u32>,
    pub marquee: bool,
    pub saving: Saving,
    pub album_colour: bool,
    pub desktop_menu: bool,
    pub pointer: Pointer,
    pub pointer_size: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub merge: Merge,
    pub joined: Vec<Island>,
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    pub locked: bool,
    pub all_screens: bool,
    pub screens: BTreeMap<String, OnScreen>,
    pub apps_on: AppsOn,
    pub floating_panels: bool,
    pub hide: Hide,
    pub edge_glow: bool,
    pub line: bool,
    pub on_alert: bool,
    pub reserve_space: bool,
    pub distance: f32,
    pub backing: Backing,
    pub icon_size: f32,
    pub magnify: bool,
    pub growth: f32,
    pub hop: bool,
    pub round_icons: bool,
    pub recycle_bin: bool,
    pub middle_click_closes: bool,
    pub several: Several,
    pub wheel: Wheel,
    pub marks: Marks,
    pub recent: u8,
    pub titles: bool,
    pub labels: bool,
    pub jumps: bool,
    pub badges: bool,
    pub previews: Previews,
    pub peek: bool,
    pub meters: Meters,
    pub disk: DiskShows,
    pub drive: String,
    pub adapter: String,
    pub bits: bool,
    pub desktops: Desks,
    pub scrolling: Scrolling,
    pub gpu: GpuShows,
    pub card: String,
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub hidden_devices: BTreeMap<String, String>,
    pub always_show: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub profiles: BTreeMap<String, Profile>,
    pub start_button: StartButton,
    pub start_pins: Option<crate::start::StartPins>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub start_folders: BTreeMap<String, String>,
    pub zapret_files: Vec<String>,
    pub tray_pins: Vec<String>,
    pub tray_order: Vec<String>,
    pub by_tray: Vec<String>,
    pub tray_hidden: Vec<String>,
    pub tray_arrow: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnScreen {
    pub off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide: Option<Hide>,
    pub without: Vec<Island>,
}

impl Bar {
    /// Smooth RU through 0.6.4 grouped apps at the first occurrence of each folder name.
    pub fn migrate_start(&mut self, taskbar: &[String]) {
        use crate::start::{Folder, Pin, StartPins};
        if self.start_folders.is_empty() {
            return;
        }
        let mut pins = self.start_pins.take().unwrap_or_else(|| StartPins::from_bar(self.pins.as_deref().unwrap_or(taskbar)));
        let legacy = std::mem::take(&mut self.start_folders);
        let mut groups = BTreeMap::new();
        let mut next = pins.folders().map(|f| f.id).max().unwrap_or(0);
        for pin in std::mem::take(&mut pins.0) {
            if let Pin::App(id) = &pin {
                if let Some(name) = legacy.get(id).filter(|n| !n.trim().is_empty()) {
                    let pos = *groups.entry(name).or_insert_with(|| {
                        next = next.wrapping_add(1);
                        pins.0.push(Pin::Folder(Folder { id: next, name: name.clone(), apps: vec![], keep_single: true }));
                        pins.0.len() - 1
                    });
                    if let Pin::Folder(f) = &mut pins.0[pos] {
                        f.apps.push(id.clone());
                    }
                    continue;
                }
            }
            pins.0.push(pin);
        }
        self.start_pins = Some(pins);
    }
    /// Update the selected entry in place. A stale dialog must never overwrite a different entry.
    pub fn save_zapret(&mut self, old: Option<&str>, path: String) -> bool {
        let index = old.and_then(|s| self.zapret_files.iter().position(|p| p == s));
        if self.zapret_files.iter().enumerate().any(|(i, p)| Some(i) != index && p.eq_ignore_ascii_case(&path)) {
            return false;
        }
        match index {
            Some(i) => self.zapret_files[i] = path,
            None if old.is_none() => self.zapret_files.push(path),
            None => return false,
        }
        true
    }

    pub const ALL_DRIVES: &'static str = "all";
    pub fn drives<'a, T>(&self, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        let one = |d: &T| self.drive.len() == 1 && self.drive.starts_with(letter(d));
        match all.iter().find(|d| one(d)) {
            Some(d) => std::slice::from_ref(d),
            None if self.drive == Self::ALL_DRIVES => all,
            None => &all[..all.len().min(1)],
        }
    }
    pub fn bars(&self, all: &[&str]) -> Vec<usize> {
        let on = |k: &str| self.all_screens && self.screens.get(k).is_none_or(|s| !s.off);
        let v: Vec<usize> = (0..all.len()).filter(|n| on(all[*n])).collect();
        if v.is_empty() {
            (0..all.len().min(1)).collect()
        } else {
            v
        }
    }
    pub fn toggle_screen(&mut self, screen: &str, all: &[&str]) {
        let on = self.bars(all);
        for n in &on {
            self.on_screen(all[*n], |s| s.off = false);
        }
        let has = on.iter().any(|n| all[*n] == screen);
        self.on_screen(screen, |s| s.off = has && on.len() > 1);
    }
    pub fn on_screen(&mut self, screen: &str, f: impl FnOnce(&mut OnScreen)) {
        let mut s = self.screens.remove(screen).unwrap_or_default();
        f(&mut s);
        if s != OnScreen::default() {
            self.screens.insert(screen.to_owned(), s);
        }
    }
    pub fn hide_on(&self, screen: &str) -> Hide {
        self.screens.get(screen).and_then(|s| s.hide).unwrap_or(self.hide)
    }
    pub fn is_on(&self, i: Island, screen: &str) -> bool {
        self.screens.get(screen).is_none_or(|s| !s.without.contains(&i))
    }
    pub const ZONES: [Zone; 3] = [Zone::Left, Zone::Middle, Zone::Right];
    pub fn row(&self, z: Zone) -> &Vec<Island> {
        match z {
            Zone::Left => &self.left,
            Zone::Middle => &self.order,
            Zone::Right => &self.right,
        }
    }
    fn row_mut(&mut self, z: Zone) -> &mut Vec<Island> {
        match z {
            Zone::Left => &mut self.left,
            Zone::Middle => &mut self.order,
            Zone::Right => &mut self.right,
        }
    }
    pub fn islands(&self) -> impl Iterator<Item = Island> + '_ {
        Self::ZONES.into_iter().flat_map(|z| self.row(z).iter().copied())
    }
    pub fn zone(&self, i: Island) -> Option<Zone> {
        Self::ZONES.into_iter().find(|z| self.row(*z).contains(&i))
    }
    pub fn gathered(&self) -> Option<Zone> {
        Self::ZONES.into_iter().find(|z| self.merge == Merge::All && self.row(*z).len() == self.islands().count())
    }
    pub fn gather(&mut self, to: Zone) {
        let (before, all) = (self.neighbours(), self.islands().collect());
        (self.left, self.order, self.right) = Default::default();
        *self.row_mut(to) = all;
        self.part(&before);
    }
    pub fn put(&mut self, i: Island, to: Option<Zone>) {
        let whole = self.gathered();
        let to = to.map(|z| whole.unwrap_or(z));
        if self.zone(i) == to {
            return;
        }
        self.take(i);
        let Some(z) = to else { return };
        let row = self.row(z);
        let next = match z {
            Zone::Right if whole.is_none() && i != Island::ShowDesktop => row.first(),
            Zone::Left | Zone::Right if whole.is_none() => None,
            _ => row.last().filter(|l| **l == Island::Status),
        };
        self.place(i, z, next.copied(), None);
    }
    pub fn arrangement(&self) -> Option<Arrangement> {
        if self.left.is_empty() && self.right.iter().all(|i| *i == Island::ShowDesktop) {
            return Some(Arrangement::Middle);
        }
        let at = [Island::Apps, Island::Pill, Island::Status].map(|i| self.zone(i));
        (at == [Some(Zone::Left), Some(Zone::Middle), Some(Zone::Right)]).then_some(Arrangement::Windows)
    }
    pub fn arrange(&mut self, to: Arrangement) {
        if self.merge == Merge::All && to == Arrangement::Middle {
            return self.gather(Zone::Middle);
        }
        if self.arrangement() == Some(to) {
            return;
        }
        use Island::*;
        let is = |i: &Island| self.zone(*i).is_some();
        let widgets = || self.islands().filter(|i| !i.fixed() && !matches!(i, Tray | ShowDesktop));
        let status = [Tray, Status].into_iter().filter(is);
        let before = self.neighbours();
        (self.left, self.order, self.right) = match to {
            Arrangement::Middle => (vec![], [Apps, Pill].into_iter().chain(widgets()).chain(status).collect(), [ShowDesktop].into_iter().filter(is).collect()),
            Arrangement::Windows => (vec![Apps], vec![Pill], widgets().chain(status).chain([ShowDesktop].into_iter().filter(is)).collect()),
        };
        self.part(&before);
    }
    fn part(&mut self, before: &[(Island, Island)]) {
        let now = self.neighbours();
        self.joined.retain(|i| now.iter().any(|p| p.1 == *i && before.contains(p)));
    }
    fn neighbours(&self) -> Vec<(Island, Island)> {
        Self::ZONES.into_iter().flat_map(|z| self.row(z).windows(2).map(|p| (p[0], p[1]))).collect()
    }
    pub fn reset_layout(&mut self) {
        let new = Bar::default();
        (self.left, self.order, self.right, self.joined) = (new.left, new.order, new.right, new.joined);
        self.place_tray();
        for s in self.screens.values_mut() {
            s.without.clear();
        }
    }
    pub fn has_tray(&self) -> bool {
        self.tray_arrow || !self.tray_pins.is_empty()
    }
    pub fn place_tray(&mut self) {
        if self.zone(Island::Tray).is_none() && self.has_tray() {
            let row = self.row_mut(self.zone(Island::Status).unwrap_or_default());
            let at = row.iter().position(|i| *i == Island::Status).unwrap_or(0);
            row.insert(at, Island::Tray);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.drop_tray(key, &TrayDrop::Pin(None));
        }
    }
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else {
            self.tray_pins.retain(|k| k != key);
            self.tray_hidden.push(key.to_owned());
        }
    }
    pub fn drop_tray(&mut self, key: &str, to: &TrayDrop) {
        match to {
            TrayDrop::Keep | TrayDrop::Among(_) => return,
            TrayDrop::Pin(Some(before)) if before == key => return,
            _ => self.tray_pins.retain(|k| k != key),
        }
        if let TrayDrop::Pin(before) = to {
            let at = before.as_ref().and_then(|b| self.tray_pins.iter().position(|k| k == b)).unwrap_or(self.tray_pins.len());
            self.tray_pins.insert(at, key.to_owned());
            self.tray_hidden.retain(|k| k != key);
            self.place_tray();
        }
    }
    fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for z in [Zone::Left, Zone::Right, Zone::Middle] {
            self.row_mut(z).retain(|i| seen.insert(*i));
        }
        self.joined.retain(|i| seen.remove(i));
        for (must, at) in [(Island::Apps, 0), (Island::Pill, 1), (Island::Status, usize::MAX)] {
            if self.zone(must).is_none() {
                self.order.insert(at.min(self.order.len()), must);
            }
        }
        for s in self.screens.values_mut() {
            s.without.retain(|i| *i != Island::Pill);
        }
        self.screens.retain(|_, s| *s != OnScreen::default());
        let (pins, hidden, start) = (&self.pins, &self.hidden_apps, &self.start_pins);
        self.profiles.retain(|id, _| pins.iter().flatten().chain(hidden).any(|p| p == id) || start.as_ref().is_some_and(|s| s.contains(id)));
        for keys in [&mut self.tray_pins, &mut self.tray_order, &mut self.tray_hidden] {
            let mut seen = std::collections::HashSet::new();
            *keys = keys.iter().map(|k| lasting(k)).filter(|k| seen.insert(k.clone())).collect();
        }
        self.tray_hidden.retain(|k| !self.tray_pins.contains(k));
        self.distance = if self.distance.is_finite() { self.distance.clamp(0.0, Bar::DISTANCE_MAX).round() } else { 8.0 };
        self.growth = if self.growth.is_finite() { self.growth.clamp(Bar::GROWTH_MIN, Bar::GROWTH_MAX) } else { 1.4 };
        self.recent = self.recent.min(Bar::RECENT_MAX);
        self.icon_size = if self.icon_size.is_finite() { self.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
    }
}

pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}
fn lasting(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TrayDrop {
    #[default]
    Keep,
    Pin(Option<String>),
    Out,
    Among(String),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub app: String,
    pub name: String,
    pub icon: String,
    pub command: String,
}

impl Profile {
    pub fn start(&self) -> (String, String) {
        crate::removal::split(&self.command, |p| Path::new(p).is_file())
    }
}

impl Bar {
    pub const DISTANCE_MAX: f32 = 24.0;
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const GROWTH_MIN: f32 = 1.1;
    pub const GROWTH_MAX: f32 = 1.8;
    pub const RECENT_MAX: u8 = 5;

    pub fn floats(&self) -> bool {
        self.floating_panels || self.edge.upright()
    }
    pub fn grows(&self) -> f32 {
        self.growth.min(47.0 / self.icon_size)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub seconds: bool,
    pub date: DateShows,
    pub two_lines: bool,
    pub calendar: bool,
    pub hidden: Vec<Symbol>,
    pub battery_percent: Percentage,
    pub keyboard: Shows,
    pub keyboard_pill: bool,
}
impl Status {
    pub const LOW: u8 = 20;
    pub fn shows(&self, s: Symbol) -> bool {
        !self.hidden.contains(&s)
    }
    pub fn show(&mut self, s: Symbol, on: bool) {
        self.hidden.retain(|x| *x != s);
        if !on {
            self.hidden.push(s);
        }
    }
    pub fn names_keyboard(&self, layouts: &[isize]) -> bool {
        match self.keyboard {
            Shows::Auto => layouts.len() > 1 || layouts.iter().any(|l| crate::keyboard::writes_two_ways(*l)),
            Shows::Always => true,
            Shows::Never => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillCfg {
    pub at_rest: AtRest,
    pub words: String,
    pub brightness: bool,
    pub changes: bool,
    pub music: bool,
    pub quiet: Vec<String>,
    pub keys: bool,
    pub progress: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickCfg {
    #[serde(deserialize_with = "known")]
    pub tiles: Vec<Tile>,
    pub percent: bool,
    pub all_screens: bool,
    pub chime: bool,
    pub drives: bool,
}

impl QuickCfg {
    pub fn toggle(&mut self, t: Tile) {
        if self.tiles.contains(&t) {
            self.tiles.retain(|x| *x != t);
        } else {
            self.tiles.push(t);
        }
    }
    pub fn step(&mut self, t: Tile, back: bool) {
        let alike: Vec<usize> = (0..self.tiles.len()).filter(|i| self.tiles[*i].wide() == t.wide()).collect();
        let Some(n) = alike.iter().position(|i| self.tiles[*i] == t) else { return };
        if let Some(to) = if back { n.checked_sub(1) } else { Some(n + 1) }.and_then(|m| alike.get(m)) {
            self.tiles.swap(alike[n], *to);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub new_songs: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    pub agents: bool,
    pub tools: Vec<Island>,
    pub player: Player,
    pub lyrics: bool,
    pub break_minutes: i64,
    pub timers: [i64; 2],
    pub ring: bool,
}
impl Home {
    pub fn toggle(&mut self, t: Island) {
        if self.tools.contains(&t) {
            self.tools.retain(|x| *x != t);
        } else {
            self.tools.push(t);
            self.tools.sort();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub here: bool,
    pub found: Option<Town>,
    pub units: Units,
    pub air: bool,
}
impl WeatherCfg {
    pub fn spot(&self) -> Option<&Town> {
        self.found.as_ref().filter(|_| self.here).or(self.town.as_ref())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaunchKey {
    Off,
    #[default]
    AltSpace,
    CtrlSpace,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub web: bool,
    pub engine: Engine,
    pub own: String,
    pub files: bool,
    pub everything: bool,
    pub windows_start: bool,
    pub start_at: StartAt,
    pub start_size: StartSize,
    pub pinned: bool,
    pub recent: bool,
    pub places: bool,
    pub all_apps: bool,
    pub sieve: bool,
    pub launcher: LaunchKey,
    pub launcher_except: Vec<String>,
    pub apps_as: AppsAs,
    pub folders: bool,
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub quiet_shared: bool,
    pub in_pill: bool,
    pub position: Position,
    pub only_ours: bool,
    pub flashing: bool,
    pub screen: TellOn,
    pub codes: bool,
    pub over_full: bool,
    pub seconds: u32,
    pub agents: Agents,
    pub copilot: Agents,
    pub opencode: Agents,
    pub shots: bool,
    pub remind: i64,
    pub low_charge: bool,
    pub downloads: bool,
    pub muted: Vec<String>,
    pub calls: bool,
    pub call_apps: Vec<String>,
    pub no_flash: Vec<String>,
}

impl Alerts {
    pub const ENDLESS: u32 = 0;
    pub const LONGEST: u32 = 3600;
    pub const TIMES: [u32; 4] = [4, 6, 10, 20];
    pub fn time(&self) -> Option<Duration> {
        (self.seconds != Self::ENDLESS).then(|| Duration::from_secs(self.seconds as u64))
    }
    pub fn brief(&self) -> Duration {
        self.time().unwrap_or(Duration::from_secs(Self::default().seconds as u64))
    }
    pub fn own_time(&self) -> bool {
        self.time().is_some() && !Self::TIMES.contains(&self.seconds)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    pub skip_secrets: bool,
    pub forget_days: u32,
    pub remember: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    pub t3: bool,
    pub claude: bool,
    pub codex: bool,
    pub ask_codex: bool,
    pub orca: bool,
    pub sources: Vec<String>,
    pub number: Number,
    pub both: bool,
    pub count: Count,
    pub detail: Detail,
    pub colours: bool,
    pub grouped: bool,
    pub warn: bool,
    pub accounts: BTreeMap<String, Showing>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phone {
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Share {
    pub on: bool,
    pub name: String,
    #[serde(deserialize_with = "known")]
    pub trusted: Vec<Trusted>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trusted {
    pub id: String,
    pub name: String,
}
impl Share {
    pub fn trusts(&self, id: &str) -> bool {
        self.trusted.iter().any(|t| t.id.eq_ignore_ascii_case(id))
    }
    pub fn trust(&mut self, who: Trusted) {
        if !who.id.is_empty() && !self.trusts(&who.id) {
            self.trusted.push(who);
        }
    }
    pub fn distrust(&mut self, id: &str) {
        self.trusted.retain(|t| !t.id.eq_ignore_ascii_case(id));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mail {
    pub tell: bool,
    #[serde(deserialize_with = "known")]
    pub accounts: Vec<Account>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feel {
    pub step: f64,
    pub step_sideways: f64,
    pub friction: f64,
    pub boost: f64,
    pub soften_ms: f64,
    pub shift_sideways: bool,
    pub reverse: bool,
    pub reverse_sideways: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scroll {
    pub on: bool,
    pub reach: Reach,
    pub apps: Vec<String>,
    pub except: Vec<String>,
    pub boost_window_ms: f64,
    pub boost_curve: f64,
    pub max_speed: f64,
    pub stop_speed: f64,
    pub at_once: f64,
    pub feel: Feel,
    pub own: BTreeMap<String, Feel>,
}

impl General {
    pub const SIZE_MIN: f32 = 70.0;
    pub const SIZE_MAX: f32 = 150.0;
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE_MIN + (Self::SIZE_MAX - Self::SIZE_MIN) * v) / 5.0).round() * 5.0
    }
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: 100.0,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            search_key: true,
            clock: Clock::Auto,
            date: DateStyle::Weekday,
            week: Week::Auto,
            calendar: Calendar::Gregorian,
            second_calendar: Calendar::Off,
            welcomed: false,
            updates: true,
        }
    }
}
impl Look {
    pub const THICKEST: f32 = 0.95;
    pub const POINTER_MOST: f32 = 3.0;
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            blur: 1.0,
            bend: 1.0,
            fringe: 1.0,
            flex: 1.0,
            accent: "#0091ff".into(),
            shadows: 100.0,
            corners: 100.0,
            border: Border::Normal,
            font: String::new(),
            switcher: Switching::Grid,
            minimise: Minimise::Windows,
            pull: 1.0,
            animations: Animations::Windows,
            style: MotionStyle::Springy,
            speed: crate::pace::NORMAL,
            speeds: BTreeMap::new(),
            waits: BTreeMap::new(),
            saving: Saving::Windows,
            marquee: true,
            album_colour: true,
            desktop_menu: false,
            pointer: Pointer::Windows,
            pointer_size: 1.0,
        }
    }
}
impl Bar {
    fn take(&mut self, i: Island) {
        let Some(z) = self.zone(i) else { return };
        let row = self.row_mut(z);
        let at = row.iter().position(|x| *x == i).unwrap_or(0);
        row.remove(at);
        let next = row.get(at).copied();
        if i != Island::Pill && !self.joined.contains(&i) {
            self.joined.retain(|x| Some(*x) != next);
        }
        self.joined.retain(|x| *x != i);
    }
    pub fn place(&mut self, i: Island, to: Zone, next: Option<Island>, onto: Option<Island>) {
        self.take(i);
        let onto = onto.filter(|o| *o != Island::Pill && i != Island::Pill);
        let row = self.row_mut(to);
        let place = |k: Option<Island>| row.iter().position(|o| Some(*o) == k);
        let after = place(onto).filter(|_| onto != next);
        let at = after.map(|k| k + 1).or(place(next)).unwrap_or(row.len());
        let (before, next) = (at.checked_sub(1).map(|k| row[k]), row.get(at).copied());
        row.insert(at, i);
        if i == Island::Pill {
            return;
        }
        if next.is_some_and(|n| self.joined.contains(&n)) {
            if before == Some(Island::Pill) {
                self.joined.retain(|x| Some(*x) != next);
            } else {
                self.joined.push(i);
            }
        }
        let glued = if after.is_some() { Some(i) } else { onto.and(next) };
        if let Some(k) = glued.filter(|k| !self.joined.contains(k)) {
            self.joined.push(k);
        }
    }
    pub fn together(&self, a: Island, b: Island) -> bool {
        if self.merge != Merge::Hand {
            return self.merge == Merge::All;
        }
        let Some(row) = self.zone(a).filter(|z| self.zone(b) == Some(*z)).map(|z| self.row(z)) else { return false };
        let place = |i| row.iter().position(|o| *o == i);
        let (Some(a), Some(b)) = (place(a), place(b)) else { return false };
        let (a, b) = (a.min(b), a.max(b));
        !row[a..=b].contains(&Island::Pill) && row[a + 1..=b].iter().all(|i| self.joined.contains(i))
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Apps, Pill, Status],
            left: vec![],
            right: vec![],
            merge: Merge::Off,
            joined: vec![],
            locked: false,
            all_screens: true,
            screens: BTreeMap::new(),
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Always,
            edge_glow: false,
            line: false,
            on_alert: false,
            reserve_space: false,
            distance: 8.0,
            backing: Backing::Off,
            icon_size: 26.0,
            magnify: true,
            growth: 1.4,
            hop: true,
            round_icons: false,
            recycle_bin: false,
            middle_click_closes: false,
            several: Several::Minimise,
            wheel: Wheel::Volume,
            marks: Marks::Dots,
            recent: 0,
            titles: false,
            labels: true,
            jumps: true,
            badges: true,
            previews: Previews::Always,
            peek: false,
            meters: Meters::Full,
            disk: DiskShows::Free,
            drive: String::new(),
            adapter: String::new(),
            bits: false,
            desktops: Desks::Dots,
            scrolling: Scrolling::Volume,
            gpu: GpuShows::Load,
            card: String::new(),
            pins: None,
            hidden_apps: vec![],
            hidden_devices: BTreeMap::new(),
            always_show: vec![],
            icons: BTreeMap::new(),
            start_button: StartButton::Smooth,
            profiles: BTreeMap::new(),
            start_pins: None,
            start_folders: BTreeMap::new(),
            zapret_files: vec![],
            tray_pins: vec![],
            tray_order: vec![],
            by_tray: vec![],
            tray_hidden: vec![],
            tray_arrow: false,
        }
    }
}
impl Default for QuickCfg {
    fn default() -> Self {
        use Tile::*;
        Self {
            tiles: vec![Network, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, ColourPicker, NightLight, Cast, Accessibility],
            percent: true,
            all_screens: false,
            chime: false,
            drives: true,
        }
    }
}
impl Default for Status {
    fn default() -> Self {
        Self { seconds: false, date: DateShows::Day, two_lines: false, calendar: false, hidden: vec![], battery_percent: Percentage::Always, keyboard: Shows::Auto, keyboard_pill: false }
    }
}
impl Default for PillCfg {
    fn default() -> Self {
        Self { at_rest: AtRest::Greeting, words: String::new(), brightness: true, changes: false, music: true, quiet: vec![], keys: true, progress: false }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            new_songs: false,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
            agents: false,
            tools: vec![],
            player: Player::Classic,
            lyrics: false,
            break_minutes: 0,
            timers: [5, 15],
            ring: false,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, here: false, found: None, units: Units::Celsius, air: false }
    }
}
const BUSY_KEYS: [&str; 7] = ["UnrealEditor.exe", "blender.exe", "Code.exe", "devenv.exe", "rider64.exe", "idea64.exe", "EXCEL.EXE"];
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            web: false,
            engine: Engine::Google,
            own: String::new(),
            files: true,
            everything: false,
            windows_start: false,
            start_at: StartAt::Pill,
            start_size: StartSize::Normal,
            pinned: true,
            recent: true,
            places: false,
            all_apps: true,
            sieve: false,
            launcher: LaunchKey::AltSpace,
            launcher_except: BUSY_KEYS.map(String::from).to_vec(),
            apps_as: AppsAs::Grid,
            folders: false,
            hidden: vec![],
        }
    }
}
impl Alerts {
    pub fn of(&self, by: Maker) -> Agents {
        match by {
            Maker::T3 => self.agents,
            Maker::Copilot => self.copilot,
            Maker::OpenCode => self.opencode,
        }
    }
    pub fn any_agents(&self) -> bool {
        Maker::ALL.iter().any(|m| self.of(*m) != Agents::Off)
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            quiet_shared: true,
            in_pill: true,
            position: Position::Bar,
            only_ours: false,
            flashing: false,
            screen: TellOn::All,
            codes: true,
            over_full: false,
            seconds: 6,
            agents: Agents::Off,
            copilot: Agents::Off,
            opencode: Agents::Off,
            shots: true,
            downloads: false,
            remind: 10,
            low_charge: true,
            muted: vec![],
            calls: false,
            call_apps: crate::calls::APPS.map(String::from).into(),
            no_flash: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true, forget_days: 0, remember: Stash::OTHERS }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            claude: true,
            codex: true,
            ask_codex: false,
            orca: false,
            sources: vec![],
            number: Number::Fullest,
            both: false,
            count: Count::Left,
            detail: Detail::Rings,
            colours: true,
            grouped: false,
            warn: true,
            accounts: BTreeMap::new(),
        }
    }
}
impl Default for Feel {
    fn default() -> Self {
        Self { step: 1.25, step_sideways: 1.15, friction: 7.2, boost: 2.0, soften_ms: 20.0, shift_sideways: true, reverse: false, reverse_sideways: false }
    }
}
impl Default for Scroll {
    fn default() -> Self {
        Self {
            on: false,
            reach: Reach::Listed,
            apps: ["chrome.exe", "msedge.exe", "brave.exe", "firefox.exe"].map(String::from).to_vec(),
            except: vec![],
            boost_window_ms: 115.0,
            boost_curve: 1.6,
            max_speed: 4000.0,
            stop_speed: 23.0,
            at_once: 0.35,
            feel: Feel::default(),
            own: BTreeMap::new(),
        }
    }
}
impl Ai {
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    pub fn take_from(&mut self, mut new: Config) {
        new.bar.zapret_files = std::mem::take(&mut self.bar.zapret_files);
        let general = General { welcomed: self.general.welcomed, ..new.general };
        *self = Config { general, share: std::mem::take(&mut self.share), tools: std::mem::take(&mut self.tools), ..new };
    }
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            switcher: section(&t, "switcher"),
            quick: section(&t, "quick"),
            status: section(&t, "status"),
            pill: section(&t, "pill"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            scroll: section(&t, "scroll"),
            spaces: section(&t, "spaces"),
            reopen: section(&t, "reopen"),
            tiling: section(&t, "tiling"),
            live: section(&t, "live"),
            phone: section(&t, "phone"),
            share: section(&t, "share"),
            mail: section(&t, "mail"),
            tools: section(&t, "tools"),
        };
        if t.get("bar").and_then(|b| b.get("merge")?.as_bool()) == Some(true) {
            c.bar.merge = Merge::Hand;
        }
        if t.get("bar").is_some_and(|b| b.get("right").is_none()) && c.bar.order.last() == Some(&Island::ShowDesktop) {
            c.bar.put(Island::ShowDesktop, Some(Zone::Right));
        }
        if let Some(q) = t.get("quick").filter(|q| q.get("percent").is_none() && q.get("tiles").is_some()) {
            if !c.quick.tiles.iter().any(|t| t.wide()) && q["tiles"].as_array().is_some_and(|a| !a.is_empty()) {
                c.quick.tiles.splice(0..0, QuickCfg::default().tiles.into_iter().filter(|t| t.wide()));
            }
        }
        if let (Some(on), None) = (t.get("alerts").and_then(|a| a.get("language")?.as_bool()), t.get("status").and_then(|s| s.get("keyboard_pill"))) {
            c.status.keyboard_pill = on;
        }
        if let Some(monday) = t.get("general").filter(|g| g.get("week").is_none()).and_then(|g| g.get("week_starts_monday")?.as_bool()) {
            c.general.week = if monday { Week::Monday } else { Week::Sunday };
        }
        c.repair();
        c
    }
    pub fn switch_share(&mut self) {
        self.share.on ^= true;
        if self.share.on != self.bar.zone(Island::Share).is_some() {
            self.bar.put(Island::Share, self.share.on.then_some(Zone::Middle));
        }
    }
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
    }
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        if !Calendar::MAIN.contains(&self.general.calendar) {
            self.general.calendar = Calendar::Gregorian;
        }
        let size = &mut self.general.size;
        *size = if size.is_finite() { size.clamp(General::SIZE_MIN, General::SIZE_MAX).round() } else { 100.0 };
        self.bar.repair();
        let mut seen = std::collections::HashSet::new();
        self.quick.tiles.retain(|t| seen.insert(*t));
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.0, Look::THICKEST) } else { 0.62 };
        self.look.pointer_size = if self.look.pointer_size.is_finite() { self.look.pointer_size.clamp(1.0, Look::POINTER_MOST) } else { 1.0 };
        self.look.repair_pace();
        crate::knob::Knob::ALL.iter().for_each(|k| k.repair(&mut self.look));
        if self.bar.start_pins.is_some() || self.bar.pins.is_some() {
            self.bar.migrate_start(&[]);
        }
        if let Some(pins) = &mut self.bar.start_pins {
            pins.repair();
        }
        for part in [&mut self.look.shadows, &mut self.look.corners] {
            *part = if part.is_finite() { part.clamp(0.0, 100.0).round() } else { 100.0 };
        }
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.min(Alerts::LONGEST);
        self.alerts.remind = self.alerts.remind.clamp(-1, 1440);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.scroll.repair();
        self.spaces.repair();
        Account::repair(&mut self.mail.accounts);
        std::mem::take(&mut self.share.trusted).into_iter().for_each(|t| self.share.trust(t));
        self.tiling.gap = self.tiling.gap.min(Tiling::GAPS[Tiling::GAPS.len() - 1]);
        if self.tiling.layout == Layout::Saved {
            self.tiling.layout = Tiling::default().layout;
        }
        self.home.break_minutes = self.home.break_minutes.clamp(0, 60);
        self.home.timers = self.home.timers.map(|m| m.clamp(1, 180));
        self.feeds.remember = self.feeds.remember.clamp(10, 1000);
    }
    pub fn changed(text: &str) -> Option<Config> {
        let t = text.trim_start_matches('\u{feff}');
        (!t.trim().is_empty() && t.parse::<toml::Table>().is_ok()).then(|| Config::parse(t))
    }
    pub fn given(text: &str) -> Option<Config> {
        let t: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
        let ours = toml::Table::try_from(Config::default()).ok()?;
        t.iter().any(|(k, v)| v.is_table() && ours.contains_key(k)).then(|| Config::parse(text.trim_start_matches('\u{feff}')))
    }
    pub fn with(&self, change: &str) -> Option<Config> {
        let mut t = toml::Table::try_from(self).ok()?;
        let new = change.parse::<toml::Table>().ok()?;
        for (section, keys) in new {
            t.get_mut(&section)?.as_table_mut()?.extend(keys.try_into::<toml::Table>().ok()?);
        }
        Some(Config::parse(&t.to_string()))
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn text(&self) -> std::io::Result<String> {
        toml::to_string_pretty(self).map_err(std::io::Error::other)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_loaded_file_brings_no_devices_and_no_programs() {
        let own = |c: &Config| (c.share.clone(), c.tools.file_manager.clone(), c.general.welcomed);
        let general = General { welcomed: true, ..Default::default() };
        let mut mine = Config { general, share: Share { on: true, name: "Desk".into(), trusted: vec![] }, ..Default::default() };
        let was = own(&mine);
        let trusted = vec![Trusted { id: "AB".into(), name: "Stranger".into() }];
        let tools = Tools { file_manager: r"C:\odd.exe".into(), ..Default::default() };
        let bar = Bar { icon_size: 31.0, ..Default::default() };
        let new = Config { bar, tools, share: Share { on: true, name: "Stranger".into(), trusted }, ..Default::default() };
        mine.take_from(new);
        assert_eq!((own(&mine), mine.bar.icon_size), (was, 31.0));
    }
    #[test]
    fn the_wallpaper_takes_any_rate_up_to_the_screen() {
        let mut c = LiveCfg::default();
        let mut at = |place| {
            c.turn(place, 165);
            (c.rate, c.rate_on(165), c.rate_on(60))
        };
        assert_eq!([at(0.0), at(0.316), at(0.5), at(1.0)], [(10, 10, 10), (60, 60, 60), (88, 88, 60), (0, 165, 60)]);
        c.turn(0.5, 165);
        assert!((c.place(165) - 0.5).abs() < 0.01);
    }
    #[test]
    fn the_chosen_town_stands_in_until_a_position_is_known() {
        let at = |lat| Some(Town::around(lat, 1.0));
        let w = |here, found| WeatherCfg { town: at(1.0), here, found, ..Default::default() };
        assert_eq!(w(false, None).spot(), at(1.0).as_ref());
        assert_eq!(w(true, None).spot(), at(1.0).as_ref());
        assert_eq!(w(true, at(2.0)).spot(), at(2.0).as_ref());
        assert_eq!(w(false, at(2.0)).spot(), at(1.0).as_ref());
        assert_eq!(WeatherCfg::default().spot(), None);
    }
    #[test]
    fn timers_of_ones_own_stay_sensible() {
        let c = Config::parse("[home]\nbreak_minutes = 999\ntimers = [0, 45]\n");
        assert_eq!((c.home.break_minutes, c.home.timers, c.home.focus_minutes), (60, [1, 45], 25));
    }
    #[test]
    fn tiles_from_another_version_do_not_take_the_others_along() {
        use Tile::*;
        let c = Config::parse("[quick]\ntiles = [\"sound\", \"teleport\", \"night-light\", 7, \"sound\"]");
        assert_eq!(c.quick.tiles, [Sound, NightLight]);
        assert_eq!(Config::parse("[quick]\ntiles = []").quick.tiles, []);
        assert_eq!(Config::parse("[quick]\ntiles = 3").quick, QuickCfg::default());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_tile_changes_places_only_with_its_like() {
        use Tile::*;
        let mut q = QuickCfg { tiles: vec![Network, Quiet, Sound, Focus], ..Default::default() };
        q.step(Sound, true);
        assert_eq!(q.tiles, [Sound, Quiet, Network, Focus]);
        q.step(Quiet, false);
        assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        for (t, back) in [(Sound, true), (Network, false), (Quiet, false), (Cast, true)] {
            q.step(t, back);
            assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        }
        q.toggle(Focus);
        q.toggle(Cast);
        assert_eq!(q.tiles, [Sound, Network, Quiet, Cast]);
    }
    #[test]
    fn a_drive_that_is_gone_can_come_back() {
        let shown = |bar: &str, all: &'static str| {
            let bar = Config::parse(&format!("[bar]\ndrive = '{bar}'")).bar;
            bar.drives(&all.chars().collect::<Vec<_>>(), |d| *d).iter().collect::<String>()
        };
        assert_eq!([shown("", "ACD"), shown("D", "ACD"), shown("all", "ACD")], ["A", "D", "ACD"]);
        assert_eq!([shown("X", "ACD"), shown("Data", "CD"), shown("D", ""), shown("", "")], ["A", "C", "", ""]);
    }
    #[test]
    fn a_program_stands_in_for_one_of_windows() {
        let all = [Tool::TaskManager, Tool::Files, Tool::Settings];
        assert!(all.iter().all(|t| Config::default().tools.chosen(*t).is_none()));
        let mut c = Config::parse("[tools]\ntask_manager = ' \"C:\\Tools\\Tasks.exe\" '\nfile_manager = '\"\"'\nsettings = 5");
        assert_eq!(all.map(|t| c.tools.chosen(t)), [Some(r"C:\Tools\Tasks.exe"), None, None]);
        *c.tools.slot(Tool::Settings) = r"D:\Set.exe".into();
        assert_eq!(c.tools.chosen(Tool::Settings), Some(r"D:\Set.exe"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn knows_what_a_program_can_stand_in_for() {
        let of = |t, folder| Tool::of(t, folder).unzip();
        assert_eq!(of("ms-settings:display", false), (Some(Tool::Settings), Some("ms-settings:display".into())));
        assert_eq!(of(r"C:\Windows\System32\Taskmgr.exe", false), (Some(Tool::TaskManager), Some(String::new())));
        assert_eq!(of(r"C:\Windows\explorer.exe", false), (Some(Tool::Files), Some(String::new())));
        assert_eq!(of(r"C:\My things", true).1.as_deref(), Some(r#""C:\My things""#));
        assert_eq!(of(r"D:\", true).1.as_deref(), Some(r#""D:\\""#));
        for other in ["https://example.org/explorer.exe?", "ms-settings-connectabledevices:devicediscovery", r"C:\a.txt", "ms-gamebar:"] {
            assert_eq!(Tool::of(other, false), None, "{other}");
        }
    }
    #[test]
    fn one_thing_is_changed_and_the_rest_stays() {
        let c = Config::default().with("status.date = \"full\"").unwrap();
        assert_eq!(c.status, Status { date: DateShows::Full, ..Default::default() });
        assert_eq!((c.bar, c.general), Default::default());
        assert!(Config::default().with("nothing.date = 1").is_none() && Config::default().with("full").is_none());
    }
    #[test]
    fn symbols_stay_until_they_are_hidden() {
        let mut c = Config::parse("[status]\nseconds = true");
        assert!(Symbol::ALL.iter().all(|s| c.status.shows(*s)));
        c.status.show(Symbol::Sound, false);
        c.status.show(Symbol::Clock, false);
        c.status.show(Symbol::Clock, true);
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.status.hidden, c.status.seconds), (vec![Symbol::Sound], true));
        assert_eq!(Config::parse("[status]\nhidden = [\"toaster\"]\nseconds = true").status, Status { seconds: true, ..Default::default() });
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn spaces_survive_the_file_and_a_bad_neighbour() {
        let stand = Stand { app: "a".into(), part: [0.5, 0.0, 0.5, 1.0], ..Default::default() };
        let mut c = Config::default();
        c.spaces.list = vec![Space { name: "Work".into(), key: 3, layout: Layout::Halves, apps: vec![stand], ..Default::default() }, Space::default()];
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(Config::parse(&text), c);
        let bad = text + "\n[[spaces.list]]\nname = \"New\"\nlayout = \"spiral\"\n\n[[spaces.list]]\nname = \"Twin\"\nkey = 3\n";
        let read = Config::parse(&bad).spaces;
        assert_eq!(read.list.iter().map(|s| (s.name.as_str(), s.key)).collect::<Vec<_>>(), [("Work", 3), ("", 0), ("Twin", 0)]);
        assert_eq!(read.keys(), 0b100);
        assert_eq!(Config::parse("[bar]\nmagnify = false").tiling, Tiling::default());
    }
    #[test]
    fn a_broken_mailbox_leaves_the_others_alone() {
        let c = Config::parse("[mail]\ntell = 3\n[[mail.accounts]]\naddress = \"Ada@example.com\"\nserver = \"mail.example.com\"\n[[mail.accounts]]\naddress = 5\n[[mail.accounts]]\naddress = \"bo@example.com\"\nserver = \"a b\"\n[[mail.accounts]]\naddress = \"ada@example.com\"\nserver = \"other.example.com\"\n");
        assert_eq!(c.mail, Mail { tell: false, accounts: vec![Account::new("ada@example.com", "mail.example.com").unwrap()] });
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn only_whole_devices_are_trusted() {
        let c = Config::parse("[share]\non = true\nname = 4\n[[share.trusted]]\nid = \"AB\"\nname = \"Desk\"\n[[share.trusted]]\nname = \"No id\"\n[[share.trusted]]\nid = \"ab\"\nname = \"Twin\"\n");
        let desk = Trusted { id: "AB".into(), name: "Desk".into() };
        assert_eq!(c.share, Share { on: true, name: String::new(), trusted: vec![desk] });
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let mut s = c.share;
        assert!(s.trusts("ab") && !s.trusts(""));
        s.distrust("aB");
        assert!(s.trusted.is_empty());
    }
    #[test]
    fn the_switch_brings_the_island_and_takes_it_along() {
        let mut c = Config::default();
        c.switch_share();
        assert_eq!((c.share.on, c.bar.zone(Island::Share)), (true, Some(Zone::Middle)));
        c.switch_share();
        assert_eq!(c, Config::default());
        c.bar.put(Island::Share, Some(Zone::Right));
        c.switch_share();
        assert_eq!(c.bar.zone(Island::Share), Some(Zone::Right), "it stays where it was put");
    }
    #[test]
    fn a_key_belongs_to_one_space() {
        let mut s = Spaces { list: vec![Space { key: 1, ..Default::default() }, Space::default(), Space::default()] };
        s.give_key(1, 1);
        assert_eq!(s.list.iter().map(|s| s.key).collect::<Vec<_>>(), [0, 1, 0]);
        assert_eq!(s.free_key(), 2);
        s.give_key(1, 0);
        assert_eq!((s.keys(), s.free_key()), (0, 1));
        s.list = (1..=Spaces::KEYS).map(|key| Space { key, ..Default::default() }).collect();
        assert_eq!(s.free_key(), 0);
    }
    #[test]
    fn a_file_that_is_not_whole_changes_nothing() {
        for t in ["", " \n", "[bar", "[bar]\nhide = "] {
            assert_eq!(Config::changed(t), None, "{t:?}");
        }
        assert_eq!(Config::changed("\u{feff}[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
        let c = Config::default();
        assert_eq!(Config::changed(&toml::to_string_pretty(&c).unwrap()), Some(c));
    }

    #[test]
    fn a_week_begins_as_before() {
        let week = |t: &str| Config::parse(t).general.week;
        assert_eq!([week(""), week("[general]\nweek_starts_monday = true"), week("[general]\nweek_starts_monday = false")], [Week::Auto, Week::Monday, Week::Sunday]);
        assert_eq!(week("[general]\nweek_starts_monday = true\nweek = \"saturday\""), Week::Saturday, "what was chosen since counts");
    }
    #[test]
    fn not_every_calendar_can_be_the_main_one() {
        let of = |main: &str| Config::parse(&format!("[general]\ncalendar = \"{main}\"\nsecond_calendar = \"chinese\"")).general;
        let read = ["persian", "chinese", "off", "maya"].map(|c| (of(c).calendar, of(c).second_calendar));
        assert_eq!(read, [Calendar::Persian, Calendar::Gregorian, Calendar::Gregorian, Calendar::Gregorian].map(|c| (c, Calendar::Chinese)));
    }
    #[test]
    fn a_file_of_another_program_holds_no_settings() {
        for t in ["", "[package]\nname = \"smooth\"", "bar = 3", "[bar"] {
            assert_eq!(Config::given(t), None, "{t:?}");
        }
        assert_eq!(Config::given("[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.scroll.change(Some("C:\\a b\\x.exe"), |f| f.reverse = true);
        c.bar.always_show.push("chat".into());
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), command: "\"C:\\b.exe\" --profile=2".into(), ..Default::default() });
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.pins = Some(vec![]);
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.profiles.is_empty(), "nobody needs it any more");
    }

    #[test]
    fn the_pill_greets_unless_told_otherwise() {
        assert_eq!(Config::parse("[pill]\nat_rest = \"fireworks\"").pill.at_rest, AtRest::Greeting);
        let mut c = Config::default();
        (c.pill.at_rest, c.pill.words) = (AtRest::Words, "Back at two".into());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_icons_stay_where_they_are_dropped() {
        let mut b = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]").bar;
        let before = |k: &str| TrayDrop::Pin(Some(k.into()));
        b.drop_tray("a", &TrayDrop::Pin(None));
        assert!(b.tray_pins == ["a"] && b.zone(Island::Tray).is_some());
        b.drop_tray("b", &before("a"));
        b.drop_tray("c", &before("a"));
        b.drop_tray("a", &before("b"));
        assert_eq!(b.tray_pins, ["a", "b", "c"], "a pin moves");
        for nothing in [TrayDrop::Keep, before("c"), TrayDrop::Among("a".into())] {
            b.drop_tray("c", &nothing);
        }
        b.drop_tray("x", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["a", "b", "c"]);
        b.drop_tray("a", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["b", "c"]);
    }
    #[test]
    fn a_tray_icon_is_pinned_or_hidden() {
        let mut b = Config::default().bar;
        b.toggle_tray_pin("a");
        b.toggle_tray_pin("b");
        b.toggle_tray_hidden("a");
        assert!(b.tray_pins == ["b"] && b.tray_hidden == ["a"]);
        b.toggle_tray_pin("a");
        assert!(b.tray_pins == ["b", "a"] && b.tray_hidden.is_empty(), "whoever pins it wants to see it");
    }
    #[test]
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C), "the handle of a window");
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]
            tray_order = ["app:chat:2", "class:Some:Window:7340038"]
            tray_hidden = ["app:synth:99999", "app:chat:2", "app:old:88888"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
        assert_eq!(c.bar.tray_order, ["app:chat:2", "class:Some:Window:any"]);
        assert_eq!(c.bar.tray_hidden, ["app:chat:2", "app:old:any"], "what is pinned is not hidden");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn an_island_is_in_one_row_only() {
        use Island::*;
        let mut c = Config::parse("[bar]\nleft = ['disk', 'disk', 'tray']\nright = ['tray', 'status']\norder = ['disk', 'pill', 'status', 'apps', 'cpu']").bar;
        assert_eq!((&c.left[..], &c.order[..], &c.right[..]), (&[Disk, Tray][..], &[Pill, Apps, Cpu][..], &[Status][..]));
        assert_eq!(c.islands().collect::<Vec<_>>(), [Disk, Tray, Pill, Apps, Cpu, Status]);
        c.put(Github, Some(Zone::Right));
        c.put(ShowDesktop, Some(Zone::Right));
        c.put(Memory, Some(Zone::Right));
        assert_eq!(c.right, [Memory, Github, Status, ShowDesktop], "the corner keeps what is in it");
        c.put(Disk, Some(Zone::Middle));
        c.put(Disk, Some(Zone::Middle));
        c.put(Cpu, None);
        assert_eq!((&c.left[..], &c.order[..], c.zone(Cpu)), (&[Tray][..], &[Pill, Apps, Disk][..], None));
        c.place(Pill, Zone::Left, Some(Tray), None);
        c.place(Apps, Zone::Left, None, None);
        assert_eq!((&c.left[..], &c.order[..]), (&[Pill, Tray, Apps][..], &[Disk][..]));
        c.left.clear();
        c.repair();
        assert_eq!(c.order, [Apps, Pill, Disk]);
        let all = Config { bar: c, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&all).unwrap()), all);
    }
    #[test]
    fn the_button_for_the_desktop_keeps_its_corner() {
        use Island::*;
        let old = Config::parse("[bar]\norder = ['status', 'pill', 'apps', 'show-desktop']").bar;
        assert_eq!((&old.order[..], &old.right[..]), (&[Status, Pill, Apps][..], &[ShowDesktop][..]));
        let old = Config::parse("[bar]\norder = ['show-desktop', 'status', 'pill', 'apps']").bar;
        assert_eq!((old.order[0], old.right.len()), (ShowDesktop, 0));
        assert_eq!(Config::parse("[bar]\nright = []\norder = ['status', 'pill', 'apps', 'show-desktop']").bar.order[3], ShowDesktop);
    }
    #[test]
    fn a_ready_made_layout_moves_what_is_there() {
        use Island::*;
        let mut b = Bar::default();
        assert_eq!(b.arrangement(), Some(Arrangement::Middle));
        for i in [Github, Memory, ShowDesktop] {
            b.put(i, Some(Zone::Middle));
        }
        b.toggle_tray_pin("app:chat:1");
        b.arrange(Arrangement::Windows);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[Apps][..], &[Pill][..], &[Github, Memory, Tray, Status, ShowDesktop][..]));
        b.right.swap(0, 1);
        b.arrange(Arrangement::Windows);
        assert_eq!((b.arrangement(), b.right[0]), (Some(Arrangement::Windows), Memory));
        b.arrange(Arrangement::Middle);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Apps, Pill, Memory, Github, Tray, Status][..], &[ShowDesktop][..]));
        b.put(Status, Some(Zone::Right));
        assert_eq!(b.arrangement(), None);
        b.reset_layout();
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Apps, Pill, Tray, Status][..], &[][..]));
    }
    #[test]
    fn a_click_that_went_to_the_next_window_minimises_now() {
        let b = Config::parse("[bar]\nseveral = \"next\"\nlocked = true").bar;
        assert_eq!((b.several, b.locked), (Several::Minimise, true));
    }
    #[test]
    fn a_bar_in_one_piece_moves_as_one() {
        use Island::*;
        let mut b = Bar { order: vec![Status, Cpu, Apps, Pill], right: vec![ShowDesktop], joined: vec![Cpu], merge: Merge::All, ..Bar::default() };
        assert_eq!(b.gathered(), None, "one of them stands elsewhere");
        for z in Bar::ZONES {
            b.gather(z);
            assert_eq!((b.gathered(), &b.row(z)[..], &b.joined[..]), (Some(z), &[Status, Cpu, Apps, Pill, ShowDesktop][..], &[Cpu][..]));
            b.put(Ai, Some(Zone::Middle));
            assert_eq!((b.gathered(), b.row(z).last()), (Some(z), Some(&Ai)), "what is added stays with the others");
            b.put(Ai, None);
        }
        b.arrange(Arrangement::Windows);
        assert_eq!((b.gathered(), b.arrangement()), (None, Some(Arrangement::Windows)));
        b.gather(Zone::Left);
        let row = b.left.clone();
        b.arrange(Arrangement::Middle);
        assert_eq!((b.gathered(), &b.order), (Some(Zone::Middle), &row), "the order stays");
        b.merge = Merge::Off;
        assert_eq!(b.gathered(), None);
    }
    #[test]
    fn a_bar_on_some_screens() {
        let all = ["main", "left", "strip"];
        let mut b = Config::parse("[bar]\nmagnify = false").bar;
        assert_eq!(b.bars(&all), [0, 1, 2], "as before there was a choice");
        b.toggle_screen("strip", &all);
        assert_eq!((b.bars(&all), b.bars(&["main", "strip", "new"])), (vec![0, 1], vec![0, 2]));
        b.toggle_screen("main", &all);
        b.toggle_screen("left", &all);
        assert_eq!(b.bars(&all), [1], "the last one stays");
        assert_eq!(b.bars(&["main", "strip"]), [0]);
        b.toggle_screen("strip", &["main", "strip"]);
        assert_eq!((b.bars(&["main", "strip"]), b.screens.len()), (vec![0, 1], 0));
        b.all_screens = false;
        assert_eq!(b.bars(&all), [0]);
        assert!(b.bars(&[]).is_empty());
    }
    #[test]
    fn a_screen_differs_only_where_it_was_told_to() {
        let mut c = Config::parse("[bar]\nhide = 'covered'");
        c.bar.on_screen("tv", |s| s.hide = Some(Hide::Always));
        c.bar.on_screen("desk", |s| s.without = vec![Island::Disk, Island::Pill]);
        c.repair();
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        c.bar.hide = Hide::Never;
        assert_eq!((c.bar.hide_on("tv"), c.bar.hide_on("desk"), c.bar.hide_on("new")), (Hide::Always, Hide::Never, Hide::Never));
        assert_eq!((c.bar.is_on(Island::Disk, "desk"), c.bar.is_on(Island::Pill, "desk"), c.bar.is_on(Island::Disk, "tv")), (false, true, true));
        c.bar.on_screen("tv", |s| s.hide = None);
        assert!(!c.bar.screens.contains_key("tv"));
        c.bar.reset_layout();
        c.repair();
        assert!(c.bar.screens.is_empty());
        assert!(Config::parse("[bar]\nedge = 'top'\n[bar.screens.tv]\nhide = 'later'").bar.edge == Edge::Top);
    }
    #[test]
    fn a_size_with_a_name_is_understood() {
        for (raw, is) in
            [("'small'", 88.0), ("'normal'", 100.0), ("'large'", 114.0), ("'larger'", 130.0), ("'huge'", 100.0), ("85", 85.0), ("92.4", 92.0), ("7", 70.0), ("900", 150.0), ("true", 100.0)]
        {
            assert_eq!(Config::parse(&format!("[general]\nsize = {raw}")).general.size, is, "size = {raw}");
        }
        assert_eq!([0.0, 0.374, 0.38, 1.0].map(General::size_at), [70.0, 100.0, 100.0, 150.0]);
    }
    #[test]
    fn the_distance_stays_sane() {
        for (raw, is) in [("20", 20.0), ("-4.0", 0.0), ("90.0", 24.0), ("7.6", 8.0), ("nan", 8.0), ("'lots'", 8.0)] {
            assert_eq!(Config::parse(&format!("[bar]\ndistance = {raw}")).bar.distance, is, "distance = {raw}");
        }
    }
    #[test]
    fn the_tray_starts_next_to_the_clock() {
        use Island::*;
        let mut b = Config::parse("[bar]\nright = ['cpu', 'status', 'show-desktop']").bar;
        b.toggle_tray_pin("app:chat:1");
        assert_eq!(b.right, [Cpu, Tray, Status, ShowDesktop]);
        b.put(Tray, Some(Zone::Left));
        b.toggle_tray_pin("app:mail:1");
        assert_eq!(b.zone(Tray), Some(Zone::Left), "moved away later, it stays there");
    }
    #[test]
    fn the_language_of_the_keyboard_is_named_when_there_is_a_choice() {
        let status = |s: &str| Config::parse(s).status;
        let (pl, en, zh) = (0x0415_0415, 0x0409_0409, 0x0804_0804);
        let auto = status("");
        assert_eq!([auto.names_keyboard(&[pl]), auto.names_keyboard(&[pl, en]), auto.names_keyboard(&[zh])], [false, true, true]);
        assert!(status("[status]\nkeyboard = \"always\"").names_keyboard(&[pl]));
        let never = status("[status]\nkeyboard = \"never\"\nkeyboard_pill = 7");
        assert!(!never.names_keyboard(&[pl, en]) && !never.keyboard_pill);
        let old = Config::parse("[alerts]\nlanguage = true\n[quick]\ntiles = [\"picker\", \"recording\"]");
        assert!(old.status.keyboard_pill);
        assert_eq!(old.quick.tiles, [Tile::Network, Tile::Bluetooth, Tile::Sound, Tile::Power, Tile::ColourPicker, Tile::Recording]);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn a_new_bar_has_the_apps_then_the_song_then_the_status() {
        let mut c = Config::default();
        assert_eq!(c.bar.order, [Island::Apps, Island::Pill, Island::Status]);
        c.repair();
        assert_eq!(c, Config::default());
        c.bar.order = vec![Island::Cpu];
        c.repair();
        assert_eq!(c.bar.order, [Island::Apps, Island::Pill, Island::Cpu, Island::Status]);
    }
    #[test]
    fn the_status_stays_last_when_an_island_is_added() {
        let mut b = Bar::default();
        b.put(Island::Ai, Some(Zone::Middle));
        b.put(Island::Ai, Some(Zone::Middle));
        assert_eq!(b.order, [Island::Apps, Island::Pill, Island::Ai, Island::Status]);
        b.put(Island::Ai, None);
        assert_eq!(b, Bar::default());
        b.order.reverse();
        b.put(Island::Cpu, Some(Zone::Middle));
        assert_eq!(b.order.last(), Some(&Island::Cpu));
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", 100.0));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn agents_stay_out_unless_let_in() {
        assert!(!Config::parse("[alerts]\nagents = true\n").home.agents);
        assert!(Config::parse("[home]\nagents = true\n").home.agents);
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Showing::Hidden)]));
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn no_program_is_asked_unless_somebody_wants_it() {
        let ai = |s: &str| Config::parse(s).ai;
        assert!(!ai("").ask_codex && !ai("").orca && ai("[ai]\nask_codex = true\n").ask_codex);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_web_is_searched_with_what_was_chosen() {
        assert_eq!(SearchCfg::default().web("a b"), ("Google", "https://www.google.com/search?q=a%20b".into()));
        let own = |address: &str| SearchCfg { engine: Engine::Own, own: address.into(), ..Default::default() };
        assert_eq!(own("https://www.find.example/s?q=%s&l=en").web("50%s"), ("find.example", "https://www.find.example/s?q=50%25s&l=en".into()));
        for wrong in ["", "find.example/?q=%s", "https://find.example/", "https://%s/", "javascript:alert('%s')", "file:///c:/%s", "https://find.example/? %s", "https://me@find.example/?%s"] {
            assert_eq!(own(wrong).web("x").0, "Google", "{wrong}");
        }
        assert!(Engine::KNOWN.iter().all(|k| site(k.2).is_some()));
        assert_eq!(Engine::KNOWN.len() + 1, Engine::ALL.len());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 90000\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", Alerts::LONGEST));
        assert!(Config::parse("[alerts]\nseconds = 0\n").alerts.time().is_none());
        for (key, part) in [("shadows", (|l| l.shadows) as fn(&Look) -> f32), ("corners", |l| l.corners)] {
            let of = |v: &str| part(&Config::parse(&format!("[look]\n{key} = {v}")).look);
            assert_eq!(["0", "35.4", "-3", "1000.0", "nan", "\"dark\""].map(of), [0.0, 35.0, 0.0, 100.0, 100.0, 100.0]);
        }
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }

    #[test]
    fn islands_share_a_capsule_and_part_again() {
        use Island::*;
        let mut b = Bar { order: vec![Apps, Cpu, Memory, Pill, Disk, Status], merge: Merge::Hand, ..Bar::default() };
        b.place(Disk, Zone::Middle, Some(Memory), Some(Memory));
        assert!(b.order == [Apps, Cpu, Disk, Memory, Pill, Status] && b.together(Disk, Memory) && !b.together(Cpu, Disk));
        b.place(Cpu, Zone::Middle, None, Some(Memory));
        assert!(b.order == [Apps, Disk, Memory, Cpu, Pill, Status] && b.together(Disk, Cpu) && !b.together(Apps, Disk));
        b.place(Status, Zone::Middle, Some(Cpu), None);
        assert!(b.together(Status, Cpu) && b.together(Disk, Status), "between two of them it belongs to them");
        b.place(Status, Zone::Middle, None, None);
        assert!(!b.together(Status, Cpu) && b.together(Memory, Cpu));
        b.place(Pill, Zone::Middle, Some(Memory), Some(Memory));
        assert!(!b.together(Disk, Memory) && !b.together(Pill, Memory) && b.together(Memory, Cpu));
        b.place(Pill, Zone::Middle, None, None);
        assert!(b.together(Disk, Memory), "the pill only passes");
        b.place(Disk, Zone::Middle, Some(Apps), None);
        assert!(!b.together(Apps, Memory) && !b.together(Apps, Disk) && b.together(Memory, Cpu), "who stays behind keeps to itself");
        b.put(Memory, None);
        assert!(!b.together(Apps, Cpu));
        b.merge = Merge::Off;
        b.place(Cpu, Zone::Middle, None, Some(Status));
        assert!(!b.together(Status, Cpu));
        b.merge = Merge::All;
        b.arrange(Arrangement::Windows);
        assert!(b.together(Pill, Cpu) && b.together(Apps, Status), "the whole bar, wherever they are");
        let read = |v: &str| Config::parse(&format!("[bar]\nmerge = {v}\nlocked = true")).bar;
        assert_eq!(["true", "false", "\"all\"", "\"hand\""].map(|v| (read(v).merge, read(v).locked)), [Merge::Hand, Merge::Off, Merge::All, Merge::Hand].map(|m| (m, true)));
    }
}

#[cfg(test)]
mod ru_tests {
    use super::*;
    #[test]
    fn settings_import_keeps_local_bat_files() {
        let mut mine = Config::default();
        mine.bar.zapret_files.push("mine.bat".into());
        let mut other = Config::default();
        other.bar.zapret_files.push("other.bat".into());
        mine.take_from(other);
        assert_eq!(mine.bar.zapret_files, ["mine.bat"]);
    }
    #[test]
    fn migrate_ru_folders() {
        let cfg = Config::parse("[bar]\nstart_pins=['a','b','c','d']\n[bar.start_folders]\na='Игры'\nc='Игры'\nd='Работа'");
        let pins = cfg.bar.start_pins.as_ref().unwrap();
        assert_eq!(pins.0.len(), 3);
        assert_eq!(pins.folders().next().unwrap().apps, ["a", "c"]);
        assert_eq!(pins.folders().last().unwrap().name, "Работа");
        assert_eq!(Config::parse(&toml::to_string(&cfg).unwrap()).bar.start_pins, cfg.bar.start_pins);
    }
    #[test]
    fn zapret_replaces_only_the_selected_shortcut_and_rejects_duplicates() {
        let mut b = Bar::default();
        let (a, b1, b2) = (r"D:\old\general.bat", r"D:\alt.bat", r"D:\new\general.bat");
        assert!(b.save_zapret(None, a.into()));
        assert!(b.save_zapret(None, b1.into()));
        assert!(!b.save_zapret(None, a.to_uppercase()));
        assert!(!b.save_zapret(Some(a), b1.into()));
        assert!(b.save_zapret(Some(a), b2.into()));
        assert!(!b.save_zapret(Some(a), a.into()));
        assert_eq!(b.zapret_files, [b2, b1]);
        let config = Config { bar: b, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&config).unwrap()).bar.zapret_files, [b2, b1]);
    }
}
