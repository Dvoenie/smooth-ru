use super::*;

impl App {
    pub(super) fn glide(&mut self) {
        if self.st.cfg.scroll.on && !self.run.trial && !self.game {
            scroll::start(&self.st.cfg.scroll);
        } else {
            scroll::stop();
        }
        self.trying = None;
        self.try_wheel();
        self.after(Tick::Wheel, 200);
    }
    pub fn try_wheel(&mut self) {
        let over = matches!(self.hover, Some((_, Slot::Sheet, _))) && self.st.cfg.scroll.on;
        let feel = match self.window() {
            Some(What::Settings(p)) if over => Some(self.st.cfg.scroll.feel_of(self.st.program.as_deref().filter(|_| *p == Page::Scroll)).clone()),
            _ => None,
        };
        if feel != self.trying {
            scroll::try_here(feel.as_ref());
            self.trying = feel;
        }
    }
    pub(super) fn watch_wheel(&mut self) {
        let taken = scroll::waiting();
        if taken != self.st.wheel_taken {
            self.st.wheel_taken = taken;
            self.dirty |= topic::VIEW;
        }
        if taken {
            self.after(Tick::Wheel, 500);
        }
    }
}
