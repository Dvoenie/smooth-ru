use crate::app::{App, Tick};
use crate::jobs::{self, Link, Msg};
use crate::state::*;
use crate::views::{bar, share as view, topic};
use smooth_core::config::{self, Island, Trusted};
use smooth_core::i18n::{pair, plural, tr};
use smooth_core::stash::StashKind;
use smooth_platform::share::{self, Cmd, Device, End, Event, Load, Move, Net, Offer, Places, Service};
use smooth_platform::{clipboard, util, vault};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const KEPT: &str = "share.json";
const LOOKS: u64 = 10_000;
const LATELY: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShareField {
    Name,
    Pin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Open(String),
    Files(String),
    Folder(String),
    Clip(String),
    Trust(String, bool),
    Answer(u64, bool),
    Cancel(u64),
    LetGo,
}
impl Do {
    pub fn device(&self) -> Option<&String> {
        match self {
            Do::Open(id) | Do::Files(id) | Do::Folder(id) | Do::Clip(id) | Do::Trust(id, _) => Some(id),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrived {
    pub name: String,
    pub from: String,
    pub opens: String,
    pub shows: String,
}

#[derive(Debug, PartialEq)]
enum Told {
    Word(String, String),
    Pin(String, &'static str),
    Files(Arrived),
    Text(String, String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage<'a> {
    Rests,
    Asks(&'a Offer),
    Moves(&'a Move),
}

#[derive(Default)]
pub struct Shares {
    pub near: Vec<Device>,
    pub moves: Vec<Move>,
    pub asks: Vec<(Offer, bool)>,
    pub proven: BTreeSet<String>,
    pub sent: BTreeMap<String, (Load, bool)>,
    pub open: Option<String>,
    pub held: Option<Load>,
    pub pin: Option<(String, Load)>,
    pub lately: Vec<Arrived>,
    pub failed: bool,
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()
}
fn called(paths: &[PathBuf]) -> String {
    match paths {
        [one] => file_name(one),
        all => plural(all.len() as u64, "file", "files"),
    }
}
fn load(files: Vec<String>, text: Option<String>) -> Option<Load> {
    if files.is_empty() {
        return text.filter(|t| !t.trim().is_empty()).map(Load::Text);
    }
    Some(Load::Files(files.into_iter().map(PathBuf::from).collect()))
}
pub fn title(load: &Load) -> String {
    match load {
        Load::Files(f) => called(f),
        Load::Text(_) => tr("Copied text").into(),
    }
}

impl Shares {
    pub fn ask(&self) -> Option<&Offer> {
        self.asks.iter().find(|a| a.1).map(|a| &a.0)
    }
    pub fn progress(&self) -> Option<f32> {
        let sum = |f: fn(&Move) -> u64| self.moves.iter().map(f).fold(0u64, u64::saturating_add);
        (!self.moves.is_empty()).then(|| bar::part(sum(|m| m.done), sum(|m| m.all)))
    }
    pub fn rows(&self) -> Vec<(&Device, Stage<'_>)> {
        let asks = self.asks.iter().map(|(o, _)| (&o.from, Stage::Asks(o)));
        let busy: Vec<_> = asks.chain(self.moves.iter().map(|m| (&m.with, Stage::Moves(m)))).collect();
        let mut all = vec![];
        for d in &self.near {
            let before = all.len();
            all.extend(busy.iter().copied().filter(|b| b.0.id == d.id));
            if all.len() == before {
                all.push((d, Stage::Rests));
            }
        }
        all.extend(busy.iter().copied().filter(|b| self.near.iter().all(|d| d.id != b.0.id)));
        all
    }
    fn arrived(&mut self, paths: &[PathBuf], from: String) -> Option<Arrived> {
        let first = paths.first()?;
        let opens = if paths.len() == 1 { first } else { first.parent()? };
        let [opens, shows] = [opens, first].map(|p| p.to_string_lossy().into_owned());
        let new = Arrived { name: called(paths), from, opens, shows };
        self.lately.insert(0, new.clone());
        self.lately.truncate(LATELY);
        Some(new)
    }
    fn hear(&mut self, e: Event, quiet: bool) -> Option<Told> {
        match e {
            Event::Devices(mut all) => {
                all.sort_by_cached_key(|d| (d.name.to_lowercase(), d.id.clone()));
                self.near = all;
            }
            Event::Asked(o) => {
                if o.proven {
                    self.proven.insert(o.from.id.clone());
                }
                self.asks.push((o, !quiet));
            }
            Event::Withdrawn(id) => self.asks.retain(|a| a.0.id != id),
            Event::Moves(m) => {
                self.asks.retain(|a| a.0.id != m.id);
                match self.moves.iter_mut().find(|x| x.id == m.id) {
                    Some(old) => *old = m,
                    None => self.moves.push(m),
                }
            }
            Event::Over { id, out, with, end, paths, text } => {
                let moved = self.moves.iter().any(|m| m.id == id);
                self.moves.retain(|m| m.id != id);
                self.asks.retain(|a| a.0.id != id);
                let sent = if out { self.sent.remove(&with.id) } else { None };
                let word = |s: &str| Some(Told::Word(with.name.clone(), s.into()));
                return match (end, sent) {
                    (End::Arrived, Some((load, _))) => Some(Told::Word(title(&load), tr("Sent to {}").replace("{}", &with.name))),
                    (End::Arrived, None) if !out => match text {
                        Some(t) => Some(Told::Text(t, with.name)),
                        None => self.arrived(&paths, with.name).map(Told::Files),
                    },
                    (End::Pin, Some((load, tried))) => {
                        self.pin = Some((with.id.clone(), load));
                        self.open = Some(with.id);
                        Some(Told::Pin(with.name, if tried { tr("The PIN was wrong") } else { tr("Wants a PIN") }))
                    }
                    (End::Declined, _) if out => word(tr("Declined")),
                    (End::Busy, _) if out => word(tr("Busy with something else")),
                    (End::Lost, _) => word(tr("The connection was lost")),
                    (End::Cancelled, _) if moved => word(tr("Cancelled")),
                    _ => None,
                };
            }
            Event::Failed => self.failed = true,
        }
        None
    }
}

pub fn own_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}
fn name(c: &config::Share) -> String {
    if c.name.is_empty() {
        own_name()
    } else {
        c.name.clone()
    }
}
fn trusted(c: &config::Share) -> Vec<String> {
    c.trusted.iter().map(|t| t.id.clone()).collect()
}
pub fn start(link: &Link, c: &config::Share) -> Service {
    let places = Places { kept: util::data_dir().join(KEPT), downloads: util::downloads() };
    share::start(Net::default(), places, name(c), trusted(c), link.post(Msg::Share))
}

impl App {
    fn tell_share(&self, c: Cmd) {
        if let Some(s) = &self.to.share {
            s.tell(c);
        }
    }
    pub fn share_switched(&mut self, was: &config::Share) {
        let now = self.st.cfg.share.clone();
        if now.on != self.to.share.is_some() {
            self.to.share = now.on.then(|| start(&self.link, &now));
            self.st.share = Shares::default();
            self.share_changed();
            return;
        }
        if was.name != now.name {
            self.tell_share(Cmd::Name(name(&now)));
        }
        if was.trusted != now.trusted {
            self.tell_share(Cmd::Trust(trusted(&now)));
            self.share_changed();
        }
    }
    fn share_changed(&mut self) {
        self.dirty |= topic::TOOLS | topic::VIEW | topic::TURN | topic::PILL | topic::NOTES;
    }
    pub fn share_look(&mut self) {
        if self.panel() != Some(&What::Widget(Island::Share)) {
            self.cancel(Tick::Share);
            self.st.share.held = None;
        } else if !self.waiting(Tick::Share) {
            self.after(Tick::Share, 0);
        }
    }
    pub fn share_announce(&self) {
        self.tell_share(Cmd::Look);
    }
    pub fn share_tick(&mut self) {
        self.share_announce();
        self.after(Tick::Share, LOOKS);
    }

    pub fn share(&mut self, e: Event) {
        if self.to.share.is_none() {
            return;
        }
        match &e {
            Event::Moves(m) if self.st.share.moves.iter().any(|x| x.id == m.id) => self.dirty |= topic::TOOLS,
            _ => self.share_changed(),
        }
        if let Event::Asked(o) = &e {
            crate::uia::announce(self, &pair(&o.from.name, view::wants(o)));
        }
        let quiet = self.quiet();
        match self.st.share.hear(e, quiet) {
            Some(Told::Word(title, body)) => self.say(&title, &body),
            Some(Told::Pin(name, body)) => self.share_says(&name, body, To::Widget(Island::Share)),
            Some(Told::Files(a)) => self.share_says(&a.name, &tr("From {}, in Downloads").replace("{}", &a.from), To::File(a.opens)),
            Some(Told::Text(text, from)) => self.text_came(text, &from),
            None => {}
        }
    }
    fn share_says(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = to;
        }
    }

    pub fn share_do(&mut self, what: Do, monitor: isize) {
        self.share_changed();
        match what {
            Do::Open(id) => {
                self.set_field(None);
                let s = &mut self.st.share;
                s.pin = None;
                match s.held.take() {
                    Some(load) => self.share_send(id, load, None),
                    None => s.open = Some(id).filter(|id| s.open.as_ref() != Some(id)),
                }
            }
            Do::Files(id) => self.share_pick(id, monitor, crate::pick::files),
            Do::Folder(id) => self.share_pick(id, monitor, || crate::pick::folder().into_iter().collect()),
            Do::Clip(id) => match clipboard::read_text(self.link_host()) {
                Some(t) => self.share_send(id, Load::Text(t), None),
                None => self.say(tr("No text was copied"), ""),
            },
            Do::Trust(id, true) => {
                if let Some(name) = self.st.share.near.iter().find(|d| d.id == id).map(|d| d.name.clone()) {
                    self.set(|c| c.share.trust(Trusted { id, name }));
                }
            }
            Do::Trust(id, false) => self.set(|c| c.share.distrust(&id)),
            Do::Answer(id, yes) => {
                self.st.share.asks.retain(|a| a.0.id != id);
                self.tell_share(Cmd::Answer(id, yes));
            }
            Do::Cancel(id) => {
                self.st.share.moves.retain(|m| m.id != id);
                self.tell_share(Cmd::Cancel(id));
            }
            Do::LetGo => self.st.share.held = None,
        }
    }
    fn share_pick(&mut self, id: String, monitor: isize, pick: fn() -> Vec<String>) {
        self.close(false);
        let link = self.link.clone();
        util::thread("share-pick", move || {
            if let Some(load) = load(pick(), None) {
                link.send(Msg::ToShare(Some(id), monitor, load));
            }
        });
    }
    pub fn share_drop(&mut self, to: Option<String>, monitor: isize, files: Vec<String>, pictures: Vec<Vec<u8>>, text: Option<String>) {
        if !files.is_empty() || pictures.is_empty() {
            if let Some(load) = load(files, text) {
                self.share_give(to, monitor, load);
            }
            return;
        }
        let link = self.link.clone();
        util::thread("share-pictures", move || {
            let path = |c: jobs::Copied| if let StashKind::Image(p) = c.kind { Some(p) } else { None };
            let files: Vec<String> = jobs::decoded(&pictures).into_iter().filter_map(path).collect();
            files.iter().for_each(|f| vault::lend(f));
            if let Some(load) = load(files, text) {
                link.send(Msg::ToShare(to, monitor, load));
            }
        });
    }
    pub fn share_give(&mut self, to: Option<String>, monitor: isize, load: Load) {
        if self.to.share.is_none() {
            return;
        }
        match to {
            Some(id) => self.share_send(id, load, None),
            None => {
                self.open(What::Widget(Island::Share), Some(monitor), None);
                (self.st.share.held, self.st.share.open) = (Some(load), None);
            }
        }
        self.share_changed();
    }
    fn share_send(&mut self, to: String, load: Load, pin: Option<String>) {
        let s = &mut self.st.share;
        if s.sent.contains_key(&to) {
            let name = s.near.iter().find(|d| d.id == to).map_or(String::new(), |d| d.name.clone());
            return self.say(&name, tr("Busy with something else"));
        }
        (s.held, s.open, s.pin) = (None, None, None);
        s.sent.insert(to.clone(), (load.clone(), pin.is_some()));
        self.tell_share(Cmd::Send { to, load, pin });
    }
    pub fn share_submit(&mut self, f: ShareField) {
        let pin = self.st.draft(Field::Share(ShareField::Pin)).trim().to_string();
        if f == ShareField::Name || pin.is_empty() {
            return self.set_field(None);
        }
        self.set_field(None);
        self.st.drafts.remove(&Field::Share(ShareField::Pin));
        if let Some((to, load)) = self.st.share.pin.take() {
            self.share_send(to, load, Some(pin));
        }
        self.share_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::share::Kind;

    fn device(id: &str) -> Device {
        Device { id: id.into(), name: format!("Device {id}"), model: String::new(), kind: Kind::Phone }
    }
    fn offer(id: u64, proven: bool) -> Event {
        Event::Asked(Offer { id, from: device("a"), proven, files: vec![("a.jpg".into(), 5)], text: None })
    }
    fn moves(id: u64, done: u64) -> Event {
        Event::Moves(Move { id, out: false, with: device("a"), name: "a.jpg".into(), file: 0, files: 1, done, all: 10 })
    }
    fn over(id: u64, out: bool, end: End, paths: &[&str], text: Option<&str>) -> Event {
        Event::Over { id, out, with: device("a"), end, paths: paths.iter().map(PathBuf::from).collect(), text: text.map(String::from) }
    }
    fn word(title: &str, body: &str) -> Option<Told> {
        Some(Told::Word(title.into(), body.into()))
    }

    #[test]
    fn a_question_leaves_when_it_is_withdrawn_or_answered_elsewhere() {
        let mut s = Shares::default();
        s.hear(offer(1, false), true);
        assert!(s.ask().is_none() && s.asks.len() == 1, "quiet: only the panel shows it");
        s.hear(offer(2, true), false);
        assert_eq!(s.ask().map(|o| o.id), Some(2));
        assert_eq!(s.proven, BTreeSet::from(["a".to_string()]));
        s.hear(Event::Withdrawn(2), false);
        assert!(s.ask().is_none());
        s.hear(moves(1, 0), false);
        assert!(s.asks.is_empty() && s.moves.len() == 1);
    }
    #[test]
    fn what_moves_is_counted_until_it_is_over() {
        let mut s = Shares::default();
        assert_eq!(s.progress(), None);
        s.hear(moves(1, 0), false);
        s.hear(moves(2, 0), false);
        s.hear(moves(2, 10), false);
        assert_eq!((s.moves.len(), s.progress()), (2, Some(0.5)));
        assert_eq!(s.hear(over(1, false, End::Cancelled, &[], None), false), word("Device a", "Cancelled"));
        assert_eq!(s.hear(over(1, false, End::Cancelled, &[], None), false), None);
        assert_eq!(s.hear(over(2, false, End::Lost, &[], None), false), word("Device a", "The connection was lost"));
        assert_eq!(s.progress(), None);
    }
    #[test]
    fn five_arrivals_are_remembered() {
        let mut s = Shares::default();
        for i in 0..7 {
            s.hear(over(i, false, End::Arrived, &[&format!("C:\\Down\\{i}.jpg")], None), false);
        }
        assert_eq!(s.lately.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["6.jpg", "5.jpg", "4.jpg", "3.jpg", "2.jpg"]);
        s.hear(over(8, false, End::Arrived, &["C:\\Down\\a", "C:\\Down\\b"], None), false);
        let last = &s.lately[0];
        assert_eq!((last.name.as_str(), last.opens.as_str(), last.shows.as_str()), ("2 files", "C:\\Down", "C:\\Down\\a"));
        assert_eq!(s.hear(over(9, false, End::Arrived, &[], Some("hi")), false), Some(Told::Text("hi".into(), "Device a".into())));
        assert_eq!(s.lately.len(), LATELY);
    }
    #[test]
    fn a_wanted_pin_keeps_what_was_to_be_sent() {
        let mut s = Shares::default();
        let load = Load::Files(vec!["C:\\a.jpg".into()]);
        for (tried, says) in [(false, "Wants a PIN"), (true, "The PIN was wrong")] {
            s.sent.insert("a".into(), (load.clone(), tried));
            assert_eq!(s.hear(over(1, true, End::Pin, &[], None), false), Some(Told::Pin("Device a".into(), says)));
            assert_eq!((&s.pin, &s.open), (&Some(("a".into(), load.clone())), &Some("a".into())));
        }
        s.sent.insert("a".into(), (load, true));
        assert_eq!(s.hear(over(2, true, End::Arrived, &[], None), false), word("a.jpg", "Sent to Device a"));
        assert!(s.sent.is_empty());
        assert_eq!(s.hear(over(3, true, End::Declined, &[], None), false), word("Device a", "Declined"));
        assert_eq!(s.hear(over(4, false, End::Declined, &[], None), false), None, "that was the answer given here");
    }
    #[test]
    fn a_drop_without_anything_sends_nothing() {
        assert_eq!(load(vec![], Some("  ".into())), None);
        assert_eq!(load(vec![], Some("hi".into())), Some(Load::Text("hi".into())));
        assert_eq!(load(vec!["C:\\a".into()], Some("hi".into())), Some(Load::Files(vec!["C:\\a".into()])));
    }
}
