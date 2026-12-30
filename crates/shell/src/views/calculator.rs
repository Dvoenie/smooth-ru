use super::tools::{FIELD, HEAD, PAD};
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::Rect;
use smooth_platform::util::decimal_comma;

const W: f32 = 320.0;
const RESULT: f32 = 48.0;
const KEY: f32 = 42.0;
const ROW: f32 = 34.0;
const SEEN: usize = 4;
const KEYS: [&str; 4] = ["789÷C", "456×<", "123-(", "0.%+)"];

pub fn size(st: &State) -> (f32, f32) {
    let n = st.tools.sums.len().min(SEEN) as f32;
    (W, PAD * 2.0 + HEAD + FIELD + RESULT + (KEYS.len() + 1) as f32 * KEY + if n > 0.0 { 6.0 + n * ROW } else { 0.0 })
}
fn copy(ui: &mut Ui, r: Rect, v: &str) {
    ui.icon_button(r.center(28.0, 28.0), g::COPY, tr("Copy"), Act::Copy(v.into())).tip = Some(tr("Copy").into());
}
pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Calculator"), "");
    ui.field(a.cut_top(FIELD), Field::Tool(ToolField::Sum), "0", None, 16.0);
    let mut r = a.cut_top(RESULT);
    if let Some(v) = crate::tools::sum(st.tool_draft(ToolField::Sum)) {
        copy(ui, r.cut_right(34.0), &v);
        ui.right(&v, r.inset(6.0, 0.0), 24.0, 600, c.text);
    }
    for row in KEYS {
        for (k, r) in row.chars().zip(a.cut_top(KEY).columns(row.chars().count(), 6.0)) {
            let r = r.inset(0.0, 3.0);
            let kind = if k.is_ascii_digit() || k == '.' { Kind::Normal } else { Kind::Quiet };
            if kind == Kind::Quiet {
                ui.plate(r, 14.0, c.well);
            }
            match k {
                'C' => ui.button(r, None, "C", kind, Act::Tool(ToolAct::KeyClear)).label = tr("Clear everything").into(),
                '<' => ui.button(r, Some(g::BACKSPACE), "", kind, Act::Tool(ToolAct::KeyBack)).label = tr("Delete").into(),
                k => {
                    let k = if k == '.' && decimal_comma() { ',' } else { k };
                    ui.button(r, None, &k.to_string(), kind, Act::Tool(ToolAct::Key(k)));
                }
            }
        }
    }
    ui.button(a.cut_top(KEY).inset(0.0, 3.0), None, "=", Kind::Primary, Act::Tool(ToolAct::KeyEquals));
    if !st.tools.sums.is_empty() {
        a.cut_top(6.0);
        ui.out.body = Some((a, st.tools.sums.len() as f32 * ROW));
    }
}
pub fn history(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for (i, (sum, v)) in st.tools.sums.iter().enumerate() {
        let mut r = a.cut_top(ROW);
        copy(ui, r.cut_right(34.0), v);
        ui.spot(r, &format!("{sum} = {v}"), 10.0, Act::Tool(ToolAct::UseSum(i)));
        let mut r = r.inset(8.0, 0.0);
        let w = ui.p.measure(v, 13.0, 600).min(r.w * 0.6) + 10.0;
        ui.right(v, r.cut_right(w), 13.0, 600, c.text);
        ui.text(sum, r, 13.0, 400, c.dim);
    }
}
