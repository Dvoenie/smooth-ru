use crate::state::What;
use smooth_core::config::{Area, Island, Look, MotionStyle};
use smooth_motion::{Motion, Style};
use std::ops::Deref;

#[derive(Clone, Copy, Debug)]
pub struct Tempo {
    all: Motion,
    areas: [Motion; Area::ALL.len()],
}

fn area(w: &What) -> Option<Area> {
    Some(match w {
        What::Switcher => Area::AltTab,
        What::Windows(_) | What::Carried(_) => Area::Previews,
        What::Menu(_) | What::Tip(_) => Area::Menus,
        What::Notice | What::Island(Island::Pill) => Area::Notices,
        What::Island(_) => return None,
        _ => Area::Panels,
    })
}

impl Tempo {
    pub fn new(look: &Look, calm: bool, still: bool) -> Tempo {
        let style = if calm || look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy };
        let mut areas = [Motion::default(); Area::ALL.len()];
        for a in Area::ALL {
            areas[*a as usize] = Motion::new(style, look.speed_of(*a), still).faster(a.lead());
        }
        Tempo { all: Motion::new(style, look.speed, still), areas }
    }
    pub fn area(&self, a: Area) -> Motion {
        self.areas[a as usize]
    }
    pub fn of(&self, w: &What) -> Motion {
        area(w).map_or(self.all, |a| self.area(a))
    }
    pub fn between(&self, was: &What, now: &What) -> Motion {
        self.of(if matches!(now, What::Island(_)) { was } else { now })
    }
}
impl Deref for Tempo {
    type Target = Motion;
    fn deref(&self) -> &Motion {
        &self.all
    }
}
