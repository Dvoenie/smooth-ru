use super::*;
use smooth_core::config::Pointer;
use smooth_core::pointer::GRID;
use smooth_platform::{desktop, pointer};

pub(super) type Worn = (Pointer, u32, bool, Color);

impl App {
    pub(super) fn heed_desktop(&mut self) {
        if self.st.cfg.look.desktop_menu && !self.run.trial && !self.game {
            desktop::start(self.link.post(Msg::Desktop));
        } else {
            desktop::stop();
        }
    }
    pub(super) fn desktop_clicked(&mut self, c: desktop::Click) {
        let m = util::monitor_at(c.x, c.y);
        let at = self.screen(m).map(|s| s.desktop_point(c.x, c.y));
        let Some((x, y)) = at.filter(|_| self.visible && !self.game && !self.covered.contains(&m)) else { return };
        if c.claim() {
            self.close(false);
            self.open_menu(What::Menu(Menu::Desktop(c.x, c.y, c.paste)), m, rect(x, y, 0.0, 0.0));
        }
    }
    pub fn on_desktop(&mut self, d: desktop::Do) {
        let link = self.link.clone();
        desktop::perform(d, move |ok| link.send(Msg::DesktopDone(ok)));
    }
    pub(super) fn wear_pointer(&mut self) {
        let look = &self.st.cfg.look;
        if look.pointer == Pointer::Windows || self.run.trial || self.run.hands_off {
            self.worn = None;
            return pointer::restore();
        }
        let scale = util::monitors().iter().find(|m| m.primary).map_or(1.0, |m| m.scale);
        let want = (look.pointer, (GRID * scale * look.pointer_size).round() as u32, self.st.pal.dark, self.st.pal.accent);
        if self.worn == Some(want) {
            return;
        }
        let shown = crate::cursors::make(&self.gfx, want.0, want.1, &self.st.pal).is_ok_and(|all| pointer::show(&all));
        self.worn = Some(want);
        if !shown {
            pointer::restore();
            self.say(tr("Mouse pointer"), tr("That did not work"));
        }
    }
    pub(super) fn wear_again(&mut self) {
        if self.worn.take().is_some() {
            self.later(Tick::Pointer, 300);
        }
    }
}
