use super::*;
use smooth_core::config::{Layout, Space};
use smooth_core::spaces::{cells, deal, fit, part_of, to_start, Stand, Waiting};
use smooth_platform::apps;

const COMES: Duration = Duration::from_secs(30);
const SETTLES: u64 = 700;
const CLOSE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Seat {
    pub seen: Rect,
    pub maximized: bool,
}

#[derive(Default)]
pub(super) struct Seating {
    waiting: Option<Waiting<Seat>>,
    placed: Vec<(isize, Seat)>,
}
impl Seating {
    pub fn busy(&self) -> bool {
        self.waiting.as_ref().is_some_and(|w| !w.over(Instant::now()))
    }
    pub fn forget(&mut self, h: isize) {
        self.placed.retain(|p| p.0 != h);
    }
}

fn near(a: Rect, b: Rect) -> bool {
    [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() <= CLOSE)
}

fn seats(stands: &[Stand], layout: Layout, desks: &[util::Monitor]) -> Vec<Option<Seat>> {
    let desk = |s: &Stand| desks.iter().position(|d| d.name == s.screen).unwrap_or(0);
    let on: Vec<usize> = stands.iter().map(desk).collect();
    let mut used = vec![0; desks.len()];
    let seat = |(s, d): (&Stand, usize)| {
        let work = desks.get(d)?.work;
        let all = cells(layout, on.iter().filter(|o| **o == d).count(), work.h > work.w);
        let part = if all.is_empty() { s.part } else { all[used[d] % all.len()] };
        used[d] += 1;
        Some(Seat { seen: fit(part, work, 0.0), maximized: s.maximized && layout == Layout::Saved })
    };
    stands.iter().zip(on.iter().copied()).map(seat).collect()
}

impl App {
    pub(super) fn known(&self, id: &str) -> bool {
        id.contains(":\\") || self.st.app(id).is_some()
    }
    pub(super) fn open_now(&self) -> Vec<(isize, &str)> {
        self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.as_str()))).collect()
    }
    fn stand(&self, w: &wins::Win, desks: &[util::Monitor]) -> Option<Stand> {
        let app = self.st.owner.get(&w.hwnd).filter(|id| self.known(id))?;
        let (seen, maximized) = wins::at(w.hwnd)?;
        let desk = desks.iter().find(|d| d.id == w.monitor)?;
        Some(Stand { app: app.clone(), screen: desk.name.clone(), part: part_of(seen, desk.work), maximized })
    }
    pub(super) fn stands(&self, which: impl Fn(&wins::Win) -> bool) -> Vec<Stand> {
        let desks = util::monitors();
        self.st.wins.iter().filter(|w| which(w)).filter_map(|w| self.stand(w, &desks)).collect()
    }

    pub fn open_space(&mut self, i: usize) {
        let Some(space) = self.st.cfg.spaces.list.get(i).cloned() else { return };
        self.close(false);
        if space.apps.is_empty() {
            return self.edit_space(Some(i));
        }
        self.bring(&space.apps, space.layout, true);
    }
    pub fn open_space_of(&mut self, key: u8) {
        if let Some(i) = self.st.cfg.spaces.list.iter().position(|s| s.key == key) {
            self.open_space(i);
        }
    }
    pub(super) fn bring(&mut self, stands: &[Stand], layout: Layout, each: bool) {
        let seats = seats(stands, layout, &util::monitors());
        let wanted: Vec<&str> = stands.iter().map(|s| s.app.as_str()).collect();
        let open = self.open_now();
        let got = deal(&wanted, &open);
        let known = open.iter().map(|o| o.0).collect();
        let busy = self.seating.busy();
        let still = |app: &str| busy && self.seating.waiting.as_ref().is_some_and(|w| w.expects(app));
        let start: Vec<String> = to_start(&wanted, &got, each).into_iter().filter(|a| !still(a)).map(String::from).collect();
        let mut later = vec![];
        let mut refused = false;
        for ((stand, seat), h) in stands.iter().zip(&seats).zip(&got).rev() {
            match (seat, h) {
                (Some(seat), Some(h)) => {
                    refused |= !self.seat(*h, *seat);
                    wins::raise(*h);
                }
                (Some(seat), None) => later.insert(0, (stand.app.clone(), *seat)),
                _ => {}
            }
        }
        self.seating.waiting = (!later.is_empty()).then(|| Waiting::new(later, known, Instant::now() + COMES));
        if !start.is_empty() {
            self.expect();
            start.iter().for_each(|id| self.starts(id));
            util::thread("space", move || {
                for id in start {
                    apps::launch(&id, false);
                }
            });
        } else if let Some(h) = got.iter().flatten().next().filter(|_| !self.run.hands_off) {
            wins::front(*h);
        }
        if refused {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }
    fn seat(&mut self, h: isize, seat: Seat) -> bool {
        self.tiler.leave(h);
        self.move_window(h, seat)
    }
    pub(super) fn move_window(&mut self, h: isize, seat: Seat) -> bool {
        self.seating.forget(h);
        let there = self.st.wins.iter().any(|w| w.hwnd == h && !w.minimized) && wins::at(h).is_some_and(|(seen, max)| max == seat.maximized && near(seen, seat.seen));
        if there {
            return true;
        }
        let moved = wins::place(h, seat.seen, seat.maximized);
        if moved && !seat.maximized {
            self.seating.placed.push((h, seat));
            self.later(Tick::Settle, SETTLES);
        }
        moved
    }
    pub(super) fn settle_windows(&mut self) {
        for (h, seat) in std::mem::take(&mut self.seating.placed) {
            if wins::at(h).is_some_and(|(seen, max)| !max && !near(seen, seat.seen)) {
                wins::place(h, seat.seen, false);
            }
        }
    }
    pub(super) fn seat_new(&mut self) {
        let Some(mut w) = self.seating.waiting.take().filter(|w| !w.over(Instant::now())) else { return };
        let new = w.claim(&self.open_now());
        self.seating.waiting = Some(w);
        for (h, seat) in new {
            self.seat(h, seat);
            wins::raise(h);
        }
    }

    pub fn save_space(&mut self, i: Option<usize>) {
        let apps = self.stands(|w| !w.minimized);
        let i = i.unwrap_or(self.st.cfg.spaces.list.len());
        let name = tr("Space {}").replace("{}", &(i + 1).to_string());
        self.set(|c| match c.spaces.list.get_mut(i) {
            Some(s) => (s.apps, s.layout) = (apps, Layout::Saved),
            None => c.spaces.list.push(Space { name, apps, key: c.spaces.free_key(), ..Default::default() }),
        });
        self.edit_space(Some(i));
    }
    pub fn edit_space(&mut self, i: Option<usize>) {
        if self.window() != Some(&What::Settings(Page::Spaces)) {
            self.open(What::Settings(Page::Spaces), None, None);
        }
        self.set_field(None);
        self.st.space = i;
        let name = i.and_then(|i| self.st.cfg.spaces.list.get(i)).map_or("", |s| s.name.as_str());
        self.st.drafts.insert(Field::SpaceName, TextBox::new(name));
        self.dirty |= topic::VIEW;
    }
    pub fn delete_space(&mut self, i: usize) {
        self.edit_space(None);
        self.set(|c| {
            if i < c.spaces.list.len() {
                c.spaces.list.remove(i);
            }
        });
    }
    pub fn add_to_space(&mut self, app: String) {
        let Some(i) = self.st.space else { return };
        let desks = util::monitors();
        let open = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd) == Some(&app));
        let screen = desks.first().map_or(String::new(), |d| d.name.clone());
        let stand = open.and_then(|w| self.stand(w, &desks)).unwrap_or(Stand { app, screen, ..Default::default() });
        self.set(|c| {
            if let Some(s) = c.spaces.list.get_mut(i) {
                s.apps.push(stand);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn desk(name: &str, x: f32) -> util::Monitor {
        util::Monitor { id: 1, name: name.into(), x: x as i32, y: 0, w: 1000, h: 500, scale: 1.0, primary: x == 0.0, work: rect(x, 0.0, 1000.0, 500.0) }
    }
    #[test]
    fn a_space_keeps_to_its_screens() {
        let on = |screen: &str| Stand { app: "a".into(), screen: screen.into(), part: [0.0, 0.0, 0.3, 1.0], maximized: true };
        let stands = [on("A"), on("B"), on("A"), on("gone")];
        let desks = [desk("A", 0.0), desk("B", 1000.0)];
        let places = |layout| seats(&stands, layout, &desks).into_iter().map(|s| s.map(|s| (s.seen, s.maximized)).unwrap()).collect::<Vec<_>>();
        let third = |x: f32| rect(x, 0.0, 333.0, 500.0);
        let got = places(Layout::Thirds);
        assert_eq!((got[0], got[1]), ((third(0.0), false), (rect(1000.0, 0.0, 1000.0, 500.0), false)));
        assert_eq!((got[2].0.x, got[3].0.x), (333.0, 667.0));
        assert_eq!(places(Layout::Saved)[1], (rect(1000.0, 0.0, 300.0, 500.0), true));
        assert_eq!(seats(&stands, Layout::Saved, &[]), [None; 4]);
    }
}
