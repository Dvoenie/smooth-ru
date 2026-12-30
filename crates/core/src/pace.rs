use crate::config::{Area, Config, Look};
use serde::{Deserialize, Deserializer};

pub const RELAXED: f32 = 0.25;
pub const NORMAL: f32 = 0.5;
pub const SNAPPY: f32 = 0.75;
pub const AT_ONCE: f32 = 1.0;
const WAIT_STEP: f32 = 10.0;

impl Area {
    pub fn lead(self) -> f32 {
        if self == Area::AltTab {
            1.6
        } else {
            1.0
        }
    }
    fn wait(self) -> Option<(u32, u32)> {
        match self {
            Area::AltTab => Some((40, 300)),
            Area::Previews => Some((450, 1500)),
            Area::Bar => Some((400, 2000)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redress {
    Never,
    AtRest,
    Now,
}
impl Look {
    pub fn redress(&self, o: &Look) -> Redress {
        let plain = Look { speed: o.speed, speeds: o.speeds.clone(), waits: o.waits.clone(), pull: o.pull, pointer_size: o.pointer_size, ..self.clone() };
        if plain == *o {
            return Redress::Never;
        }
        let slid = Look { tint: o.tint, blur: o.blur, bend: o.bend, fringe: o.fringe, flex: o.flex, shadows: o.shadows, corners: o.corners, ..plain };
        if slid == *o {
            Redress::AtRest
        } else {
            Redress::Now
        }
    }
    pub fn speed_of(&self, a: Area) -> f32 {
        self.speeds.get(&a).copied().unwrap_or(self.speed)
    }
    pub fn wait_of(&self, a: Area) -> u32 {
        self.waits.get(&a).copied().or(a.wait().map(|w| w.0)).unwrap_or(0)
    }
    pub(crate) fn repair_pace(&mut self) {
        self.speed = if self.speed.is_finite() { self.speed.clamp(0.0, AT_ONCE) } else { NORMAL };
        self.speeds.retain(|_, v| v.is_finite());
        self.speeds.values_mut().for_each(|v| *v = v.clamp(0.0, AT_ONCE));
        self.waits.retain(|a, _| a.wait().is_some());
        self.waits.iter_mut().for_each(|(a, v)| *v = (*v).min(a.wait().map_or(0, |w| w.1)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    All,
    Speed(Area),
    Wait(Area),
}

impl Pace {
    pub fn place(self, l: &Look) -> f32 {
        match self {
            Pace::All => l.speed,
            Pace::Speed(a) => l.speed_of(a),
            Pace::Wait(a) => a.wait().map_or(0.0, |w| l.wait_of(a) as f32 / w.1 as f32),
        }
    }
    pub fn turn(self, c: &mut Config, place: f32) {
        let l = &mut c.look;
        let shown = |v: f32| (v * 100.0).round();
        match self {
            Pace::All => l.speed = place,
            Pace::Speed(a) if shown(place) == shown(l.speed) => {
                l.speeds.remove(&a);
            }
            Pace::Speed(a) => {
                l.speeds.insert(a, place);
            }
            Pace::Wait(a) => {
                let Some((usual, longest)) = a.wait() else { return };
                let ms = ((place * longest as f32 / WAIT_STEP).round() * WAIT_STEP) as u32;
                l.waits.insert(a, ms);
                l.waits.retain(|x, v| *x != a || *v != usual);
            }
        }
    }
}

pub(crate) fn read<'a, D: Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        Place(f32),
        Name(String),
    }
    match Written::deserialize(d)? {
        Written::Place(p) => Ok(p),
        Written::Name(n) => match n.as_str() {
            "relaxed" => Ok(RELAXED),
            "normal" => Ok(NORMAL),
            "snappy" => Ok(SNAPPY),
            _ => Err(serde::de::Error::custom("no such speed")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_files_keep_their_speed_and_wrong_values_fall_back() {
        let look = |s: &str| Config::parse(&format!("[look]\n{s}\n")).look;
        assert_eq!(["relaxed", "normal", "snappy", "warp"].map(|n| look(&format!("speed = \"{n}\"")).speed), [RELAXED, NORMAL, SNAPPY, NORMAL]);
        let l = look("style = \"calm\"\nspeed = nan\nspeeds = { menus = 7.0, bar = nan }\nwaits = { alt-tab = 90000, menus = 5 }");
        assert_eq!((l.speed, l.speed_of(Area::Menus), l.speed_of(Area::Bar)), (NORMAL, AT_ONCE, NORMAL));
        assert_eq!((l.wait_of(Area::AltTab), l.wait_of(Area::Menus)), (300, 0));
    }
    #[test]
    fn a_slider_makes_new_glass_only_when_the_glass_changes_and_then_at_rest() {
        let after = |f: fn(&mut Look)| {
            let (was, mut now) = (Look::default(), Look::default());
            f(&mut now);
            was.redress(&now)
        };
        assert_eq!([after(|l| l.pull = 0.1), after(|l| l.speed = 0.1), after(|l| l.pointer_size = 2.0)], [Redress::Never; 3]);
        assert_eq!([after(|l| l.tint = 0.1), after(|l| (l.blur, l.pull) = (0.1, 0.1))], [Redress::AtRest; 2]);
        assert_eq!(after(|l| (l.tint, l.accent) = (0.1, "#ff0000".into())), Redress::Now);
    }
    #[test]
    fn a_part_follows_until_it_is_moved_and_again_when_put_back() {
        let mut c = Config::default();
        Pace::All.turn(&mut c, 0.74);
        assert_eq!((c.look.speed, c.look.speed_of(Area::Menus)), (0.74, 0.74));
        Pace::Speed(Area::Menus).turn(&mut c, 0.3);
        Pace::Wait(Area::Bar).turn(&mut c, 0.0);
        assert_eq!((c.look.speed_of(Area::Menus), c.look.speed_of(Area::Panels), c.look.wait_of(Area::Bar)), (0.3, 0.74, 0));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        Pace::Speed(Area::Menus).turn(&mut c, 0.742);
        for a in [Area::AltTab, Area::Previews, Area::Bar] {
            Pace::Wait(a).turn(&mut c, 1.0);
            let (usual, longest) = a.wait().unwrap();
            assert_eq!(c.look.wait_of(a), longest);
            Pace::Wait(a).turn(&mut c, usual as f32 / longest as f32);
        }
        Pace::All.turn(&mut c, NORMAL);
        assert_eq!(c, Config::default());
    }
}
