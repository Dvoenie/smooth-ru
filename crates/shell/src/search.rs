use crate::state::*;
use crate::ui::g;
use smooth_core::config::Island;
use smooth_core::date::Date;
use smooth_core::i18n::{pair, tr};
use smooth_core::removal::Remove;
use smooth_core::{calc, quickadd, search, sieve};
use smooth_platform::apps::App;

const PAGES: &[(&str, &str, &str, char)] = &[
    ("Display", "screen resolution, scaling, refresh rate", "ms-settings:display", g::SCREEN),
    ("Sound", "speakers, microphone, headphones", "ms-settings:sound", g::SPEAKER),
    ("Volume mixer", "", "ms-settings:apps-volume", g::SPEAKER),
    ("Bluetooth and devices", "", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "Ethernet, proxy, IP address", "ms-settings:network", g::NETWORK),
    ("VPN", "", "ms-settings:network-vpn", g::SHIELD),
    ("Wallpaper", "desktop background", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "dark mode, light mode, accent color", "ms-settings:personalization-colors", g::BRUSH),
    ("Lock screen", "", "ms-settings:lockscreen", g::LOCK),
    ("Fonts", "", "ms-settings:fonts", g::TEXT),
    ("Installed apps", "uninstall a program, add or remove programs", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "default browser, file types", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "", "ms-settings:startupapps", g::APPS),
    ("Optional features", "", "ms-settings:optionalfeatures", g::ADD),
    ("Windows Update", "check for updates", "ms-settings:windowsupdate", g::RESTART),
    ("Recovery", "reset this PC, advanced startup", "ms-settings:recovery", g::RESTART),
    ("Power and sleep", "battery, screen timeout", "ms-settings:powersleep", g::POWER),
    ("Storage", "free up space, temporary files", "ms-settings:storagesense", g::DISK),
    ("Mouse", "", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Touchpad", "", "ms-settings:devices-touchpad", g::SETTINGS),
    ("Keyboard", "on-screen keyboard, sticky keys", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "add a language, keyboard layout", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "time zone", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "", "ms-settings:printers", g::FILE),
    ("Accounts", "", "ms-settings:yourinfo", g::PERSON),
    ("Sign-in options", "password, PIN, fingerprint", "ms-settings:signinoptions", g::KEY),
    ("Privacy and security", "camera, location, permissions", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "antivirus, firewall, virus scan", "windowsdefender:", g::SHIELD),
    ("Device encryption", "BitLocker", "ms-settings:deviceencryption", g::LOCK),
    ("Notifications", "do not disturb", "ms-settings:notifications", g::BELL),
    ("Accessibility", "text size, magnifier, animation effects, contrast", "ms-settings:easeofaccess", g::ACCESS),
    ("Night light", "", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "", "ms-settings:taskbar", g::APPS),
    ("About this PC", "computer name, Windows version, system information", "ms-settings:about", g::INFO),
    ("Device Manager", "drivers", "devmgmt.msc", g::CPU),
    ("Computer Management", "", "compmgmt.msc", g::SCREEN),
    ("Disk Management", "partitions, drive letters", "diskmgmt.msc", g::DISK),
    ("Services", "", "services.msc", g::SETTINGS),
    ("Windows features", "turn Windows features on or off", "OptionalFeatures.exe", g::ADD),
    ("Event Viewer", "", "eventvwr.msc", g::TODO),
    ("Task Scheduler", "", "taskschd.msc", g::TIMER),
    ("Advanced system settings", "environment variables, virtual memory", "SystemPropertiesAdvanced.exe", g::SETTINGS),
    ("Create a restore point", "System Restore", "SystemPropertiesProtection.exe", g::RESTART),
    ("Control Panel", "", "control.exe", g::SETTINGS),
    ("Network connections", "", "shell:::{7007ACC7-3202-11D1-AAD2-00805FC1270E}", g::NETWORK),
    ("Power options", "power plan", "shell:::{025A5937-A6BE-4686-A844-36FE4BEC8B6D}", g::BOLT),
    ("Credential Manager", "saved passwords", "shell:::{1206F5F1-0569-412C-8FEC-3204630DFB70}", g::KEY),
];

pub fn tool(name: &str) -> Option<(char, &'static str, Act)> {
    let (name, _, to, glyph) = PAGES.iter().find(|p| p.0 == name)?;
    let to = if to.contains(':') { to.to_string() } else { Some(smooth_platform::util::system(to)).filter(|p| std::path::Path::new(p).exists())? };
    Some((*glyph, tr(name), Act::Url(to)))
}

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, info: String::new(), more: vec![], score }
}

fn app_hit(st: &State, app: &App, score: i32) -> Hit {
    let id = app.id.as_str();
    let game = id.starts_with("steam:");
    let mut h = hit(&app.name, "", IconRef::App(id.into()), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = app_actions(st, id, Some(app)).concat();
    h
}
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    app_place(id, st.app(st.profile(id).map_or(id, |p| &p.app)))
}
fn app_place(id: &str, a: Option<&App>) -> Option<(char, &'static str, Act)> {
    let act = match a {
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    app_actions(st, id, st.app(id))
}
fn app_actions(st: &State, id: &str, app: Option<&App>) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(app_place(id, app));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let pinned = st.pins().iter().any(|p| p == id);
    let start = st.cfg.bar.start_pins.as_ref().map_or(pinned, |pins| pins.contains(id));
    let bar = pinned && !st.cfg.bar.hidden_apps.iter().any(|h| h == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match app.map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}
pub fn found(f: &smooth_core::index::Found, month_first: bool) -> Hit {
    let mut h = file_hit(&smooth_platform::files::Hit { name: f.name.clone(), path: f.path.clone(), folder: f.folder });
    h.score = LEAST + f.score.max(0) / 5;
    let day = Date::of(smooth_platform::util::to_local(f.time as i64));
    let day = if month_first { day.month_first() } else { day.day_first() };
    h.info = if f.folder { day } else { format!("{}, {day}", crate::ui::bytes(f.size)) };
    h
}
const LEAST: i32 = 40;
pub fn put_files(st: &mut State, files: Vec<Hit>) -> bool {
    let is_file = |h: &Hit| matches!(h.icon, IconRef::File(_));
    let what = |v: &[Hit]| v.iter().map(|h| (h.title.clone(), h.sub.clone(), h.info.clone())).collect::<Vec<_>>();
    let before = what(&st.results);
    let on = before.get(st.selected).cloned();
    st.results.retain(|h| !is_file(h));
    st.results.extend(files);
    merge(&mut st.results);
    let after = what(&st.results);
    if st.selected > 0 {
        st.selected = on.and_then(|on| after.iter().position(|a| *a == on)).unwrap_or(st.selected.min(after.len().saturating_sub(1)));
    }
    before != after
}
fn merge(v: &mut [Hit]) {
    v.sort_by_key(|h| std::cmp::Reverse(h.score));
}
pub fn typed(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if st.files_wanted().is_some() {
        let words = sieve::plain(query);
        let fits = |h: &&Hit| matches!(h.icon, IconRef::File(_)) && (words.is_empty() || search::score_exact(&words, &h.title).is_some());
        v.extend(previous.iter().filter(fits).cloned());
        merge(&mut v);
    }
    v
}

pub fn choices(st: &State, k: usize) -> Vec<(String, String)> {
    let v: &[(&str, &str)] = match k {
        0 => &[("", tr("Best match")), ("sort:new", tr("Newest first")), ("sort:old", tr("Oldest first")), ("sort:large", tr("Largest first"))],
        1 => &[
            ("", tr("All types")),
            ("type:folder", tr("Folders")),
            ("type:picture", tr("Pictures")),
            ("type:video", tr("Videos")),
            ("type:sound", tr("Sound")),
            ("type:document", tr("Documents")),
            ("type:program", tr("Programs")),
            ("type:archive", tr("Archives")),
        ],
        2 => &[("", tr("Any time")), ("changed:today", tr("Today")), ("changed:week", tr("Last 7 days")), ("changed:month", tr("Last 30 days")), ("changed:year", tr("This year"))],
        3 => &[("", tr("Any size")), ("size:>100mb", tr("Over 100 MB")), ("size:>1gb", tr("Over 1 GB"))],
        _ => &[("", tr("All drives"))],
    };
    let drives = st.index.drives.iter().filter(|_| k == 4).map(|d| (format!("in:{d}:"), format!("{d}:")));
    v.iter().map(|(a, b)| (a.to_string(), b.to_string())).chain(drives).collect()
}

fn commands(st: &State, typed: &str) -> Vec<Hit> {
    let mut v = vec![];
    if !typed.is_empty() {
        let mut h = hit(typed, tr("Runs in a terminal"), IconRef::Glyph(g::CODE), tr("Command"), Act::Shell(typed.into(), false), 0);
        h.more = vec![(g::SHIELD, tr("Run as administrator"), Act::Shell(typed.into(), true))];
        v.push(h);
    }
    let low = typed.to_lowercase();
    v.extend(st.commands.iter().filter(|c| *c != typed && c.to_lowercase().contains(&low)).map(|c| {
        let mut h = hit(c, tr("Used before"), IconRef::Glyph(g::CLOCK), tr("Command"), Act::Recall(c.clone()), 0);
        h.more = vec![(g::DELETE, tr("Forget it"), Act::ForgetCommand(c.clone()))];
        h
    }));
    v
}
pub fn earlier(st: &State) -> Option<String> {
    let at = st.commands.iter().position(|c| Some(c.as_str()) == st.command()).map_or(0, |i| i + 1);
    st.commands.get(at).cloned()
}
pub const MOST_COMMANDS: usize = 50;
const BY_NAME: i32 = 600;
fn runnable(st: &State, q: &str) -> Option<Hit> {
    let full = smooth_platform::util::expand(q);
    let full = full.trim_matches('"');
    let drive = matches!(full.as_bytes(), [d, b':', b'\\' | b'/', ..] if d.is_ascii_alphabetic());
    let (glyph, target, args) = if drive || full.starts_with(r"\\") && full.len() > 2 {
        (g::FOLDER, full, "")
    } else {
        let (name, args) = full.split_once(' ').unwrap_or((full, ""));
        (g::BOLT, st.programs.get(&name.to_lowercase())?.as_str(), args.trim())
    };
    if args.is_empty() && st.apps.iter().any(|a| a.target.eq_ignore_ascii_case(target) && search::score(q, &a.name) > Some(BY_NAME)) {
        return None;
    }
    let sub = if glyph == g::FOLDER { "" } else { target };
    let mut h = hit(if glyph == g::FOLDER { full } else { q }, sub, IconRef::Glyph(glyph), tr("Command"), Act::Run(target.into(), args.into(), false), BY_NAME);
    h.more = vec![(g::SHIELD, tr("Run as administrator"), Act::Run(target.into(), args.into(), true))];
    Some(h)
}

pub fn results(st: &State, query: &str) -> Vec<Hit> {
    if let Some(c) = st.command() {
        return commands(st, c);
    }
    let q = query.trim();
    if q.is_empty() || st.cfg.search.files && sieve::read(q, 0, 0).1.active() {
        return vec![];
    }
    let mut v = vec![];
    let comma = smooth_platform::util::decimal_comma();
    let days = quickadd::sum(q, smooth_core::date::Date::of(st.now));
    if let Some(sum) = days {
        let (title, sub, copy) = match sum {
            quickadd::Sum::Day(d) => (smooth_core::i18n::capital(&st.long_date(d)), d.key(), d.key()),
            quickadd::Sum::Days(n) => (smooth_core::i18n::plural(n, "day", "days"), q.to_string(), n.to_string()),
        };
        v.push(hit(&title, &sub, IconRef::Glyph(g::CALENDAR), tr("Result"), Act::Copy(copy), 1000));
    } else if let Some(x) = calc::eval(q, comma, smooth_platform::util::thousand_points()) {
        let s = calc::show(x, comma);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    v.extend(runnable(st, q).filter(|_| st.launcher));
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    let low: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let first: Vec<&str> = low.iter().map(String::as_str).collect();
    if let ["alarm" | "budzik", _, ..] = first[..] {
        let text = words[1..].join(" ");
        if let Some((m, _, label)) = quickadd::alarm(&text) {
            v.push(hit(&format!("{} {}", tr("Alarm"), st.clock(m)), &label, IconRef::Glyph(g::BELL), tr("Command"), Act::AlarmAdd(text), 990));
        }
    }
    let wait = match first[..] {
        ["shutdown" | "wyłącz", _, ..] => 1,
        ["shut", "down", _, ..] => 2,
        _ => 0,
    };
    if let Some(s) = quickadd::until(&words[wait..].join(" "), st.now).filter(|_| wait > 0) {
        v.push(hit(&format!("{} {}", tr("Shut down"), tr("in {}").replace("{}", &smooth_core::i18n::exact(s))), "", IconRef::Glyph(g::POWER), tr("Command"), Act::Later(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&pair(name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    let other = search::other_layout(q);
    let mistaken = |name: &str| other.as_deref().filter(|o| o.is_ascii() || !name.is_ascii()).and_then(|o| search::score_exact(o, name)).map(|s| s - 90);
    let score = |name: &str| search::score(q, name).max(mistaken(name));
    let habits = st.choices.lifts(q);
    let habit = |what: &str| habits.get(what).copied().unwrap_or(0);
    for a in &st.apps {
        if let Some(s) = score(&a.name).max(search::program_score(q, &a.target)) {
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            v.push(app_hit(st, a, s + known + habit(&a.id)));
        }
    }
    let commands: [(&'static str, char, Act); 21] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Hibernate", g::HIBERNATE, Act::Session(Session::Hibernate)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Storage", g::DISK, Act::Open(What::Storage)),
        ("Task Manager", g::SPEED, Act::Url(smooth_platform::util::system("taskmgr.exe"))),
        ("Alarms", g::BELL, Act::Open(What::Widget(Island::Alarms))),
        ("Shut down timer", g::CLOCK, Act::Open(What::Widget(Island::Shutdown))),
        ("Device charge", g::HEADPHONES, Act::Open(What::Widget(Island::Charge))),
        ("Run", g::WINDOW, Act::RunDialog),
        ("Show desktop", g::HIDE, Act::ShowDesktop),
        ("Calendar", g::CALENDAR, Act::Open(What::Calendar)),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() || name == "Hibernate" && !st.can_hibernate {
            continue;
        }
        let found = |name: &str| if matches!(act, Act::Session(_)) { search::score_exact(q, name) } else { score(name) };
        if let Some(s) = found(tr(name)).max(found(name)) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    for (i, s) in st.cfg.spaces.list.iter().enumerate() {
        if let Some(score) = search::score(q, &s.name) {
            v.push(hit(&s.name, "", IconRef::Glyph(crate::views::spaces::badge(s.icon)), tr("Space"), Act::Space(i), score));
        }
    }
    for i in Island::TOOLS.into_iter().filter(|i| st.tool_on(*i)) {
        let name = crate::views::settings::island_name(i);
        if let Some(s) = search::score(q, name).max(search::score(q, &format!("{i:?}"))) {
            v.push(hit(name, smooth_core::APP, IconRef::Glyph(crate::views::tools::glyph(i)), tr("Command"), Act::Open(What::Widget(i)), s - 30));
        }
    }
    let bare = q.get(..8).filter(|w| w.eq_ignore_ascii_case("windows ")).map(|w| q[w.len()..].trim_start());
    for (name, also, url, glyph) in PAGES {
        let tool = !url.contains(':');
        let found = |q: &str| {
            let enough = 230 * q.split_whitespace().count() as i32;
            let called = [*also, tr(also)].into_iter().flat_map(|w| w.split(", ")).filter_map(|w| search::score_exact(q, w)).max().filter(|s| *s > enough);
            let file = tool.then(|| search::program_score(q, url)).flatten();
            search::score(q, tr(name)).max(search::score(q, name)).max(called.map(|s| s - 25)).max(file)
        };
        let Some(s) = found(q).max(bare.and_then(found)).max(mistaken(tr(name))).max(mistaken(name)) else { continue };
        if tool && st.apps.iter().any(|a| a.target.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(url))) {
            continue;
        }
        let (sub, kind, to) = if tool { (*url, tr("App"), smooth_platform::util::system(url)) } else { (tr("Windows settings"), tr("Settings"), url.to_string()) };
        v.push(hit(tr(name), sub, IconRef::Glyph(*glyph), kind, Act::Url(to), s - 45 + habit(url)));
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score_exact(q, &w.title).max(mistaken(&w.title)).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    if st.cfg.search.web {
        let (name, url) = st.cfg.search.web(q);
        v.push(hit(q, &tr("Search with {}").replace("{}", name), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 40));
    }
    sort(&mut v);
    v
}
pub fn habit(h: &Hit) -> Option<&str> {
    match &h.act {
        Act::Launch(id) => Some(id),
        Act::Url(u) => PAGES.iter().map(|p| p.2).find(|p| u == p || !p.contains(':') && u.ends_with(p)),
        _ => None,
    }
}
fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !query.trim().is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        merge(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let mut st = state();
        st.cfg.search.web = true;
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("alarm 7:30 gym"), "Alarm 7:30");
        assert_eq!(first("shut down 30"), "Shut down in 30m");
        assert_eq!(first("shutdown 1h 30m"), "Shut down in 1h 30m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn the_launcher_runs_only_what_is_behind_the_sign() {
        let mut st = state();
        st.programs.insert("regedit".into(), r"C:\Windows\regedit.exe".into());
        st.commands = vec!["git status".into(), "ipconfig /all".into()];
        let ask = |st: &mut State, q: &str| {
            st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(q));
            results(st, q)
        };
        let runs = |v: &[Hit]| v.iter().any(|h| matches!(h.act, Act::Shell(..) | Act::Run(..)));
        assert!(!runs(&ask(&mut st, "> ipconfig")) && !runs(&ask(&mut st, "regedit")), "Start runs nothing");
        st.launcher = true;
        let v = ask(&mut st, "> ipconfig");
        assert!(matches!(&v[0].act, Act::Shell(c, false) if c == "ipconfig") && matches!(&v[1].act, Act::Recall(_)) && v.len() == 2);
        assert!(st.files_wanted().is_none());
        assert_eq!(earlier(&st).as_deref(), Some("git status"));
        assert_eq!((ask(&mut st, ">").len(), earlier(&st).as_deref()), (2, Some("git status")));
        ask(&mut st, "> git status");
        assert_eq!(earlier(&st).as_deref(), Some("ipconfig /all"));
        assert!(!runs(&ask(&mut st, "ipconfig")));
        st.apps.push(smooth_platform::apps::App { id: "r".into(), name: "Registry Editor".into(), target: r"C:\Windows\regedit.exe".into(), ..Default::default() });
        assert!(runs(&ask(&mut st, "regedit")), "the app goes by another name");
        assert!(matches!(&ask(&mut st, "Regedit /m")[0].act, Act::Run(p, a, false) if p.ends_with("regedit.exe") && a == "/m"));
        assert!(matches!(&ask(&mut st, r"D:\Games")[0].act, Act::Run(p, _, false) if p == r"D:\Games"));
    }
    #[test]
    fn found_files_join_without_moving_the_choice() {
        let mut st = state();
        st.cfg.search.files = true;
        let file = |name: &str, score| {
            let f = smooth_core::index::Found { name: name.into(), path: format!(r"C:\Work\{name}"), folder: false, size: 2048, time: 1_800_000_000, score, rank: (true, 0) };
            found(&f, false)
        };
        let names = |v: &[Hit]| v.iter().map(|h| h.title.clone()).collect::<Vec<_>>();
        let only = |v: Vec<Hit>| v.into_iter().filter(|h| matches!(h.icon, IconRef::App(_) | IconRef::File(_))).collect::<Vec<_>>();
        st.results = only(results(&st, "not"));
        assert_eq!(names(&st.results), ["Notion", "Notepad"]);
        assert!(put_files(&mut st, vec![file("notes.txt", 900), file("nothing.txt", 300)]));
        assert_eq!(names(&st.results), ["Notion", "Notepad", "notes.txt", "nothing.txt"]);
        assert!(st.results[2].info.contains("2"));
        st.selected = 2;
        assert!(put_files(&mut st, vec![file("not.txt", 1160), file("notes.txt", 900)]));
        assert_eq!(st.results[st.selected].title, "notes.txt");
        assert!(!put_files(&mut st, vec![file("not.txt", 1160), file("notes.txt", 900)]));
        st.drafts.entry(Field::Search).or_default().insert("note");
        assert_eq!(names(&only(typed(&st, "note", &st.results))), ["Notepad", "notes.txt", "Notion"]);
        st.cfg.search.files = false;
        assert_eq!(names(&only(typed(&st, "note", &st.results))), ["Notepad", "Notion"]);
    }
    #[test]
    fn the_web_is_only_searched_on_request() {
        let mut st = state();
        let words = "how tall is the eiffel tower";
        assert!(results(&st, words).is_empty());
        let file = file_hit(&smooth_platform::files::Hit { name: "tower.txt".into(), path: r"C:\tower.txt".into(), folder: false });
        assert_eq!(refresh(&st, words, std::slice::from_ref(&file)).len(), 1);
        assert!(refresh(&st, " ", &[file]).is_empty());
        st.cfg.search.web = true;
        assert!(matches!(&results(&st, words)[0].act, Act::Url(u) if u.contains("google")));
    }
    #[test]
    fn an_app_hidden_from_the_bar_can_be_pinned_there_again() {
        let mut st = state();
        st.cfg.bar.pins = Some(vec!["notion".into()]);
        let bar = |st: &State| with_app(st, "notion")[1].last().map(|a| a.1);
        assert_eq!(bar(&st), Some("Unpin from the bar"));
        st.cfg.bar.hidden_apps.push("notion".into());
        assert_eq!(bar(&st), Some("Pin to the bar"));
        assert_eq!(with_app(&st, "notion")[1][0].1, "Unpin from Start", "there it still is");
    }
    #[test]
    fn a_slip_finds_an_app_but_ends_no_session() {
        let st = state();
        assert_eq!(results(&st, "claculator")[0].title, "Calculator");
        for q in ["reset", "shot down", "sleap"] {
            assert!(!results(&st, q).iter().any(|h| matches!(h.act, Act::Session(_))), "{q}");
        }
        assert!(matches!(results(&st, "restart")[0].act, Act::Session(Session::Restart)));
    }
    #[test]
    fn the_wrong_layout_finds_the_same() {
        let mut st = state();
        (st.apps[0].name, st.apps[1].name) = ("Discord".into(), "Блокнот".into());
        for (typed, found) in [("вшысщкв", "Discord"), (",kjryjn", "Блокнот"), ("ыщгтв", "Sound")] {
            assert_eq!(results(&st, typed)[0].title, found);
        }
        assert!(!results(&st, "куыефке").iter().any(|h| matches!(h.act, Act::Session(_))), "that is restart");
        st.apps[2].name = "вшысщкв".into();
        assert_eq!(results(&st, "вшысщкв")[0].title, "вшысщкв");
    }
    #[test]
    fn a_hit_uses_the_matched_app_for_its_name_and_actions() {
        let st = state();
        let app = App { id: "notes".into(), name: "Notes".into(), target: r"C:\Notes\notes.exe".into(), remove: Remove::Entry(Default::default()), ..Default::default() };
        let h = app_hit(&st, &app, 100);
        assert_eq!(h.title, app.name);
        assert!(h.more.iter().any(|m| matches!(&m.2, Act::Reveal(path) if path == &app.target)));
        assert!(h.more.iter().any(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == &app.id)));
    }
    #[test]
    fn what_was_chosen_before_comes_first() {
        let mut st = state();
        let first = |st: &State, q: &str| results(st, q)[0].title.clone();
        assert_eq!(first(&st, "not"), "Notion");
        let chosen = results(&st, "not").into_iter().find(|h| h.title == "Notepad").unwrap();
        st.choices.learn("not", habit(&chosen).unwrap(), 1);
        assert_eq!((first(&st, "not"), first(&st, "no"), first(&st, "noti")), ("Notepad".into(), "Notepad".into(), "Notion".into()));
        assert!(results(&st, "zzzz").iter().all(|h| habit(h).is_none()), "the web is not remembered");
    }
    #[test]
    fn settings_answer_to_what_people_call_them() {
        let st = state();
        for (q, name) in [
            ("dark mode", "Colours"),
            ("resolution", "Display"),
            ("add or remove", "Installed apps"),
            ("bitlocker", "Device encryption"),
            ("environment var", "Advanced system settings"),
            ("restore point", "Create a restore point"),
            ("time zone", "Date and time"),
        ] {
            let found: Vec<_> = results(&st, q).into_iter().filter(|h| h.title == name).collect();
            assert!(found.len() == 1 && results(&st, q)[0].title == name, "{q}");
        }
        assert!(!results(&st, "rkm").iter().any(|h| h.title == "Colours"), "letters here and there are not enough");
    }
    #[test]
    fn a_page_is_found_with_windows_in_front() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        for (typed, page) in [
            ("windows recovery", "Recovery"),
            ("Windows restore point", "Create a restore point"),
            ("windows bluetooth", "Bluetooth and devices"),
            ("windows sound", "Sound"),
            ("windows update", "Windows Update"),
        ] {
            assert_eq!(first(typed), page, "{typed}");
        }
        assert!(!results(&st, "windows notepad").iter().any(|h| h.title == "Notepad"), "only what belongs to Windows");
    }
    #[test]
    fn a_program_is_found_by_its_file() {
        let mut st = state();
        for (id, name, target) in [("git", "Git CMD", r"C:\Git\git-cmd.exe"), ("cmd", "Eingabeaufforderung", r"C:\Windows\System32\cmd.exe"), ("chat", "Chat", r"C:\Chat\Update.exe")] {
            st.apps.push(App { id: id.into(), name: name.into(), target: target.into(), ..Default::default() });
        }
        for (q, name) in [("cmd", "Eingabeaufforderung"), ("CMD.exe", "Eingabeaufforderung"), ("git cmd", "Git CMD"), ("devmgmt.msc", "Device Manager"), ("diskmgmt", "Disk Management")] {
            assert_eq!(results(&st, q)[0].title, name, "{q}");
        }
        assert!(!results(&st, "update").iter().any(|h| h.title == "Chat"));
    }
    #[test]
    fn tools_of_windows_are_found_once() {
        let mut st = state();
        let hits = |st: &State| results(st, "device man").into_iter().filter(|h| h.title.starts_with("Device")).collect::<Vec<_>>();
        let found = hits(&st);
        assert!(matches!(&found[..], [Hit { act: Act::Url(u), .. }] if u.to_lowercase().ends_with(r"\system32\devmgmt.msc")), "by its full path");
        assert_eq!(habit(&found[0]), Some("devmgmt.msc"));
        (st.apps[0].name, st.apps[0].target) = ("Device Manager".into(), r"C:\Windows\system32\devmgmt.msc".into());
        assert!(matches!(&hits(&st)[..], [Hit { act: Act::Launch(_), .. }]));
    }
    #[test]
    fn what_win_x_offers_is_found_by_its_name() {
        let st = state();
        for name in [
            "Installed apps",
            "Power options",
            "Event Viewer",
            "About this PC",
            "Device Manager",
            "Network connections",
            "Disk Management",
            "Computer Management",
            "Services",
            "Task Manager",
            "Run",
            "Show desktop",
        ] {
            assert_eq!(results(&st, name)[0].title, name);
        }
    }
    #[test]
    fn hibernate_is_found_only_while_windows_has_it() {
        let mut st = state();
        let found = |st: &State| results(st, "hiber").iter().any(|h| matches!(h.act, Act::Session(Session::Hibernate)));
        assert!(!found(&st));
        st.can_hibernate = true;
        assert!(found(&st));
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(smooth_core::start::StartPins::from_bar(&["notepad".into()]));
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        let pins = st.cfg.bar.start_pins.as_mut().unwrap();
        use smooth_core::start::Tile;
        pins.set_pin("notion", true);
        pins.group(&Tile::App("notepad".into()), &Tile::App("notion".into()), "Tools");
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        st.cfg.bar.start_pins.as_mut().unwrap().set_pin("notepad", false);
        pins_changed(&mut st);
        assert!(can(&st, true) && !can(&st, false));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().flat_map(|p| [p.0, p.1]).filter(|t| !t.is_empty()).map(String::from).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
