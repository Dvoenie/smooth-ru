use crate::app::{file, App, Tick};
use crate::state::{Pill, State};
use crate::views::topic;
use smooth_core::calls::calling;
use smooth_core::config::Island;
use smooth_platform::audio;
use smooth_platform::util::thread;
use std::time::Instant;

const KEPT: &str = "microphone.txt";

pub struct Talk {
    pub app: String,
    pub since: Instant,
    pub news: Instant,
}
impl Talk {
    pub fn new(app: String, news: Instant) -> Talk {
        Talk { app, since: Instant::now(), news }
    }
}

impl State {
    pub fn talker(&self, used: &str) -> String {
        let window = self.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(used)).and_then(|w| self.owner.get(&w.hwnd));
        let app = || self.apps.iter().find(|a| a.target.eq_ignore_ascii_case(used) || a.id.split_once('!').is_some_and(|p| p.0 == used)).map(|a| &a.id);
        window.or_else(app).cloned().unwrap_or_else(|| used.into())
    }
}

fn give_back(over: bool) {
    let kept = file(KEPT);
    if kept.exists() {
        thread("microphone", move || drop(audio::give_back(&kept, over)));
    }
}

impl App {
    pub fn call_start(&mut self) {
        give_back(false);
    }
    pub fn call_look(&mut self) {
        let (a, used) = (&self.st.cfg.alerts, &self.st.in_use);
        let of = |programs: &[String], packages: &[String]| calling(&a.call_apps, programs, packages).filter(|_| a.calls);
        let same = self.st.talk.as_ref().map(|t| [t.app.clone()]).filter(|t| used.microphone.contains(&t[0]) || used.packages.contains(&t[0]));
        let app = same.and_then(|t| of(&t, &t)).or_else(|| of(&used.microphone, &used.packages));
        if used.microphone.is_empty() {
            give_back(self.st.talk.is_some());
        }
        self.dirty |= topic::PILL;
        if app.as_ref() == self.st.talk.as_ref().map(|t| &t.app) {
            return;
        }
        if self.st.talk.is_some() && a.calls {
            give_back(true);
        }
        let news = Instant::now() + a.brief();
        self.st.talk = app.map(|app| Talk::new(app, news));
    }
    pub fn call_mute(&mut self, on: bool) {
        thread("microphone", move || drop(audio::mute_microphones(on, &file(KEPT))));
    }
    pub fn deafen(&mut self, on: bool) {
        let _ = std::fs::remove_file(file(KEPT));
        self.st.sound.deaf = Some(on);
        let _ = self.to.audio.send(audio::Cmd::Microphones(on));
        self.dirty |= topic::SOUND;
    }
    pub(crate) fn call_clock(&mut self) {
        let Some(t) = &self.st.talk else { return };
        if self.screens.iter().any(|s| s.side.shows(Island::Pill) && self.st.pill(s.m.id) == Pill::Talk) {
            let ms = 1000 - u64::from(t.since.elapsed().subsec_millis());
            self.after(Tick::Second, ms + 2);
        }
    }
}
