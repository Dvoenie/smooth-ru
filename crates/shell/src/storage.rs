use crate::acts::At;
use crate::app::App;
use crate::state::*;
use crate::views::{storage, topic};
use smooth_core::config::DateStyle;
use smooth_core::i18n::tr;
use smooth_platform::index::{Cmd, Event, Wanted};
use smooth_platform::stats;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

impl App {
    pub fn open_storage(&mut self) {
        let s = &mut self.st.storage;
        s.open = true;
        let (letter, path) = match stats::fixed().contains(&s.letter) {
            true => (s.letter, s.path.clone()),
            false => {
                let own = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C');
                (own, format!("{own}:\\"))
            }
        };
        self.show_storage(letter, path);
    }
    pub fn show_storage(&mut self, letter: char, path: String) {
        let Some(ctx) = self.shown.window.as_ref().and_then(|p| self.screens.iter().find(|s| s.m.id == p.monitor)).map(|s| s.ctx) else { return };
        let s = &mut self.st.storage;
        if s.letter != letter {
            (s.map, s.read) = (None, 0);
        }
        (s.letter, s.path, s.chosen) = (letter, path.clone(), None);
        self.dirty |= topic::STORAGE;
        self.to.index.send(Cmd::Map(Wanted { letter, path, area: storage::map_area(ctx) }));
    }
    pub fn leave_storage(&mut self) {
        let s = &mut self.st.storage;
        if std::mem::take(&mut s.open) {
            (s.map, s.chosen, s.read) = (None, None, 0);
            self.to.index.send(Cmd::MapClosed);
        }
    }
    pub fn indexed(&mut self, e: Event) {
        let st = &mut self.st;
        match e {
            Event::Found(q, files, count) if st.query() == q => {
                let month_first = st.cfg.general.date == DateStyle::MonthDay;
                let mut hits: Vec<_> = files.iter().map(|f| crate::search::found(f, month_first)).collect();
                if smooth_core::sieve::read(&q, 0, 0).1.order != smooth_core::sieve::Order::Best {
                    hits.iter_mut().for_each(|h| h.score = 0);
                }
                let waited = std::mem::take(&mut st.seeking);
                st.files_found = count;
                if crate::search::put_files(st, hits) || waited {
                    self.reveal = true;
                    self.dirty |= topic::SEARCH;
                }
            }
            Event::NotReady(q) if smooth_core::sieve::read(&q, 0, 0).1.active() => {}
            Event::NotReady(q) => crate::jobs::files(&self.link, q, None),
            Event::Disks(d) if st.storage.open => {
                st.stats.disks = d;
                self.dirty |= topic::STORAGE;
            }
            Event::Map(m) if st.storage.open && m.letter == st.storage.letter => {
                let s = &mut st.storage;
                s.chosen = s.chosen.take().filter(|c| m.blocks.iter().any(|b| b.path == *c));
                (s.path, st.stats.disks) = (m.path.clone(), m.disks.clone());
                s.map = Some(m);
                self.dirty |= topic::STORAGE;
            }
            Event::Reading(letter, bytes) if st.storage.open && letter == st.storage.letter => {
                st.storage.read = bytes.max(1);
                self.dirty |= topic::STORAGE;
            }
            Event::Status(s) => {
                st.index = s;
                self.dirty |= topic::UPDATE;
            }
            _ => {}
        }
    }
    pub fn recycled(&mut self, path: &str, done: Result<bool, String>) {
        let name = storage::name(path).to_string();
        match done {
            Ok(true) => self.say(tr("In the recycle bin"), &name),
            Ok(false) => {}
            Err(e) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
        }
        let folder = path.rsplit_once('\\').map_or(path, |p| p.0);
        self.to.index.send(Cmd::Changed(format!("{folder}\\")));
    }
    pub fn storage_key(&mut self, k: VIRTUAL_KEY) -> bool {
        if self.panel() != Some(&What::Storage) {
            return false;
        }
        let s = &self.st.storage;
        let act = match k {
            VK_BACK => s.path.trim_end_matches('\\').rsplit_once('\\').map(|(up, _)| Act::Storage(s.letter, if up.ends_with(':') { format!("{up}\\") } else { up.into() })),
            VK_DELETE => self.focused_file().or(s.chosen.clone()).filter(|p| storage::can_go(p)).map(|p| Act::Open(What::Menu(Menu::Recycle(p)))),
            VK_F5 => Some(Act::StorageAgain),
            _ => return false,
        };
        if let Some(a) = act {
            let r = self.middle_of_panel();
            self.act(a, At { x: r.0, y: r.1, ..self.keyboard() });
        }
        true
    }
    fn focused_file(&self) -> Option<String> {
        let (w, slot, p) = self.focus?;
        match &self.screens.iter().find(|s| s.input == w)?.spot(slot, p)?.0.alt {
            Act::Open(What::Menu(Menu::Stored(path, _))) => Some(path.clone()),
            _ => None,
        }
    }
    fn middle_of_panel(&self) -> (f32, f32) {
        let r = self.front().and_then(|(n, slot)| self.screens[n].surface(slot)).map(|s| s.rect);
        r.map_or((0.0, 0.0), |r| r.center_point())
    }
}
