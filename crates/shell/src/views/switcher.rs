use crate::state::*;
use crate::ui::*;
use smooth_core::fan;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const FILTER: f32 = 40.0;
const FOOT: f32 = 66.0;
const WIDEST: f32 = 600.0;
const NARROWEST: f32 = 380.0;
const DOTS: usize = 24;
const DOT: f32 = 6.0;
const DOT_STEP: f32 = 14.0;

fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        let empty = (cols * rows - n) as f32 / cols as f32;
        (wide / 2.6).ln().abs() + 0.75 * empty
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols);
    (cols, w, w / 1.6 + HEAD)
}

fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

fn fanned(n: usize, ctx: Ctx) -> ((f32, f32), usize) {
    let sides = fan::SIDE.min(n.saturating_sub(1));
    let (wide, tall) = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD - FOOT - FILTER);
    let w = (wide / (2.0 * fan::edge(sides).0)).min(tall * 1.6).min(WIDEST).floor();
    ((w, (w / 1.6).floor()), sides)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.room();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { FILTER };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    if st.in_cards() {
        let ((w, h), sides) = fanned(n, ctx);
        return ((w * 2.0 * fan::edge(sides).0 + 2.0 * PAD).max(NARROWEST), h + FOOT + 2.0 * PAD + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, if st.draft(Field::Filter).is_empty() { tr("No windows") } else { tr("Nothing found") });
    }
    if st.in_cards() {
        return cards(ui, a);
    }
    let (cols, w, h) = grid(st.switch.room(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    let mut close = None;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.room(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = st.cfg.switcher.by_click.then_some(16.0);
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if st.pointed == Some(*hwnd) {
            close = Some((t.cut_right(24.0).center(24.0, 24.0), format!("{} {}", tr("Close"), win.title), *hwnd));
        } else if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.plate(shot, 11.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    if let Some((r, label, hwnd)) = close {
        ui.icon_button(r, g::CLOSE, &label, Act::CloseWindow(hwnd));
    }
}

fn cards(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let ((w, h), _) = fanned(st.switch.room(), ui.ctx);
    let centre = (a.cx(), a.y + h / 2.0);
    let (mut cards, aimed) = (vec![], st.aimed());
    let slid = st.slide.map_or(0.0, |s| s.value(std::time::Instant::now()));
    let (first, last) = (slid.min(0.0).floor() as isize, slid.max(0.0).ceil() as isize);
    let more = fan::SIDE as isize + (st.swing.held || st.slide.is_some()) as isize;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let away = i as isize - st.selected as isize;
        let n = away.unsigned_abs();
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd).filter(|_| (first - more..=last + more).contains(&away)) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        cards.push((*hwnd, away, st.app_icon(&id).map_or_else(|| Drawn::Letter(st.app_name(&id)), |b| Drawn::Icon(b, 1.0))));
        if n > fan::SIDE {
            continue;
        }
        let (outer, near) = fan::edge(n);
        let inner = if n == 0 { -outer } else { fan::edge(n - 1).0 };
        let (from, to) = if away < 0 { (-outer, -inner) } else { (inner, outer) };
        let s = ui.spot(rect(centre.0 + from * w, centre.1 - h * near / 2.0, (to - from) * w, h * near), &win.title, 14.0, Act::Window(*hwnd));
        s.role = Role::Radio(n == 0);
        s.glow = None;
        if aimed == Some(*hwnd) {
            let text = ui.p.measure(&win.title, 14.0, 600).min(a.w - 40.0);
            let mut t = rect(a.x, a.y + h + 12.0, a.w, 24.0).center(text + 28.0, 24.0);
            ui.picture(&IconRef::App(id), t.cut_left(20.0).center(20.0, 20.0));
            t.cut_left(8.0);
            ui.text(&win.title, t, 14.0, 600, c.text);
        }
    }
    ui.out.fan = Some(Fan { card: (w, h), centre, cards, up: st.pointed, aimed, swing: st.swing, slide: st.slide });
    let foot = rect(a.x, a.y + h + 44.0, a.w, 18.0);
    let (n, room) = (st.switch.len(), st.switch.room());
    if room > DOTS {
        return ui.center(&format!("{} / {n}", st.selected + 1), foot, 12.0, 400, c.dim);
    }
    let left = foot.cx() - (room - 1) as f32 * DOT_STEP / 2.0;
    for i in 0..n {
        ui.p.circle(left + i as f32 * DOT_STEP, foot.cy(), DOT / 2.0, if i == st.selected { c.accent } else { c.track });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::places::Places;
    fn drawn(st: &mut State, windows: &[(isize, &str, bool)]) -> Vec<isize> {
        out(st, windows).thumbs.iter().map(|t| t.0).collect()
    }
    fn out(st: &mut State, windows: &[(isize, &str, bool)]) -> Out {
        for &(hwnd, id, minimized) in windows {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.owner.insert(hwnd, id.into());
        }
        st.switch = Places::of(windows.iter().map(|w| w.0).collect());
        let ctx = screen(1080.0);
        Easel::new().draw(st, ctx, size(st, ctx), draw)
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        assert_eq!(drawn(&mut state(), &[(1, "", false), (2, "", true)]), [1, 2]);
    }
    #[test]
    fn the_window_under_the_pointer_can_be_closed() {
        let mut st = state();
        st.pointed = Some(1);
        let is = out(&mut st, &[(1, "", false), (2, "", false)]).spots.into_iter().map(|s| s.act).collect::<Vec<_>>();
        assert!(matches!(is[..], [Act::Window(1), Act::Window(2), Act::CloseWindow(1)]), "the windows keep their places");
    }
    #[test]
    fn a_chosen_icon_is_shown_here_too() {
        let mut st = state();
        st.cfg.bar.icons.insert("a".into(), r"C:\a.png".into());
        drawn(&mut st, &[(1, "a", false), (2, "b", false)]);
        let mut asked: Vec<String> = st.wanted.borrow_mut().drain().collect();
        asked.sort();
        assert_eq!(asked, [r"C:\a.png", "a", "b"], "its own one as well, until the chosen one is there");
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h, flat: true };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn nine_windows_use_two_centered_rows_on_landscape_screens() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h, flat: true };
            assert_eq!(grid(8, ctx).0, 4);
            let (cols, tw, th) = grid(9, ctx);
            assert_eq!(cols, 5);
            assert_eq!(cell(5, 9, cols), (0.5, 1.0));
            assert_eq!(cell(8, 9, cols), (3.5, 1.0));
            assert!(cols as f32 * tw + 2.0 * PAD <= w * 0.86 + 0.01);
            assert!(2.0 * th + 2.0 * PAD <= h * 0.74 + 0.01);
            assert_eq!(grid(10, ctx).0, 5);
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, flat: true };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 5));
    }
}
