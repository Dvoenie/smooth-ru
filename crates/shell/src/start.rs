use crate::app::{App, Tick};
use crate::state::What;
use smooth_platform::{keys, taskbar, wins};
use std::time::{Duration, Instant};

const TOGETHER: Duration = Duration::from_millis(800);
const JUST_NOW: Duration = Duration::from_millis(500);
const TRIES: u32 = 15;

struct Next {
    ours: bool,
    _right: keys::Right,
}
#[derive(Default)]
pub struct Theirs {
    came: Option<Instant>,
    went: Option<(Instant, Duration)>,
    next: Option<Next>,
    tries: u32,
}
impl Theirs {
    pub fn opened(&mut self) {
        self.came = Some(Instant::now());
    }
    pub fn closed(&mut self) {
        self.went = self.came.take().map(|t| (Instant::now(), t.elapsed()));
    }
    fn ours(&self) -> Option<Duration> {
        self.came.map(|t| t.elapsed()).or(self.went.filter(|w| w.0.elapsed() < JUST_NOW).map(|w| w.1))
    }
}
fn meant_to_close(ours: Option<Duration>) -> bool {
    ours.is_some_and(|t| t >= TOGETHER)
}

impl App {
    pub fn replace_start(&mut self) {
        let welcome = !self.st.cfg.general.win_key || self.st.cfg.search.windows_start;
        if self.run.trial || self.run.hands_off || welcome || self.theirs.next.is_none() && !wins::start_host(wins::foreground()) {
            self.theirs.tries = 0;
            return;
        }
        let open = wins::start_open();
        if let (Some(next), false) = (&self.theirs.next, open) {
            if next.ours {
                self.open(What::Start, Some(self.here()), None);
            }
            (self.theirs.next, self.theirs.tries) = (None, 0);
        } else if self.theirs.tries >= TRIES {
            self.theirs.next = None;
        } else {
            self.theirs.tries += 1;
            if open && self.theirs.next.is_none() {
                self.theirs.next = Some(Next { ours: !meant_to_close(self.theirs.ours()), _right: keys::Right::earn() });
                taskbar::close_start();
            }
            self.after(Tick::Start, 30);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_opens_ours_and_closes_it_again() {
        let mut t = Theirs::default();
        assert!(!meant_to_close(t.ours()));
        t.opened();
        assert!(t.ours().is_some() && !meant_to_close(t.ours()));
        t.closed();
        assert!(t.ours().is_some() && !meant_to_close(t.ours()));
        t.went = Some((Instant::now(), Duration::from_secs(3)));
        assert!(meant_to_close(t.ours()));
        t.went = Instant::now().checked_sub(JUST_NOW).map(|w| (w, Duration::from_secs(3)));
        assert!(!meant_to_close(t.ours()), "closed for another reason");
    }
}
