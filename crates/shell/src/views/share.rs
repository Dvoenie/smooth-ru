use super::alarms::Call;
use super::bar::{part, percent};
use super::note::{icon, opens};
use super::tools::{EMPTY, FIELD, HEAD, PAD};
use super::widgets::title;
use crate::share::{Do, ShareField, Stage};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};
use smooth_platform::share::{self, Device, Load, Offer};

const W: f32 = 380.0;
const H: f32 = 540.0;
const ROW: f32 = 70.0;
const LINE: f32 = 34.0;
const MORE: f32 = LINE + 8.0;
const NOBODY: f32 = 144.0;
const HINT: f32 = 82.0;
const LABEL: f32 = 28.0;
const LATE: f32 = 46.0;
const GAP: f32 = 6.0;

pub fn glyph(k: &share::Kind) -> char {
    match k {
        share::Kind::Phone => g::PHONE,
        share::Kind::Computer => g::SCREEN,
        share::Kind::Web => g::GLOBE,
        share::Kind::Server => g::DEVICE,
    }
}
fn files(n: usize) -> String {
    plural(n as u64, "file", "files")
}
pub fn wants(o: &Offer) -> String {
    if o.text.is_some() {
        return tr("Wants to send text").into();
    }
    let size = o.files.iter().fold(0u64, |sum, f| sum.saturating_add(f.1));
    format!("{}, {}", tr("Wants to send {}").replace("{}", &files(o.files.len())), bytes(size))
}
pub fn call(st: &State) -> Option<Call> {
    let o = st.share.ask()?;
    let answer = |label: &str, yes| (label.to_string(), Act::Share(Do::Answer(o.id, yes)));
    Some(Call { title: o.from.name.clone(), sub: wants(o), widest: wants(o), buttons: [answer(tr("Decline"), false), answer(tr("Accept"), true)] })
}

fn trouble(st: &State) -> Option<&'static str> {
    if !st.cfg.share.on {
        Some(tr("Off"))
    } else {
        st.share.failed.then(|| tr("Not connected"))
    }
}
fn asks_pin(st: &State, d: &Device) -> bool {
    st.share.pin.as_ref().is_some_and(|p| p.0 == d.id)
}
fn can_be_trusted(st: &State, d: &Device) -> bool {
    st.share.proven.contains(&d.id) || st.cfg.share.trusts(&d.id)
}
fn is_open(st: &State, d: &Device) -> bool {
    st.share.open.as_ref() == Some(&d.id)
}
fn more(st: &State, d: &Device, s: Stage) -> f32 {
    match s {
        Stage::Asks(_) => MORE,
        Stage::Rests if is_open(st, d) && can_be_trusted(st, d) && !asks_pin(st, d) => 2.0 * MORE,
        Stage::Rests if is_open(st, d) => MORE,
        _ => 0.0,
    }
}
fn rows_height(st: &State) -> f32 {
    let rows = st.share.rows();
    let near = if rows.is_empty() { NOBODY } else { rows.into_iter().map(|(d, s)| ROW + more(st, d, s)).sum() };
    let late = st.share.lately.len() as f32 * LATE;
    near + if late > 0.0 { LABEL + late } else { 0.0 }
}
pub fn size(st: &State) -> (f32, f32) {
    let rows = if trouble(st).is_some() { EMPTY + FIELD } else { rows_height(st) };
    (W, (PAD * 2.0 + HEAD + rows).min(H))
}

pub fn draw(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    let held = st.share.held.as_ref().map(|load| match load {
        Load::Files(f) => files(f.len()),
        Load::Text(_) => crate::share::title(load),
    });
    let mut top = a;
    if held.is_some() {
        ui.icon_button(rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0), g::CLOSE, tr("Cancel"), Act::Share(Do::LetGo));
        top.w -= 34.0;
    }
    title(ui, &mut top, &held.map_or_else(|| tr("Send files").to_string(), |h| tr("{}, choose a device").replace("{}", &h)), "");
    let mut a = rect(a.x, top.y, a.w, top.h);
    if let Some(what) = trouble(st) {
        let foot = a.cut_bottom(FIELD);
        ui.empty(a, g::SEND, what);
        ui.button(foot.center(180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Phone)));
        return;
    }
    ui.out.body = Some((a, rows_height(st)));
}

pub fn body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let rows = st.share.rows();
    if rows.is_empty() {
        let q = a.cut_top(NOBODY);
        ui.empty(rect(q.x, q.y, q.w, 100.0), g::SEND, tr("Looking for devices…"));
        let style = TextStyle { size: 12.0, weight: 400, align: Align::Center, color: c.dim, wrap: true };
        ui.p.text(tr("The other device needs Smooth or the free app LocalSend, in the same network"), rect(q.x + 12.0, q.y + HINT, q.w - 24.0, q.h - HINT), style);
    }
    for (d, s) in rows {
        let r = a.cut_top(ROW + more(st, d, s)).inset(0.0, 3.0);
        row(ui, r, d, s);
    }
    if st.share.lately.is_empty() {
        return;
    }
    ui.text(tr("Arrived"), a.cut_top(LABEL).inset(4.0, 0.0), 12.5, 600, c.dim);
    for x in &st.share.lately {
        let all = a.cut_top(LATE).inset(0.0, 3.0);
        ui.card(all);
        ui.spot(all, &x.name, 16.0, opens(&x.opens)).detail = x.from.clone();
        let mut r = rect(all.x + 12.0, all.y, all.w - 18.0, all.h);
        ui.icon_button(r.cut_right(30.0).center(30.0, 30.0), g::FOLDER, tr("Show in folder"), Act::Reveal(x.shows.clone())).detail = x.name.clone();
        ui.picture(&icon(&x.opens), r.cut_left(24.0).center(22.0, 22.0));
        r.cut_left(10.0);
        r.cut_right(8.0);
        let w = (ui.p.measure(&x.from, 11.5, 400).ceil() + 2.0).min(r.w * 0.4);
        ui.right(&x.from, r.cut_right(w), 11.5, 400, c.dim);
        r.cut_right(8.0);
        ui.text(&x.name, r, 12.5, 600, c.text);
    }
}

fn row(ui: &mut Ui, all: Rect, d: &Device, s: Stage) {
    let (st, c) = (ui.st, ui.c);
    ui.card(all);
    let mut r = rect(all.x + 14.0, all.y, all.w - 24.0, ROW - 6.0);
    ui.p.icon(glyph(&d.kind), r.cut_left(20.0), 17.0, c.dim);
    r.cut_left(12.0);
    let waits = tr("Waiting for an answer");
    let sub = match s {
        Stage::Asks(o) => wants(o),
        Stage::Moves(m) if m.out && m.done == 0 => waits.into(),
        Stage::Moves(m) => match st.share.sent.get(&d.id) {
            Some((load @ Load::Text(_), _)) if m.out => crate::share::title(load),
            _ => m.name.clone(),
        },
        Stage::Rests if st.share.sent.contains_key(&d.id) => waits.into(),
        Stage::Rests => d.model.clone(),
    };
    match s {
        Stage::Moves(m) => {
            let done = part(m.done, m.all);
            ui.icon_button(r.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("Cancel"), Act::Share(Do::Cancel(m.id))).detail = format!("{}, {sub}", d.name);
            ui.right(&percent(done), r.cut_right(44.0).inset(4.0, 0.0), 12.5, 400, c.dim);
            ui.meter(rect(r.x, r.bottom() - 12.0, r.w, 3.0), done, c.accent);
        }
        Stage::Rests => {
            let spot = ui.spot(all, &d.name, 16.0, Act::Share(Do::Open(d.id.clone())));
            (spot.detail, spot.role) = (sub.clone(), Role::Toggle(is_open(st, d)));
        }
        Stage::Asks(_) => {}
    }
    if sub.is_empty() {
        ui.text(&d.name, r, 13.0, 600, c.text);
    } else {
        ui.text(&d.name, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, c.text);
        ui.text(&sub, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
    }
    let mut under = rect(all.x + 10.0, all.y + ROW - 6.0, all.w - 20.0, LINE);
    match s {
        Stage::Asks(o) => buttons(ui, under, d, [(tr("Decline"), Kind::Normal, Do::Answer(o.id, false)), (tr("Accept"), Kind::Primary, Do::Answer(o.id, true))]),
        Stage::Rests if is_open(st, d) && asks_pin(st, d) => {
            let pin = Field::Share(ShareField::Pin);
            let w = ui.p.measure(tr("Send"), 13.0, 600).ceil() + 32.0;
            ui.button(under.cut_right(w), None, tr("Send"), Kind::Primary, Act::Submit(pin)).detail = d.name.clone();
            under.cut_right(GAP);
            ui.field(under, pin, tr("PIN from the other device"), Some(g::KEY), 13.0);
        }
        Stage::Rests if is_open(st, d) => {
            let id = || d.id.clone();
            buttons(ui, under, d, [(tr("Files"), Kind::Normal, Do::Files(id())), (tr("Folder"), Kind::Normal, Do::Folder(id())), (tr("Copied text"), Kind::Normal, Do::Clip(id()))]);
            if can_be_trusted(st, d) {
                let on = st.cfg.share.trusts(&d.id);
                let label = if on { tr("Do not trust") } else { tr("Trust") };
                let spot = ui.button(rect(under.x, under.y + MORE, under.w, LINE), None, label, Kind::Quiet, Act::Share(Do::Trust(id(), !on)));
                (spot.detail, spot.tip) = (d.name.clone(), Some(tr("Its files arrive without a question").into()));
            }
        }
        _ => {}
    }
}
fn buttons<const N: usize>(ui: &mut Ui, mut r: Rect, d: &Device, all: [(&str, Kind, Do); N]) {
    let wide = all.each_ref().map(|b| ui.p.measure(b.0, 13.0, 600).ceil() + 18.0);
    let room = r.w - GAP * (N - 1) as f32;
    let (even, spare) = (room / N as f32, (room - wide.iter().sum::<f32>()) / N as f32);
    let fits = wide.iter().all(|w| *w <= even);
    for ((label, kind, what), w) in all.into_iter().zip(wide) {
        ui.button(r.cut_left(if fits { even } else { w + spare }), None, label, kind, Act::Share(what)).detail = d.name.clone();
        r.cut_left(GAP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::Arrived;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_platform::share::Move;

    fn device(id: &str) -> Device {
        Device { id: id.into(), name: format!("Device {id}"), model: "Laptop".into(), kind: share::Kind::Computer }
    }
    fn offer(id: u64, from: &str) -> Offer {
        Offer { id, from: device(from), proven: false, files: vec![("a.jpg".into(), 3 << 20), ("b.jpg".into(), 1 << 20)], text: None }
    }
    fn shown() -> State {
        let mut st = state();
        st.cfg.share.on = true;
        st.share.near = vec![device("a"), device("b")];
        st
    }
    fn acts(st: &State) -> Vec<Do> {
        let out = Easel::new().draw(st, screen(1080.0), (W - 2.0 * PAD, rows_height(st)), |ui| {
            let a = ui.p.area();
            body(ui, a)
        });
        out.spots.into_iter().filter_map(|s| if let Act::Share(what) = s.act { Some(what) } else { None }).collect()
    }

    #[test]
    fn the_panel_keeps_its_size_while_something_moves() {
        let mut st = shown();
        let rests = size(&st);
        st.share.moves = vec![Move { id: 1, out: true, with: device("a"), name: "a.jpg".into(), file: 0, files: 1, done: 5, all: 10 }];
        assert_eq!(size(&st), rests);
        assert_eq!(acts(&st), [Do::Cancel(1), Do::Open("b".into())]);
        st.share.moves[0].with = device("c");
        assert_eq!(size(&st).1, rests.1 + ROW, "a device that is not near gets a row");
    }
    #[test]
    fn the_island_keeps_its_size_while_something_moves() {
        use smooth_core::config::{Edge, Island};
        let sh = smooth_compose::Gfx::fonts().unwrap();
        for edge in [Edge::Bottom, Edge::Left] {
            let mut st = shown();
            st.cfg.bar.edge = edge;
            let wide = |st: &State| super::super::bar::size(st, &sh, screen(1080.0), Island::Share);
            let rests = wide(&st);
            st.share.moves = vec![Move { id: 1, out: false, with: device("a"), name: "a.jpg".into(), file: 1, files: 1, done: 0, all: 0 }];
            assert_eq!(wide(&st), rests, "{edge:?}");
        }
    }
    #[test]
    fn a_row_opens_with_what_can_be_sent() {
        let mut st = shown();
        let (id, rests) = (|| "a".to_string(), size(&st).1);
        st.share.open = Some(id());
        assert_eq!(size(&st).1, rests + MORE);
        let sends = [Do::Open(id()), Do::Files(id()), Do::Folder(id()), Do::Clip(id())];
        assert_eq!(acts(&st)[..4], sends);
        assert!(!acts(&st).contains(&Do::Trust(id(), true)), "nothing proves who it is");
        st.share.proven.insert(id());
        assert_eq!(size(&st).1, rests + 2.0 * MORE);
        assert!(acts(&st).contains(&Do::Trust(id(), true)));
        st.share.pin = Some((id(), Load::Text("x".into())));
        assert_eq!((size(&st).1, acts(&st).len()), (rests + MORE, 2), "only the PIN is asked for");
    }
    #[test]
    fn the_question_stands_in_the_pill_and_in_the_panel() {
        let mut st = shown();
        st.share.asks = vec![(offer(7, "a"), false)];
        assert!(call(&st).is_none() && !st.urgent(), "do not disturb");
        assert_eq!(acts(&st), [Do::Answer(7, false), Do::Answer(7, true), Do::Open("b".into())]);
        st.share.asks[0].1 = true;
        let c = call(&st).unwrap();
        assert_eq!((c.title.as_str(), c.sub.as_str()), ("Device a", "Wants to send 2 files, 4 MB"));
        assert!(st.urgent() && matches!(c.buttons, [(_, Act::Share(Do::Answer(7, false))), (_, Act::Share(Do::Answer(7, true)))]));
        st.share.asks[0].0.text = Some("hello".into());
        assert_eq!(call(&st).unwrap().sub, "Wants to send text");
    }
    #[test]
    fn a_full_panel_stays_on_the_screen() {
        let mut st = shown();
        st.share.near = (0..20).map(|i| device(&i.to_string())).collect();
        st.share.lately = vec![Arrived { name: "a.jpg".into(), from: "Device a".into(), opens: "C:\\a.jpg".into(), shows: "C:\\a.jpg".into() }];
        assert_eq!(size(&st), (W, H));
        st.cfg.share.on = false;
        assert_eq!(size(&st).1, PAD * 2.0 + HEAD + EMPTY + FIELD);
    }
}
