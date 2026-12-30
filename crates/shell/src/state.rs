pub use crate::tools::{ToolAct, ToolField, Tools};
use crate::ui::Badge;
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::alarm::{Alarms, Remind};
use smooth_core::calendars::{self, Day};
use smooth_core::charge::Charge;
use smooth_core::choices::Choices;
use smooth_core::color::{Color, Contrast, Palette};
use smooth_core::config::{
    Agents, Animations, AppsOn, AtRest, Border, Calendar, Config, DateShows, DateStyle, Glass, Hide, Home, Island, Previews, Profile, Saving, Several, Switching, Tool, TrayDrop,
};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::fan::Swing;
use smooth_core::feeds::{Town, Weather};
use smooth_core::i18n::{self, tr};
use smooth_core::ics::Event;
use smooth_core::jumps::Group;
use smooth_core::knob::Knob;
use smooth_core::pace::Pace;
use smooth_core::places::Places;
use smooth_core::release::{Release, Version};
use smooth_core::scroll::Dial;
use smooth_core::start::{Folder, StartPins, Tile};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::{Aside, Task};
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Calendar,
    Start,
    Launcher,
    StartFolder(u32),
    Code,
    Clips,
    Shot,
    Notice,
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    Storage,
    Windows(String),
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Tiles,
    Wifi,
    Bluetooth,
    Vpn,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    Zapret,
    ZapretRun,
    ZapretReplace,
    ZapretRemove,
    App(String),
    One(String, isize),
    StartApp(String),
    StartFolder(u32),
    Letters,
    Uninstall(String),
    File(String),
    Stored(String, bool),
    Recycle(String),
    Bar(Option<Island>),
    System,
    Power,
    Language,
    Position,
    Seconds,
    Sieve(usize),
    Desktop(i32, i32, bool),
    DesktopIcons,
    DesktopSort,
    Calendar,
    SecondCalendar,
    Fonts,
    Screens,
    Date,
    Keyboard,
    AtRest,
    Engine,
    Drive,
    Adapter,
    Card,
    RecycleBin,
    Limits,
    Stash(u64),
    Sender(String, bool),
    Tray(Option<u32>, String),
    Desktops,
    Tab(Tab),
    Program(os::stats::Process),
    End(os::stats::Process),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Wallpaper,
    Bar,
    Scroll,
    Islands,
    Apps,
    Home,
    Quick,
    Search,
    Alerts,
    Keys,
    Spaces,
    Ai,
    Feeds,
    Phone,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 18] = [
        Page::General,
        Page::Look,
        Page::Wallpaper,
        Page::Bar,
        Page::Islands,
        Page::Apps,
        Page::Scroll,
        Page::Home,
        Page::Quick,
        Page::Search,
        Page::Alerts,
        Page::Keys,
        Page::Spaces,
        Page::Ai,
        Page::Feeds,
        Page::Phone,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Setting {
    pub section: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}
impl Tab {
    pub fn shown(self, h: &mut Home) -> &mut bool {
        match self {
            Tab::Stash => &mut h.stash,
            Tab::Todo => &mut h.todo,
            Tab::Notes => &mut h.notifications,
        }
    }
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
    AlarmName,
    Later,
    WifiPassword,
    Town,
    Github,
    Calendar,
    Limits,
    Program,
    CallApp,
    BusyApp,
    App(AppList),
    SpaceName,
    Name,
    Seconds,
    Words,
    Engine,
    Filter,
    Clips,
    Settings,
    Reply(u32),
    Tool(ToolField),
    Mail(crate::mail::MailField),
    Share(crate::share::ShareField),
}
impl Field {
    pub fn secret(self) -> bool {
        self == Field::WifiPassword || matches!(self, Field::Mail(f) if f.secret())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AppList {
    Space,
    Reopen,
    Tiling,
}
impl AppList {
    pub fn left_out(self, c: &mut Config) -> &mut Vec<String> {
        if self == AppList::Reopen {
            &mut c.reopen.except
        } else {
            &mut c.tiling.except
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Pointer,
    Knob(Knob),
    Pace(Pace),
    Wheel(Dial),
    Shadows,
    Corners,
    IconSize,
    Rate,
    Growth,
    Recent,
    Distance,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

pub type Change = Rc<dyn Fn(&mut Config)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

impl Act {
    pub fn app(&self) -> Option<&String> {
        match self {
            Act::App(id) | Act::One(id, _) => Some(id),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub enum Act {
    PreviewPage(usize),
    RunZapret(Option<String>),
    ChooseZapret(Option<String>),
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Playing(String),
    One(String, isize),
    Windows(String),
    Launch(String),
    Admin(String),
    Shell(String, bool),
    Run(String, String, bool),
    Recall(String),
    ForgetCommand(String),
    Jump(String, String),
    Document(String, String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    StartTile(Tile),
    EditFolder(u32),
    Ungroup(u32),
    NewFolder(String),
    Group(String, Tile),
    TakePins,
    AppFolder(String),
    Letter(char),
    MoveOut(u32, String),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    EndProgram(os::stats::Process),
    Window(isize),
    ShowDesktop,
    Desk(usize),
    NewDesktop,
    CloseDesktop,
    TaskView,
    EmptyRecycleBin,
    Hush(String, bool),
    Eject(u32),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Snooze,
    Join(String),
    Tab(Tab),
    Only(Option<String>),
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Words(String),
    Peek,
    Sort(Sort),
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    TodoRename(usize),
    NoteOpen(u32),
    Agent(String),
    NoteDismiss(u32),
    NotesDismiss(Vec<u32>),
    Unfold(String),
    NotesClear,
    Phone(crate::phone::Do),
    Mail(crate::mail::Do),
    Share(crate::share::Do),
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
    Tool(ToolAct),
    CopyCode,
    Day(Date),
    ShowDay(Date),
    Travel(Option<Travel>, Date),
    Forecast(usize),
    Month,
    EventDelete(usize),
    EventBell(usize),
    EventRemind(usize, Remind),
    Field(Field),
    OwnSeconds,
    Sieve(usize, String),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Space(usize),
    SpaceEdit(Option<usize>),
    SpaceSave(Option<usize>),
    SpaceDelete(usize),
    SpaceAdd(String),
    Again(bool),
    Wifi(bool),
    RefreshWifi,
    Hotspot(bool),
    Desktop(smooth_platform::desktop::Do),
    Bluetooth(bool),
    NightLight(bool),
    Transparency(bool),
    Airplane(bool),
    Vpn(String, bool),
    AllDark(bool),
    Device(u128, bool),
    Connect(String, bool),
    Network(String),
    Disconnect,
    ShowPassword,
    AskForget(Option<String>),
    Forget(String),
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Microphone(bool),
    Deafen(bool),
    Keyboard(isize),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    RunDialog,
    Terminal(bool),
    Url(String),
    Storage(char, String),
    StorageChoose(String),
    StorageAgain,
    Recycle(String),
    Reveal(String),
    Unlist(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Reset(Option<Page>),
    Setting(Page, Setting),
    Undo,
    Program(Option<String>),
    Autostart(bool),
    Install,
    ChooseTool(Tool),
    KeepSettings,
    LoadSettings,
    Claude(Claude),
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
    pub fn new(secs: i64, focus: bool) -> Timer {
        Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus }
    }
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
    pub fn over(&self) -> bool {
        self.paused.is_none() && self.left().is_zero()
    }
    pub fn shown(&self) -> (String, f32) {
        let left = self.left().as_secs_f32();
        (countdown(left.ceil() as i64), left / self.total as f32)
    }
    pub fn go_on(&mut self) {
        if let Some(t) = self.paused.take() {
            self.ends = Instant::now() + t;
        }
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
    pub total: i64,
    pub ends: Instant,
    pub warned: bool,
}
impl Later {
    pub fn left(&self) -> Duration {
        self.ends.saturating_duration_since(Instant::now())
    }
    pub fn secs(&self) -> i64 {
        self.left().as_secs_f32().ceil() as i64
    }
}

pub const CODE: Duration = Duration::from_secs(45);

#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Option<Instant>,
    pub to: To,
}
impl Toast {
    pub fn over(&self, now: Instant) -> bool {
        self.until.is_some_and(|t| t <= now)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Sender,
    Flash,
    Thread(String),
    File(String),
    Update,
    Day(Date),
    Note(u64),
    Widget(Island),
    Mail(crate::mail::Key),
    Timer(bool),
    Event(Option<String>),
}

#[derive(Clone, Debug, Default)]
pub struct Update {
    pub release: Option<Release>,
    pub stage: Stage,
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    Waiting,
    Ready,
    Failed(String),
}
impl Update {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    pub away: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys {
    pub monitor: isize,
    pub width: f32,
    pub hold: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    pub glyph: char,
    pub what: String,
    pub how: &'static str,
    pub until: Instant,
}

const SILENCE: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Agents,
    Ring,
    Call,
    Talk,
    Later,
    Back,
    Volume,
    Keyboard,
    Light,
    Hint,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(i64, String),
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

pub type Entry = (i64, i64, String, String, Option<usize>, Option<String>);

pub struct TrayDrag {
    pub key: String,
    pub pinned: bool,
    pub to: TrayDrop,
}
impl TrayDrag {
    pub fn pins(&self, bar: &mut smooth_core::config::Bar) {
        let off = self.pinned && matches!(self.to, TrayDrop::Among(_));
        bar.drop_tray(&self.key, if off { &TrayDrop::Out } else { &self.to });
    }
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub week: usize,
    pub contrast: Option<Contrast>,
    pub pal: Palette,
    pub other: Option<Palette>,
    pub accent: Color,
    pub now: i64,
    pub user: String,
    pub fonts: Vec<String>,
    pub user_picture: Option<String>,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    pub away: Vec<isize>,
    pub owner: HashMap<isize, String>,
    pub left_out: Vec<(String, Aside)>,
    pub names: HashMap<String, String>,
    pub profiles: HashMap<String, Profile>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub blinking: HashMap<String, os::tray::Icon>,
    pub closed: Vec<String>,
    pub opened: Vec<isize>,
    pub badges: HashMap<isize, Rc<Bitmap>>,
    pub progress: HashMap<isize, os::tray::Progress>,
    pub numbers: os::badges::Numbers,
    pub tasks: Vec<Task>,
    pub jumps: Vec<Group>,
    pub in_tray: bool,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub lyrics: crate::lyrics::Lyrics,
    pub talk: Option<crate::calls::Talk>,
    pub silent: Option<Instant>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Vec<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub charges: Vec<Charge>,
    pub saver: u8,
    pub can_hibernate: bool,
    pub screens: Vec<os::power::Screen>,
    pub hertz: u32,
    pub mode: Option<os::power::Mode>,
    pub all_dark: bool,
    pub night: Option<bool>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub drives: Vec<os::drives::Drive>,
    pub ejecting: Vec<u32>,
    pub keyboard: os::keyboard::Now,
    pub keyboard_until: Option<Instant>,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: smooth_core::gpu::Past,
    pub traffic: VecDeque<(f32, f32)>,
    pub adapters: Vec<os::stats::Adapter>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub phone: crate::phone::Phones,
    pub mail: crate::mail::Mails,
    pub share: crate::share::Shares,
    pub unfolded: Option<String>,
    pub toast: Option<Toast>,
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub volume_of: Option<(String, f32)>,
    pub song_until: Option<Instant>,
    pub told_until: Option<Instant>,
    pub no_place: Cell<Option<isize>>,
    pub light: Option<(f32, Instant)>,
    pub hint: Option<Hint>,
    pub keys: Option<Keys>,
    pub bright: Option<u8>,
    pub tray: Vec<os::tray::Icon>,
    pub tray_drag: Option<TrayDrag>,

    pub weather: Option<Weather>,
    pub forecast: usize,
    pub towns: Vec<Town>,
    pub towns_for: String,
    pub no_towns: &'static str,
    pub place: Option<smooth_platform::place::Fix>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub choices: Choices,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub desktops: std::collections::HashMap<isize, Rc<Bitmap>>,
    pub desks: os::desks::Desks,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub alarms: Alarms,
    pub alarm_open: Option<usize>,
    pub tools: Tools,
    pub ring: Option<Ring>,
    pub snoozed: Option<Ring>,
    pub later: Option<Later>,
    pub later_act: Session,

    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub travel: Option<Travel>,
    pub bell: Option<usize>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub sought: Option<Setting>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    pub files_found: usize,
    pub sieve: [String; 5],
    pub launcher: bool,
    pub commands: Vec<String>,
    pub programs: HashMap<String, String>,
    pub index: os::index::Status,
    pub storage: Storage,
    pub seeking: bool,
    pub start_folder: Option<u32>,
    pub open_folders: std::collections::BTreeSet<String>,
    pub pin_drag: Option<smooth_core::start::Drag>,
    pub clips: Vec<u64>,
    pub sort: Sort,
    pub selected: usize,
    pub pointed: Option<isize>,
    pub swing: Swing,
    pub slide: Option<smooth_motion::Animated>,
    pub peek: bool,
    pub reads: Option<bool>,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub wifi_show: bool,
    pub wifi_open: Option<String>,
    pub wifi_forget: Option<String>,
    pub switch: Places,
    pub previews: Places,
    pub preview_page: usize,
    pub preview_popup: bool,
    pub monitor: isize,
    pub main: isize,
    pub bars: Vec<isize>,
    pub displays: Vec<Display>,
    pub only: Option<String>,
    pub size: Option<f32>,
    pub told_on: Option<isize>,
    pub claude_ready: bool,
    pub program: Option<String>,
    pub undo: Option<(Option<Page>, Config)>,
    pub wheel_taken: bool,
    pub autostart: bool,
    pub space: Option<usize>,
    pub monitors: Vec<String>,
    pub back: Option<String>,
    pub installed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub monitor: isize,
    pub key: String,
    pub name: String,
}
impl Display {
    pub fn list(all: &[os::util::Monitor], names: &HashMap<String, os::util::MonitorName>) -> Vec<Display> {
        let name = |m: &os::util::Monitor| match names.get(&m.name) {
            Some(n) if !n.label.is_empty() => n.label.clone(),
            _ => tr("Screen {}").replace("{}", m.name.trim_start_matches(|c: char| !c.is_ascii_digit())),
        };
        let path = |m: &os::util::Monitor| names.get(&m.name).map(|n| &n.path);
        let display = |m: &os::util::Monitor| {
            let label = name(m);
            let same = || all.iter().filter(|o| name(o) == label);
            let before = same().filter(|o| (o.x, o.y) < (m.x, m.y)).count();
            Display {
                monitor: m.id,
                key: path(m).filter(|p| all.iter().filter(|o| path(o) == Some(*p)).count() == 1).unwrap_or(&m.name).clone(),
                name: if same().count() > 1 { format!("{label} ({})", before + 1) } else { label },
            }
        };
        all.iter().map(display).collect()
    }
}

pub struct NoteRow {
    pub i: usize,
    pub behind: Vec<u32>,
    pub group: Option<String>,
    pub open: bool,
}
impl State {
    pub fn offer(&self) -> Option<&Release> {
        let by_itself = self.cfg.general.updates && !matches!(self.update.stage, Stage::Failed(_));
        self.update.newer().filter(|_| !by_itself)
    }
    pub fn solid(&self) -> bool {
        match self.cfg.look.glass {
            _ if self.contrast.is_some() => true,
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
            week: 0,
            contrast: None,
            accent,
            now,
            user: String::new(),
            fonts: vec![],
            user_picture: None,
            apps: vec![],
            wins: vec![],
            away: vec![],
            owner: Default::default(),
            left_out: vec![],
            names: Default::default(),
            profiles: Default::default(),
            active: 0,
            attention: Default::default(),
            blinking: Default::default(),
            closed: vec![],
            opened: vec![],
            badges: Default::default(),
            progress: Default::default(),
            numbers: Default::default(),
            agents: None,
            tasks: vec![],
            jumps: vec![],
            in_tray: false,
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            silent: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            saver: 0,
            can_hibernate: false,
            screens: vec![],
            hertz: 60,
            mode: None,
            all_dark: false,
            night: None,
            plans: vec![],
            drives: vec![],
            ejecting: vec![],
            in_use: Default::default(),
            lyrics: Default::default(),
            talk: None,
            keyboard: Default::default(),
            keyboard_until: None,
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            adapters: vec![],
            top: vec![],
            notes: vec![],
            notes_denied: false,
            phone: Default::default(),
            mail: Default::default(),
            share: Default::default(),
            unfolded: None,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            volume_of: None,
            song_until: None,
            told_until: None,
            no_place: Cell::new(None),
            light: None,
            hint: None,
            keys: None,
            bright: None,
            tray: vec![],
            tray_drag: None,
            weather: None,
            forecast: 0,
            towns: vec![],
            towns_for: String::new(),
            no_towns: "",
            place: None,
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            choices: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            desktops: Default::default(),
            desks: Default::default(),
            charges: vec![],
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            alarms: Alarms::default(),
            alarm_open: None,
            tools: Tools::default(),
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
            sought: None,
            field: None,
            results: vec![],
            files_found: 0,
            sieve: Default::default(),
            launcher: false,
            commands: vec![],
            programs: HashMap::new(),
            index: Default::default(),
            storage: Default::default(),
            seeking: false,
            start_folder: None,
            open_folders: Default::default(),
            pin_drag: None,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            pointed: None,
            swing: Swing::default(),
            slide: None,
            peek: false,
            reads: None,
            screen_day: 0,
            wifi_ask: None,
            wifi_show: false,
            wifi_open: None,
            wifi_forget: None,
            switch: Places::default(),
            previews: Places::default(),
            preview_page: 0,
            preview_popup: false,
            monitor: 0,
            main: 0,
            bars: vec![],
            displays: vec![],
            only: None,
            size: None,
            told_on: None,
            claude_ready: false,
            program: None,
            undo: None,
            wheel_taken: false,
            autostart: false,
            space: None,
            monitors: vec![],
            back: None,
            installed: false,
        }
    }
    pub fn moves(&self) -> bool {
        match self.cfg.look.animations {
            Animations::Windows => self.look.animations,
            Animations::On => true,
            Animations::Off => false,
        }
    }
    pub fn saving(&self) -> bool {
        match self.cfg.look.saving {
            Saving::Windows => self.saver != 0,
            Saving::Always => true,
            Saving::Never => false,
        }
    }
    pub fn colour(&mut self, dark: bool, accent: Color) {
        self.other = None;
        if let Some(c) = self.contrast {
            self.pal = Palette::contrast(c);
            return;
        }
        let look = &self.cfg.look;
        let liquid = look.glass == Glass::Liquid;
        let tint = if liquid { look.tint } else { look.tint.max(smooth_core::color::FULL) };
        let palette = match () {
            _ if liquid => Palette::liquid,
            _ if self.solid() => Palette::plain,
            _ => Palette::new,
        };
        self.pal = palette(dark, accent, tint);
        self.other = (liquid && self.pal.haze.turns.is_some()).then(|| Palette::liquid(!dark, accent, tint));
        let line = match look.border {
            Border::Normal => return,
            Border::Clear if dark => Color::WHITE.alpha(0.45),
            Border::Clear => Color::BLACK.alpha(0.30),
            Border::Off => Color::WHITE.alpha(0.0),
        };
        for p in [Some(&mut self.pal), self.other.as_mut()].into_iter().flatten() {
            p.rim = (line, line.alpha(line.a * 0.6));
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
    pub fn tool_on(&self, i: Island) -> bool {
        self.cfg.home.tools.contains(&i) || self.cfg.bar.zone(i).is_some() || i == Island::Mail && !self.cfg.mail.accounts.is_empty()
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn first_day(&self) -> usize {
        use smooth_core::config::Week;
        match self.cfg.general.week {
            Week::Auto => self.week,
            Week::Monday => 0,
            Week::Saturday => 5,
            Week::Sunday => 6,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn masked(&self, f: Field) -> bool {
        f.secret() && !(f == Field::WifiPassword && self.wifi_show)
    }
    pub fn bar_clock(&self, secs: i64) -> String {
        if self.cfg.status.seconds {
            smooth_core::date::clock_seconds(secs, self.h24())
        } else {
            self.clock(smooth_core::date::minutes(secs))
        }
    }
    fn dated(&self, day: Date) -> Option<Rc<Day>> {
        let of = self.cfg.general.calendar;
        (of != Calendar::Gregorian).then(|| os::calendars::day(of, day))?
    }
    pub fn second(&self, day: Date) -> Option<Rc<Day>> {
        let of = self.cfg.general.second_calendar;
        (of != self.cfg.general.calendar).then(|| os::calendars::day(of, day))?
    }
    pub fn day_number(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| day.d.to_string(), |d| d.number.clone())
    }
    pub fn long_date(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| i18n::long_date(day), |d| i18n::weekday_and_day(day.weekday(), &d.number, &d.month))
    }
    pub fn month_year(&self, day: Date) -> String {
        self.dated(day).map_or_else(|| i18n::month_year(day), |d| i18n::month_and_year(&d.title, &d.year))
    }
    pub fn month_of(&self, day: Date) -> (Date, i64) {
        calendars::month(day, |d| self.dated(d)?.number.parse().ok()).unwrap_or((Date::new(day.y, day.m, 1), day.month_len() as i64))
    }
    pub fn bar_date(&self, how: DateShows) -> String {
        let (day, d) = (self.today(), smooth_core::i18n::weekday_short(self.today().weekday()));
        let short = || self.dated(day).map_or_else(|| os::util::short_date(day), |d| d.digits.clone());
        match how {
            DateShows::Day if self.cfg.general.date == DateStyle::Weekday => format!("{d} {}", self.day_number(day)),
            DateShows::Day => self.date(day, self.cfg.general.date),
            DateShows::Windows => short(),
            DateShows::Full => format!("{d} {}", short()),
            DateShows::Off => String::new(),
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    pub fn files_wanted(&self) -> Option<String> {
        let q = self.query();
        if self.command().is_some() {
            return None;
        }
        (self.cfg.search.files && (q.chars().count() >= 2 && !smooth_core::sieve::plain(&q).is_empty() || self.sifts())).then_some(q)
    }
    pub fn command(&self) -> Option<&str> {
        self.draft(Field::Search).trim().strip_prefix('>').filter(|_| self.launcher).map(str::trim)
    }
    pub fn sieve_on(&self) -> bool {
        self.cfg.search.sieve && self.cfg.search.files
    }
    pub fn query(&self) -> String {
        let mut q = self.draft(Field::Search).trim().to_string();
        for s in self.sieve.iter().filter(|s| !s.is_empty() && self.sieve_on()) {
            q.push(' ');
            q.push_str(s);
        }
        q.trim().into()
    }
    pub fn sifts(&self) -> bool {
        self.cfg.search.files && smooth_core::sieve::read(&self.query(), 0, 0).1.active()
    }
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let key = self.profile(key).map_or(key, |p| if p.icon.is_empty() { &p.app } else { &p.icon });
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    pub fn app_icon(&self, id: &str) -> Option<Rc<Bitmap>> {
        self.cfg.bar.icons.get(id).and_then(|p| self.icon(p)).or_else(|| self.icon(id))
    }
    pub fn sender(&self, n: &os::notify::Note) -> String {
        self.sender_of(&n.aumid, &n.app)
    }
    pub fn mutes(&self, n: &os::notify::Note) -> bool {
        let muted = &self.cfg.alerts.muted;
        muted.contains(&n.aumid) || !muted.is_empty() && muted.contains(&self.sender(n))
    }
    pub fn sender_of(&self, id: &str, name: &str) -> String {
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).to_string()
    }
    pub fn note_rows(&self) -> Vec<NoteRow> {
        let from: Vec<_> = self.notes.iter().map(|n| format!("{}\n{}\n{}", self.sender(n), n.app, n.source.as_deref().unwrap_or(""))).collect();
        let groups = smooth_core::toast::groups(&from);
        let row = |i| NoteRow { i, behind: vec![], group: None, open: false };
        if groups.len() < 2 {
            return (0..from.len()).map(row).collect();
        }
        let mut out = vec![];
        for g in groups {
            let key = &from[g[0]];
            let open = self.unfolded.as_ref() == Some(key);
            let behind = g[1..].iter().map(|i| self.notes[*i].id).collect();
            out.push(NoteRow { behind, group: (g.len() > 1).then(|| key.clone()), open, ..row(g[0]) });
            if open {
                out.extend(g[1..].iter().map(|i| NoteRow { open, ..row(*i) }));
            }
        }
        out
    }
    pub fn same_message(&self, balloon: &os::notify::Note, filed: &os::notify::Note) -> bool {
        let from = self.sender(filed);
        (&balloon.title, &balloon.body) == (&filed.title, &filed.body) && (balloon.at - filed.at).abs() <= 5 && (from == self.sender(balloon) || self.app(&from).is_none())
    }
    pub fn app_of(&self, exe: String) -> String {
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        smooth_core::tasks::match_app("", &exe, &apps).map_or(exe, |i| self.apps[i].id.clone())
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        if let Some(p) = self.profile(id) {
            return p.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn programs(&self, app: &str) -> Vec<String> {
        let installed = self.app(app).map(|a| &a.target);
        let open = self.wins.iter().filter(|w| w.aumid.eq_ignore_ascii_case(app) || self.owner.get(&w.hwnd).is_some_and(|o| o == app)).map(|w| &w.exe);
        installed.into_iter().chain(open).cloned().collect()
    }
    pub fn player(&self) -> Option<&os::audio::Session> {
        let app = self.track.as_ref()?.app.as_str();
        let programs = self.programs(app);
        let programs: Vec<&str> = programs.iter().map(String::as_str).collect();
        let exes: Vec<&str> = self.sound.sessions.iter().map(|s| s.exe.as_str()).collect();
        smooth_core::tasks::player(app, &programs, &exes).map(|i| &self.sound.sessions[i])
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.get(id).or_else(|| self.cfg.bar.profiles.get(id))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn urgent(&self) -> bool {
        self.ring.is_some() || self.phone.call.is_some() || self.share.ask().is_some() || self.later.as_ref().is_some_and(|l| l.warned)
    }
    pub fn apart(&self) -> bool {
        self.cfg.alerts.position.place().is_some()
    }
    pub fn notice(&self, monitor: isize) -> Option<Pill> {
        self.news(monitor).filter(|_| self.apart()).filter(|p| *p != Pill::Code || self.code_is_new())
    }
    pub fn code_is_new(&self) -> bool {
        let now = Instant::now();
        self.code.as_ref().is_some_and(|c| c.until > now && c.copied) || self.code_grows_old().is_some_and(|t| t > now)
    }
    pub fn code_grows_old(&self) -> Option<Instant> {
        let until = self.code.as_ref().filter(|c| !c.copied)?.until;
        match self.cfg.alerts.time() {
            Some(t) => until.checked_sub(CODE)?.checked_add(t),
            None => Some(until),
        }
    }
    pub fn start_pins(&self) -> StartPins {
        self.cfg.bar.start_pins.clone().unwrap_or_else(|| StartPins::from_bar(self.pins()))
    }
    pub fn start_folder(&self) -> Option<&Folder> {
        self.cfg.bar.start_pins.as_ref()?.folder(self.start_folder?)
    }
    fn own_only(&self, monitor: isize) -> bool {
        let on = self.cfg.bar.apps_on;
        self.bars.len() > 1 && (on == AppsOn::Own || on == AppsOn::MainAndOwn && monitor != self.main)
    }
    fn belongs(&self, w: &os::wins::Win, monitor: isize) -> bool {
        w.monitor == monitor || monitor == self.main && !self.bars.contains(&w.monitor)
    }
    pub fn choice(&self) -> &[Display] {
        if self.cfg.bar.all_screens && self.displays.len() > 1 {
            &self.displays
        } else {
            &[]
        }
    }
    pub fn only(&self) -> Option<&Display> {
        self.choice().iter().find(|d| Some(&d.key) == self.only.as_ref())
    }
    fn key(&self, monitor: isize) -> &str {
        self.choice().iter().find(|d| d.monitor == monitor).map_or("", |d| &d.key)
    }
    pub fn hide_on(&self, monitor: isize) -> Hide {
        self.cfg.bar.hide_on(self.key(monitor))
    }
    pub fn islands_on(&self, monitor: isize) -> impl Iterator<Item = Island> + '_ {
        let key = self.key(monitor);
        self.cfg.bar.islands().filter(move |i| self.cfg.bar.is_on(*i, key))
    }
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let all = self.apps_on(monitor);
        if self.cfg.bar.several == Several::Apart {
            smooth_core::tasks::apart(all, &self.opened)
        } else {
            all
        }
    }
    pub fn one(&self, t: &Task) -> Option<&os::wins::Win> {
        let w = t.windows.first().filter(|_| self.cfg.bar.several == Several::Apart)?;
        self.wins.iter().find(|x| x.hwnd == *w)
    }
    pub fn icon_of(&self, id: &str, window: isize) -> String {
        if self.cfg.bar.several == Several::Apart {
            format!("{id}#{window}")
        } else {
            id.to_string()
        }
    }
    pub fn tray_pins(&self) -> Vec<usize> {
        let mut bar = std::borrow::Cow::Borrowed(&self.cfg.bar);
        if let Some(d) = self.tray_drag.as_ref().filter(|d| d.to != TrayDrop::Keep) {
            d.pins(bar.to_mut());
        }
        let of = |key: &String| (0..self.tray.len()).filter(|i| self.tray[*i].available() && self.tray[*i].pin_key == *key).collect::<Vec<_>>();
        bar.tray_pins.iter().flat_map(of).collect()
    }
    pub fn cards(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.stats.gpus.iter().map(|g| g.name.as_str()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    pub fn tray_icons(&self) -> Vec<usize> {
        let bar = &self.cfg.bar;
        let mut all: Vec<usize> = (0..self.tray.len()).filter(|i| self.tray[*i].available() && !bar.tray_hidden.contains(&self.tray[*i].pin_key)).collect();
        all.sort_by_key(|i| bar.tray_order.iter().position(|k| *k == self.tray[*i].pin_key).unwrap_or(usize::MAX));
        if let Some(TrayDrag { key, to: TrayDrop::Among(there), .. }) = &self.tray_drag {
            let at = |k: &String| all.iter().position(|i| self.tray[*i].pin_key == *k);
            if let (Some(from), Some(to)) = (at(key), at(there)) {
                smooth_core::layout::move_item(&mut all, from, to);
            }
        }
        all
    }
    pub fn apps_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && self.belongs(w, monitor)))
    }
    pub fn in_cards(&self) -> bool {
        self.cfg.look.switcher == Switching::Cards
    }
    pub fn aimed(&self) -> Option<isize> {
        let pointed = self.pointed.filter(|h| self.in_cards() && !self.cfg.switcher.by_click && self.switch.contains(h));
        pointed.or_else(|| self.switch.get(self.selected).copied())
    }
    pub fn look_at(&mut self, id: &str, monitor: isize) {
        self.preview_page = 0;
        self.preview_popup = false;
        self.previews = Places::of(self.windows_on(id, monitor).iter().map(|w| w.hwnd).collect());
    }
    pub fn previewed(&self, id: &str, monitor: isize) -> bool {
        let n = self.windows_on(id, monitor).len();
        match self.cfg.bar.previews {
            Previews::Always => n > 0,
            Previews::Several => n > 1,
            Previews::Never => false,
        }
    }
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id) && !self.away.contains(&w.hwnd)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| self.belongs(w, monitor)).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    fn news(&self, monitor: isize) -> Option<Pill> {
        let now = Instant::now();
        let toast = self.toast.as_ref().filter(|t| !t.over(now) && self.tells(monitor)).map(|t| t.until);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let endless = toast == Some(None);
        if self.ring.is_some() {
            Some(Pill::Ring)
        } else if self.phone.call.is_some() || self.share.ask().is_some() {
            Some(Pill::Call)
        } else if self.later.as_ref().is_some_and(|l| l.warned) {
            Some(Pill::Later)
        } else if shot.is_some() && (endless || shot > toast.flatten()) {
            Some(Pill::Shot)
        } else if toast.is_some() && !(endless && self.code_is_new()) {
            Some(Pill::Toast)
        } else if self.code.as_ref().is_some_and(|c| c.until > now && self.tells(monitor)) {
            Some(Pill::Code)
        } else {
            self.back.as_ref().map(|_| Pill::Back)
        }
    }
    fn news_below(&self, monitor: isize) -> Option<Pill> {
        self.news(monitor).filter(|p| !self.apart() || *p == Pill::Code && !self.code_is_new())
    }
    pub fn music_alone(&self) -> bool {
        self.cfg.bar.zone(Island::Music).is_some()
    }
    pub fn hush(&mut self) {
        (self.volume_until, self.light, self.hint, self.keyboard_until) = (None, None, None, None);
    }
    pub fn music(&self) -> Option<&os::media::Track> {
        self.track.as_ref().filter(|t| !self.music_alone() && self.heard(t))
    }
    fn heard(&self, t: &os::media::Track) -> bool {
        self.cfg.pill.music && !self.cfg.pill.quiet.contains(&t.app)
    }
    pub fn tells(&self, monitor: isize) -> bool {
        self.told_on.is_none_or(|m| m == monitor)
    }
    pub fn pill(&self, monitor: isize) -> Pill {
        let now = Instant::now();
        if let Some(p @ (Pill::Ring | Pill::Call | Pill::Later)) = self.news_below(monitor) {
            p
        } else if self.keyboard_until.is_some_and(|t| t > now) && self.keyboard.layout().is_some() {
            Pill::Keyboard
        } else if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.light.is_some_and(|l| l.1 > now) {
            Pill::Light
        } else if self.hint.as_ref().is_some_and(|h| h.until > now) {
            Pill::Hint
        } else {
            self.pill_below(monitor)
        }
    }
    pub fn pill_below(&self, monitor: isize) -> Pill {
        if let Some(p) = self.news_below(monitor) {
            p
        } else if self.talk.is_none() && self.music().is_some() && self.song_until.is_some_and(|t| t > Instant::now()) {
            Pill::Media
        } else {
            self.pill_rest()
        }
    }
    pub fn pill_rest(&self) -> Pill {
        if self.talk.is_some() {
            Pill::Talk
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.music().is_some_and(|t| t.playing || self.keys.is_some_and(|k| k.hold)) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.music().is_some() && self.gives_way().is_none_or(|t| t > Instant::now()) {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    pub fn between_songs(&self, next: Option<&os::media::Track>, open: bool) -> bool {
        let Some(now) = &self.track else { return false };
        let Some(next) = next else { return true };
        !open && now.playing && !next.playing && now.app == next.app && (self.next_event().is_some() || !self.busy_agents().is_empty())
    }
    pub fn song_news(&self, next: Option<&os::media::Track>) -> Option<Duration> {
        let (was, is) = (self.track.as_ref()?, next.filter(|t| self.cfg.home.new_songs && self.heard(t))?);
        if (&was.title, &was.artist, &was.app) != (&is.title, &is.artist, &is.app) {
            is.playing.then_some(Duration::from_millis(2500))
        } else {
            (was.playing != is.playing).then_some(Duration::from_millis(1500))
        }
    }
    pub fn gives_way(&self) -> Option<Instant> {
        self.silent.filter(|_| self.cfg.pill.at_rest != AtRest::Greeting).map(|t| t + SILENCE)
    }
    pub fn pill_news(&self) -> Option<String> {
        match self.pill_rest() {
            Pill::Timer => self.timer.as_ref().map(|t| format!("timer{}{}", t.focus, t.total)),
            Pill::Agents => self.busy_agents().first().map(|a| format!("{}{}", a.id, a.phase.waits())),
            Pill::Next(start, title) => Some(format!("{start}{title}")),
            Pill::Media => Some("music".into()),
            _ => None,
        }
    }
    pub fn pill_lies(&self, monitor: isize) -> bool {
        let (what, now) = (self.pill(monitor), Instant::now());
        let news = [self.told_until, self.song_until.filter(|_| what == Pill::Media)].into_iter().flatten().any(|t| t > now);
        let more = what != self.pill_rest() || news || self.keys.is_some_and(|k| k.monitor == monitor);
        self.cfg.bar.edge.upright() && what != Pill::Idle && more && self.no_place.get() != Some(monitor)
    }
    pub fn pill_away(&self, monitor: isize) -> bool {
        self.cfg.pill.at_rest == AtRest::Nothing && self.pill(monitor) == Pill::Idle
    }
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.app_by(Maker::T3)
    }
    pub fn app_by(&self, by: Maker) -> Option<&os::apps::App> {
        by.apps().iter().find_map(|n| self.apps.iter().find(|a| a.name.starts_with(n)))
    }
    pub fn window(&self, a: &Agent) -> Option<&os::wins::Win> {
        a.within.iter().find_map(|p| self.wins.iter().find(|w| w.pid == *p))
    }
    pub fn program(&self, a: &Agent) -> Option<&os::apps::App> {
        self.app_by(a.by).or_else(|| self.app(self.owner.get(&self.window(a)?.hwnd)?))
    }
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() {
            all().filter(|a| a.phase == Phase::Working && self.cfg.alerts.of(a.by) == Agents::All).collect()
        } else {
            waiting
        }
    }
    pub fn badge(&self, t: &Task) -> Option<Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        picture.map(Badge::Picture).or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    pub fn alert(&self, t: &Task) -> bool {
        let here = |a: &Agent| match a.within[..] {
            [] => !t.windows.is_empty() && self.app_by(a.by).is_some_and(|p| p.id == t.id),
            _ => self.window(a).is_some_and(|w| t.windows.contains(&w.hwnd)),
        };
        self.blinking.contains_key(&t.id) || t.windows.iter().any(|w| self.attention.contains(w)) || self.agents.iter().flatten().any(|a| a.phase.waits() && here(a))
    }
    pub fn alerts(&self, monitor: isize) -> bool {
        !self.blinking.is_empty() || self.tasks_on(monitor).iter().any(|t| self.alert(t))
    }
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    pub fn call(&self, start: i64) -> Option<&String> {
        self.events.iter().filter(|e| e.start == start && start - self.now <= 600).find_map(|e| e.link.as_ref())
    }
    fn planned(&self, day: Date) -> (impl Iterator<Item = &Event>, impl Iterator<Item = (usize, &OwnEvent)>) {
        let (a, b) = (day.at(0), day.add(1).at(0));
        (self.events.iter().filter(move |e| e.start < b && e.end.max(e.start + 1) > a), self.own.iter().enumerate().filter(move |(_, e)| e.start >= a && e.start < b))
    }
    pub fn count(&self, day: Date, most: usize) -> usize {
        let (events, own) = self.planned(day);
        events.map(drop).chain(own.map(drop)).take(most).count()
    }
    pub fn agenda(&self, day: Date) -> Vec<Entry> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let (events, own) = self.planned(day);
        let mut v: Vec<_> = events.map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None, e.link.clone())).collect();
        v.extend(own.map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i), None)));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn leaf(&self, n: i64, whole: bool) -> Date {
        if whole {
            calendars::further(self.day, n, |d| self.dated(d)?.number.parse().ok()).unwrap_or_else(|| self.day.add_months(n as i32))
        } else {
            self.day.add(n * 7)
        }
    }
    pub fn note(&self, id: u32) -> Option<&os::notify::Note> {
        self.toast.iter().map(|t| &t.note).chain(&self.notes).find(|n| n.id == id)
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn with(apps: Vec<os::apps::App>) -> State {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.apps = apps;
        st
    }
    #[test]
    fn movement_and_saving_follow_windows_unless_told_otherwise() {
        let mut st = with(vec![]);
        for windows in [true, false] {
            (st.look.animations, st.saver) = (windows, if windows { 2 } else { 0 });
            let mut now = |a, s| {
                (st.cfg.look.animations, st.cfg.look.saving) = (a, s);
                (st.moves(), st.saving())
            };
            assert_eq!(now(Animations::Windows, Saving::Windows), (windows, windows));
            assert_eq!(now(Animations::On, Saving::Always), (true, true));
            assert_eq!(now(Animations::Off, Saving::Never), (false, false));
        }
    }
    #[test]
    fn an_app_keeps_its_own_icon_until_the_chosen_one_is_there() {
        let mut st = with(vec![]);
        st.cfg.bar.icons.insert("app".into(), "chosen.png".into());
        let (own, chosen) = (Bitmap::new(1, 1, vec![0; 4]), Bitmap::new(1, 1, vec![255; 4]));
        st.icons.borrow_mut().insert("app".into(), Some(own.clone()));
        assert!(Rc::ptr_eq(&st.app_icon("app").unwrap(), &own));
        assert!(st.wanted.borrow().contains("chosen.png"));
        for (file, seen) in [(None, &own), (Some(chosen.clone()), &chosen)] {
            st.icons.borrow_mut().insert("chosen.png".into(), file);
            assert!(Rc::ptr_eq(&st.app_icon("app").unwrap(), seen));
        }
    }
    #[test]
    fn a_program_is_not_taken_for_an_app_without_one() {
        let app = |id: &str, target: &str| os::apps::App { id: id.into(), target: target.into(), ..Default::default() };
        let st = with(vec![app("Store!App", ""), app("Maker.Game", r"C:\Game\GameLauncher.exe")]);
        for (exe, id) in [("", ""), (r"C:\Game\Bin\Game.exe", "Maker.Game"), (r"C:\Other\o.exe", r"C:\Other\o.exe")] {
            assert_eq!(st.app_of(exe.into()), id);
        }
    }
    #[test]
    fn a_message_is_known_again_by_its_words_and_its_sender() {
        let mut st = with(["Mail", "Chat"].map(|id| os::apps::App { id: id.into(), name: id.into(), ..Default::default() }).into());
        let note = |id, aumid: &str, body: &str, at| os::notify::Note {
            id,
            app: String::new(),
            aumid: aumid.into(),
            title: "Hi".into(),
            body: body.into(),
            at,
            face: None,
            click: None,
            source: None,
            asks: false,
            tray: None,
        };
        let balloon = note(0, "Mail", "there", 100);
        let filed = [note(1, "Mail", "there", 101), note(2, "Some.Program", "there", 100), note(3, "Chat", "there", 100), note(4, "Mail", "you", 100), note(5, "Mail", "there", 90)];
        assert_eq!(filed.map(|n| st.same_message(&balloon, &n)), [true, true, false, false, false]);
        st.cfg.alerts.muted = vec!["Mail".into(), "Some.Program".into()];
        assert_eq!(["Mail", "Mail.Work", "Some.Program", "Chat"].map(|a| st.mutes(&note(1, a, "", 0))), [true, true, true, false]);
    }
    #[test]
    fn a_badge_belongs_to_the_app_of_its_window() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let task = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), ..Default::default() };
        let (chat, mail) = (task("chat", &[7, 8]), task("mail", &[9]));
        st.badges.insert(8, Bitmap::new(1, 1, vec![0, 0, 255, 255]));
        assert!(st.badge(&chat).is_some() && st.badge(&mail).is_none());
        st.badges.remove(&8);
        assert!(st.badge(&chat).is_none());
    }
    #[test]
    fn a_notice_without_an_end_lets_newer_news_through() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.cfg.alerts.seconds = smooth_core::config::Alerts::ENDLESS;
        let now = Instant::now();
        let note =
            os::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Hello".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        st.toast = Some(Toast { note, until: None, to: To::Sender });
        assert!(!st.toast.as_ref().unwrap().over(now + Duration::from_secs(1_000_000)));
        assert_eq!(st.pill(1), Pill::Toast);
        st.shot = Some(Shot { id: 1, until: now + Duration::from_secs(6), away: false });
        assert_eq!(st.pill(1), Pill::Shot);
        st.shot = None;
        st.code = Some(Code { digits: "123456".into(), from: String::new(), copied: false, until: now + CODE });
        assert_eq!(st.pill(1), Pill::Code);
        st.code = None;
        assert_eq!(st.pill(1), Pill::Toast);
    }
    #[test]
    fn news_is_told_in_one_place() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let soon = Instant::now() + Duration::from_secs(60);
        st.ring = Some(Ring { label: "Gym".into(), at: st.now, until: soon });
        assert_eq!((st.pill(1), st.notice(1)), (Pill::Ring, None));
        st.cfg.alerts.position = smooth_core::config::Position::TopRight;
        assert_eq!((st.pill(1), st.notice(1)), (Pill::Idle, Some(Pill::Ring)));
        st.volume_until = Some(soon);
        assert_eq!((st.pill(1), st.notice(1)), (Pill::Volume, Some(Pill::Ring)));
        (st.ring, st.volume_until) = (None, None);
        let code = |left: u64| Some(Code { digits: "123456".into(), from: String::new(), copied: false, until: Instant::now() + Duration::from_secs(left) });
        st.code = code(45);
        assert_eq!((st.pill(1), st.notice(1)), (Pill::Idle, Some(Pill::Code)));
        st.code = code(20);
        assert_eq!((st.pill(1), st.notice(1)), (Pill::Code, None));
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        (st.main, st.bars) = (1, vec![1, 2]);
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        st.wins.push(os::wins::Win { hwnd: 13, title: "x".into(), aumid: "c".into(), exe: String::new(), pid: 1, minimized: false, monitor: 3 });
        st.owner.insert(13, "c".into());
        st.tasks.push(task("c", &[13], false));
        assert_eq!((shown(&st, 1), shown(&st, 2), windows(&st, "c", 1)), ("pin0 a1 b1 c1".into(), "a1".into(), vec![13]));
        st.bars = vec![1];
        assert_eq!(shown(&st, 1), "pin0 a2 b1 c1");
        st.cfg.bar.several = Several::Apart;
        st.opened = vec![11, 10];
        assert_eq!(shown(&st, 1), "pin0 a1 a1 b1 c1");
        assert_eq!(st.tasks_on(1).iter().filter_map(|t| st.one(t)).map(|w| w.hwnd).collect::<Vec<_>>(), [11, 10, 12, 13]);
    }
    #[test]
    fn screens_are_told_apart() {
        let m = |id, n: u8, x| os::util::Monitor { id, name: format!(r"\\.\DISPLAY{n}"), x, y: 0, w: 1920, h: 1080, scale: 1.0, primary: id == 1, work: Default::default() };
        let all = [m(1, 1, 0), m(2, 2, -1920), m(3, 3, 1920), m(4, 4, 3840), m(5, 5, 5760)];
        let name = |n: u8, path: &str, label: &str| (format!(r"\\.\DISPLAY{n}"), os::util::MonitorName { path: path.into(), label: label.into() });
        let names = HashMap::from([name(1, "p1", "Desk"), name(2, "p2", "Desk"), name(3, "p3", ""), name(4, "twin", "Glasses"), name(5, "twin", "Remote")]);
        let v = Display::list(&all, &names);
        assert_eq!(v.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Desk (2)", "Desk (1)", "Screen 3", "Glasses", "Remote"]);
        assert_eq!(v.iter().map(|d| d.key.as_str()).collect::<Vec<_>>(), ["p1", "p2", "p3", r"\\.\DISPLAY4", r"\\.\DISPLAY5"]);
    }
    #[test]
    fn what_is_said_of_one_screen_counts_beside_others() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let display = |monitor, key: &str| Display { monitor, key: key.into(), name: key.into() };
        st.displays = vec![display(1, "desk"), display(2, "tv")];
        st.cfg.bar.on_screen("tv", |s| (s.hide, s.without) = (Some(Hide::Never), vec![Island::Status]));
        st.only = Some("tv".into());
        assert_eq!((st.hide_on(1), st.hide_on(2), st.only().map(|d| d.monitor)), (Hide::Always, Hide::Never, Some(2)));
        assert_eq!((st.islands_on(1).count(), st.islands_on(2).count()), (3, 2));
        st.displays.remove(0);
        assert_eq!((st.hide_on(2), st.islands_on(2).count(), st.only()), (Hide::Always, 3, None));
    }
    #[test]
    fn the_calendar_turns_by_what_it_shows() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.day = Date::new(2026, 1, 31);
        assert_eq!(st.leaf(-1, false), Date::new(2026, 1, 24));
        assert_eq!([st.leaf(1, true), st.leaf(-2, true)], [Date::new(2026, 2, 28), Date::new(2025, 11, 30)]);
        assert_eq!(st.month_of(st.day), (Date::new(2026, 1, 1), 31));
        st.cfg.general.calendar = Calendar::Persian;
        st.day = Date::new(2026, 5, 21);
        assert_eq!((st.month_of(st.day), st.day_number(st.day).as_str()), ((Date::new(2026, 4, 21), 31), "31"));
        assert_eq!([st.leaf(1, true), st.leaf(5, true), st.leaf(1, false)], [Date::new(2026, 6, 21), Date::new(2026, 10, 22), Date::new(2026, 5, 28)]);
        st.cfg.general.second_calendar = Calendar::Persian;
        assert_eq!(st.second(st.day), None);
    }
    #[test]
    fn a_stale_notification_click_cannot_open_a_different_toast() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let note =
            |id| os::notify::Note { id, app: String::new(), aumid: String::new(), title: String::new(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        st.notes.push(note(1));
        st.toast = Some(Toast { note: note(2), until: Some(Instant::now()), to: To::Sender });
        assert_eq!(st.note(1), Some(&note(1)));
        assert_eq!(st.note(2), Some(&note(2)));
        st.notes.clear();
        assert_eq!(st.note(1), None);
    }
    #[test]
    fn news_is_told_on_one_screen_or_on_all() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let until = Instant::now() + Duration::from_secs(60);
        st.code = Some(Code { digits: "482913".into(), from: "Bank".into(), copied: false, until });
        assert_eq!([st.pill(1), st.pill(2)], [Pill::Code, Pill::Code]);
        st.told_on = Some(2);
        assert_eq!([st.pill(1), st.pill(2)], [Pill::Idle, Pill::Code]);
        st.volume_until = Some(until);
        assert_eq!([st.pill(1), st.pill(2)], [Pill::Volume, Pill::Volume]);
    }
    #[test]
    fn a_paused_timer_goes_on_where_it_was() {
        let mut t = Timer::new(120, false);
        t.paused = Some(Duration::from_secs(90));
        t.go_on();
        assert_eq!((t.shown().0.as_str(), t.paused), ("1:30", None));
        assert!(Timer { ends: Instant::now(), ..Timer::new(60, false) }.over());
    }
    pub fn track(app: &str, playing: bool) -> os::media::Track {
        let (title, artist) = ("Northern Lights".into(), "The Quiet Hours".into());
        os::media::Track {
            app: app.into(),
            title,
            artist,
            album: String::new(),
            cover: None,
            playing,
            position: 0.0,
            duration: 200.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            source: Some(0),
            sources: 1,
        }
    }
    #[test]
    fn the_pill_of_an_upright_bar_lies_down_only_to_tell() {
        use smooth_core::config::Edge;
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.track = Some(track("player", true));
        let soon = Some(Instant::now() + Duration::from_secs(60));
        st.volume_until = soon;
        assert!(!st.pill_lies(1), "it always does on the others");
        for edge in [Edge::Left, Edge::Right] {
            (st.cfg.bar.edge, st.volume_until) = (edge, soon);
            assert!(st.pill_lies(1) && st.pill_lies(2));
            st.no_place.set(Some(1));
            assert!(!st.pill_lies(1) && st.pill_lies(2));
            (st.volume_until, st.no_place) = (None, Cell::new(None));
            assert!(!st.pill_lies(1), "music can go on for hours");
            st.told_until = soon;
            assert!(st.pill_lies(1));
            (st.told_until, st.keys) = (None, Some(Keys { monitor: 2, width: 200.0, hold: false }));
            assert!(!st.pill_lies(1) && st.pill_lies(2), "where it is pointed at");
            st.keys = None;
        }
        let playing = st.pill_news();
        assert!(playing.is_some());
        st.track = None;
        assert_eq!((st.pill_news(), st.pill_lies(1)), (None, false));
        assert_ne!(playing, st.pill_news());
    }
    #[test]
    fn the_pill_keeps_the_song_until_the_next_one() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        assert!(!st.between_songs(None, false));
        st.track = Some(track("a", true));
        let (paused, other) = (track("a", false), track("b", false));
        assert!(st.between_songs(None, false) && !st.between_songs(Some(&track("a", true)), false));
        assert!(!st.between_songs(Some(&paused), false), "the song stays in the pill anyway");
        st.now = Date::new(2026, 12, 24).at(14 * 60 + 30);
        st.own = vec![OwnEvent { title: "Dentist".into(), start: st.now + 600, remind: Default::default() }];
        assert!(st.between_songs(Some(&paused), false));
        assert!(!st.between_songs(Some(&paused), true) && !st.between_songs(Some(&other), false));
    }
    #[test]
    fn a_new_song_is_shown_for_a_moment_if_that_is_wanted() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let song = |title: &str, playing| os::media::Track { title: title.into(), ..track("a", playing) };
        let (a, b) = (song("One", true), song("Two", true));
        assert!(st.song_news(Some(&a)).is_none(), "it was already playing when Smooth began");
        st.track = Some(a.clone());
        assert!(st.song_news(Some(&b)).is_none(), "nobody asked for it");
        st.cfg.home.new_songs = true;
        assert!(st.song_news(Some(&b)).is_some() && st.song_news(Some(&song("One", false))).is_some());
        assert!(st.song_news(Some(&a)).is_none() && st.song_news(None).is_none());
        st.cfg.pill.quiet = vec!["a".into()];
        assert!(st.song_news(Some(&b)).is_none(), "the pill leaves this player out");
        st.cfg.pill.quiet.clear();
        st.timer = Some(Timer { ends: Instant::now(), total: 60, paused: None, focus: false });
        assert!(st.pill(0) == Pill::Timer);
        st.song_until = Some(Instant::now() + Duration::from_secs(9));
        assert!(st.pill(0) == Pill::Media);
        st.cfg.bar.put(Island::Music, Some(smooth_core::config::Zone::Middle));
        assert!(st.pill(0) == Pill::Timer, "the music has an island of its own");
        st.timer = None;
        assert!(st.pill(0) != Pill::Media);
    }
    #[test]
    fn music_that_is_left_out_is_not_in_the_pill() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.track = Some(track("video", true));
        assert_eq!(st.pill(0), Pill::Media);
        st.cfg.pill.quiet = vec!["video".into()];
        assert_eq!(st.pill(0), Pill::Idle);
        st.track = Some(track("songs", false));
        assert_eq!(st.pill(0), Pill::Media);
        st.cfg.pill.music = false;
        assert_eq!(st.pill(0), Pill::Idle);
    }
    #[test]
    fn music_paused_in_the_pill_stays_there() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.track = Some(track("player", false));
        st.events = vec![Event { title: "Dentist".into(), place: String::new(), start: st.now + 600, end: st.now + 1200, all_day: false, link: None }];
        assert!(matches!(st.pill(0), Pill::Next(..)));
        st.keys = Some(Keys { monitor: 1, width: 200.0, hold: true });
        assert_eq!(st.pill(0), Pill::Media);
        st.track = None;
        assert!(matches!(st.pill(0), Pill::Next(..)));
    }
    #[test]
    fn silent_music_gives_way_to_what_was_chosen() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.track = Some(track("player", false));
        let ago = |s| Instant::now().checked_sub(Duration::from_secs(s));
        st.silent = ago(400);
        assert_eq!(st.pill(0), Pill::Media);
        st.cfg.pill.at_rest = AtRest::Nothing;
        assert!(st.pill_away(0));
        st.silent = ago(20);
        assert_eq!((st.pill(0), st.pill_away(0)), (Pill::Media, false));
        st.track = None;
        assert!(st.pill_away(0));
        st.volume_until = Some(Instant::now() + Duration::from_secs(60));
        assert!(!st.pill_away(0));
    }
    #[test]
    fn previews_can_be_kept_for_apps_with_several_windows() {
        let mut st = with(vec![]);
        for (hwnd, app) in [(1, "one"), (2, "two"), (3, "two")] {
            st.owner.insert(hwnd, app.into());
            st.wins.push(os::wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
        }
        let mut shown = |p| {
            st.cfg.bar.previews = p;
            ["none", "one", "two"].map(|id| st.previewed(id, 1))
        };
        assert_eq!(shown(Previews::Always), [false, true, true]);
        assert_eq!(shown(Previews::Several), [false, false, true]);
        assert_eq!(shown(Previews::Never), [false; 3]);
    }
    #[test]
    fn an_app_wears_the_badge_of_one_of_its_windows() {
        let mut st = with(vec![]);
        let task = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), pinned: true };
        let b = Bitmap::new(1, 1, vec![255; 4]);
        st.badges.insert(11, b.clone());
        assert!(st.badge(&task("a", &[10, 11])) == Some(Badge::Picture(b)));
        assert!(st.badge(&task("a", &[10])).is_none() && st.badge(&task("a", &[])).is_none());
        st.numbers.insert("shop.chat_x!app".into(), "3".into());
        assert!(st.badge(&task("Shop.Chat_x!App", &[])) == Some(Badge::Number("3".into())));
        st.cfg.bar.badges = false;
        assert!(st.badge(&task("Shop.Chat_x!App", &[])).is_none() && st.badge(&task("a", &[11])).is_none(), "switched off");
    }
    #[test]
    fn an_app_shows_the_work_that_will_take_longest() {
        let mut st = with(vec![]);
        let at = |percent| os::tray::Progress { percent, pace: os::tray::Pace::Going };
        st.progress = [(2, at(98)), (3, at(12)), (9, at(5))].into();
        let mut of = |windows: &[isize], on| {
            st.cfg.bar.badges = on;
            st.progress(&Task { id: "a".into(), windows: windows.to_vec(), pinned: false }).map(|p| p.percent)
        };
        assert_eq!((of(&[1, 2, 3], true), of(&[1, 2], true), of(&[1], true), of(&[2], false)), (Some(12), Some(98), None, None));
    }
    #[test]
    fn a_pinned_profile_is_known_without_a_window() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let p = |name: &str, icon: &str| Profile { app: "B".into(), name: name.into(), icon: icon.into(), command: "b.exe".into() };
        st.cfg.bar.profiles.insert("B.2".into(), p("Work", r"C:\2.ico"));
        assert_eq!(st.app_name("B.2"), "Work");
        assert!(st.icon("B.2").is_none() && st.wanted.borrow().contains(r"C:\2.ico"), "its own picture is asked for");
        st.profiles.insert("B.2".into(), p("Renamed", ""));
        assert_eq!(st.app_name("B.2"), "Renamed");
        assert!(st.icon("B.2").is_none() && st.wanted.borrow().contains("B"));
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        assert_eq!(st.count(d, 3), 0);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: None }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
        st.own = (0..5).map(|h| OwnEvent { title: "x".into(), start: d.at(h * 60), remind: Default::default() }).collect();
        assert_eq!([st.count(d, 3), st.count(d, 9), st.count(d.add(1), 3), st.count(d.add(2), 3)], [3, 6, 1, 0]);
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start, remind: Default::default() };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(0), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: None }];
        assert_eq!(st.pill(0), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
