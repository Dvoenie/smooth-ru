//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::alarm::{Alarms, Remind};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, DateStyle, Glass, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::knob::Knob;
use smooth_core::release::{Release, Version};
use smooth_core::scroll::Dial;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    Notice,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    Storage,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    StartFolder(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Stored(String, bool),
    Recycle(String),
    Bar,
    Power,
    Language,
    Position,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Scroll,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Scroll, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    FolderName,
    Todo,
    Rename(u64),
    Agenda,
    Timer,
    Alarm,
    Later,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Program,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Knob(Knob),
    Wheel(Dial),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

#[derive(Clone, Debug)]
pub enum FolderEdit {
    Move(String),
    Rename(String),
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    PreviewPage(usize),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    StartFolder(Option<String>),
    EditFolder(FolderEdit),
    PickFolder(String),
    Ungroup(String),
    TakeOut(String),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    TodoRename(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    TodoClear,
    AlarmAdd(String),
    AlarmOpen(usize),
    AlarmToggle(usize),
    AlarmDelete(usize),
    AlarmDay(usize, u8),
    RingStop,
    RingSnooze,
    Later(i64),
    LaterKind(Session),
    LaterMore,
    LaterStop,
    CopyCode,
    Day(Date),
    ShowDay(Date),
    Travel(Option<Travel>, Date),
    Month,
    EventDelete(usize),
    EventBell(usize),
    EventRemind(usize, Remind),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    NightLight(bool),
    Transparency(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Storage(char, String),
    StorageChoose(String),
    StorageAgain,
    Recycle(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Reset(Option<Page>),
    Undo,
    Program(Option<String>),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    pub info: String,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    Months,
    Years,
}

#[derive(Clone, Debug)]
pub struct Ring {
    pub label: String,
    pub at: i64,
    pub until: Instant,
}

#[derive(Clone, Debug)]
pub struct Later {
    pub act: Session,
    pub total: i64,
    pub ends: Instant,
    pub warned: bool,
}
impl Later {
    pub fn left(&self) -> Duration {
        self.ends.saturating_duration_since(Instant::now())
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    Day(Date),
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    Waiting,
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Ring,
    Later,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

#[derive(Default)]
pub struct Storage {
    pub letter: char,
    pub path: String,
    pub map: Option<os::index::Map>,
    pub chosen: Option<String>,
    pub read: u64,
    pub open: bool,
}
impl Storage {
    pub fn target(&self) -> Option<&str> {
        self.chosen.as_deref().or(self.map.as_ref().map(|m| m.path.as_str()))
    }
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    pub other: Option<Palette>,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub badges: HashMap<isize, Rc<Bitmap>>,
    pub tasks: Vec<Task>,
    pub start_folder: Option<String>,
    pub folder_edit: Option<FolderEdit>,
    pub preview_page: usize,
    pub preview_popup: bool,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Vec<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub night: Option<bool>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub towns_for: String,
    pub no_towns: &'static str,
    pub place: Option<smooth_platform::place::Fix>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub alarms: Alarms,
    pub alarm_open: Option<usize>,
    pub ring: Option<Ring>,
    pub snoozed: Option<Ring>,
    pub later: Option<Later>,
    pub later_act: Session,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub travel: Option<Travel>,
    pub bell: Option<usize>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    pub files_found: usize,
    pub index: os::index::Status,
    pub storage: Storage,
    pub seeking: bool,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    pub claude_ready: bool,
    pub program: Option<String>,
    pub undo: Option<(Option<Page>, Config)>,
    pub wheel_taken: bool,
    pub autostart: bool,
}

impl State {
    pub fn offer(&self) -> Option<&Release> {
        let by_itself = self.cfg.general.updates && !matches!(self.update.stage, Stage::Failed(_));
        self.update.newer().filter(|_| !by_itself)
    }
    /// Without transparency in Windows there is nothing to blur.
    pub fn solid(&self) -> bool {
        match self.cfg.look.glass {
            Glass::Solid => true,
            Glass::Liquid => false,
            _ => !self.look.transparency,
        }
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            other: None,
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            badges: Default::default(),
            agents: None,
            tasks: vec![],
            start_folder: None,
            folder_edit: None,
            preview_page: 0,
            preview_popup: false,
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            night: None,
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            towns_for: String::new(),
            no_towns: "",
            place: None,
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            alarms: Alarms::default(),
            alarm_open: None,
            ring: None,
            snoozed: None,
            later: None,
            later_act: Session::ShutDown,
            travel: None,
            bell: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            files_found: 0,
            index: Default::default(),
            storage: Default::default(),
            seeking: false,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            claude_ready: false,
            program: None,
            undo: None,
            wheel_taken: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn date(&self, day: Date, style: DateStyle) -> String {
        match style {
            DateStyle::Weekday => format!("{} {}", smooth_core::i18n::weekday_short(day.weekday()), day.d),
            DateStyle::DayMonth => day.day_first(),
            DateStyle::MonthDay => day.month_first(),
        }
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    pub fn files_wanted(&self) -> Option<String> {
        let q = self.draft(Field::Search).trim();
        (self.cfg.search.files && q.chars().count() >= 2).then(|| q.to_string())
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn player(&self) -> Option<&os::audio::Session> {
        let app = self.track.as_ref()?.app.as_str();
        let installed = self.app(app).map(|a| a.target.as_str());
        let open = self.wins.iter().filter(|w| w.aumid.eq_ignore_ascii_case(app)).map(|w| w.exe.as_str());
        let programs: Vec<&str> = installed.into_iter().chain(open).collect();
        let exes: Vec<&str> = self.sound.sessions.iter().map(|s| s.exe.as_str()).collect();
        smooth_core::tasks::player(app, &programs, &exes).map(|i| &self.sound.sessions[i])
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn urgent(&self) -> bool {
        self.ring.is_some() || self.later.as_ref().is_some_and(|l| l.warned)
    }
    pub fn apart(&self) -> bool {
        self.cfg.alerts.position.place().is_some()
    }
    pub fn notice(&self) -> Option<Pill> {
        self.news().filter(|_| self.apart()).filter(|p| *p != Pill::Code || self.code_is_new())
    }
    pub fn code_is_new(&self) -> bool {
        let now = Instant::now();
        self.code.as_ref().is_some_and(|c| c.until > now && c.copied) || self.code_grows_old().is_some_and(|t| t > now)
    }
    pub fn code_grows_old(&self) -> Option<Instant> {
        self.code.as_ref().filter(|c| !c.copied)?.until.checked_sub(crate::app::CODE)?.checked_add(Duration::from_secs(self.cfg.alerts.seconds as u64))
    }
    fn news(&self) -> Option<Pill> {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.ring.is_some() {
            Some(Pill::Ring)
        } else if self.later.as_ref().is_some_and(|l| l.warned) {
            Some(Pill::Later)
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Some(Pill::Shot)
        } else if toast.is_some() {
            Some(Pill::Toast)
        } else {
            self.code.as_ref().is_some_and(|c| c.until > now).then_some(Pill::Code)
        }
    }
    pub fn pill(&self) -> Pill {
        let news = self.news().filter(|p| !self.apart() || *p == Pill::Code && !self.code_is_new());
        if let Some(p @ (Pill::Ring | Pill::Later)) = news {
            p
        } else if self.volume_until.is_some_and(|t| t > Instant::now()) {
            Pill::Volume
        } else if let Some(p) = news {
            p
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    pub fn badge(&self, t: &Task) -> Option<&Rc<Bitmap>> {
        t.windows.iter().find_map(|w| self.badges.get(w))
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_badge_belongs_to_the_app_of_its_window() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let task = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), ..Default::default() };
        let (chat, mail) = (task("chat", &[7, 8]), task("mail", &[9]));
        st.badges.insert(8, Bitmap::new(1, 1, vec![0, 0, 255, 255]));
        assert!(st.badge(&chat).is_some() && st.badge(&mail).is_none());
        st.badges.remove(&8);
        assert!(st.badge(&chat).is_none());
    }
    #[test]
    fn news_is_told_in_one_place() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let soon = Instant::now() + Duration::from_secs(60);
        st.ring = Some(Ring { label: "Gym".into(), at: st.now, until: soon });
        assert_eq!((st.pill(), st.notice()), (Pill::Ring, None));
        st.cfg.alerts.position = smooth_core::config::Position::TopRight;
        assert_eq!((st.pill(), st.notice()), (Pill::Idle, Some(Pill::Ring)));
        st.volume_until = Some(soon);
        assert_eq!((st.pill(), st.notice()), (Pill::Volume, Some(Pill::Ring)));
        (st.ring, st.volume_until) = (None, None);
        let code = |left: u64| Some(Code { digits: "123456".into(), from: String::new(), copied: false, until: Instant::now() + Duration::from_secs(left) });
        st.code = code(45);
        assert_eq!((st.pill(), st.notice()), (Pill::Idle, Some(Pill::Code)));
        st.code = code(20);
        assert_eq!((st.pill(), st.notice()), (Pill::Code, None));
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
