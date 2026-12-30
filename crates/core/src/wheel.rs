use std::time::{Duration, Instant};

const NOTCH: i32 = 120;
const REST: Duration = Duration::from_millis(150);

#[derive(Default)]
pub struct Steps {
    turned: i32,
    done: i32,
    at: Option<Instant>,
}

impl Steps {
    pub fn turn(&mut self, delta: i32, fine: bool, now: Instant) -> i32 {
        let rested = self.at.replace(now).is_none_or(|t| now.saturating_duration_since(t) >= REST);
        if !fine {
            (self.turned, self.done) = (0, 0);
            return delta / NOTCH;
        }
        if rested || self.done == -delta.signum() {
            self.done = 0;
        }
        if rested || self.turned.signum() == -delta.signum() {
            self.turned = 0;
        }
        if self.done != 0 {
            return 0;
        }
        self.turned += delta;
        if self.turned.abs() < NOTCH {
            return 0;
        }
        self.turned = 0;
        self.done = delta.signum();
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_notch_is_a_step() {
        let (mut w, t) = (Steps::default(), Instant::now());
        assert_eq!([-120, -120, 120, 240].map(|d| w.turn(d, false, t)), [-1, -1, 1, 2]);
    }
    #[test]
    fn a_swipe_is_one_step_however_long() {
        let (mut w, t) = (Steps::default(), Instant::now());
        let at = |i: u64| t + Duration::from_millis(i * 10);
        assert_eq!((0..60).map(|i| w.turn(-30, true, at(i))).sum::<i32>(), -1);
        assert_eq!((60..70).map(|i| w.turn(30, true, at(i))).sum::<i32>(), 1);
        assert_eq!((90..100).map(|i| w.turn(30, true, at(i))).sum::<i32>(), 1);
        assert_eq!(w.turn(360, true, at(100)), 0);
    }
    #[test]
    fn a_touch_is_not_a_step_yet() {
        let (mut w, t) = (Steps::default(), Instant::now());
        for i in 0..20 {
            assert_eq!(w.turn(40, true, t + REST * i), 0);
        }
    }
}
