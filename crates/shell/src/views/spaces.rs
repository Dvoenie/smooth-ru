use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Badge;
use smooth_core::i18n::tr;
use smooth_core::Rect;

const PAD: f32 = 18.0;
const W: f32 = 320.0;
const HEAD: f32 = 30.0;
const ROW: f32 = 48.0;
const NONE: f32 = 116.0;
const FOOT: f32 = 36.0;

pub fn badge(b: Badge) -> char {
    match b {
        Badge::Apps => g::APPS,
        Badge::Work => g::CALENDAR,
        Badge::Code => g::CODE,
        Badge::Web => g::GLOBE,
        Badge::Write => g::EDIT,
        Badge::Music => g::HEADPHONES,
        Badge::Play => g::GAMEPAD,
        Badge::Home => g::HOME,
    }
}
pub fn badge_name(b: Badge) -> &'static str {
    match b {
        Badge::Apps => tr("Apps"),
        Badge::Work => tr("Calendar"),
        Badge::Code => tr("Code"),
        Badge::Web => tr("Web"),
        Badge::Write => tr("Writing"),
        Badge::Music => tr("Music"),
        Badge::Play => tr("Game"),
        Badge::Home => tr("Home"),
    }
}
pub fn shortcut(key: u8) -> String {
    if key == 0 {
        String::new()
    } else {
        format!("Alt + {key}")
    }
}

fn total(st: &State) -> f32 {
    match st.cfg.spaces.list.len() {
        0 => NONE,
        n => n as f32 * ROW,
    }
}
pub fn size(st: &State, max: f32) -> (f32, f32) {
    (W, (PAD * 2.0 + HEAD + total(st) + 10.0 + FOOT).min(max))
}
pub fn draw(ui: &mut Ui, mut a: Rect) {
    title(ui, &mut a, tr("Spaces"), "");
    let foot = a.cut_bottom(FOOT);
    a.cut_bottom(10.0);
    ui.button(foot, None, tr("Save what is open now"), Kind::Normal, Act::SpaceSave(None));
    if ui.st.cfg.spaces.list.is_empty() {
        ui.empty(a, g::WINDOW, tr("No spaces yet"));
    } else if total(ui.st) <= a.h + 0.5 {
        rows(ui, a);
    } else {
        ui.out.body = Some((a, total(ui.st)));
    }
}
pub fn rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for (i, s) in st.cfg.spaces.list.iter().enumerate() {
        let r = a.cut_top(ROW).inset(0.0, 3.0);
        ui.card(r);
        ui.spot(r, &s.name, 14.0, Act::Space(i));
        let mut q = r.inset(14.0, 0.0);
        ui.p.icon(badge(s.icon), q.cut_left(20.0), 16.0, c.accent);
        q.cut_left(12.0);
        let key = shortcut(s.key);
        let w = ui.p.measure(&key, 11.5, 400) + 4.0;
        ui.right(&key, q.cut_right(w), 11.5, 400, c.faint);
        ui.text(&s.name, q, 13.5, 600, c.text);
    }
}
