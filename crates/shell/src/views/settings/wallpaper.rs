use super::*;
use smooth_compose::live;

const COLUMNS: usize = 3;
const GAP: f32 = 12.0;
const NAME: f32 = 26.0;
const ROUND: f32 = 12.0;

fn tile(l: &mut List, r: Rect, m: Option<&'static live::Motif>) {
    let (st, c) = (l.ui.st, l.ui.c);
    let (key, name) = m.map_or(("", tr("None")), |m| (m.key, m.name));
    let on = st.cfg.live.picture == key;
    let shown = rect(r.x, r.y, r.w, r.h - NAME);
    let look = if st.pal.dark { "dark" } else { "light" };
    match m.and_then(|_| st.icon(&format!("live:{key}:{look}"))) {
        Some(b) => l.ui.p.image(&b, shown, ROUND, 1.0),
        None => l.ui.plate(shown, ROUND, c.card),
    }
    if m.is_none() {
        l.ui.p.icon(g::PICTURE, shown, 22.0, c.dim);
    }
    if on {
        l.ui.p.stroke(shown.inset(1.0, 1.0), ROUND - 1.0, 2.5, c.accent);
    }
    let foot = rect(r.x + 3.0, shown.bottom() + 5.0, r.w - 6.0, NAME - 7.0);
    l.ui.text(name, foot, 12.5, if on { 600 } else { 400 }, c.text);
    l.ui.spot(shown, name, ROUND, Act::Set(Rc::new(move |c: &mut Config| c.live.picture = key.into()))).role = Role::Radio(on);
}

fn grid(l: &mut List, all: &[Option<&'static live::Motif>]) {
    let high = (l.a.w - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32 * 9.0 / 16.0 + NAME;
    for row in all.chunks(COLUMNS) {
        let r = l.a.cut_top(high + GAP);
        for (m, r) in row.iter().zip(rect(r.x, r.y + 4.0, r.w, high).columns(COLUMNS, GAP)) {
            match m {
                Some(m) if l.dry => l.enter(m.name, ""),
                _ if l.dry => {}
                m => tile(l, r, *m),
            }
        }
    }
}

pub(super) fn page(l: &mut List) {
    let live = &l.ui.st.cfg.live;
    l.note(tr("Smooth draws these itself, in front of your own picture. None brings yours back."));
    l.section(tr("Static"));
    grid(l, &std::iter::once(None).chain(live::STILLS.iter().map(Some)).collect::<Vec<_>>());
    l.section(tr("Live"));
    grid(l, &live::ALL.iter().map(Some).collect::<Vec<_>>());
    let hertz = l.ui.st.hertz;
    let shown = format!("{} Hz", live.rate_on(hertz));
    l.bar(tr("Frame rate"), tr("Less needs less power. All the way right follows the screen"), live.place(hertz), &shown, Slide::Rate);
    l.toggle(tr("React to the mouse"), tr("For all live wallpapers"), live.mouse, |c| c.live.mouse ^= true);
    l.toggle(tr("React to music"), tr("For all live wallpapers"), live.music, |c| c.live.music ^= true);
    l.toggle(tr("Move on battery"), tr("Otherwise the picture stands still until the PC is plugged in"), live.on_battery, |c| c.live.on_battery ^= true);
    l.note(tr("It rests while a game or a film fills the screen and while windows cover the desktop. When Wallpaper Engine or another program shows its own wallpaper, this one makes room."));
}
