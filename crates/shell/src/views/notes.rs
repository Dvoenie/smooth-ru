use super::tools::{EMPTY, FIELD};
use super::widgets::title;
use crate::state::*;
use crate::tools::Naming;
use crate::ui::*;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::tr;
use smooth_core::notes::{laid_out, Note, Shelf};
use smooth_core::{rect, Rect};

pub const SIZE: (f32, f32) = (420.0, 480.0);
const TEXT: f32 = 14.0;
const EDGE: f32 = 14.0;
const CHIP: f32 = 30.0;
const GAP: f32 = 6.0;
const ROW: f32 = 58.0;
const SPARE: f32 = 40.0;
const LONGEST: f32 = 180.0;

fn field(f: ToolField) -> Field {
    Field::Tool(f)
}
fn open(st: &State) -> Option<&Note> {
    st.tools.note.and_then(|id| st.tools.notes.get(id))
}
fn found(st: &State) -> Vec<&Note> {
    st.tools.notes.found(&st.tools.shelf, st.tool_draft(ToolField::Find))
}

struct Chip {
    r: Rect,
    label: String,
    on: bool,
    act: ToolAct,
}
fn chips(ui: &Ui, w: f32) -> (Vec<Chip>, f32) {
    let t = &ui.st.tools;
    let mut all = vec![(tr("All").to_string(), Some(Shelf::All))];
    all.extend(t.notes.books.iter().map(|b| (b.clone(), Some(Shelf::Book(b.clone())))));
    if t.notes.any_deleted() {
        all.push((tr("Deleted").into(), Some(Shelf::Deleted)));
    }
    all.push((String::new(), None));
    let (mut x, mut y, mut v) = (0.0, 0.0, vec![]);
    for (label, shelf) in all {
        let wide = if shelf.is_some() { (ui.p.measure(&label, 12.5, 600) + 24.0).min(LONGEST) } else { CHIP };
        if x + wide > w {
            (x, y) = (0.0, y + CHIP + GAP);
        }
        let on = shelf.as_ref() == Some(&t.shelf);
        v.push(Chip { r: rect(x, y, wide, CHIP), label, on, act: shelf.map_or(ToolAct::BookNew, ToolAct::Shelf) });
        x += wide + GAP;
    }
    (v, y + CHIP + 8.0)
}
fn height(ui: &Ui, text: &str, w: f32) -> f32 {
    ui.p.height(&format!("{} ", laid_out(text)), TEXT, 400, w) + EDGE * 2.0 + SPARE
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    if let Some(n) = open(st) {
        return note(ui, a, n);
    }
    let mut top = rect(a.x, a.y - 4.0, a.w, 32.0);
    let mut key = |ui: &mut Ui, glyph, name: &str, act| ui.icon_button(top.cut_right(34.0).center(30.0, 30.0), glyph, name, Act::Tool(act)).tip = Some(name.into());
    key(ui, g::ADD, tr("New note"), ToolAct::NoteNew);
    if matches!(st.tools.shelf, Shelf::Book(_)) {
        key(ui, g::DELETE, tr("Delete notebook"), ToolAct::BookDelete);
        key(ui, g::EDIT, tr("Rename"), ToolAct::BookRename);
    }
    title(ui, &mut a, tr("Notes"), "");
    let r = a.cut_top(FIELD);
    match st.tools.naming {
        Some(n) => ui.field(r, field(ToolField::Book), tr("Name of the notebook"), Some(if n == Naming::New { g::ADD } else { g::EDIT }), 13.0),
        None => ui.field(r, field(ToolField::Find), tr("Search"), Some(g::SEARCH), 13.0),
    }
    a.cut_top(10.0);
    let (_, y) = chips(ui, a.w);
    let n = found(st).len();
    ui.out.body = Some((a, y + if n > 0 { n as f32 * ROW } else { EMPTY }));
}
fn note(ui: &mut Ui, mut a: Rect, n: &Note) {
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(30.0);
    ui.icon_button(top.cut_left(34.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Tool(ToolAct::NoteBack));
    let mut key = |glyph, name: &str, act| ui.icon_button(top.cut_right(34.0).center(30.0, 30.0), glyph, name, Act::Tool(act)).tip = Some(name.into());
    key(g::DELETE, tr("Delete"), ToolAct::NoteDelete(n.id));
    key(g::TODO, tr("Checklist"), ToolAct::NoteList);
    if !st.tools.notes.books.is_empty() {
        let name = if n.book.is_empty() { tr("No notebook") } else { &n.book };
        let w = (ui.p.measure(name, 13.0, 600) + 46.0).min(top.w);
        ui.button(top.cut_left(w), Some(g::FOLDER), name, Kind::Quiet, Act::Tool(ToolAct::NoteBook)).tip = Some(tr("Move to the next notebook").into());
    }
    a.cut_top(8.0);
    let mut foot = a.cut_bottom(FIELD);
    a.cut_bottom(10.0);
    match n.remind {
        Some(at) => {
            ui.plate(foot, 14.0, c.well);
            let coming = at > st.now;
            ui.icon_button(foot.cut_right(40.0).center(28.0, 28.0), g::CLOSE, tr("No reminder"), Act::Tool(ToolAct::NoteForget));
            foot.cut_left(14.0);
            ui.p.icon(g::BELL, foot.cut_left(18.0), 15.0, if coming { c.accent } else { c.dim });
            foot.cut_left(8.0);
            ui.text(&when(st, at), foot, 13.0, 600, if coming { c.text } else { c.dim });
        }
        None => ui.field(foot, field(ToolField::Remind), tr("Remind me: tomorrow 9:00"), Some(g::BELL), 13.0),
    }
    ui.card(a);
    let shown = st.drafts.get(&field(ToolField::Note)).map_or(String::new(), |t| t.display_text());
    ui.out.body = Some((a, height(ui, &shown, a.w - EDGE * 2.0).max(a.h)));
}
fn when(st: &State, at: i64) -> String {
    format!("{}, {}", smooth_core::i18n::long_date(Date::of(at)), st.clock(minutes(at)))
}

pub fn body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if open(st).is_some() {
        return ui.edit_lines(a.inset(EDGE, EDGE), field(ToolField::Note), tr("Write something"), TEXT);
    }
    let (all, y) = chips(ui, a.w);
    for x in all {
        if x.label.is_empty() {
            ui.icon_button(x.r, g::ADD, tr("New notebook"), Act::Tool(x.act)).tip = Some(tr("New notebook").into());
            continue;
        }
        ui.plate(x.r, CHIP / 2.0, if x.on { c.accent } else { c.track });
        ui.center(&x.label, x.r.inset(10.0, 0.0), 12.5, if x.on { 600 } else { 400 }, if x.on { c.on_accent } else { c.text });
        ui.spot(x.r, &x.label, CHIP / 2.0, Act::Tool(x.act)).role = Role::Radio(x.on);
    }
    a.cut_top(y);
    let list = found(st);
    if list.is_empty() {
        return ui.empty(a, g::NOTE, if st.tool_draft(ToolField::Find).trim().is_empty() { tr("No notes") } else { tr("Nothing found") });
    }
    for n in list {
        let r = a.cut_top(ROW).inset(0.0, 3.0);
        ui.card(r);
        let mut q = r.inset(14.0, 0.0);
        let title = if n.title().is_empty() { tr("New note") } else { n.title() };
        if let Some(at) = n.deleted {
            let days = smooth_core::notes::KEPT_DAYS - (st.now - at) / smooth_core::date::DAY;
            ui.spot(r, &format!("{}: {title}", tr("Restore")), 16.0, Act::Tool(ToolAct::NoteRestore(n.id))).tip = Some(tr("Restore").into());
            let left = smooth_core::i18n::plural(days.max(0) as u64, "day", "days");
            ui.right(&left, q.cut_right(70.0), 11.5, 400, c.dim);
        } else {
            ui.spot(r, title, 16.0, Act::Tool(ToolAct::NoteOpen(n.id)));
            let edited = Date::of(n.edited);
            let time = if edited == Date::of(st.now) { st.clock(minutes(n.edited)) } else { st.day_text(edited) };
            let side = q.cut_right(70.0);
            ui.right(&time, rect(side.x, side.cy() - 18.0, side.w, 18.0), 11.5, 400, c.dim);
            if n.remind.is_some_and(|at| at > st.now) {
                ui.p.icon(g::BELL, rect(side.right() - 16.0, side.cy() + 2.0, 16.0, 14.0), 12.0, c.accent);
            }
        }
        let boxes = n.boxes().map(|(done, all)| format!("{done}/{all}  ")).unwrap_or_default();
        let second = format!("{boxes}{}", n.second());
        if second.is_empty() {
            ui.text(title, q, 13.0, 600, c.text);
        } else {
            ui.text(title, rect(q.x, q.cy() - 18.0, q.w, 18.0), 13.0, 600, c.text);
            ui.text(&second, rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
        }
    }
}
