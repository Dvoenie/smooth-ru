use super::*;
use crate::views::spaces::{badge, badge_name, shortcut};
use smooth_core::config::Badge;

const ICON: f32 = 34.0;
const MOST_OPEN: usize = 8;

pub(super) fn page(l: &mut List) {
    let st = l.ui.st;
    let c = &st.cfg;
    if let Some((i, s)) = st.space.and_then(|i| Some((i, c.spaces.list.get(i)?))) {
        return edit(l, i, s);
    }
    l.note(tr("A space opens a set of apps and puts each in its place. Open one from Start, with its shortcut or from the bar."));
    for (i, s) in c.spaces.list.iter().enumerate() {
        l.pair(&s.name, &shortcut(s.key), (tr("Edit"), Act::SpaceEdit(Some(i))), (tr("Open"), Act::Space(i)));
    }
    l.button(tr("New space"), tr("From the windows that are open now"), tr("Save"), Act::SpaceSave(None));

    l.section(tr("Pick up where you left off"));
    l.pick(
        tr("Open apps again after a restart"),
        tr("In their old places. Unsaved work does not come back"),
        picks!(c.reopen.mode, reopen.mode; tr("Off") => Again::Off, tr("Ask") => Again::Ask, tr("Always") => Again::Always),
    );
    if c.reopen.mode != Again::Off {
        left_out(l, AppList::Reopen, &c.reopen.except);
    }

    l.section(tr("Tiling"));
    l.toggle(tr("Arrange with Alt + 0"), tr("The windows of the screen you are on, once"), c.tiling.key, |c| c.tiling.key ^= true);
    l.toggle(tr("Arrange by itself"), tr("When a window opens or closes. One you drag away stays there"), c.tiling.auto, |c| c.tiling.auto ^= true);
    if !c.tiling.key && !c.tiling.auto {
        return;
    }
    l.pick(tr("Layout"), "", &layouts(c.tiling.layout, |l| *l != Layout::Saved, |l| Rc::new(move |c| c.tiling.layout = l)));
    let gaps = Tiling::GAPS.map(|n| (n.to_string(), c.tiling.gap == n, Act::Set(Rc::new(move |c: &mut Config| c.tiling.gap = n))));
    l.choose(tr("Gap"), "", &gaps);
    for (i, name) in st.monitors.iter().enumerate().filter(|_| st.monitors.len() > 1) {
        let (on, name) = (!c.tiling.not_on.contains(name), name.clone());
        l.switch(
            &screen(i),
            "",
            on,
            Act::Set(Rc::new(move |c| {
                c.tiling.not_on.retain(|n| *n != name);
                if on {
                    c.tiling.not_on.push(name.clone());
                }
            })),
        );
    }
    left_out(l, AppList::Tiling, &c.tiling.except);
}

fn screen(i: usize) -> String {
    tr("Screen {}").replace("{}", &(i + 1).to_string())
}
fn layouts(now: Layout, which: fn(&Layout) -> bool, set: impl Fn(Layout) -> Change) -> Vec<Pick<'static>> {
    let name = |l| match l {
        Layout::Saved => tr("As saved"),
        Layout::Halves => tr("Halves"),
        Layout::Thirds => tr("Thirds"),
        Layout::MainAndTwo => "1 + 2",
        Layout::Quarters => tr("Quarters"),
    };
    Layout::ALL.iter().copied().filter(which).map(|l| (name(l), l == now, set(l))).collect()
}
fn left_out(l: &mut List, list: AppList, apps: &[String]) {
    for id in apps {
        let gone = id.clone();
        l.button(&l.ui.st.app_name(id), tr("Left out"), tr("Remove"), Act::Set(Rc::new(move |c| list.left_out(c).retain(|a| *a != gone))));
    }
    l.field(tr("Leave out an app"), tr("Its name, then Enter"), Field::App(list), tr("App"));
}

fn edit(l: &mut List, i: usize, s: &Space) {
    let st = l.ui.st;
    let set = move |f: Rc<dyn Fn(&mut Space)>| {
        Rc::new(move |c: &mut Config| {
            if let Some(s) = c.spaces.list.get_mut(i) {
                f(s)
            }
        }) as Change
    };
    l.section_with(&s.name, tr("Done"), Some(Act::SpaceEdit(None)));
    l.field(tr("Name"), "", Field::SpaceName, tr("Name"));
    icons(l, s.icon, &set);
    l.pick(tr("Layout"), "", &layouts(s.layout, |_| true, |l| set(Rc::new(move |s| s.layout = l))));
    let keys: Vec<_> = (0..=Spaces::KEYS).map(|k| (if k == 0 { "–".into() } else { k.to_string() }, s.key == k, Act::Set(Rc::new(move |c: &mut Config| c.spaces.give_key(i, k))))).collect();
    l.choose(tr("Shortcut"), "Alt", &keys);
    l.note(tr("While a space has a number, programs no longer get that Alt + number."));

    l.section(tr("Apps"));
    for (n, stand) in s.apps.iter().enumerate() {
        let desk = st.monitors.iter().position(|d| *d == stand.screen).unwrap_or(0);
        let mut tools = vec![];
        if st.monitors.len() > 1 {
            let next = st.monitors[(desk + 1) % st.monitors.len()].clone();
            tools.push((g::SCREEN, tr("Other screen"), set(Rc::new(move |s| s.apps.iter_mut().skip(n).take(1).for_each(|a| a.screen.clone_from(&next))))));
        }
        if n > 0 {
            tools.push((
                g::UP,
                tr("Move up"),
                set(Rc::new(move |s| {
                    if n < s.apps.len() {
                        s.apps.swap(n - 1, n)
                    }
                })),
            ));
        }
        tools.push((
            g::CLOSE,
            tr("Remove"),
            set(Rc::new(move |s| {
                if n < s.apps.len() {
                    s.apps.remove(n);
                }
            })),
        ));
        let sub = if st.monitors.len() > 1 { screen(desk) } else { String::new() };
        let name = st.app_name(&stand.app);
        if let Some(q) = l.row(&name, &sub, tools.len() as f32 * ICON) {
            let mut r = rect(q.right() - tools.len() as f32 * ICON, q.cy() - ICON / 2.0, tools.len() as f32 * ICON, ICON);
            for (glyph, label, act) in tools {
                l.ui.icon_button(r.cut_left(ICON).center(30.0, 30.0), glyph, label, Act::Set(act)).detail = name.clone();
            }
        }
    }
    l.field(tr("Add an app"), tr("Its name, then Enter"), Field::App(AppList::Space), tr("App"));
    let mut free: Vec<&String> = st.owner.values().filter(|id| !s.apps.iter().any(|a| a.app == **id)).collect();
    free.sort();
    free.dedup();
    if !free.is_empty() {
        l.section(tr("Open now"));
    }
    for id in free.into_iter().take(MOST_OPEN) {
        l.button(&st.app_name(id), "", tr("Add"), Act::SpaceAdd(id.clone()));
    }
    l.section(tr("This space"));
    l.button(tr("Save what is open now"), tr("Replaces the apps above and their places"), tr("Save"), Act::SpaceSave(Some(i)));
    l.button(tr("Delete this space"), "", tr("Delete"), Act::SpaceDelete(i));
}

fn icons(l: &mut List, now: Badge, set: &impl Fn(Rc<dyn Fn(&mut Space)>) -> Change) {
    let w = Badge::ALL.len() as f32 * ICON;
    let Some(q) = l.row(tr("Icon"), "", w) else { return };
    let mut r = rect(q.right() - w, q.cy() - ICON / 2.0, w, ICON);
    let c = l.ui.c;
    for b in Badge::ALL.iter().copied() {
        let r = r.cut_left(ICON).center(30.0, 30.0);
        if b == now {
            l.ui.p.fill(r, 10.0, c.accent);
        }
        l.ui.p.icon(badge(b), r, 15.0, if b == now { c.on_accent } else { c.dim });
        l.ui.spot(r, badge_name(b), 10.0, Act::Set(set(Rc::new(move |s| s.icon = b)))).role = Role::Radio(b == now);
    }
}
