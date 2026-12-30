use crate::app::App;
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::codes;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::mail::{Account, Mail, Wrong};
use smooth_platform::mail::{self, Cmd, Event, Service, Status};
use smooth_platform::{notify, util};
use std::collections::BTreeMap;
use std::sync::Arc;

const NEWS: i64 = 10 * 60;
const TOLD_MOST: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MailField {
    Address,
    Server,
    Password,
    Again,
}
impl MailField {
    pub fn secret(self) -> bool {
        matches!(self, MailField::Password | MailField::Again)
    }
}

pub type Key = (String, u32);

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Open(Key),
    Back,
    Seen(Key, bool),
    Add,
    Remove(String),
}

#[derive(Default)]
pub struct Mailbox {
    pub mails: Vec<Mail>,
    pub unread: usize,
    pub status: Status,
}
pub struct Opened {
    pub key: Key,
    pub mail: Mail,
    pub text: Option<Option<String>>,
}
#[derive(Default)]
pub struct Mails {
    pub boxes: BTreeMap<String, Mailbox>,
    pub open: Option<Opened>,
}
impl Mails {
    pub fn unread(&self) -> usize {
        self.boxes.values().map(|b| b.unread).sum()
    }
    pub fn all(&self) -> Vec<(&String, &Mail)> {
        let mut v: Vec<_> = self.boxes.iter().flat_map(|(a, b)| b.mails.iter().map(move |m| (a, m))).collect();
        v.sort_by_key(|(_, m)| std::cmp::Reverse((m.at, m.uid)));
        v
    }
    pub fn refused(&self) -> Option<&String> {
        self.boxes.iter().find(|(_, b)| b.status == Status::Refused).map(|b| b.0)
    }
    fn get(&mut self, (address, uid): &Key) -> Option<&mut Mail> {
        self.boxes.get_mut(address)?.mails.iter_mut().find(|m| m.uid == *uid)
    }
    fn mark(&mut self, key: &Key, seen: bool) -> bool {
        if let Some(o) = self.open.as_mut().filter(|o| o.key == *key) {
            o.mail.seen = seen;
        }
        let Some(m) = self.get(key).filter(|m| m.seen != seen) else { return false };
        m.seen = seen;
        if let Some(b) = self.boxes.get_mut(&key.0) {
            b.unread = if seen { b.unread.saturating_sub(1) } else { b.unread + 1 };
        }
        true
    }
}

#[derive(Default)]
pub struct Posts {
    all: BTreeMap<String, (u64, Account, Service)>,
    last: u64,
}
impl Posts {
    fn tell(&self, address: &str, c: Cmd) {
        if let Some((_, _, s)) = self.all.get(address) {
            s.tell(c);
        }
    }
    fn start(&mut self, link: &Link, account: &Account) {
        self.last += 1;
        let (n, link, address) = (self.last, link.clone(), account.address.clone());
        let service = mail::start(account.clone(), Default::default(), Arc::new(move |e| link.send(Msg::Mail(n, address.clone(), e))));
        self.all.insert(account.address.clone(), (n, account.clone(), service));
    }
}

impl App {
    pub fn mail_switched(&mut self) {
        let accounts = &self.st.cfg.mail.accounts;
        self.to.mail.all.retain(|_, (_, a, _)| accounts.contains(a));
        let all = &self.to.mail.all;
        self.st.mail.boxes.retain(|a, _| all.contains_key(a));
        if self.st.mail.open.as_ref().is_some_and(|o| !all.contains_key(&o.key.0)) {
            self.st.mail.open = None;
        }
        for a in accounts {
            if !self.to.mail.all.contains_key(&a.address) {
                self.to.mail.start(&self.link, a);
                self.st.mail.boxes.insert(a.address.clone(), Mailbox::default());
            }
        }
    }
    pub fn mail_wake(&self) {
        self.to.mail.all.values().for_each(|(_, _, s)| s.tell(Cmd::Wake));
    }

    pub fn mail(&mut self, n: u64, address: String, e: Event) {
        if self.to.mail.all.get(&address).is_none_or(|s| s.0 != n) {
            return;
        }
        self.dirty |= topic::TOOLS | topic::VIEW | topic::TURN;
        let Some(b) = self.st.mail.boxes.get_mut(&address) else { return };
        match e {
            Event::Status(s) => {
                b.status = s;
                if s == Status::Refused {
                    self.say(&address, tr("The password was not accepted"));
                }
            }
            Event::List { mails, unread, fresh } => {
                (b.mails, b.unread) = (mails, unread);
                let since = util::now() - NEWS;
                let new: Vec<Mail> = b.mails.iter().filter(|m| fresh.contains(&m.uid) && m.at >= since).take(TOLD_MOST).cloned().collect();
                if let Some(o) = self.st.mail.open.as_mut().filter(|o| o.key.0 == address) {
                    if let Some(m) = b.mails.iter().find(|m| m.uid == o.key.1) {
                        o.mail.seen = m.seen;
                    }
                }
                for m in new.into_iter().rev() {
                    self.mail_came(&address, m);
                }
            }
            Event::Text(uid, text) => {
                if let Some(o) = self.st.mail.open.as_mut().filter(|o| o.key == (address, uid)) {
                    o.text = Some(text);
                }
            }
        }
    }
    fn mail_came(&mut self, address: &str, m: Mail) {
        let note = notify::Note { id: 0, app: address.into(), aumid: String::new(), title: m.from.clone(), body: m.told(), at: m.at, face: None, click: None, source: None, tray: None, asks: false };
        let code = self.st.cfg.alerts.codes && codes::find(&format!("{}\n{}", note.title, note.body)).is_some();
        if !code && !self.st.cfg.mail.tell {
            return;
        }
        let same = |t: &Toast| t.to == To::Sender && t.note.id == 0 && t.note.app == address;
        self.toast(note);
        if let Some(t) = self.st.toast.as_mut().filter(|t| same(t)) {
            t.to = To::Mail((address.into(), m.uid));
        }
    }

    pub fn mail_do(&mut self, what: Do, monitor: isize) {
        self.dirty |= topic::TOOLS | topic::VIEW | topic::TURN;
        match what {
            Do::Open(key) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Mail(key.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if self.panel() != Some(&What::Widget(Island::Mail)) {
                    self.open(What::Widget(Island::Mail), Some(monitor), None);
                }
                let Some(mail) = self.st.mail.get(&key).cloned() else { return };
                self.to.mail.tell(&key.0, Cmd::Text(key.1));
                self.st.mail.open = Some(Opened { key: key.clone(), mail, text: None });
                self.mail_seen(&key, true);
            }
            Do::Back => self.st.mail.open = None,
            Do::Seen(key, seen) => self.mail_seen(&key, seen),
            Do::Add => self.mail_add(),
            Do::Remove(address) => {
                mail::forget_password(&address);
                self.set(|c| c.mail.accounts.retain(|a| a.address != address));
            }
        }
    }
    fn mail_seen(&mut self, key: &Key, seen: bool) {
        if self.st.mail.mark(key, seen) {
            self.to.mail.tell(&key.0, Cmd::Seen(key.1, seen));
        }
    }

    pub fn mail_submit(&mut self, f: MailField) {
        let next = match f {
            MailField::Address => match self.st.mail_draft() {
                Err(Wrong::Server) => MailField::Server,
                Err(Wrong::Address) => return self.say(tr("This address does not look right"), ""),
                Err(Wrong::Microsoft) => return,
                Ok(_) => MailField::Password,
            },
            MailField::Server => MailField::Password,
            MailField::Password => return self.mail_add(),
            MailField::Again => {
                let account = self.st.mail.refused().and_then(|a| self.st.cfg.mail.accounts.iter().find(|x| x.address == *a)).cloned();
                if let Some(a) = account {
                    self.mail_keep(a, MailField::Again);
                }
                return;
            }
        };
        self.set_field(Some(Field::Mail(next)));
    }
    fn mail_add(&mut self) {
        match self.st.mail_draft() {
            Ok(a) => {
                if self.mail_keep(a.clone(), MailField::Password) {
                    for f in [MailField::Address, MailField::Server] {
                        self.st.drafts.insert(Field::Mail(f), TextBox::default());
                    }
                    self.set(|c| {
                        c.mail.accounts.retain(|x| x.address != a.address);
                        c.mail.accounts.push(a);
                    });
                }
            }
            Err(Wrong::Server) => self.set_field(Some(Field::Mail(MailField::Server))),
            Err(_) => self.mail_submit(MailField::Address),
        }
    }
    fn mail_keep(&mut self, a: Account, from: MailField) -> bool {
        let secret = a.password(self.st.draft(Field::Mail(from)));
        if secret.is_empty() {
            self.set_field(Some(Field::Mail(from)));
            return false;
        }
        if !mail::keep_password(&a, &secret) {
            self.say(tr("Windows could not keep the password"), "");
            return false;
        }
        self.set_field(None);
        self.st.drafts.remove(&Field::Mail(from));
        self.to.mail.tell(&a.address, Cmd::Password);
        self.dirty |= topic::EDIT | topic::VIEW;
        true
    }
}

impl State {
    pub fn mail_draft(&self) -> Result<Account, Wrong> {
        Account::new(self.draft(Field::Mail(MailField::Address)), self.draft(Field::Mail(MailField::Server)))
    }
}
