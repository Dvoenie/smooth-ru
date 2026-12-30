use serde::{Deserialize, Serialize};

const LAPS: usize = 999;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stopwatch {
    pub since: Option<i64>,
    pub before: i64,
    pub laps: Vec<i64>,
}

impl Stopwatch {
    pub fn total(&self, now: i64) -> i64 {
        self.before + self.since.map_or(0, |s| (now - s).max(0))
    }
    pub fn toggle(&mut self, now: i64) {
        match self.since {
            Some(_) => (self.before, self.since) = (self.total(now), None),
            None => self.since = Some(now),
        }
    }
    pub fn lap(&mut self, now: i64) {
        if self.since.is_some() && self.laps.len() < LAPS {
            self.laps.push(self.total(now));
        }
    }
    pub fn lap_time(&self, i: usize) -> i64 {
        self.laps[i] - if i > 0 { self.laps[i - 1] } else { 0 }
    }
    pub fn used(&self) -> bool {
        self.since.is_some() || self.before > 0
    }
}

pub fn tenths(ms: i64) -> String {
    let clock = crate::date::countdown(ms / 1000);
    format!("{clock}.{}", ms / 100 % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_only_while_it_runs() {
        let mut s = Stopwatch::default();
        s.lap(0);
        s.toggle(1000);
        s.lap(3000);
        s.lap(3500);
        s.toggle(5000);
        assert_eq!((s.total(99_000), s.laps.clone(), s.lap_time(1)), (4000, vec![2000, 2500], 500));
        s.toggle(100_000);
        assert_eq!(s.total(101_000), 5000);
        assert_eq!(s.total(0), 4000);
    }
}
