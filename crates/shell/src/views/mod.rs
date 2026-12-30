pub mod alarms;
pub mod bar;
pub mod calculator;
pub mod charge;
pub mod clips;
pub mod habits;
pub mod home;
pub mod mail;
pub mod marks;
pub mod menu;
pub mod note;
pub mod notes;
pub mod phone;
pub mod player;
pub mod quick;
pub mod settings;
pub mod share;
pub mod spaces;
pub mod start;
pub mod stopwatch;
pub mod storage;
pub mod subscriptions;
pub mod switcher;
pub mod tools;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

pub mod topic {
    pub const CLOCK: u64 = 1;
    pub const MEDIA: u64 = 1 << 1;
    pub const SOUND: u64 = 1 << 2;
    pub const NET: u64 = 1 << 3;
    pub const POWER: u64 = 1 << 4;
    pub const CPU: u64 = 1 << 5;
    pub const APPS: u64 = 1 << 6;
    pub const ICONS: u64 = 1 << 7;
    pub const NOTES: u64 = 1 << 8;
    pub const TRAY: u64 = 1 << 9;
    pub const WEATHER: u64 = 1 << 10;
    pub const AGENDA: u64 = 1 << 11;
    pub const LISTS: u64 = 1 << 12;
    pub const TIMER: u64 = 1 << 13;
    pub const SEARCH: u64 = 1 << 14;
    pub const LIMITS: u64 = 1 << 15;
    pub const GITHUB: u64 = 1 << 16;
    pub const SCREEN: u64 = 1 << 17;
    pub const WALL: u64 = 1 << 18;
    pub const EDIT: u64 = 1 << 19;
    pub const PRIVACY: u64 = 1 << 20;
    pub const PILL: u64 = 1 << 21;
    pub const VIEW: u64 = 1 << 22;
    pub const UPDATE: u64 = 1 << 23;
    pub const TURN: u64 = 1 << 24;
    pub const STORAGE: u64 = 1 << 25;
    pub const PLAYERS: u64 = 1 << 26;
    pub const CHARGE: u64 = 1 << 27;
    pub const TOOLS: u64 = 1 << 28;
    pub const MEMORY: u64 = 1 << 29;
    pub const DISKS: u64 = 1 << 30;
    pub const TRAFFIC: u64 = 1 << 31;
    pub const KEYBOARD: u64 = 1 << 32;
    pub const SECOND: u64 = 1 << 33;
    pub const GPU: u64 = 1 << 34;
    pub const STATS: u64 = CPU | MEMORY | DISKS | TRAFFIC | GPU;
    pub const ALL: u64 = u64::MAX;
}

pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::StartFolder(_) => st.start_folder().map_or_else(|| tr("Folder").into(), |f| f.name.clone()),
        What::Calendar => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Launcher => tr("Launcher").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Notice => tr("Notification").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Storage => tr("Storage").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::Recycle(path)) => menu::bin_question(path),
        What::Menu(Menu::End(p)) => menu::ending(st, p),
        What::Menu(Menu::Keyboard) => tr("Keyboard language").into(),
        What::Menu(Menu::Desktops) => tr("Virtual desktops").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn has_player(w: &What) -> bool {
    matches!(w, What::Home | What::Widget(smooth_core::config::Island::Music))
}

pub fn topics(w: &What) -> u64 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) | What::Notice => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS | KEYBOARD | WEATHER,
        What::Island(I::Status) => CLOCK | SECOND | NET | SOUND | POWER | WEATHER | PRIVACY | KEYBOARD,
        What::Island(I::Mutes) => SOUND,
        What::Island(I::Music) => MEDIA | ICONS,
        What::Widget(I::Music) => MEDIA | ICONS | SOUND | APPS,
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::Charge) | What::Widget(I::Charge) => CHARGE,
        What::Island(I::ShowDesktop | I::Spaces | I::Settings) => 0,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory) => MEMORY,
        What::Island(I::Cpu) => CPU,
        What::Island(I::Gpu) => GPU,
        What::Island(I::Disk) => DISKS,
        What::Island(I::Network) => TRAFFIC,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) => LIMITS | CLOCK,
        What::Widget(I::Ai) => LIMITS | CLOCK | ICONS | APPS,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Alarms) => LISTS | CLOCK | TIMER,
        What::Widget(I::Alarms) => LISTS | CLOCK | TIMER | EDIT | VIEW | TURN,
        What::Island(I::Shutdown) => TIMER,
        What::Widget(I::Shutdown) => TIMER | EDIT | VIEW | TURN,
        What::Island(I::Stopwatch | I::Calculator | I::Notes | I::Habits | I::Subscriptions | I::Mail | I::Share) => TOOLS | CLOCK,
        What::Widget(I::Stopwatch | I::Calculator | I::Notes | I::Habits | I::Subscriptions | I::Mail) => TOOLS | CLOCK | EDIT | VIEW | TURN,
        What::Widget(I::Share) => TOOLS | ICONS | EDIT | VIEW | TURN,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE | SOUND | TURN,
        What::Start | What::StartFolder(_) | What::Launcher => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Calendar => AGENDA | CLOCK | EDIT | VIEW | TURN,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT | TURN,
        What::Quick(_) => SOUND | NET | POWER | PRIVACY | TRAY | ICONS | VIEW | EDIT | TIMER | CHARGE,
        What::Weather => WEATHER | VIEW,
        What::Storage => STORAGE | VIEW,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA | TURN,
        What::Carried(_) => APPS | ICONS,
        What::Menu(Menu::Keyboard) => VIEW | KEYBOARD,
        What::Menu(Menu::Desktops) => VIEW | APPS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | PLAYERS,
    }
}

pub struct Key {
    shell: String,
    content: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    InPlace,
    Content,
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

fn told(st: &State, p: &Pill) -> String {
    match p {
        Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
        Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
        Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
        Pill::Hint => st.hint.as_ref().map_or(String::new(), |h| format!("h{}{}", h.what, h.how)),
        Pill::Idle => format!("{:?}", st.cfg.pill.at_rest),
        p => format!("{p:?}"),
    }
}

pub fn key(st: &State, w: &What, monitor: isize) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => {
            let now = st.pill(monitor);
            let keys = now == Pill::Media && st.keys.is_some_and(|k| k.monitor == monitor);
            (told(st, &now), if keys { "keys" } else { "" }.to_string() + if st.pill_lies(monitor) { " lies" } else { "" })
        }
        What::Notice => (st.notice(monitor).map_or(String::new(), |p| told(st, &p)), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}{}", st.tab, home::empty(st))),
        What::Clips => (format!("clips{}", st.peek), format!("{:?}", st.sort)),
        What::Start | What::Launcher => (format!("start{}{}", st.launcher, st.query().is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(p) => ("settings".into(), format!("{p:?}{:?}{}", st.space, settings::seeking(st))),
        What::Storage => ("storage".into(), st.storage.map.as_ref().map_or(String::new(), |m| m.path.clone())),
        What::Widget(I::Notes) => (format!("notes{:?}", st.tools.note), format!("{:?}", st.tools.shelf)),
        What::Widget(I::Mail) => (format!("mail{:?}", st.mail.open.as_ref().map(|o| &o.key)), String::new()),
        What::Tip(_) => ("tip".into(), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Calendar => home::month_size(st, ctx),
        What::Start | What::Launcher => start::size(st, ctx),
        What::StartFolder(_) => start::folder_size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Notice => bar::notice_size(st, sh, ctx),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(640.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Storage => storage::size(ctx),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

pub fn glides(from: &What, to: &What) -> bool {
    matches!((from, to), (What::Island(_), What::Island(_)) | (What::Notice, What::Notice))
}

pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

pub fn radius(st: &State, what: &What, (w, h): (f32, f32)) -> f32 {
    let round = match what {
        What::Island(_) | What::Notice => (w.min(h) / 2.0).min(24.0),
        What::Menu(_) | What::Widget(smooth_core::config::Island::Tray) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Calendar | What::Windows(_) => 24.0,
        _ => 28.0,
    };
    round * st.cfg.look.corners / 100.0
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Calendar => home::month(ui),
        What::Start | What::Launcher => start::draw(ui),
        What::StartFolder(_) => start::folder(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Notice => bar::notice(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Storage => storage::draw(ui),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

pub use home::{crowded_out, day, day_row};
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start | What::Launcher => start::body(ui),
        What::StartFolder(_) => start::folder_body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Storage => storage::body(ui),
        What::Update => update::body(ui),
        What::Menu(m) => menu::body(ui, m),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_panel_with_pictures_of_apps_hears_when_they_arrive() {
        use smooth_core::config::Island as I;
        for w in [I::Ai, I::Apps, I::Memory, I::Cpu, I::ScreenTime] {
            assert_ne!(topics(&What::Widget(w)) & topic::ICONS, 0, "{w:?}");
        }
    }
    #[test]
    fn only_an_island_that_stays_one_glides() {
        let pill = What::Island(smooth_core::config::Island::Pill);
        assert!(glides(&pill, &pill));
        assert!(!glides(&pill, &What::Home) && !glides(&What::Home, &pill) && !glides(&What::Home, &What::Home));
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home, 0);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home, 0);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General), 0), &key(&st, &What::Settings(Page::Look), 0)), Change::Content);
        let clips = key(&st, &What::Clips, 0);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips, 0)), Change::Content);
        let start = key(&st, &What::Start, 0);
        st.start_folder = Some(1);
        assert_eq!(change(&start, &key(&st, &What::Start, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main), 0), &key(&st, &What::Quick(Quick::Wifi), 0)), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0), 0), &key(&st, &What::Welcome(1), 0)), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General), 0)), Change::Page);
        let tip = |t: &str| What::Tip(t.into());
        assert_eq!(change(&key(&st, &tip("12 MB/s"), 0), &key(&st, &tip("13 MB/s"), 0)), Change::InPlace);
        assert!(flows(&tip("#ff0000"), &tip("#ff0011")) && !flows(&tip("One icon"), &tip("Another")));
        let pill = |st: &State, monitor| key(st, &What::Island(smooth_core::config::Island::Pill), monitor);
        st.track = Some(crate::state::tests::track("player", true));
        let plain = pill(&st, 1);
        st.keys = Some(Keys { monitor: 1, width: 200.0, hold: false });
        assert_eq!((change(&plain, &pill(&st, 1)), change(&plain, &pill(&st, 2))), (Change::Content, Change::InPlace));
    }
}
