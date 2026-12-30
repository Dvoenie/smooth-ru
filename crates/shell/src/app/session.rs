use super::*;
use smooth_core::config::{Again, Layout};
use smooth_core::session::{Keeper, Kept, FILE};
use smooth_core::spaces::{deal, to_start, Stand};

const OTHERS: u64 = 20_000;
const QUIET: u64 = 15_000;
const APPS: u64 = 1000;

impl App {
    pub(super) fn keep_windows(&mut self) {
        if self.run.trial || self.run.hands_off {
            return;
        }
        if self.st.cfg.reopen.mode == Again::Off {
            self.keeper = None;
            self.st.back = None;
            self.cancel(Tick::Remember);
            return;
        }
        let held = self.keeper.get_or_insert_with(|| Keeper::new(store::load(&file(FILE)), util::session::signed_in())).held();
        self.later(Tick::Remember, if held && self.st.back.is_none() { OTHERS } else { QUIET });
    }
    pub(super) fn forget_windows(&mut self) {
        self.unsaved.session = false;
        let _ = std::fs::remove_file(file(FILE));
    }
    pub(super) fn kept(&self) -> Option<&Kept> {
        self.keeper.as_ref().map(Keeper::kept)
    }
    pub(super) fn windows_changed(&mut self) {
        match &self.keeper {
            Some(k) if !k.held() => self.after(Tick::Remember, QUIET),
            Some(_) if self.st.back.is_some() => self.propose(),
            _ => {}
        }
    }
    pub(super) fn remember(&mut self) {
        let Some(k) = &self.keeper else { return };
        if k.held() {
            return self.propose();
        }
        if util::session::ending() || self.seating.busy() {
            return self.later(Tick::Remember, QUIET);
        }
        if self.st.apps.is_empty() {
            return;
        }
        let except = &self.st.cfg.reopen.except;
        let mut now = self.stands(|w| !self.st.owner.get(&w.hwnd).is_some_and(|id| except.contains(id)) && !wins::elevated(w.pid));
        now.sort_by(|a, b| a.app.cmp(&b.app).then(a.screen.cmp(&b.screen)).then(a.part.partial_cmp(&b.part).unwrap_or(std::cmp::Ordering::Equal)));
        if self.keeper.as_mut().is_some_and(|k| k.learn(now)) {
            self.unsaved.session = true;
            self.after(Tick::Save, 0);
        }
    }
    pub fn remember_now(&mut self) {
        self.cancel(Tick::Remember);
        if self.keeper.as_ref().is_some_and(|k| !k.held()) {
            self.remember();
        }
    }
    fn wanted(&self) -> Vec<Stand> {
        let all = self.keeper.as_ref().map_or(vec![], |k| k.wanted(&self.st.cfg.reopen.except));
        all.into_iter().filter(|s| self.known(&s.app)).collect()
    }
    fn propose(&mut self) {
        if self.st.apps.is_empty() {
            return self.later(Tick::Remember, APPS);
        }
        let stands = self.wanted();
        let wanted: Vec<&str> = stands.iter().map(|s| s.app.as_str()).collect();
        let missing: Vec<String> = to_start(&wanted, &deal(&wanted, &self.open_now()), false).into_iter().map(|id| self.st.app_name(id)).collect();
        if self.st.cfg.reopen.mode == Again::Always {
            return self.answer(true);
        }
        if missing.is_empty() {
            return self.answer(false);
        }
        let missing = Some(missing.join(", "));
        if self.st.back != missing {
            self.st.back = missing;
            self.dirty |= topic::PILL;
        }
    }
    pub fn answer(&mut self, yes: bool) {
        self.st.back = None;
        self.dirty |= topic::PILL;
        if !self.keeper.as_ref().is_some_and(Keeper::held) {
            return;
        }
        if yes {
            let stands = self.wanted();
            self.bring(&stands, Layout::Saved, false);
        }
        if let Some(k) = &mut self.keeper {
            k.settle();
        }
        self.unsaved.session = true;
        self.after(Tick::Save, 0);
        self.later(Tick::Remember, QUIET);
    }
}
