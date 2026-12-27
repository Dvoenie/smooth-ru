use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::storage::{guarded, Block, Part, HEAD};
use smooth_core::{rect, Rect};

pub const W: f32 = 1180.0;
pub const H: f32 = 780.0;
const PAD: f32 = 20.0;
const TOP: f32 = 48.0;
const FOOT: f32 = 50.0;
const BIN: &str = "$Recycle.Bin";
const HUES: [u32; 8] = [0x0091ff, 0x30d158, 0xff9230, 0xdb34f2, 0x00d2e0, 0xff375f, 0x6d7cff, 0xffd600];
const GREY: u32 = 0x8e8e93;
const RADIUS: [f32; 3] = [10.0, 7.0, 5.0];
const NAMED: (f32, f32) = (38.0, 17.0);
const MEASURED: f32 = 34.0;
const CRUMBS: usize = 5;
const METER: f32 = 180.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (W.min(ctx.w - 24.0), H.min(ctx.h - 90.0))
}
pub fn map_area(ctx: Ctx) -> Rect {
    let (w, h) = size(ctx);
    rect(0.0, 0.0, w - 2.0 * PAD, h - 2.0 * PAD - TOP - FOOT)
}
pub fn name(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
}
pub fn can_go(path: &str) -> bool {
    !guarded(path, &smooth_platform::util::windows_dir())
}
fn is_bin(path: &str) -> bool {
    path.get(3..).is_some_and(|p| p.eq_ignore_ascii_case(BIN))
}
fn in_bin(path: &str) -> bool {
    path.get(3..15).is_some_and(|p| p.eq_ignore_ascii_case(BIN)) && path.len() > 15
}
fn shown(path: &str) -> &str {
    if is_bin(path) {
        tr("Recycle bin")
    } else {
        name(path)
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(TOP);
    head.h = 34.0;
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(36.0).center(32.0, 32.0), g::RESTART, tr("Read again"), Act::StorageAgain).tip = Some(tr("Read again").into());
    head.cut_right(8.0);
    let disk = st.stats.disks.iter().find(|d| d.letter == s.letter);
    if let Some(d) = disk {
        let t = format!("{} {}, {} {}", bytes(d.total - d.free), tr("used"), bytes(d.free), tr("free"));
        let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
        let w = ui.p.measure(&t, 12.5, 400) + 6.0;
        ui.right(&t, head.cut_right(w), 12.5, 400, c.dim);
        head.cut_right(8.0);
        let r = head.cut_right(METER.min(head.w * 0.2));
        ui.meter(r.center(r.w, 8.0), v, super::bar::load_color(&c, v));
        head.cut_right(14.0);
    }
    let w = ui.p.measure(tr("Storage"), 17.0, 600) + 18.0;
    ui.text(tr("Storage"), head.cut_left(w), 17.0, 600, c.text);
    if st.stats.disks.len() > 1 {
        let drives: Vec<_> = st.stats.disks.iter().map(|d| (format!("{}:", d.letter), d.letter == s.letter, Act::Storage(d.letter, format!("{}:\\", d.letter)))).collect();
        ui.segments(head.cut_left(drives.len() as f32 * 48.0).center(drives.len() as f32 * 48.0, 32.0), &drives);
        head.cut_left(14.0);
    }
    if s.map.is_some() {
        crumbs(ui, head);
    }
    let foot = a.cut_bottom(FOOT);
    match &s.map {
        Some(m) if !m.blocks.is_empty() => {
            ui.out.body = Some((a, a.h));
            footer(ui, foot);
        }
        Some(m) if m.path.len() > 3 || m.size > 0 => ui.empty(a, g::FOLDER, tr("This folder is empty")),
        Some(_) => ui.empty(a, g::DISK, tr("This drive could not be read")),
        None => {
            let part = disk.map_or(0.0, |d| s.read as f32 / (d.total - d.free).max(1) as f32).clamp(0.0, 1.0);
            let q = a.center(320.0, 70.0);
            ui.center(&tr("Reading drive {}, this happens once").replace("{}", &format!("{}:", s.letter)), rect(q.x, q.y, q.w, 24.0), 14.0, 600, c.text);
            ui.meter(rect(q.x, q.y + 38.0, q.w, 6.0), part.max(0.01), c.accent);
        }
    }
}

fn crumbs(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let parts: Vec<&str> = s.path.split('\\').filter(|p| !p.is_empty()).collect();
    let skipped = parts.len().saturating_sub(CRUMBS);
    let mut path = String::new();
    for (i, p) in parts.iter().enumerate() {
        path = if i == 0 { format!("{p}\\") } else { smooth_core::storage::join(&path, p) };
        if i > 0 && i <= skipped {
            if i == 1 {
                ui.center("…", a.cut_left(24.0), 12.5, 400, c.faint);
            }
            continue;
        }
        if i > 0 {
            ui.p.icon(g::RIGHT, a.cut_left(14.0), 9.0, c.faint);
        }
        let last = i + 1 == parts.len();
        let w = (ui.p.measure(p, 12.5, if last { 600 } else { 400 }) + 14.0).min(190.0);
        if a.w < w {
            return;
        }
        let r = a.cut_left(w).center(w, 26.0);
        if !last {
            ui.spot(r, p, 9.0, Act::Storage(s.letter, path.clone()));
        }
        ui.center(p, r.inset(4.0, 0.0), 12.5, if last { 600 } else { 400 }, if last { c.text } else { c.dim });
    }
}

fn footer(ui: &mut Ui, foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let Some(path) = s.target() else { return };
    let mut a = foot;
    a.cut_top(foot.h - 34.0);
    let bin = is_bin(path);
    let open = if bin { "shell:RecycleBinFolder" } else { path };
    let mut buttons = vec![(tr("Open"), Kind::Primary, Act::Url(open.into()))];
    if !bin && path.len() > 3 {
        buttons.push((tr("Show in folder"), Kind::Normal, Act::Reveal(path.into())));
    }
    for (label, kind, act) in buttons {
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(a.cut_left(w), None, label, kind, act);
        a.cut_left(8.0);
    }
    if can_go(path) {
        let label = tr("Move to the recycle bin…");
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        let r = a.cut_left(w);
        ui.p.fill(r, 17.0, c.bad.alpha(0.16));
        ui.center(label, r, 13.0, 600, c.bad);
        ui.spot(r, label, 17.0, Act::Open(What::Menu(Menu::Recycle(path.into()))));
        a.cut_left(8.0);
    }
    a.cut_left(10.0);
    let size = match (&s.chosen, &s.map) {
        (Some(p), Some(m)) => m.blocks.iter().find(|b| b.path == *p).map_or(0, |b| b.size),
        (_, Some(m)) => m.size,
        _ => 0,
    };
    ui.right(&format!("{}   {}", shown(path), bytes(size)), rect(a.x, a.y - 1.0, a.w, 18.0), 12.5, 600, c.text);
    let dir = path.trim_end_matches('\\').rsplit_once('\\').map_or("", |d| d.0);
    ui.right(dir, rect(a.x, a.y + 17.0, a.w, 16.0), 11.5, 400, c.faint);
}

fn ink(b: &Block, leaf: bool, dark: bool, base: Color) -> Color {
    let depth = b.depth.min(5) as f32;
    let part = match (leaf, dark) {
        (true, true) => 0.62,
        (true, false) => 0.5,
        (false, true) => 0.16 + 0.045 * depth,
        (false, false) => 0.1 + 0.05 * depth,
    };
    base.mix(rgb(HUES.get(b.hue).copied().unwrap_or(GREY)), part)
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(m) = &st.storage.map else { return };
    let base = c.solid.alpha(1.0);
    let bright = if c.dark { Color::WHITE } else { c.text };
    for b in m.blocks.iter().filter(|b| !in_bin(&b.path)) {
        let r = b.r;
        let q = RADIUS[(b.depth - 1).min(2)].min(r.w.min(r.h) * 0.22);
        let label = match b.part {
            Part::Free => tr("Free"),
            Part::Other => tr("System data"),
            _ => shown(&b.path),
        };
        let leaf = b.leaf || is_bin(&b.path);
        let named = r.w > NAMED.0 && r.h > NAMED.1;
        if let Part::File | Part::Folder = b.part {
            let act = if b.part == Part::Folder && !is_bin(&b.path) { Act::Storage(m.letter, b.path.clone()) } else { Act::StorageChoose(b.path.clone()) };
            let s = ui.spot(r, label, q, act);
            s.detail = bytes(b.size);
            s.alt = Act::Open(What::Menu(Menu::Stored(b.path.clone(), b.part == Part::Folder)));
            if leaf {
                s.tip = Some(format!("{label}   {}", bytes(b.size)));
            }
            if st.storage.chosen.as_ref() == Some(&b.path) {
                ui.out.ring = Some((r, q));
            }
        }
        if b.part == Part::Other {
            let s = ui.spot(r, label, q, Act::None);
            (s.glow, s.detail) = (None, bytes(b.size));
            s.tip = Some(tr("File table, restore points and folders locked by Windows").into());
        }
        if !ui.p.sees(r) {
            continue;
        }
        let made = matches!(b.part, Part::Free | Part::Other);
        ui.p.fill(r, q, if made { c.card } else { ink(b, leaf, c.dark, base) });
        if !leaf {
            let mut h = rect(r.x + 6.0, r.y, r.w - 12.0, HEAD);
            if h.w > 110.0 {
                ui.right(&bytes(b.size), h.cut_right(58.0), 10.5, 400, bright.alpha(0.68));
            }
            ui.text(label, h, 11.0, 600, bright);
        } else if named {
            let ink = if made { c.dim } else { bright };
            let two = r.h > MEASURED;
            let t = r.center(r.w - 10.0, if two { 30.0 } else { 15.0 });
            ui.center(label, rect(t.x, t.y, t.w, 15.0), 11.0, 600, ink);
            if two {
                ui.center(&bytes(b.size), rect(t.x, t.y + 15.0, t.w, 15.0), 10.5, 400, ink.alpha(ink.a * 0.75));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_bin_and_names_are_told_apart() {
        assert!(is_bin(r"C:\$Recycle.Bin") && !in_bin(r"C:\$Recycle.Bin"));
        assert!(in_bin(r"D:\$RECYCLE.BIN\S-1-5") && !is_bin(r"D:\$RECYCLE.BIN\S-1-5"));
        assert!(!is_bin("C:\\") && !in_bin(r"C:\żółw"));
        assert_eq!([name(r"C:\Games\Old game\"), name("C:\\")], ["Old game", "C:"]);
    }
}
