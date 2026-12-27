use super::*;

pub(super) const RETRY: u64 = 30 * 60_000;
const AWAY: u32 = 3 * 60;
const ASK: u64 = 30_000;

#[derive(Default)]
pub(super) struct Updating {
    brought: Option<Version>,
    asked: bool,
}
impl Updating {
    pub(super) fn holds(&self) -> bool {
        self.brought.is_some()
    }
    pub(super) fn drop(&mut self) {
        self.brought = None;
    }
}

impl App {
    pub fn update(&mut self, asked: bool) {
        let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) else { return };
        self.updating.asked = asked;
        self.dirty |= topic::UPDATE;
        if self.updating.brought != Some(r.version) {
            self.st.update.stage = Stage::Fetching(0.0);
            crate::update::fetch(&self.link, r);
            return;
        }
        self.st.update.stage = Stage::Ready;
        self.memory.silent = !asked;
        let _ = store::save(&crate::update::memory_file(), &self.memory);
        crate::update::install(&self.link, r, self.run.trial);
    }
    pub(super) fn not_updated(&mut self, e: String) {
        let v = self.st.update.newer().map(|r| r.version);
        self.st.update.stage = Stage::Failed(e.clone());
        self.dirty |= topic::UPDATE;
        self.memory.silent = false;
        if self.updating.asked {
            if self.panel() != Some(&What::Update) {
                self.say(tr("That did not work"), &e);
            }
        } else if let Some(v) = v.filter(|v| !self.memory.skips(*v) && !self.quiet() && !self.game) {
            if self.memory.tell(v) {
                self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
            }
        }
        let _ = store::save(&crate::update::memory_file(), &self.memory);
    }
    fn undisturbed(&self) -> bool {
        let (st, shown) = (&self.st, &self.shown);
        let open = shown.panel.is_some() || shown.window.is_some() || shown.menu.is_some() || shown.picker.is_some() || !matches!(self.grab, crate::input::Grab::None);
        let telling = st.ring.is_some() || st.snoozed.is_some() || st.later.is_some() || st.toast.is_some() || st.code.is_some();
        !open && !telling && !self.game && self.covered.is_empty() && util::idle_seconds() >= AWAY
    }
    pub(super) fn install_when_undisturbed(&mut self) {
        if self.st.update.stage == Stage::Waiting && self.st.cfg.general.updates {
            if self.undisturbed() {
                self.update(false);
            } else {
                self.later(Tick::Install, ASK);
            }
        }
    }
    pub(super) fn brought(&mut self, v: Version, done: std::result::Result<(), Trouble>) {
        match done {
            Ok(()) => {
                self.updating.brought = Some(v);
                self.st.update.stage = Stage::Waiting;
                self.dirty |= topic::UPDATE;
                if self.updating.asked {
                    self.update(true);
                } else {
                    self.later(Tick::Install, ASK);
                }
            }
            Err(Trouble::Network(_)) if !self.updating.asked => {
                self.st.update.stage = Stage::Rest;
                self.dirty |= topic::UPDATE;
                self.later(Tick::Update, RETRY);
            }
            Err(t) => {
                if matches!(t, Trouble::Version(_)) {
                    self.memory.skip = v.to_string();
                }
                let (Trouble::Network(e) | Trouble::Folder(e) | Trouble::Version(e)) = t;
                self.not_updated(e);
            }
        }
    }
    pub(super) fn already_brought(&mut self, v: Version) -> bool {
        let here = self.updating.brought == Some(v);
        if here {
            self.st.update.stage = Stage::Waiting;
            self.later(Tick::Install, ASK);
        }
        here
    }
    pub(super) fn bring_silently(&mut self) {
        if self.waiting(Tick::Clean) {
            self.later(Tick::Update, ASK);
        } else {
            self.update(false);
        }
    }
}
