use crate::alarm::WEEK;
use crate::date::Date;
use crate::store::next;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habit {
    #[serde(skip, default = "next")]
    pub id: u64,
    pub name: String,
    pub days: u8,
    pub done: BTreeSet<Date>,
}
impl Default for Habit {
    fn default() -> Self {
        Self { id: next(), name: String::new(), days: WEEK, done: BTreeSet::new() }
    }
}

impl Habit {
    pub fn planned(&self, d: Date) -> bool {
        self.days >> d.weekday() & 1 == 1
    }
    pub fn toggle(&mut self, d: Date) {
        if !self.done.remove(&d) {
            self.done.insert(d);
        }
    }
    pub fn toggle_day(&mut self, day: u8) {
        let days = self.days ^ 1 << day;
        if days & WEEK != 0 {
            self.days = days;
        }
    }
    pub fn streak(&self, today: Date) -> usize {
        let Some(first) = self.done.first() else { return 0 };
        let (mut day, mut n) = (today, 0);
        if !self.done.contains(&day) {
            day = day.add(-1);
        }
        while day >= *first {
            if self.done.contains(&day) {
                n += 1;
            } else if self.planned(day) {
                break;
            }
            day = day.add(-1);
        }
        n
    }
}

pub fn left(all: &[Habit], today: Date) -> usize {
    all.iter().filter(|h| h.planned(today) && !h.done.contains(&today)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_counts_the_days_that_were_chosen() {
        let friday = Date::new(2027, 1, 8);
        let mut h = Habit { days: 0b10101, ..Default::default() };
        assert_eq!(h.streak(friday), 0);
        for back in [2, 4, 7, 9] {
            h.toggle(friday.add(-back));
        }
        assert_eq!(h.streak(friday), 4, "today is not over yet, and Tuesday was free");
        h.toggle(friday);
        assert_eq!(h.streak(friday), 5);
        assert_eq!(h.streak(friday.add(2)), 5, "a free weekend");
        assert_eq!(h.streak(friday.add(4)), 0, "Monday was missed");
        h.toggle(friday.add(-4));
        assert_eq!(h.streak(friday), 2);
        assert_eq!(h.streak(friday.add(-30)), 0);
    }
    #[test]
    fn some_day_is_always_chosen() {
        let mut h = Habit { days: 1, ..Default::default() };
        h.toggle_day(0);
        assert_eq!(h.days, 1);
    }
}
