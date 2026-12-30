use super::spaces::Seat;
use super::*;
use smooth_core::spaces::{cells, fit, Tiles};

#[derive(Default)]
pub(super) struct Tiler {
    on: HashMap<isize, Tiles>,
    out: HashSet<isize>,
}
impl Tiler {
    pub fn leave(&mut self, h: isize) {
        self.on.values_mut().for_each(|t| t.order.retain(|w| *w != h));
        self.out.insert(h);
    }
}

impl App {
    fn tiles(&self, monitor: isize) -> Vec<isize> {
        let except = &self.st.cfg.tiling.except;
        let wanted = |w: &&wins::Win| w.monitor == monitor && !self.st.owner.get(&w.hwnd).is_some_and(|id| except.contains(id)) && !self.is_game(&w.exe.to_lowercase()) && wins::tileable(w);
        self.st.wins.iter().filter(wanted).map(|w| w.hwnd).collect()
    }
    fn tiled(&self, desk: &util::Monitor) -> bool {
        !self.st.cfg.tiling.not_on.contains(&desk.name) && !self.covered.contains(&desk.id)
    }
    pub fn tile_here(&mut self) {
        self.windows();
        let front = wins::root_owner(wins::foreground());
        let here = self.st.wins.iter().find(|w| w.hwnd == front).map_or_else(|| self.here(), |w| w.monitor);
        let Some(desk) = util::monitors().into_iter().find(|d| d.id == here).filter(|d| self.tiled(d)) else { return };
        let order = self.tiles(here);
        self.tiler.out.retain(|w| !order.contains(w));
        self.lay(&desk, &order, &[]);
        self.tiler.on.insert(here, Tiles { order });
    }
    pub(super) fn tile_new(&mut self) {
        if !self.st.cfg.tiling.auto || self.game || self.run.hands_off {
            return;
        }
        let open: HashSet<isize> = self.st.wins.iter().map(|w| w.hwnd).collect();
        self.tiler.out.retain(|h| open.contains(h));
        let desks: Vec<util::Monitor> = util::monitors().into_iter().filter(|d| self.tiled(d)).collect();
        for desk in desks {
            let mut now = self.tiles(desk.id);
            now.retain(|w| !self.tiler.out.contains(w));
            let tiles = self.tiler.on.entry(desk.id).or_default();
            let before = tiles.order.clone();
            if tiles.follow(&now) {
                let order = tiles.order.clone();
                self.lay(&desk, &order, &before);
            }
        }
    }
    fn lay(&mut self, desk: &util::Monitor, order: &[isize], before: &[isize]) {
        let t = &self.st.cfg.tiling;
        let (all, gap) = (cells(t.layout, order.len(), desk.work.h > desk.work.w), t.gap as f32 * desk.scale);
        for (h, part) in order.iter().zip(all.iter().cycle()) {
            if before.contains(h) && wins::maximized(*h) {
                continue;
            }
            self.move_window(*h, Seat { seen: fit(*part, desk.work, gap), maximized: false });
        }
    }
    pub(super) fn dropped_window(&mut self, h: isize) {
        self.seating.forget(h);
        if self.st.cfg.tiling.auto && self.tiler.on.values().any(|t| t.order.contains(&h)) {
            self.tiler.leave(h);
        }
    }
}
