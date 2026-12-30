use super::*;

const FADE: Duration = Duration::from_millis(120);

pub(super) struct Capsule {
    pub who: Vec<Island>,
    pub rect: Rect,
    pub glass: Glass,
    pub carrier: Carrier,
}

impl Capsule {
    pub fn lead(&self) -> Option<Island> {
        self.who.iter().copied().find(|i| *i != Island::Pill)
    }
}

impl Overlay {
    pub(super) fn united(&self, i: Island, own: Rect) -> Rect {
        self.around(i).map_or(own, |c| c.rect)
    }
    fn around(&self, i: Island) -> Option<&Capsule> {
        self.capsules.iter().find(|c| c.who.contains(&i)).filter(|_| self.joins(i))
    }
    pub(super) fn capsule_places(&self) -> impl Iterator<Item = Rect> + '_ {
        let shown = self.capsules.iter().filter(|_| self.side == Side::Here);
        shown.map(|c| {
            let s = self.seat(c.rect);
            self.edge.place((self.ctx.w, self.ctx.h), Seat { off: 0.0, deep: s.off + s.deep, ..s })
        })
    }
    pub(super) fn part_pill(&self) {
        let pill = self.bar.iter().find(|b| b.0 == Island::Pill).filter(|_| self.side == Side::Pill).map(|b| &b.1.glass);
        if let (Some(glass), Some(c)) = (pill, self.carriers.iter().find(|c| c.0 == Island::Pill)) {
            let _ = glass.bare(false, Duration::ZERO).and_then(|_| c.1.around(glass));
        }
    }
    pub(super) fn merge(&mut self, st: &State, tempo: Tempo, mut want: Vec<(Vec<Island>, Rect)>, grow: (f32, f32), jump: bool) -> Result<()> {
        let resting = |i: Island| self.bar.iter().find(|b| b.0 == i && self.loose != Some(i) && matches!(b.1.what, What::Island(_))).map(|b| &b.1);
        for c in self.capsules.iter().filter(|c| !want.iter().any(|w| shares(&w.0, &c.who))).collect::<Vec<_>>() {
            if let Some((i, s)) = c.who.iter().find_map(|i| Some((*i, resting(*i)?))) {
                want.push((vec![i], s.rect));
            }
        }
        let now = Instant::now();
        let mut old = std::mem::take(&mut self.capsules);
        for (who, r) in want {
            let shape = Shape { rect: solid(r, self.scale), radius: views::radius(st, &What::Island(who[0]), (r.w, r.h)) * self.scale };
            let spring = if jump { None } else { tempo.of(&What::Island(who[0])).retreat() };
            let c = match old.iter().position(|c| shares(&c.who, &who)) {
                Some(k) => Capsule { who, rect: r, ..old.remove(k) },
                None => {
                    let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
                    glass.style(&self.style, &st.pal)?;
                    glass.set_anchor(grow.0, grow.1)?;
                    let deep = |r: Rect| self.edge.turn((r.w, r.h)).1;
                    let flat = |s: &&Surface| deep(s.glass.shape(now).rect) <= deep(shape.rect) + 1.0;
                    let from = who.iter().filter_map(|i| resting(*i)).filter(flat).map(|s| s.glass.shape(now).rect).reduce(|a, b| {
                        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                        rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
                    });
                    glass.move_to(Shape { rect: from.unwrap_or(shape.rect), ..shape }, None)?;
                    let carrier = Carrier::new(&self.gfx, &glass)?;
                    self.bars.Children()?.InsertAtBottom(&carrier.visual)?;
                    glass.show()?;
                    if self.side != Side::Here {
                        carrier.stow()?;
                    }
                    Capsule { who, rect: r, glass, carrier }
                }
            };
            c.glass.glide_to(shape, spring)?;
            self.capsules.push(c);
        }
        for c in old {
            self.bars.Children()?.Remove(&c.carrier.visual)?;
        }
        for (i, s) in &self.bar {
            if let Some(c) = self.carriers.iter().find(|c| c.0 == *i) {
                c.1.around(self.around(*i).map_or(&s.glass, |c| &c.glass))?;
            }
        }
        Ok(())
    }
    pub(super) fn joins(&self, i: Island) -> bool {
        let apart = self.loose == Some(i) || self.side == Side::Pill && i == Island::Pill;
        !apart && self.capsules.iter().any(|c| c.who.contains(&i)) && self.bar.iter().any(|b| b.0 == i && matches!(b.1.what, What::Island(_)) && self.flat(b.1.rect))
    }
    pub(super) fn rest(&mut self, now: Instant) -> Option<Instant> {
        let joined: Vec<Island> = self.bar.iter().map(|b| b.0).filter(|i| self.joins(*i)).collect();
        let (bar, bars) = (&self.bar, &self.bars);
        let band = self.band.as_ref().is_some_and(Glass::visible);
        let mut next: Option<Instant> = None;
        self.capsules.retain(|c| {
            let settled = c.glass.settled(now);
            let mut wait = |left: Duration| {
                let t = now + left.max(Duration::from_millis(16));
                next = Some(next.map_or(t, |n| n.min(t)));
            };
            if !settled {
                wait(c.glass.left(now));
            }
            let mine = || bar.iter().filter(|b| c.who.contains(&b.0) && joined.contains(&b.0)).map(|b| &b.1);
            if settled && c.who.len() == 1 {
                let _ = mine().try_for_each(|s| s.glass.bare(band, Duration::ZERO));
                let _ = bars.Children().and_then(|k| k.Remove(&c.carrier.visual));
                return false;
            }
            for s in mine() {
                if s.glass.settled(now) {
                    let _ = s.glass.bare(true, FADE);
                } else {
                    wait(s.glass.left(now));
                }
            }
            true
        });
        next
    }
}

fn shares(a: &[Island], b: &[Island]) -> bool {
    a.iter().any(|i| b.contains(i))
}
