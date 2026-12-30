use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

pub const REST: Duration = Duration::from_millis(2500);

pub struct Blinks<K>(HashMap<K, (Instant, bool)>);
impl<K> Default for Blinks<K> {
    fn default() -> Self {
        Blinks(HashMap::new())
    }
}
impl<K: Hash + Eq> Blinks<K> {
    pub fn blank(&mut self, icon: K, now: Instant) -> bool {
        self.rest(now);
        let was = self.0.get(&icon).map(|b| b.1);
        self.0.insert(icon, (now, was.is_some()));
        was == Some(false)
    }
    pub fn rest(&mut self, now: Instant) -> bool {
        self.0.retain(|_, b| now.duration_since(b.0) < REST);
        !self.0.is_empty()
    }
    pub fn on(&self, icon: &K) -> bool {
        self.0.get(icon).is_some_and(|b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn going_blank_twice_is_blinking_and_is_told_once() {
        let (mut b, start) = (Blinks::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!([0, 500, 1000, 1500].map(|t| b.blank("chat", at(t))), [false, true, false, false]);
        assert!(!b.blank("sync", at(1500)) && b.on(&"chat") && !b.on(&"sync"));
        assert!(b.rest(at(3900)) && b.on(&"chat"));
        assert!(!b.rest(at(4000)) && !b.on(&"chat"));
        assert_eq!([9000, 20_000, 21_000].map(|t| b.blank("chat", at(t))), [false, false, true]);
    }
}
