//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Alerts, Island, Position};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';
pub fn position(p: Position) -> &'static str {
    match p {
        Position::Bar => tr("In the bar"),
        Position::TopLeft => tr("Top left"),
        Position::Top => tr("Top center"),
        Position::TopRight => tr("Top right"),
        Position::BottomLeft => tr("Bottom left"),
        Position::Bottom => tr("Bottom center"),
        Position::BottomRight => tr("Bottom right"),
    }
}

pub fn seconds(a: &Alerts) -> String {
    a.time().map_or(tr("Always").into(), |t| tr("{} s").replace("{}", &t.as_secs().to_string()))
}

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
pub fn bin_question(path: &str) -> String {
    tr("Move {} to the recycle bin?").replace("{}", super::storage::name(path))
}
pub(super) fn batch_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Show enough of the parent path to tell identically named scripts apart.
fn batch_label(files: &[String], path: &str) -> String {
    let mut suffix = std::path::Path::new(batch_name(path)).to_path_buf();
    for parent in std::path::Path::new(path).ancestors().skip(1) {
        if files.iter().filter(|p| std::path::Path::new(p).ends_with(&suffix)).take(2).count() <= 1 {
            break;
        }
        let Some(dir) = parent.file_name() else { return path.to_owned() };
        suffix = std::path::Path::new(dir).join(suffix);
    }
    suffix.to_string_lossy().into_owned()
}

fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::Zapret => {
            let paths = &st.cfg.bar.zapret_files;
            let mut rows = vec![];
            if let Some(first) = paths.first() {
                let change = if paths.len() == 1 { Act::ChooseZapret(Some(first.clone())) } else { Act::Open(What::Menu(Menu::ZapretReplace)) };
                rows.push(i(g::EDIT, tr("Replace a .bat file…"), change));
            }
            rows.push(i(g::ADD, tr("Add a .bat file…"), Act::ChooseZapret(None)));
            if !paths.is_empty() {
                rows.push(None);
                rows.push(i(g::UNPIN, tr("Remove from list…"), Act::Open(What::Menu(Menu::ZapretRemove))));
            }
            rows
        }
        Menu::ZapretRun | Menu::ZapretReplace | Menu::ZapretRemove => {
            let files = &st.cfg.bar.zapret_files;
            let title = match m {
                Menu::ZapretRun => tr("Zapret · Run"),
                Menu::ZapretReplace => tr("Zapret · Replace"),
                _ => tr("Zapret · Remove from list"),
            };
            let mut rows = vec![i(QUESTION, title, Act::None)];
            for p in files {
                let path = p.clone();
                let (glyph, act) = match m {
                    Menu::ZapretRun => (g::BOLT, Act::RunZapret(Some(path))),
                    Menu::ZapretReplace => (g::EDIT, Act::ChooseZapret(Some(path))),
                    _ => (g::UNPIN, Act::Set(Rc::new(move |c| c.bar.zapret_files.retain(|v| v != &path)))),
                };
                rows.push(i(glyph, &batch_label(files, p), act));
            }
            rows
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartFolder(name) => vec![i(g::EDIT, tr("Rename"), Act::EditFolder(FolderEdit::Rename(name.clone()))), i(g::UNPIN, tr("Ungroup apps"), Act::Ungroup(name.clone()))],
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(i(g::FOLDER, tr("Move to folder…"), Act::EditFolder(FolderEdit::Move(id.clone()))));
            if st.cfg.bar.start_folders.contains_key(id) {
                v.push(i(g::BACK, tr("Remove from folder"), Act::TakeOut(id.clone())));
            }
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Stored(path, folder) => {
            let open = if *folder { Act::Storage(st.storage.letter, path.clone()) } else { Act::Url(path.clone()) };
            let mut v = vec![i(g::WINDOW, tr("Open"), open), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))];
            if super::storage::can_go(path) {
                v.extend([None, bad(g::DELETE, tr("Move to the recycle bin…"), Act::Open(What::Menu(Menu::Recycle(path.clone()))))]);
            }
            v
        }
        Menu::Recycle(path) => {
            let first = Item { glyph: QUESTION, label: bin_question(path), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Move to the recycle bin"), Act::Recycle(path.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.offer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Automatic"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
            i(g::CLOCK, tr("Shut down later…"), Act::Open(What::Widget(Island::Shutdown))),
        ],
        Menu::Position => Position::ALL.iter().map(|&p| i(if p == st.cfg.alerts.position { g::CHECK } else { NONE }, position(p), Act::Set(Rc::new(move |c| c.alerts.position = p)))).collect(),
        Menu::Seconds => {
            let now = &st.cfg.alerts;
            let row = |n: u32| i(if n == now.seconds { g::CHECK } else { NONE }, &seconds(&Alerts { seconds: n, ..Alerts::default() }), Act::Set(Rc::new(move |c| c.alerts.seconds = n)));
            let own = i(if now.own_time() { g::CHECK } else { NONE }, tr("Custom…"), Act::OwnSeconds);
            Alerts::TIMES.into_iter().map(row).chain([own, row(Alerts::ENDLESS)]).collect()
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    let h = v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0;
    let h = if batch_list(m) { h.min((ctx.h - 100.0).max(ROW * 2.0 + 14.0)) } else { h };
    (w.ceil() + 68.0, h)
}

fn batch_list(m: &Menu) -> bool {
    matches!(m, Menu::ZapretRun | Menu::ZapretReplace | Menu::ZapretRemove)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let a = ui.p.area().inset(7.0, 7.0);
    if batch_list(m) {
        ui.out.body = Some((a, (ui.st.cfg.bar.zapret_files.len() + 1) as f32 * ROW));
    } else {
        rows(ui, m, a);
    }
}

pub fn body(ui: &mut Ui, m: &Menu) {
    rows(ui, m, ui.p.area());
}

fn rows(ui: &mut Ui, m: &Menu, mut a: smooth_core::Rect) {
    let c = ui.c;
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zapret_actions_target_the_selected_path_without_running_on_edit() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let (a, b) = (r"D:\old\general.bat", r"D:\new\general.bat");
        st.cfg.bar.zapret_files = vec![a.into(), b.into()];
        let list = |menu| items(&st, 1, &menu).into_iter().flatten().collect::<Vec<_>>();
        let add = list(Menu::Zapret);
        assert!(matches!(add[0].act, Act::Open(What::Menu(Menu::ZapretReplace))));
        assert!(matches!(add[1].act, Act::ChooseZapret(None)));
        let run = list(Menu::ZapretRun);
        assert_eq!(run[1].label, r"old\general.bat");
        assert_eq!(run[2].label, r"new\general.bat");
        assert!(matches!(&run[1].act, Act::RunZapret(Some(path)) if path == a));
        assert!(matches!(&list(Menu::ZapretReplace)[2].act, Act::ChooseZapret(Some(path)) if path == b));
        let remove = list(Menu::ZapretRemove);
        let Act::Set(remove_one) = &remove[1].act else { panic!() };
        remove_one(&mut st.cfg);
        assert_eq!(st.cfg.bar.zapret_files, [b]);
        assert!(matches!(&items(&st, 1, &Menu::Zapret)[0].as_ref().unwrap().act, Act::ChooseZapret(Some(path)) if path == b));
    }
}
