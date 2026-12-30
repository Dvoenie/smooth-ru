use std::time::{Duration, Instant};

const BEFORE: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct Banner {
    shown: Option<Instant>,
    told: Option<Instant>,
    asked: Option<Instant>,
}
impl Banner {
    pub fn shown(&mut self, now: Instant) -> bool {
        self.shown = Some(now);
        self.asked.take().is_some_and(|a| now.saturating_duration_since(a) <= BEFORE)
    }
    pub fn told(&mut self, now: Instant) {
        self.told = Some(now);
    }
    pub fn asked(&mut self, now: Instant) {
        self.asked = Some(now);
    }
    pub fn missed(&mut self) -> bool {
        self.shown.take().is_some_and(|s| self.told.is_none_or(|t| t + BEFORE < s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_banner_nobody_can_explain_comes_back() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut b = Banner::default();
        assert!(!b.missed(), "there was none");
        b.shown(at(0));
        assert!(b.missed());
        assert!(!b.missed(), "once is enough");
        for (shown, told) in [(10_000, 10_800), (20_000, 19_500)] {
            b.shown(at(shown));
            b.told(at(told));
            assert!(!b.missed());
        }
        b.shown(at(30_000));
        assert!(b.missed());
    }
    #[test]
    fn a_banner_that_is_needed_may_come_later() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut b = Banner::default();
        assert!(!b.shown(at(0)));
        b.asked(at(100));
        assert!(b.shown(at(300)));
        assert!(!b.shown(at(400)), "only that one");
        b.asked(at(1000));
        assert!(!b.shown(at(9000)), "there was none for it");
    }
}
