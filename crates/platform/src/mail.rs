use crate::tls::{self, KnownHost, Roots, PATIENCE};
use crate::{util, vault, Post};
use smooth_core::mail::imap::{self, Count, Item, Reply, Verdict};
use smooth_core::mail::{mime, Account, Mail, Secret, LISTED, MAIL_MOST, PREVIEW_MOST};
use std::collections::BTreeMap;
use std::io::{self, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Globalization::MultiByteToWideChar;

const PORT: u16 = 993;
const PLACES_MOST: usize = 4;
const REPLIES_MOST: usize = 10_000;
const ANSWER: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(25 * 60);
const LOOK: Duration = Duration::from_secs(5 * 60);
const SETTLE: Duration = Duration::from_secs(1);
const STEADY: Duration = Duration::from_secs(5 * 60);
const DOUBTS_MOST: u32 = 2;
const AGAIN: [u64; 5] = [5, 30, 120, 600, 1800];
const ALIVE: i32 = 300;
const KIND: &str = "mail";
const FIELDS: &str = "FROM SUBJECT CONTENT-TYPE CONTENT-TRANSFER-ENCODING CONTENT-DISPOSITION";

pub fn keep_password(a: &Account, s: &Secret) -> bool {
    vault::keep(KIND, &a.address, s).is_ok()
}
pub fn forget_password(address: &str) {
    vault::forget(KIND, address);
}
pub fn forget_passwords() {
    vault::forget_all(KIND);
}

type Ask = Box<dyn Fn(&Account) -> Option<Secret> + Send>;
pub struct Net {
    at: Option<SocketAddr>,
    roots: Roots,
    password: Ask,
}
impl Default for Net {
    fn default() -> Self {
        Net { at: None, roots: Roots::windows(), password: Box::new(|a| vault::recall(KIND, &a.address)) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Connecting,
    Here,
    Away,
    Refused,
    Stranger,
}

#[derive(Debug)]
pub enum Event {
    Status(Status),
    List { mails: Vec<Mail>, unread: usize, fresh: Vec<u32> },
    Text(u32, Option<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Text(u32),
    Seen(u32, bool),
    Password,
    Wake,
}
enum In {
    Cmd(Cmd),
    Reply(u64, Reply),
    Down(u64),
    Stop,
}

pub struct Service(Sender<In>);
impl Service {
    pub fn tell(&self, c: Cmd) {
        let _ = self.0.send(In::Cmd(c));
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.send(In::Stop);
    }
}

pub fn start(account: Account, net: Net, post: Post<Event>) -> Service {
    let (tx, rx) = channel();
    let own = tx.clone();
    util::thread("mail", move || {
        let w = Worker {
            account,
            net,
            post,
            tx: own,
            rx,
            session: 0,
            to: None,
            tags: 0,
            exists: 0,
            news: false,
            wishes: vec![],
            known: BTreeMap::new(),
            order: vec![],
            validity: None,
            top: None,
            status: None,
            doubts: 0,
        };
        w.run();
    });
    Service(tx)
}

enum End {
    Stop,
    Refused,
    Stranger,
    Trouble,
}
impl From<io::Error> for End {
    fn from(e: io::Error) -> End {
        if e.kind() == io::ErrorKind::PermissionDenied {
            End::Stranger
        } else {
            End::Trouble
        }
    }
}
enum Up {
    Rested,
    Called,
}
type Step<T> = Result<T, End>;

struct Worker {
    account: Account,
    net: Net,
    post: Post<Event>,
    tx: Sender<In>,
    rx: Receiver<In>,
    session: u64,
    to: Option<tls::Writer<KnownHost>>,
    tags: u32,
    exists: u32,
    news: bool,
    wishes: Vec<Cmd>,
    known: BTreeMap<u32, Mail>,
    order: Vec<u32>,
    validity: Option<String>,
    top: Option<u32>,
    status: Option<Status>,
    doubts: u32,
}
struct Answer {
    verdict: Verdict,
    code: String,
    data: Vec<Vec<Item>>,
    codes: Vec<String>,
}

fn wide(page: u32, b: &[u8]) -> Option<String> {
    if b.is_empty() {
        return Some(String::new());
    }
    unsafe {
        let n = MultiByteToWideChar(page, Default::default(), b, None);
        let mut w = vec![0u16; usize::try_from(n).ok().filter(|n| *n > 0)?];
        let n = MultiByteToWideChar(page, Default::default(), b, Some(&mut w));
        Some(String::from_utf16_lossy(&w[..n as usize]))
    }
}

impl Worker {
    fn run(mut self) {
        let mut step = 0;
        loop {
            self.show(Status::Connecting);
            let began = Instant::now();
            let end = match self.connected() {
                Err(e) => e,
                Ok(never) => match never {},
            };
            if let Some(to) = self.to.take() {
                to.cut();
            }
            self.give_up_wishes();
            match end {
                End::Stop => return,
                End::Refused => {
                    self.show(Status::Refused);
                    (step, self.doubts) = (0, 0);
                    if self.rest(None).is_none() {
                        return;
                    }
                }
                End::Stranger | End::Trouble => {
                    self.show(if matches!(end, End::Stranger) { Status::Stranger } else { Status::Away });
                    if began.elapsed() > STEADY {
                        step = 0;
                    }
                    let wait = Duration::from_secs(AGAIN[step]);
                    step = (step + 1).min(AGAIN.len() - 1);
                    match self.rest(Some(wait)) {
                        None => return,
                        Some(Up::Called) => step = 0,
                        Some(Up::Rested) => {}
                    }
                }
            }
        }
    }
    fn show(&mut self, s: Status) {
        let hidden = s == Status::Connecting && matches!(self.status, Some(Status::Away | Status::Stranger));
        if !hidden && self.status != Some(s) {
            self.status = Some(s);
            (self.post)(Event::Status(s));
        }
    }
    fn rest(&mut self, wait: Option<Duration>) -> Option<Up> {
        let until = wait.map(|w| Instant::now() + w);
        loop {
            let next = match until {
                Some(t) => self.rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(In::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => return Some(Up::Rested),
                Ok(In::Cmd(Cmd::Password)) => return Some(Up::Called),
                Ok(In::Cmd(Cmd::Wake)) if until.is_some() => return Some(Up::Called),
                Ok(In::Cmd(c @ (Cmd::Text(_) | Cmd::Seen(..)))) => {
                    self.wishes.push(c);
                    if until.is_some() {
                        return Some(Up::Rested);
                    }
                    self.give_up_wishes();
                }
                Ok(_) => {}
            }
        }
    }
    fn give_up_wishes(&mut self) {
        let lost = std::mem::take(&mut self.wishes);
        for c in &lost {
            if let Cmd::Text(uid) = c {
                (self.post)(Event::Text(*uid, None));
            }
        }
        if lost.iter().any(|c| matches!(c, Cmd::Seen(..))) {
            self.list(vec![], None);
        }
    }

    fn connected(&mut self) -> Step<std::convert::Infallible> {
        let password = (self.net.password)(&self.account).ok_or(End::Refused)?;
        let to = self.dial()?;
        self.to = Some(to);
        (self.exists, self.news) = (0, true);
        let Reply::Said { verdict: Verdict::Ok, .. } = self.reply(ANSWER)? else { return Err(End::Trouble) };
        let can = self.abilities()?;
        self.sign_in(&password, &can)?;
        drop(password);
        let idles = self.abilities()?.iter().any(|c| c == "IDLE");
        self.select()?;
        loop {
            while !self.wishes.is_empty() {
                let c = self.wishes[0].clone();
                self.fulfil(c)?;
                self.wishes.remove(0);
            }
            if std::mem::take(&mut self.news) {
                self.look()?;
                self.show(Status::Here);
            }
            self.wait(idles)?;
        }
    }
    fn dial(&mut self) -> Step<tls::Writer<KnownHost>> {
        let host = self.account.server.clone();
        let places: Vec<SocketAddr> = match self.net.at {
            Some(a) => vec![a],
            None => (host.as_str(), PORT).to_socket_addrs()?.take(PLACES_MOST).collect(),
        };
        let sock = places.iter().find_map(|a| TcpStream::connect_timeout(a, PATIENCE).ok()).ok_or(End::Trouble)?;
        tls::keep_alive(&sock, ALIVE);
        let (from, to) = tls::open_checked(sock, &host, &self.net.roots)?;
        from.patience(None)?;
        self.session += 1;
        let (n, tx) = (self.session, self.tx.clone());
        util::thread("mail-in", move || {
            let mut from = BufReader::new(from);
            while let Ok(r) = imap::read(&mut from) {
                if tx.send(In::Reply(n, r)).is_err() {
                    return;
                }
            }
            let _ = tx.send(In::Down(n));
        });
        Ok(to)
    }

    fn next(&mut self, wait: Duration) -> Step<Option<Reply>> {
        let until = Instant::now() + wait;
        loop {
            match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(In::Reply(n, r)) if n == self.session => {
                    if let Reply::Data(d) = &r {
                        match imap::count(d) {
                            Some(Count::Exists(n)) => (self.exists, self.news) = (n, true),
                            Some(Count::Gone) => (self.exists, self.news) = (self.exists.saturating_sub(1), true),
                            None => {}
                        }
                    }
                    if matches!(r, Reply::Said { tag: None, verdict: Verdict::Bye, .. }) {
                        return Err(End::Trouble);
                    }
                    return Ok(Some(r));
                }
                Ok(In::Down(n)) if n == self.session => return Err(End::Trouble),
                Ok(In::Stop) | Err(RecvTimeoutError::Disconnected) => return Err(End::Stop),
                Ok(In::Cmd(Cmd::Wake | Cmd::Password)) => self.news = true,
                Ok(In::Cmd(c)) => self.wishes.push(c),
                Ok(In::Reply(..) | In::Down(_)) => continue,
                Err(RecvTimeoutError::Timeout) => {}
            }
            return Ok(None);
        }
    }
    fn reply(&mut self, wait: Duration) -> Step<Reply> {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if let Some(r) = self.next(until.saturating_duration_since(Instant::now()))? {
                return Ok(r);
            }
        }
        Err(End::Trouble)
    }
    fn write(&mut self, line: &str) -> Step<()> {
        let to = self.to.as_mut().ok_or(End::Trouble)?;
        Ok(to.write_all(format!("{line}\r\n").as_bytes())?)
    }
    fn begin(&mut self, line: &str) -> Step<String> {
        self.tags += 1;
        let tag = format!("S{}", self.tags);
        self.write(&format!("{tag} {line}"))?;
        Ok(tag)
    }
    fn finish(&mut self, tag: &str, mut more: Option<String>) -> Step<Answer> {
        let (mut data, mut codes) = (vec![], vec![]);
        for _ in 0..REPLIES_MOST {
            match self.reply(ANSWER)? {
                Reply::Said { tag: Some(t), verdict, code } if t == tag => return Ok(Answer { verdict, code, data, codes }),
                Reply::Said { code, .. } => codes.push(code),
                Reply::Data(d) => data.push(d),
                Reply::More => match more.take() {
                    Some(l) => self.write(&l)?,
                    None => return Err(End::Trouble),
                },
            }
        }
        Err(End::Trouble)
    }
    fn ask(&mut self, line: &str) -> Step<Answer> {
        let tag = self.begin(line)?;
        let a = self.finish(&tag, None)?;
        if a.verdict == Verdict::Ok {
            Ok(a)
        } else {
            Err(End::Trouble)
        }
    }

    fn abilities(&mut self) -> Step<Vec<String>> {
        let a = self.ask("CAPABILITY")?;
        Ok(a.data.iter().filter_map(|d| imap::listed(d, "CAPABILITY")).flatten().map(str::to_ascii_uppercase).collect())
    }
    fn sign_in(&mut self, password: &Secret, can: &[String]) -> Step<()> {
        let user = &self.account.address;
        let (line, more) = if can.iter().any(|c| c == "AUTH=PLAIN") {
            ("AUTHENTICATE PLAIN".to_string(), Some(mime::to_base64(format!("\0{user}\0{}", password.reveal()).as_bytes())))
        } else {
            (format!("LOGIN {} {}", imap::quoted(user), imap::quoted(password.reveal())), None)
        };
        let tag = self.begin(&line)?;
        let a = match self.finish(&tag, more) {
            Err(End::Trouble) => {
                self.doubts += 1;
                return Err(if self.doubts < DOUBTS_MOST { End::Trouble } else { End::Refused });
            }
            a => a?,
        };
        self.doubts = 0;
        match a.verdict {
            Verdict::Ok => Ok(()),
            Verdict::No if imap::for_now(&a.code) => Err(End::Trouble),
            _ => Err(End::Refused),
        }
    }
    fn select(&mut self) -> Step<()> {
        let a = self.ask("SELECT INBOX")?;
        let validity = a.codes.iter().find_map(|c| c.strip_prefix("UIDVALIDITY ")).map(String::from);
        if validity != self.validity {
            self.known.clear();
            (self.validity, self.top) = (validity, None);
        }
        Ok(())
    }

    fn fetch(&mut self, line: &str) -> Step<Vec<imap::Fetched>> {
        Ok(self.ask(line)?.data.into_iter().filter_map(imap::fetched).collect())
    }
    fn look(&mut self) -> Step<()> {
        let mut here = vec![];
        if self.exists > 0 {
            let from = self.exists.saturating_sub(LISTED - 1).max(1);
            here = self.fetch(&format!("FETCH {from}:* (UID FLAGS)"))?;
            here.retain(|f| !f.deleted);
            here.sort_by_key(|f| std::cmp::Reverse(f.uid));
            here.dedup_by_key(|f| f.uid);
            here.truncate(LISTED as usize);
        }
        let missing: Vec<String> = here.iter().filter(|f| !self.known.contains_key(&f.uid)).map(|f| f.uid.to_string()).collect();
        if !missing.is_empty() {
            let line = format!("UID FETCH {} (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS ({FIELDS})] BODY.PEEK[TEXT]<0.{PREVIEW_MOST}>)", missing.join(","));
            for f in self.fetch(&line)? {
                if here.iter().any(|h| h.uid == f.uid) {
                    self.known.insert(f.uid, Mail::of(&f, wide));
                }
            }
        }
        self.known.retain(|uid, _| here.iter().any(|h| h.uid == *uid));
        for h in &here {
            if let Some(m) = self.known.get_mut(&h.uid) {
                m.seen = h.seen;
            }
        }
        self.order = here.iter().map(|h| h.uid).filter(|u| self.known.contains_key(u)).collect();
        let unread = self.ask("UID SEARCH UNSEEN")?.data.iter().filter_map(|d| imap::listed(d, "SEARCH")).flatten().count();
        let fresh = match self.top {
            Some(top) => self.order.iter().copied().filter(|u| *u > top && !self.known[u].seen).collect(),
            None => vec![],
        };
        self.top = Some(self.top.unwrap_or(0).max(self.order.first().copied().unwrap_or(0)));
        self.list(fresh, Some(unread));
        Ok(())
    }
    fn list(&self, fresh: Vec<u32>, unread: Option<usize>) {
        let mails: Vec<Mail> = self.order.iter().filter_map(|u| self.known.get(u)).cloned().collect();
        let unread = unread.unwrap_or_else(|| mails.iter().filter(|m| !m.seen).count());
        (self.post)(Event::List { mails, unread, fresh });
    }
    fn fulfil(&mut self, c: Cmd) -> Step<()> {
        match c {
            Cmd::Text(uid) => {
                let got = self.fetch(&format!("UID FETCH {uid} (UID BODY.PEEK[]<0.{MAIL_MOST}>)"))?;
                let text = got.iter().find(|f| f.uid == uid).map(|f| Mail::whole(&f.whole, wide));
                (self.post)(Event::Text(uid, text));
            }
            Cmd::Seen(uid, seen) => {
                self.ask(&format!("UID STORE {uid} {}FLAGS.SILENT (\\Seen)", if seen { '+' } else { '-' }))?;
                self.news = true;
            }
            Cmd::Password | Cmd::Wake => {}
        }
        Ok(())
    }

    fn wait(&mut self, idles: bool) -> Step<()> {
        if !self.wishes.is_empty() {
            return Ok(());
        }
        if self.news {
            return self.listen(SETTLE);
        }
        if !idles {
            self.listen(LOOK)?;
            self.news |= self.wishes.is_empty();
            if self.news {
                self.ask("NOOP")?;
            }
            return Ok(());
        }
        let tag = self.begin("IDLE")?;
        loop {
            match self.reply(ANSWER)? {
                Reply::More => break,
                Reply::Said { tag: Some(t), .. } if t == tag => return Err(End::Trouble),
                _ => {}
            }
        }
        if !self.news && self.wishes.is_empty() {
            self.listen(IDLE)?;
        }
        self.write("DONE")?;
        let a = self.finish(&tag, None)?;
        self.news |= a.data.iter().any(|d| imap::is_fetch(d));
        Ok(())
    }
    fn listen(&mut self, most: Duration) -> Step<()> {
        let mut until = Instant::now() + most;
        let mut noticed = false;
        while Instant::now() < until {
            let r = self.next(until.saturating_duration_since(Instant::now()))?;
            self.news |= matches!(&r, Some(Reply::Data(d)) if imap::is_fetch(d));
            if !self.wishes.is_empty() {
                return Ok(());
            }
            if self.news && !noticed {
                noticed = true;
                until = Instant::now() + SETTLE;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
