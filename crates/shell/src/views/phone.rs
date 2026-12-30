use super::alarms::Call;
use crate::phone::Do;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::Rect;

const BUTTONS: f32 = 38.0;
const REPLY: f32 = 42.0;
const INDENT: f32 = 52.0;
const GAP: f32 = 6.0;

pub fn tools(st: &State, id: u32) -> f32 {
    let open = st.phone.told(id).filter(|_| st.phone.open == Some(id));
    open.map_or(0.0, |t| if t.note.actions.is_empty() { 0.0 } else { BUTTONS } + if t.note.reply.is_some() { REPLY } else { 0.0 })
}

pub fn draw_tools(ui: &mut Ui, r: Rect, id: u32) {
    let st = ui.st;
    let Some(t) = st.phone.told(id).filter(|_| r.h > 0.0) else { return };
    let mut a = r;
    a.cut_left(INDENT);
    a.cut_right(GAP);
    if !t.note.actions.is_empty() {
        let mut row = a.cut_top(BUTTONS);
        let most = (row.w + GAP) / t.note.actions.len() as f32 - GAP;
        for action in &t.note.actions {
            let w = (ui.p.measure(action, 13.0, 600).ceil() + 28.0).min(most);
            ui.button(row.cut_left(w).center(w, 30.0), None, action, Kind::Normal, Act::Phone(Do::Press(id, action.clone())));
            row.cut_left(GAP);
        }
    }
    if t.note.reply.is_some() {
        ui.field(a.cut_top(REPLY).center(a.w, 34.0), Field::Reply(id), tr("Reply"), None, 13.0);
    }
}

pub fn call(st: &State) -> Option<Call> {
    let (_, who) = st.phone.call.as_ref()?;
    let title = if who.is_empty() { tr("Unknown number").to_string() } else { who.clone() };
    let sub = tr("Calls on the phone");
    Some(Call { title, sub: sub.into(), widest: sub.into(), buttons: [(tr("Hide").into(), Act::Phone(Do::Hide)), (tr("Silence").into(), Act::Phone(Do::Hush))] })
}
