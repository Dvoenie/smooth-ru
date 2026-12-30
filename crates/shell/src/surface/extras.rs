use super::*;
use smooth_compose::deck::{Card, Deck, Pose};
use smooth_core::fan;
use smooth_motion::Animated;

const CARD_RADIUS: f32 = 14.0;
const FACE: f32 = 64.0;
const OUTLINE: (f32, f32) = (2.0, 0.8);
const SAMPLE: f32 = 1.0 / 60.0;
const REORDER: Duration = Duration::from_millis(16);
const ARRIVED: f32 = 0.002;

pub(super) struct Fanned {
    deck: Deck,
    card: (f32, f32),
    centre: (f32, f32),
    cards: HashMap<isize, (Card, Drawn)>,
    order: Vec<isize>,
    places: Vec<(isize, isize)>,
    up: Option<isize>,
    slide: Option<Animated>,
    leaving: Vec<(Card, Instant)>,
}
impl Fanned {
    fn pose(&self, away: isize, up: bool, swing: fan::Swing) -> Pose {
        let (p, w) = (fan::swung(away, up, swing), self.card.0);
        Pose { at: (self.centre.0 + p.x * w, self.centre.1), z: p.z * w, turn: p.turn, shade: p.shade, alpha: p.alpha }
    }
    fn slid(&self, away: isize, slide: &Animated, now: Instant) -> (Vec<Pose>, Duration) {
        let time = slide.left(now, ARRIVED).max(REORDER);
        let steps = (time.as_secs_f32() / SAMPLE).ceil().max(1.0) as u32;
        let at = |i| if i == steps { 0.0 } else { slide.value(now + time * i / steps) };
        ((0..=steps).map(|i| self.pose(away, false, fan::Swing { slid: at(i), ..Default::default() })).collect(), time)
    }
    fn stack(&mut self, now: Instant) -> Result<()> {
        let slid = self.slide.map_or(0.0, |s| s.value(now));
        let depth = |c: &(isize, isize)| {
            let far = (c.1 as f32 - slid).abs();
            if self.up == Some(c.0) {
                far.min(0.5)
            } else {
                far
            }
        };
        let mut order: Vec<_> = self.places.iter().map(|c| (depth(c), c.0)).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let order: Vec<isize> = order.into_iter().map(|c| c.1).collect();
        if order != self.order {
            order.iter().filter_map(|h| self.cards.get(h)).try_for_each(|c| self.deck.raise(&c.0))?;
            self.order = order;
        }
        Ok(())
    }
    pub(super) fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.slide.is_some() {
            let _ = self.stack(now);
            self.slide = self.slide.filter(|s| !s.settled(now));
        }
        for (c, _) in self.leaving.extract_if(.., |c| now >= c.1) {
            self.deck.remove(&c);
        }
        self.leaving.iter().map(|c| c.1).chain(self.slide.map(|_| now + REORDER)).min()
    }
}

impl Page {
    pub(super) fn glows(&mut self, cx: &Cx) -> Result<()> {
        let mut old = std::mem::take(&mut self.glows);
        for (r, col) in self.out.glows.clone() {
            let r = px(r, cx.scale);
            let glow = match old.iter().position(|g| (g.0, g.1) == (r, col)) {
                Some(i) => old.swap_remove(i),
                None => {
                    let g = Glow::new(cx.gfx, r, cx.scale, col)?;
                    self.root.Children()?.InsertAtTop(&g.visual)?;
                    (r, col, g)
                }
            };
            self.glows.push(glow);
        }
        for (_, _, g) in old {
            self.drop_part(&g.visual);
        }
        Ok(())
    }
    pub(super) fn skies(&mut self, cx: &Cx) -> Result<()> {
        let (k, kids) = (cx.scale, self.root.Children()?);
        let mut old = std::mem::take(&mut self.skies).into_iter();
        let mut turns = std::mem::take(&mut self.turns).into_iter();
        for (r, col, sky) in self.out.skies.clone() {
            let at = px(r, k);
            let was = old.next();
            let turn = was.as_ref().map(|(_, _, o)| o.turn()).or_else(|| turns.next());
            let orb = match was {
                Some((place, was, orb)) if place == at && !orb.stale() => {
                    if was != col {
                        orb.color(col)?;
                    }
                    orb
                }
                other => {
                    if let Some((_, _, o)) = other {
                        self.drop_part(&o.visual);
                    }
                    let orb = Orb::new(cx.gfx, (at.cx(), at.cy()), k, col, sky, turn)?;
                    kids.InsertAtTop(&orb.visual)?;
                    orb
                }
            };
            orb.go(sky, cx.motion.dusk())?;
            self.skies.push((at, col, orb));
        }
        for (_, _, o) in old {
            self.drop_part(&o.visual);
        }
        Ok(())
    }
    pub(super) fn previews(&mut self, cx: &Cx, on: Option<Spring>) -> Result<()> {
        let (k, kids) = (cx.scale, self.root.Children()?);
        let mut old = std::mem::take(&mut self.previews);
        for (source, r) in &self.out.thumbs {
            let at = px(*r, k);
            if let Some(i) = old.iter().position(|p| p.suits(*source, at)) {
                let mut p = old.remove(i);
                p.go(at, on)?;
                self.previews.push(p);
            } else if let Ok(p) = Preview::new(cx.gfx, cx.win, *source, at, PICTURE_RADIUS * k) {
                match &self.ring {
                    Some(f) => kids.InsertBelow(&p.visual, &f.visual)?,
                    None => kids.InsertAtTop(&p.visual)?,
                }
                self.previews.push(p);
            }
        }
        for p in old {
            self.drop_part(&p.visual);
        }
        Ok(())
    }
    pub fn swing(&mut self, to: fan::Swing) -> Result<()> {
        let (Some(want), Some(f)) = (self.out.fan.as_mut(), self.fan.as_ref()) else { return Ok(()) };
        want.swing = to;
        want.cards.iter().filter_map(|(h, away, _)| Some((h, away, f.cards.get(h)?))).try_for_each(|(h, away, c)| c.0.go(f.pose(*away, want.up == Some(*h), to), None))
    }
    pub(super) fn fan(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let Some(want) = self.out.fan.clone() else {
            if let Some(f) = self.fan.take() {
                self.drop_part(&f.deck.visual);
            }
            return Ok(());
        };
        let card = ((want.card.0 * k).round(), (want.card.1 * k).round());
        let centre = ((want.centre.0 * k).round(), (want.centre.1 * k).round());
        let mut f = match self.fan.take() {
            Some(f) if (f.card, f.centre) == (card, centre) => f,
            old => {
                if let Some(f) = old {
                    self.drop_part(&f.deck.visual);
                }
                let deck = Deck::new(cx.gfx, centre, fan::DISTANCE * card.0)?;
                self.root.Children()?.InsertAtTop(&deck.visual)?;
                Fanned { deck, card, centre, cards: HashMap::new(), order: vec![], places: vec![], up: None, slide: None, leaving: vec![] }
            }
        };
        let on = cx.motion.follow().filter(|_| !want.swing.held);
        let first = f.cards.is_empty();
        let now = Instant::now();
        let slide = want.slide.filter(|s| !first && !want.swing.held && want.up.is_none() && !s.settled(now));
        let line = (OUTLINE.0 * k, cx.pal.accent.alpha(OUTLINE.1));
        let until = Instant::now() + cx.motion.dismissed();
        let here: HashSet<isize> = want.cards.iter().map(|c| c.0).collect();
        for (h, (c, _)) in f.cards.extract_if(|h, _| !here.contains(h)).collect::<Vec<_>>() {
            match cx.st.switch.iter().position(|x| *x == h) {
                Some(i) => c.go(f.pose(i as isize - cx.st.selected as isize, false, want.swing), on.filter(|_| slide.is_none()))?,
                None => c.fade(on)?,
            }
            f.leaving.push((c, until));
        }
        for (h, away, face) in &want.cards {
            let paint = |c: &Card| {
                c.back.paint(want.card.0, want.card.1, k, |p| {
                    let a = p.area();
                    p.fill(a, 0.0, cx.pal.solid);
                    draw_sprite(p, cx.pal, face, a.center(FACE, FACE))
                })
            };
            match f.cards.get_mut(h) {
                Some((c, was)) => {
                    if was != face || c.back.stale() {
                        paint(c)?;
                        *was = face.clone();
                    }
                }
                None => {
                    let c = Card::new(cx.gfx, cx.win, *h, card, CARD_RADIUS * k, line)?;
                    paint(&c)?;
                    let from = match away.signum() {
                        _ if first => f.pose(*away, false, want.swing),
                        0 => Pose { alpha: 0.0, ..f.pose(0, false, want.swing) },
                        side => f.pose(side * (fan::SIDE as isize + 1), false, fan::Swing::default()),
                    };
                    c.go(from, None)?;
                    f.cards.insert(*h, (c, face.clone()));
                }
            }
            let c = &f.cards[h].0;
            c.mark(want.aimed == Some(*h), cx.motion.dismissed())?;
            match &slide {
                Some(s) => {
                    let (way, time) = f.slid(*away, s, now);
                    c.slide(&way, time)?;
                }
                None if !first => c.go(f.pose(*away, want.up == Some(*h), want.swing), on)?,
                None => {}
            }
        }
        f.places = want.cards.iter().map(|c| (c.0, c.1)).collect();
        (f.up, f.slide) = (want.up, slide);
        f.stack(now)?;
        self.fan = Some(f);
        Ok(())
    }
}
