//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::start::{grouped, Pin};
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Spring};
use std::time::Instant;

/// Positions follow the preview order. Keep the grab point fixed relative to
/// the pointer even when scrolling brings a different row underneath it.
pub struct PinMotion {
    cells: Vec<(Animated, Animated)>,
    origin: usize,
    held: usize,
    press: (f32, f32),
    width: f32,
    lift: Animated,
    pub moving: bool,
}

impl PinMotion {
    fn cell(i: usize, width: f32) -> (f32, f32) {
        ((i % COLS) as f32 * width, (i / COLS) as f32 * TILE)
    }

    pub fn begin(st: &State, name: &str, press: (f32, f32), width: f32) -> Option<Self> {
        let pins = tiles(st);
        let origin = pins.iter().position(|p| matches!(p, Pin::Folder(n,_) if n == name))?;
        Some(Self::new(pins.len(), origin, press, width))
    }
    fn new(count: usize, origin: usize, press: (f32, f32), width: f32) -> Self {
        let width = width / COLS as f32;
        let cells = (0..count)
            .map(|i| {
                let (x, y) = Self::cell(i, width);
                (Animated::new(x), Animated::new(y))
            })
            .collect();
        Self { cells, origin, held: origin, press, width, lift: Animated::new(0.0), moving: false }
    }

    pub fn active(&self, now: Instant) -> bool {
        !self.lift.settled(now) || self.cells.iter().any(|(x, y)| !x.settled(now) || !y.settled(now))
    }

    pub fn aim(&mut self, to: Option<usize>, pointer: Option<(f32, f32)>, spring: Option<Spring>, now: Instant) {
        let lift = if pointer.is_some() { 1.0 } else { 0.0 };
        if self.lift.target() != lift {
            self.lift.go(now, lift, spring);
            self.moving |= spring.is_some();
        }
        let to = to.unwrap_or(self.origin);
        let from = self.held;
        smooth_core::layout::move_item(&mut self.cells, from, to);
        self.held = to;
        for i in from.min(to)..=from.max(to) {
            let (x, y) = &mut self.cells[i];
            if i == to {
                if let Some((px, py)) = pointer {
                    let (left, top) = Self::cell(self.origin, self.width);
                    x.set(left + px - self.press.0);
                    y.set(top + py - self.press.1);
                    continue;
                }
            }
            let (left, top) = Self::cell(i, self.width);
            x.go(now, left, spring);
            y.go(now, top, spring);
            self.moving |= spring.is_some();
        }
    }
}

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
const HEADER: f32 = 30.0;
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
fn tiles(st: &State) -> Vec<Pin> {
    if matches!(st.folder_edit, Some(FolderEdit::Rename(_))) {
        return vec![];
    }
    let mut pins = grouped(pinned(st), &st.cfg.bar.start_folders, st.start_folder.as_deref(), st.folder_edit.is_some());
    if let Some((name, to)) = &st.folder_drag {
        if let Some(from) = pins.iter().position(|p| matches!(p, Pin::Folder(n, _) if n == name)) {
            smooth_core::layout::move_item(&mut pins, from, *to);
        }
    }
    pins
}

/// Only the pinned grid is a drop target. The last row may have empty cells.
pub fn folder_slots(st: &State) -> usize {
    if root(st) && !searching(st) {
        tiles(st).len()
    } else {
        0
    }
}

/// Only scroll as far as the pinned grid. Recent files and All apps are not destinations.
pub fn edge_scroll(count: usize, height: f32, y: f32, offset: f32) -> f32 {
    let remaining = HEADER + count.div_ceil(COLS) as f32 * TILE - height - offset;
    if y < 22.0 && offset > 0.0 {
        -offset.min(TILE / 2.0)
    } else if y > height - 22.0 && remaining > 0.5 {
        remaining.min(TILE / 2.0)
    } else {
        0.0
    }
}

pub fn drop_at(count: usize, width: f32, x: f32, y: f32) -> Option<usize> {
    if count == 0 || !(0.0..width).contains(&x) || !(HEADER..HEADER + count.div_ceil(COLS) as f32 * TILE).contains(&y) {
        return None;
    }
    let row = ((y - HEADER) / TILE) as usize;
    let col = (x / width * COLS as f32) as usize;
    Some((row * COLS + col).min(count - 1))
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
    let list = HEADER + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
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
    let list = HEADER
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

    let zapret = foot.cut_right(40.0).center(36.0, 36.0);
    let files = &st.cfg.bar.zapret_files;
    let tip = match files.as_slice() {
        [] => tr("Choose and run a Zapret .bat file").to_string(),
        [path] => tr("Zapret · {} · Right-click to change").replace("{}", super::menu::batch_name(path)),
        _ => tr("Zapret · Choose a file to run · Right-click to manage").to_string(),
    };
    ui.p.icon(g::BOLT, zapret, 17.0, c.accent);
    let s = ui.spot(zapret, "Zapret", 18.0, zapret_action(files));
    s.alt = Act::Open(What::Menu(Menu::Zapret));
    s.detail = tip.clone();
    s.tip = Some(tip);
}
fn zapret_action(files: &[String]) -> Act {
    match files {
        [] => Act::RunZapret(None),
        [only] => Act::RunZapret(Some(only.clone())),
        _ => Act::Open(What::Menu(Menu::ZapretRun)),
    }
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

fn folder_spot(ui: &mut Ui, r: Rect, name: &str) {
    let q = r.inset(4.0, 3.0);
    if ui.st.folder_edit.is_some() {
        ui.spot(q, name, 16.0, Act::PickFolder(name.into())).tip = Some(name.into());
    } else {
        let s = ui.spot(q, name, 16.0, Act::StartFolder(Some(name.into())));
        s.drag = Some(name.into());
        s.alt = Act::Open(What::Menu(Menu::StartFolder(name.into())));
        s.tip = Some(name.into());
    }
}
fn folder_tile(ui: &mut Ui, r: Rect, name: &str, ids: &[String], lift: f32) {
    let q = r.inset(4.0, 3.0);
    if lift > 0.0 {
        let card = q.inset(-2.0 * lift, -2.0 * lift);
        ui.p.fill(card, 16.0, ui.c.solid.mix(ui.c.accent, 0.12).alpha(0.96 * lift));
        ui.p.stroke(card, 16.0, 1.5, ui.c.accent.alpha(0.8 * lift));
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
    let mut header = a.cut_top(HEADER).inset(6.0, 0.0);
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
    let motion = st.pin_motion.as_ref().filter(|m| root(st) && m.cells.len() == pins.len());
    let now = Instant::now();
    let mut lifted = None;
    let top = a.y;
    for (row_index, row) in pins.chunks(COLS).enumerate() {
        for (col, (id, mut r)) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)).enumerate() {
            if let Some(m) = motion {
                let i = row_index * COLS + col;
                let (x, y) = &m.cells[i];
                let slot = r;
                r.x = a.x + x.value(now);
                r.y = top + y.value(now);
                if i == m.held {
                    if let Pin::Folder(name, ids) = id {
                        if st.folder_drag.is_some() {
                            let q = slot.inset(4.0, 3.0);
                            ui.p.fill(q, 16.0, c.accent.alpha(0.09));
                            ui.p.stroke(q, 16.0, 1.0, c.accent.alpha(0.5));
                        }
                        folder_spot(ui, r, name);
                        lifted = Some((r, name, ids, m.lift.value(now).clamp(0.0, 1.0)));
                        continue;
                    }
                }
            }
            match id {
                Pin::App(id) => tile(ui, r, id),
                Pin::Folder(name, ids) => {
                    folder_spot(ui, r, name);
                    folder_tile(ui, r, name, ids, 0.0);
                }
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
    if let Some((r, name, ids, lift)) = lifted {
        folder_tile(ui, r, name, ids, lift);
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
mod tests {
    use super::*;
    #[test]
    fn drag_preserves_grip_and_reverses_without_jumping() {
        let mut m = PinMotion::new(8, 0, (15.0, 20.0), 600.0);
        let t = Instant::now();
        let spring = smooth_motion::Motion::default().follow();
        m.aim(Some(2), Some((222.0, 25.0)), spring, t);
        assert_eq!(m.cells[2].0.value(t), 207.0);
        assert_eq!(m.cells[2].1.value(t), 5.0);
        let mid = t + std::time::Duration::from_millis(55);
        let before = m.cells[1].0.at(mid);
        assert!(before.0 > 100.0 && before.0 < 200.0);
        m.aim(None, None, spring, mid);
        assert_eq!(m.cells[2].0.at(mid), before);
        let end = mid + std::time::Duration::from_secs(2);
        assert!(!m.active(end));
        assert_eq!(m.cells[0].0.value(end), 0.0);
        assert_eq!(m.cells[2].0.value(end), 200.0);
    }

    #[test]
    fn drop_across_rows_follows_motion_preference() {
        for spring in [None, smooth_motion::Motion::default().follow()] {
            let mut m = PinMotion::new(8, 5, (530.0, 20.0), 600.0);
            let t = Instant::now();
            m.aim(Some(6), Some((52.0, 100.0)), spring, t);
            m.aim(Some(6), None, spring, t);
            assert_eq!(m.active(t), spring.is_some());
            let end = t + std::time::Duration::from_secs(2);
            assert_eq!(m.cells[6].0.value(end), 0.0);
            assert_eq!(m.cells[6].1.value(end), TILE);
            assert_eq!(m.cells[5].0.value(end), 500.0);
        }
    }

    #[test]
    fn drop_handles_rows_and_rejects_header_recent_files_and_edges() {
        assert_eq!(drop_at(8, 600.0, 1.0, HEADER), Some(0));
        assert_eq!(drop_at(8, 600.0, 590.0, HEADER + 10.0), Some(5));
        assert_eq!(drop_at(8, 600.0, 10.0, HEADER + TILE), Some(6));
        assert_eq!(drop_at(8, 600.0, 590.0, HEADER + TILE), Some(7));
        assert_eq!(drop_at(8, 600.0, 20.0, HEADER + 2.0 * TILE), None);
        assert_eq!(drop_at(8, 600.0, 20.0, 1.0), None);
        assert_eq!(drop_at(8, 600.0, 600.0, HEADER), None);
        assert_eq!(drop_at(0, 600.0, 1.0, HEADER), None);
    }

    #[test]
    fn scrolling_stops_at_first_and_last_pinned_rows() {
        let h = HEADER + 2.0 * TILE;
        assert_eq!(edge_scroll(13, h, h - 2.0, 0.0), TILE / 2.0);
        assert_eq!(edge_scroll(13, h, h - 2.0, TILE), 0.0);
        assert_eq!(edge_scroll(13, h, 5.0, TILE), -TILE / 2.0);
        assert_eq!(edge_scroll(13, h, 5.0, 0.0), 0.0);
        assert_eq!(edge_scroll(13, h, h * 0.5, 0.0), 0.0);
    }

    #[test]
    fn zapret_only_prompts_for_a_script_when_several_are_saved() {
        assert!(matches!(zapret_action(&[]), Act::RunZapret(None)));
        assert!(matches!(zapret_action(&["a.bat".into()]), Act::RunZapret(Some(p)) if p == "a.bat"));
        assert!(matches!(zapret_action(&["a.bat".into(), "b.bat".into()]), Act::Open(What::Menu(Menu::ZapretRun))));
    }
}
