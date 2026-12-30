use crate::app::App;
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::charge::{Charge, Kind};
use smooth_core::i18n::tr;
use smooth_core::phone::{self as says, Heard, Note, NOTES_MOST};
use smooth_core::toast::{Click, Face};
use smooth_platform::clipboard;
use smooth_platform::notify;
use smooth_platform::phone::{self, Cmd, Event, Net, Phone, Places, Service};
use smooth_platform::util;
use std::collections::BTreeMap;

pub const KEPT: &str = "phone.json";
const OURS: u32 = 1 << 31;

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Pair(String),
    Accept(String),
    Refuse(String),
    Forget(String),
    File(String),
    Clip(String),
    Ring(String),
    Press(u32, String),
    Hush,
    Hide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub id: u32,
    pub from: String,
    pub note: Note,
    icon: Option<String>,
    at: i64,
}

#[derive(Default)]
pub struct Phones {
    pub all: Vec<Phone>,
    pub notes: Vec<Told>,
    pub charge: BTreeMap<String, Charge>,
    pub call: Option<(String, String)>,
    pub open: Option<u32>,
    pub failed: bool,
    looking: bool,
    last: u32,
}

pub fn is_ours(id: u32) -> bool {
    id & OURS != 0
}

impl Phones {
    pub fn told(&self, id: u32) -> Option<&Told> {
        self.notes.iter().find(|t| t.id == id)
    }
    fn name(&self, id: &str) -> String {
        self.all.iter().find(|p| p.id == id).map_or(String::new(), |p| p.name.clone())
    }
    pub fn mix(&self, into: &mut Vec<notify::Note>) {
        into.retain(|n| !is_ours(n.id));
        if !self.notes.is_empty() {
            into.extend(self.notes.iter().map(Told::shown));
            into.sort_by_key(|n| std::cmp::Reverse(n.at));
        }
    }
    pub fn hear(&mut self, from: &str, note: Note, icon: Option<String>, now: i64) -> Option<notify::Note> {
        let i = self.notes.iter().position(|t| t.from == from && t.note.key == note.key);
        let old = i.map(|i| self.notes.remove(i));
        let id = old.as_ref().map_or_else(
            || {
                self.last = (self.last + 1) % OURS;
                OURS | self.last
            },
            |t| t.id,
        );
        let fresh = !note.silent && old.is_none_or(|t| (&t.note.title, &t.note.text) != (&note.title, &note.text));
        let told = Told { id, from: from.into(), at: note.at.unwrap_or(now).min(now), note, icon };
        let shown = told.shown();
        self.notes.push(told);
        if self.notes.len() > NOTES_MOST {
            self.notes.remove(0);
        }
        fresh.then_some(shown)
    }
}
impl Told {
    fn shown(&self) -> notify::Note {
        let n = &self.note;
        let face = self.icon.clone().map(|path| Face { path, round: false });
        notify::Note { id: self.id, app: n.app.clone(), aumid: String::new(), title: n.title.clone(), body: n.text.clone(), at: self.at, face, click: None, source: None, tray: None, asks: false }
    }
}

pub fn start(link: &Link) -> Service {
    let home = util::data_dir();
    let places = Places { kept: home.join(KEPT), icons: home.join("phone"), downloads: util::downloads() };
    phone::start(Net::default(), places, link.post(Msg::Phone))
}

impl App {
    fn tell_phone(&self, c: Cmd) {
        if let Some(p) = &self.to.phone {
            p.tell(c);
        }
    }
    pub fn phone_switched(&mut self) {
        let on = self.st.cfg.phone.on;
        if on != self.to.phone.is_some() {
            self.to.phone = on.then(|| start(&self.link));
            self.st.phone = Phones::default();
            self.phone_notes();
            self.phone_charge();
        }
    }
    pub fn phone_look(&mut self) {
        let on = self.to.phone.is_some() && self.window() == Some(&What::Settings(Page::Phone));
        if std::mem::replace(&mut self.st.phone.looking, on) != on {
            self.tell_phone(Cmd::Look(on));
        }
    }
    pub fn phone_announce(&self) {
        self.tell_phone(Cmd::Announce);
    }
    fn phone_notes(&mut self) {
        let mut all = std::mem::take(&mut self.st.notes);
        self.st.phone.mix(&mut all);
        self.st.notes = all;
        let st = &mut self.st;
        if st.toast.as_ref().is_some_and(|t| is_ours(t.note.id) && st.phone.told(t.note.id).is_none()) {
            st.toast = None;
        }
        self.dirty |= topic::NOTES | topic::TURN;
    }

    pub fn phone(&mut self, e: Event) {
        if self.to.phone.is_none() {
            return;
        }
        match e {
            Event::Phones(all) => {
                let here = |id: &str| all.iter().any(|p| p.id == id && p.paired && p.here);
                let p = &mut self.st.phone;
                p.notes.retain(|t| here(&t.from));
                p.charge.retain(|id, _| here(id));
                p.call = p.call.take().filter(|c| here(&c.0));
                p.all = all;
                self.phone_notes();
                self.phone_charge();
                self.dirty |= topic::VIEW | topic::PILL;
            }
            Event::Heard(from, what, icon) => self.phone_says(from, what, icon.map(|p| p.to_string_lossy().into_owned())),
            Event::Received(path) => {
                self.say(&path.file_name().unwrap_or_default().to_string_lossy(), tr("From the phone, in Downloads"));
                if let Some(t) = &mut self.st.toast {
                    t.note.click = path.parent().map(|p| Click::Open(p.to_string_lossy().into_owned()));
                }
            }
            Event::Lost(name) => self.say(&name, tr("The file did not arrive")),
            Event::Sent(name, true) => self.say(&name, tr("Sent to the phone")),
            Event::Sent(name, false) => self.say(&name, tr("The file could not be sent")),
            Event::Changed(name) => self.say(&name, tr("Refused: this phone has a new certificate. If it is yours, forget it and pair again")),
            Event::Refused(name) => self.say(&name, tr("The phone declined")),
            Event::WrongClock(name) => self.say(&name, tr("The clocks of the phone and the PC differ too much")),
            Event::Failed => {
                self.st.phone.failed = true;
                self.dirty |= topic::VIEW;
            }
        }
    }
    fn phone_says(&mut self, from: String, what: Heard, icon: Option<String>) {
        match what {
            Heard::Note(n) => {
                let fresh = self.st.phone.hear(&from, *n, icon, util::now());
                self.phone_notes();
                if let Some(n) = fresh {
                    self.toast(n);
                }
            }
            Heard::NoteGone(key) => {
                self.st.phone.notes.retain(|t| t.from != from || t.note.key != key);
                self.phone_notes();
            }
            Heard::Battery { percent, charging } => {
                let name = self.st.phone.name(&from);
                self.st.phone.charge.insert(from.clone(), Charge { id: from, name, kind: Kind::Phone, percent, charging, only_bluetooth: false });
                self.phone_charge();
            }
            Heard::Call { who, ringing } => {
                self.st.phone.call = (ringing && !self.quiet()).then_some((from, who));
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Heard::CallOver => {
                self.st.phone.call = None;
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Heard::Copied(text) => {
                let name = self.st.phone.name(&from);
                self.text_came(text, &name);
            }
            Heard::File { .. } => {}
        }
    }

    pub fn phone_open(&mut self, id: u32, monitor: isize) {
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        let home = self.panel() == Some(&What::Home);
        self.st.phone.open = (!home || self.st.phone.open != Some(id)).then_some(id);
        if self.st.cfg.home.notifications {
            if !home {
                self.open(What::Home, Some(monitor), None);
            }
            self.st.tab = Tab::Notes;
        }
        self.dirty |= topic::NOTES | topic::TURN;
    }
    pub fn phone_dismiss(&mut self, id: u32) {
        if let Some(t) = self.st.phone.told(id) {
            if t.note.clearable {
                self.tell_phone(Cmd::Say(t.from.clone(), says::dismiss(&t.note.key)));
            }
        }
        self.st.phone.notes.retain(|t| t.id != id);
        self.phone_notes();
    }
    pub fn phone_clear(&mut self) {
        let all: Vec<u32> = self.st.phone.notes.iter().map(|t| t.id).collect();
        all.into_iter().for_each(|id| self.phone_dismiss(id));
    }
    pub fn phone_reply(&mut self, id: u32, text: &str) {
        let Some((from, to)) = self.st.phone.told(id).and_then(|t| Some((t.from.clone(), t.note.reply.clone()?))) else { return };
        self.tell_phone(Cmd::Say(from, says::reply(&to, text)));
        self.st.phone.open = None;
    }

    pub fn phone_do(&mut self, what: Do) {
        match what {
            Do::Pair(id) => self.tell_phone(Cmd::Pair(id)),
            Do::Accept(id) => self.tell_phone(Cmd::Accept(id)),
            Do::Refuse(id) => self.tell_phone(Cmd::Refuse(id)),
            Do::Forget(id) => self.tell_phone(Cmd::Forget(id)),
            Do::Ring(id) => self.tell_phone(Cmd::Say(id, says::ring())),
            Do::File(id) => {
                let link = self.link.clone();
                util::thread("phone-file", move || {
                    if let Some(p) = crate::pick::any() {
                        link.send(Msg::ForPhone(id, p));
                    }
                });
            }
            Do::Clip(id) => match clipboard::read_text(self.link_host()) {
                Some(t) => self.tell_phone(Cmd::Say(id, says::paste(&t))),
                None => self.say(tr("No text was copied"), ""),
            },
            Do::Press(id, action) => {
                if let Some(t) = self.st.phone.told(id) {
                    self.tell_phone(Cmd::Say(t.from.clone(), says::press(&t.note.key, &action)));
                }
            }
            Do::Hush | Do::Hide => {
                if let Some((from, _)) = self.st.phone.call.take().filter(|_| what == Do::Hush) {
                    self.tell_phone(Cmd::Say(from, says::hush()));
                }
                self.dirty |= topic::PILL | topic::NOTES;
            }
        }
    }
    pub fn phone_file(&self, id: String, path: String) {
        self.tell_phone(Cmd::Send(id, path.into()));
    }
}
