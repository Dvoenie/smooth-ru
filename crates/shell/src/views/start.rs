//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
const INFO: f32 = 18.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
#[derive(Debug, PartialEq)]
enum Pin {
    App(String),
    Folder(String, Vec<String>),
}

fn grouped(pins: Vec<String>, folders: &std::collections::BTreeMap<String, String>, inside: Option<&str>, picking: bool) -> Vec<Pin> {
    let mut list = Vec::new();
    let mut positions = std::collections::HashMap::<&str, usize>::new();
    for id in pins {
        let name = folders.get(&id).map(String::as_str);
        if !picking && name == inside {
            list.push(Pin::App(id));
        } else if let Some(name) = name.filter(|_| picking || inside.is_none()) {
            let pos = *positions.entry(name).or_insert_with(|| {
                list.push(Pin::Folder(name.into(), Vec::new()));
                list.len() - 1
            });
            if let Pin::Folder(_, ids) = &mut list[pos] {
                ids.push(id);
            }
        }
    }
    list
}

fn tiles(st: &State) -> Vec<Pin> {
    if matches!(st.folder_edit, Some(FolderEdit::Rename(_))) {
        return vec![];
    }
    grouped(pinned(st), &st.cfg.bar.start_folders, st.start_folder.as_deref(), st.folder_edit.is_some())
}

fn root(st: &State) -> bool {
    st.start_folder.is_none() && st.folder_edit.is_none()
}

/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if root(st) && st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    st.folder_edit.is_none() && !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE + if h.info.is_empty() { 0.0 } else { INFO }).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = tiles(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = recent(st).div_ceil(2) as f32;
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(48.0);
    if st.folder_edit.is_some() {
        ui.icon_button(top.cut_right(42.0).center(36.0, 36.0), g::CLOSE, tr("Cancel"), Act::StartFolder(st.start_folder.clone()));
        ui.icon_button(top.cut_right(42.0).center(36.0, 36.0), g::CHECK, tr("Save folder"), Act::PickFolder(st.draft(Field::FolderName).into()));
        ui.field(top, Field::FolderName, tr("Folder name"), Some(g::FOLDER), 15.0);
    } else {
        ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    }
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let list = 30.0
        + tiles(st).len().div_ceil(COLS).max(1) as f32 * TILE
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if listed(st).is_empty() { 0.0 } else { 34.0 + listed(st).len().div_ceil(COLS) as f32 * TILE };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
    let settings = foot.cut_right(40.0).center(36.0, 36.0);
    let label = tr("Smooth settings");
    super::welcome::mark(ui, settings.center(16.0, 16.0));
    ui.spot(settings, label, 18.0, Act::Open(What::Settings(Page::General))).tip = Some(label.into());
}
fn recent(st: &State) -> usize {
    if root(st) && st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

fn folder_tile(ui: &mut Ui, r: Rect, name: &str, ids: &[String]) {
    let q = r.inset(4.0, 3.0);
    if ui.st.folder_edit.is_some() {
        ui.spot(q, name, 16.0, Act::PickFolder(name.into())).tip = Some(name.into());
    } else {
        let s = ui.spot(q, name, 16.0, Act::StartFolder(Some(name.into())));
        s.alt = Act::Open(What::Menu(Menu::StartFolder(name.into())));
        s.tip = Some(name.into());
    }
    let box_r = rect(q.cx() - 23.0, q.y + 9.0, 46.0, 46.0);
    ui.p.fill(box_r, 11.0, ui.c.accent.alpha(0.20));
    for (i, id) in ids.iter().take(4).enumerate() {
        let key = ui.st.cfg.bar.icons.get(id).unwrap_or(id);
        ui.picture(&IconRef::App(key.clone()), rect(box_r.x + 5.0 + 19.0 * (i % 2) as f32, box_r.y + 5.0 + 19.0 * (i / 2) as f32, 17.0, 17.0));
    }
    ui.center(name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 600, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    if searching(ui.st) {
        return found(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut header = a.cut_top(30.0).inset(6.0, 0.0);
    let title = match &st.folder_edit {
        Some(FolderEdit::Move(_)) => tr("Enter a new name or choose a folder"),
        Some(FolderEdit::Rename(_)) => tr("Rename"),
        None => match &st.start_folder {
            Some(name) => {
                ui.icon_button(header.cut_left(34.0), g::BACK, tr("Back"), Act::StartFolder(None));
                name
            }
            None => tr("Pinned"),
        },
    };
    ui.text(title, header, 13.0, 600, c.dim);
    let pins = tiles(st);
    if pins.is_empty() && root(st) {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            match id {
                Pin::App(id) => tile(ui, r, id),
                Pin::Folder(name, ids) => folder_tile(ui, r, name, ids),
            }
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id);
        }
    }
}

fn found(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, h) in st.results.iter().enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    if st.files_found > 0 {
        ui.right(&tr("{} files and folders").replace("{}", &thousands(st.files_found)), foot, 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    if st.results.is_empty() {
        if !st.seeking {
            ui.empty(a, g::SEARCH, tr("Nothing found"));
        }
        return;
    }
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    ui.out.body = Some((a, st.results.len() as f32 * ROW));
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    if !h.info.is_empty() {
        ui.center(&h.info, side.cut_top(INFO), 12.0, 400, c.dim);
    }
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;
    #[test]
    fn folders_keep_pin_order_and_ignore_stale_entries() {
        let pins = || ["a", "b", "c"].map(String::from).to_vec();
        let folders = ["a", "c", "missing"].map(|id| (id.to_string(), "Игры".to_string())).into();
        let folder = || Pin::Folder("Игры".into(), vec!["a".into(), "c".into()]);
        assert_eq!(grouped(pins(), &folders, None, false), vec![folder(), Pin::App("b".into())]);
        assert_eq!(grouped(pins(), &folders, Some("Игры"), false), vec![Pin::App("a".into()), Pin::App("c".into())]);
        assert_eq!(grouped(pins(), &folders, None, true), vec![folder()]);
    }
}
