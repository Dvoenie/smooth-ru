mod tls;

use crate::key::{self, Cert};
use crate::lan::{self, *};
use crate::{util, Post};
use smooth_core::phone::*;
use smooth_core::store;
use std::collections::HashSet;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tls::{Reader, Role, Writer, PATIENCE};

const GREETINGS_MOST: usize = 8;
const STRANGERS_MOST: usize = 8;
const ICONS_AT_ONCE: usize = 8;
const FILES_AT_ONCE: usize = 4;
const ICONS_KEPT: usize = 300;
const STRANGER_LINES: usize = 64;
const AGAIN: [u64; 4] = [5, 30, 120, 600];
const BIND_TRIES: usize = 10;
const ALIVE: i32 = 30;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone)]
pub struct Net {
    pub at: Ipv4Addr,
    pub udp: u16,
    pub tcp: RangeInclusive<u16>,
    pub files: RangeInclusive<u16>,
    pub everyone: SocketAddr,
}
impl Default for Net {
    fn default() -> Self {
        Net { at: Ipv4Addr::UNSPECIFIED, udp: *PORTS.start(), tcp: PORTS, files: FILE_PORTS, everyone: (Ipv4Addr::BROADCAST, *PORTS.start()).into() }
    }
}

#[derive(Clone)]
pub struct Places {
    pub kept: PathBuf,
    pub icons: PathBuf,
    pub downloads: PathBuf,
}

pub enum Cmd {
    Look(bool),
    Announce,
    Pair(String),
    Accept(String),
    Refuse(String),
    Forget(String),
    Say(String, Packet),
    Send(String, PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Phone {
    pub id: String,
    pub name: String,
    pub paired: bool,
    pub here: bool,
    pub key: Option<String>,
    pub wanted: bool,
}

#[derive(Debug)]
pub enum Event {
    Phones(Vec<Phone>),
    Heard(String, Heard, Option<PathBuf>),
    Received(PathBuf),
    Lost(String),
    Sent(String, bool),
    Changed(String),
    Refused(String),
    WrongClock(String),
    Failed,
}

struct Greeted {
    who: Identity,
    cert: Vec<u8>,
    ip: Ipv4Addr,
    from: BufReader<Reader>,
    to: Writer,
}
enum In {
    Cmd(Cmd),
    Seen(Identity, Ipv4Addr),
    Came(TcpStream, Ipv4Addr),
    Greeted(Box<Greeted>),
    Line(u64, Packet),
    Down(u64),
    Icon(u64, String, Note, Option<PathBuf>),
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

pub fn start(net: Net, places: Places, post: Post<Event>) -> Service {
    let (tx, rx) = channel();
    let own = tx.clone();
    util::thread("phone", move || {
        if Hub::open(net, places, post.clone(), own).map(|h| h.run(rx)).is_err() {
            post(Event::Failed);
        }
    });
    Service(tx)
}

struct Me {
    id: String,
    name: String,
    cert: Cert,
    public: Vec<u8>,
}

struct Link {
    n: u64,
    who: Identity,
    cert: Vec<u8>,
    ip: Ipv4Addr,
    to: Writer,
    pair: Pair,
    trusted: Arc<AtomicBool>,
    refused: bool,
}

struct Hub {
    net: Net,
    places: Places,
    post: Post<Event>,
    tx: Sender<In>,
    me: Arc<Me>,
    kept: Kept,
    udp: UdpSocket,
    tcp_port: u16,
    stop: Arc<AtomicBool>,
    links: Vec<Link>,
    last: u64,
    looking: bool,
    again: Option<(usize, Instant)>,
    told: HashSet<String>,
    icons: Vec<(u64, String, String)>,
    greeting: Arc<AtomicUsize>,
    fetching: Arc<AtomicUsize>,
    moving: Arc<AtomicUsize>,
    shown: Vec<Phone>,
}

fn stamp() -> i64 {
    util::now() * 1000
}
fn identity(kept: &mut Kept, at: &Path) -> io::Result<Me> {
    let (cert, new) = key::own(&mut kept.id, &mut kept.cert, &key::OURS)?;
    if new {
        kept.known.clear();
        store::save(at, kept)?;
    }
    Ok(Me { id: kept.id.clone(), name: std::env::var("COMPUTERNAME").unwrap_or_default(), public: cert.public().map_err(other)?, cert })
}

pub fn forget_key(at: &Path) {
    key::remove(&store::load::<Kept>(at).id, &key::OURS);
}

fn tidy_icons(dir: &Path) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    all.sort();
    for (_, p) in all.iter().rev().skip(ICONS_KEPT) {
        let _ = std::fs::remove_file(p);
    }
}

fn greet(me: &Me, mut sock: TcpStream, ip: Ipv4Addr, seen: Option<Identity>, welcome: impl Fn(&Identity) -> bool) -> io::Result<Greeted> {
    let no = || other("not for us");
    sock.set_read_timeout(Some(PATIENCE))?;
    sock.set_write_timeout(Some(PATIENCE))?;
    tls::keep_alive(&sock, ALIVE);
    let (who, role) = match seen {
        Some(who) => {
            sock.write_all(&introduce(&me.id, &me.name, None, Some(&who)).line(stamp()))?;
            (who, Role::Server)
        }
        None => {
            let until = Instant::now() + PATIENCE;
            let mut b = vec![];
            while b.last() != Some(&b'\n') {
                let mut one = [0u8];
                sock.read_exact(&mut one)?;
                b.push(one[0]);
                if b.len() > IDENTITY_MOST || Instant::now() > until {
                    return Err(no());
                }
            }
            let who = Identity::parse(&b).filter(|w| w.meant_for(&me.id) && w.id != me.id && welcome(w)).ok_or_else(no)?;
            (who, Role::Client)
        }
    };
    let (from, mut to, cert) = tls::open(sock, role, &me.cert)?;
    to.write_all(&introduce(&me.id, &me.name, None, None).line(stamp()))?;
    let mut from = BufReader::new(from);
    let sealed = line(&mut from, IDENTITY_MOST).and_then(|l| Identity::parse(&l)).filter(|s| who.same(s)).ok_or_else(no)?;
    from.get_ref().patience(None)?;
    Ok(Greeted { who: sealed, cert, ip, from, to })
}

fn fetch(me: &Me, ip: Ipv4Addr, port: u16, cert: &[u8]) -> io::Result<Reader> {
    let sock = TcpStream::connect_timeout(&(ip, port).into(), PATIENCE)?;
    let (from, _, peer) = tls::open(sock, Role::Client, &me.cert)?;
    if peer != cert {
        return Err(other("another certificate"));
    }
    Ok(from)
}

fn receive(me: &Me, from: (Ipv4Addr, Vec<u8>), payload: Option<Payload>, dir: &Path, name: &str, stop: &AtomicBool) -> io::Result<PathBuf> {
    if payload.and_then(|p| p.size).is_some_and(|s| s > FILE_MOST) {
        return Err(other("too big"));
    }
    let mut source = payload.map(|p| fetch(me, from.0, p.port, &from.1).map(|r| (r, p.size))).transpose()?;
    let (path, mut file) = free(dir, name, |p| std::fs::File::create_new(p))?;
    let done = source.as_mut().map_or(Ok(true), |(r, size)| copy(r, &mut file, size.unwrap_or(FILE_MOST), |_| !stop.load(SeqCst)).map(|n| size.is_none_or(|s| s == n)));
    drop(file);
    match done {
        Ok(true) => Ok(path),
        e => {
            let _ = std::fs::remove_file(&path);
            Err(e.err().unwrap_or_else(|| io::ErrorKind::UnexpectedEof.into()))
        }
    }
}

fn send(me: &Me, net: &Net, to: (Ipv4Addr, Vec<u8>), path: &Path, stop: &AtomicBool, tell: impl FnOnce(Packet)) -> io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata().map(|m| if m.is_file() { m.len() } else { 0 })?;
    if size == 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let door = listen(net.at, &net.files)?;
    tell(smooth_core::phone::file(&path.file_name().unwrap_or_default().to_string_lossy(), size, door.local_addr()?.port()));
    let until = Instant::now() + PATIENCE;
    let sock = loop {
        let (s, a) = accept(&door)?;
        if a.ip() == to.0 {
            break s;
        }
        if Instant::now() > until {
            return Err(io::ErrorKind::TimedOut.into());
        }
    };
    let (mut from, mut out, peer) = tls::open(sock, Role::Server, &me.cert)?;
    if peer != to.1 {
        return Err(other("another certificate"));
    }
    if copy(&mut file, &mut out, size, |_| !stop.load(SeqCst))? != size {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    out.finish();
    let _ = from.read(&mut [0u8]);
    Ok(())
}

impl Hub {
    fn open(net: Net, places: Places, post: Post<Event>, tx: Sender<In>) -> io::Result<Hub> {
        let mut kept: Kept = store::load(&places.kept);
        let me = Arc::new(identity(&mut kept, &places.kept)?);
        tidy_icons(&places.icons);
        let door = listen(net.at, &net.tcp)?;
        let tcp_port = door.local_addr()?.port();
        let ear = (0..BIND_TRIES).find_map(|i| {
            if i > 0 {
                std::thread::sleep(BIND_WAIT);
            }
            UdpSocket::bind((net.at, net.udp)).ok()
        });
        let stop = Arc::new(AtomicBool::new(false));
        let udp = match &ear {
            Some(u) => u.try_clone()?,
            None => UdpSocket::bind((net.at, 0))?,
        };
        udp.set_broadcast(true)?;
        if let Some(ear) = ear {
            let (tx, ports, own) = (tx.clone(), net.tcp.clone(), me.id.clone());
            let mut pace = Pace::default();
            lan::hear("phone-udp", ear, stop.clone(), move |b, from| {
                let Some(who) = Identity::parse(b).filter(|w| w.id != own && w.port.is_some_and(|p| ports.contains(&p))) else { return };
                if pace.allows(*from.ip()) {
                    let _ = tx.send(In::Seen(who, *from.ip()));
                }
            });
        }
        {
            let (tx, mut pace) = (tx.clone(), Pace::default());
            lan::host("phone-tcp", door, stop.clone(), move |sock, ip| {
                if pace.allows(ip) {
                    let _ = tx.send(In::Came(sock, ip));
                }
            });
        }
        Ok(Hub {
            net,
            places,
            post,
            tx,
            me,
            kept,
            udp,
            tcp_port,
            stop,
            links: vec![],
            last: 0,
            looking: false,
            again: None,
            told: HashSet::new(),
            icons: vec![],
            greeting: Arc::default(),
            fetching: Arc::default(),
            moving: Arc::default(),
            shown: vec![],
        })
    }

    fn run(mut self, rx: Receiver<In>) {
        self.search();
        self.show();
        loop {
            let due = self.links.iter().filter_map(|l| l.pair.until()).min().map(|u| Duration::from_secs((u - util::now()).max(0) as u64));
            let again = self.again.map(|(_, t)| t.saturating_duration_since(Instant::now()));
            let next = match [due, again].into_iter().flatten().min() {
                Some(d) => rx.recv_timeout(d.max(BIND_WAIT)),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(In::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(m) => self.take(m),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.stop.store(true, SeqCst);
        self.links.iter().for_each(|l| l.to.cut());
        if let Ok(a) = self.udp.local_addr() {
            let _ = self.udp.send_to(&[0], (home(self.net.at), a.port()));
        }
        knock(self.net.at, self.tcp_port);
    }

    fn tick(&mut self) {
        let now = util::now();
        let mut over = vec![];
        for l in &mut self.links {
            let asked = matches!(l.pair, Pair::Asked { .. });
            if l.pair.expire(now) && asked {
                over.push(l.n);
            }
        }
        for n in over {
            self.refuse(n);
        }
        match self.again {
            Some(_) if self.kept.known.iter().all(|k| self.link(&k.id).is_some()) => self.again = None,
            Some((i, t)) if t <= Instant::now() => {
                self.announce();
                self.again = AGAIN.get(i + 1).map(|s| (i + 1, Instant::now() + Duration::from_secs(*s)));
            }
            _ => {}
        }
        self.show();
    }

    fn search(&mut self) {
        self.announce();
        self.again = Some((0, Instant::now() + Duration::from_secs(AGAIN[0])));
    }
    fn announce(&self) {
        if self.kept.known.is_empty() && !self.looking {
            return;
        }
        let hello = introduce(&self.me.id, &self.me.name, Some(self.tcp_port), None).line(stamp());
        let known = self.kept.known.iter().filter_map(|k| k.at).map(|ip| SocketAddr::from((ip, self.net.everyone.port())));
        for a in known.chain([self.net.everyone]) {
            let _ = self.udp.send_to(&hello, a);
        }
    }

    fn show(&mut self) {
        let mut all: Vec<Phone> = self.kept.known.iter().map(|k| Phone { id: k.id.clone(), name: k.name.clone(), paired: true, here: false, key: None, wanted: false }).collect();
        for l in &self.links {
            let key = l.pair.stamp().and_then(|s| Some(util::sha256(&seal(&self.me.public, &Cert::read(&l.cert).ok()?.public().ok()?, s)).get(..8)?.to_uppercase()));
            let p = Phone { id: l.who.id.clone(), name: l.who.name.clone(), paired: l.pair == Pair::Paired, here: true, key, wanted: matches!(l.pair, Pair::Wanted { .. }) };
            match all.iter_mut().find(|a| a.id == p.id) {
                Some(a) => *a = p,
                None => all.push(p),
            }
        }
        if all != self.shown {
            self.shown.clone_from(&all);
            (self.post)(Event::Phones(all));
        }
    }

    fn link(&self, id: &str) -> Option<&Link> {
        self.links.iter().find(|l| l.who.id == id && l.pair == Pair::Paired)
    }
    fn with(&mut self, id: &str) -> Option<&mut Link> {
        self.links.iter_mut().find(|l| l.who.id == id)
    }
    fn say(&mut self, n: u64, p: &Packet) {
        let Some(l) = self.links.iter_mut().find(|l| l.n == n) else { return };
        if l.to.write_all(&p.line(stamp())).is_err() {
            self.down(n);
        }
    }
    fn refuse(&mut self, n: u64) {
        let Some(l) = self.links.iter_mut().find(|l| l.n == n) else { return };
        l.trusted.store(false, SeqCst);
        let no = l.pair.refuse();
        self.say(n, &no);
    }
    fn down(&mut self, n: u64) {
        let Some(i) = self.links.iter().position(|l| l.n == n) else { return };
        let l = self.links.remove(i);
        l.to.cut();
        if l.pair == Pair::Paired {
            self.icons.retain(|(_, id, _)| *id != l.who.id);
            self.again = Some((0, Instant::now() + Duration::from_secs(AGAIN[0])));
        }
    }
    fn forget(&mut self, id: &str) {
        let before = self.kept.known.len();
        self.kept.known.retain(|k| k.id != id);
        if self.kept.known.len() != before {
            self.save();
        }
    }
    fn save(&self) {
        let _ = store::save(&self.places.kept, &self.kept);
    }
    fn paired(&mut self, n: u64) {
        let Some(l) = self.links.iter().find(|l| l.n == n) else { return };
        l.trusted.store(true, SeqCst);
        let known = Known { id: l.who.id.clone(), name: l.who.name.clone(), cert: hex(&l.cert), at: Some(l.ip) };
        if !self.kept.known.contains(&known) {
            self.kept.known.retain(|k| k.id != known.id);
            self.kept.known.push(known);
            self.save();
        }
        self.say(n, &all_notes());
    }

    fn take(&mut self, m: In) {
        match m {
            In::Cmd(c) => self.obey(c),
            In::Seen(who, ip) => {
                let welcome = self.kept.known.iter().any(|k| k.id == who.id) || self.looking && who.phone;
                if let Some(port) = who.port.filter(|_| welcome) {
                    self.greet(ip, Some(who), move || TcpStream::connect_timeout(&(ip, port).into(), PATIENCE));
                }
            }
            In::Came(sock, ip) => self.greet(ip, None, move || Ok(sock)),
            In::Greeted(g) => self.greeted(*g),
            In::Line(n, p) => self.line(n, p),
            In::Down(n) => self.down(n),
            In::Icon(n, id, note, path) => {
                if let Some(i) = self.icons.iter().position(|x| x.0 == n) {
                    self.icons.remove(i);
                    (self.post)(Event::Heard(id, Heard::Note(Box::new(note)), path));
                }
            }
            In::Stop => {}
        }
    }

    fn obey(&mut self, c: Cmd) {
        match c {
            Cmd::Look(on) => {
                self.looking = on;
                if on {
                    self.told.clear();
                    self.announce();
                } else {
                    let gone: Vec<u64> = self.links.iter().filter(|l| l.pair == Pair::Stranger).map(|l| l.n).collect();
                    gone.into_iter().for_each(|n| self.down(n));
                }
            }
            Cmd::Announce => self.search(),
            Cmd::Pair(id) => {
                let ask = self.with(&id).and_then(|l| Some((l.n, l.pair.ask(util::now())?)));
                if let Some((n, p)) = ask {
                    self.say(n, &p);
                }
            }
            Cmd::Accept(id) => {
                let yes = self.with(&id).and_then(|l| Some((l.n, l.pair.accept(util::now())?)));
                if let Some((n, p)) = yes {
                    self.say(n, &p);
                    self.paired(n);
                }
            }
            Cmd::Refuse(id) => {
                if let Some(n) = self.with(&id).map(|l| l.n) {
                    self.refuse(n);
                }
            }
            Cmd::Forget(id) => {
                self.forget(&id);
                if let Some(n) = self.with(&id).map(|l| l.n) {
                    self.refuse(n);
                }
            }
            Cmd::Say(id, p) => {
                if let Some(n) = self.link(&id).map(|l| l.n) {
                    self.say(n, &p);
                }
            }
            Cmd::Send(id, path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let to = self.link(&id).map(|l| (l.ip, l.cert.clone()));
                let slot = Slot::take(&self.moving, FILES_AT_ONCE);
                let (Some(to), Some(slot)) = (to, slot) else { return (self.post)(Event::Sent(name, false)) };
                let (me, net, tx, post, stop) = (self.me.clone(), self.net.clone(), self.tx.clone(), self.post.clone(), self.stop.clone());
                util::thread("phone-send", move || {
                    let _slot = slot;
                    let done = send(&me, &net, to, &path, &stop, |p| drop(tx.send(In::Cmd(Cmd::Say(id, p)))));
                    if !stop.load(SeqCst) {
                        post(Event::Sent(name, done.is_ok()));
                    }
                });
            }
        }
    }

    fn greet(&self, ip: Ipv4Addr, seen: Option<Identity>, sock: impl FnOnce() -> io::Result<TcpStream> + Send + 'static) {
        let Some(slot) = Slot::take(&self.greeting, GREETINGS_MOST) else { return };
        let known: HashSet<String> = self.kept.known.iter().map(|k| k.id.clone()).collect();
        let (me, tx, looking) = (self.me.clone(), self.tx.clone(), self.looking);
        util::thread("phone-hello", move || {
            let _slot = slot;
            let welcome = |w: &Identity| known.contains(&w.id) || looking;
            if let Ok(g) = sock().and_then(|s| greet(&me, s, ip, seen, welcome)) {
                let _ = tx.send(In::Greeted(Box::new(g)));
            }
        });
    }

    fn greeted(&mut self, g: Greeted) {
        let trust = self.kept.trust(&g.who.id, &hex(&g.cert));
        let strangers = self.links.iter().filter(|l| l.pair != Pair::Paired).count();
        let taken = self.links.iter().any(|l| l.who.id == g.who.id && l.cert != g.cert && l.pair != Pair::Stranger);
        let welcome = match trust {
            Trust::Known => true,
            Trust::Stranger => self.looking && g.who.phone && !taken && strangers < STRANGERS_MOST,
            Trust::Changed => {
                if self.told.insert(g.who.id.clone()) {
                    (self.post)(Event::Changed(g.who.name.clone()));
                }
                false
            }
        };
        if !welcome {
            return g.to.cut();
        }
        self.links.retain(|l| {
            let old = l.who.id == g.who.id;
            if old {
                l.to.cut();
            }
            !old
        });
        self.last += 1;
        let (n, tx, mut from) = (self.last, self.tx.clone(), g.from);
        let trusted = Arc::new(AtomicBool::new(trust == Trust::Known));
        let sure = trusted.clone();
        util::thread("phone-link", move || {
            let mut strange = 0;
            loop {
                let known = sure.load(SeqCst);
                strange = if known { 0 } else { strange + 1 };
                let Some(l) = line(&mut from, if known { LINE_MOST } else { STRANGER_MOST }).filter(|_| strange <= STRANGER_LINES) else { break };
                if let Some(p) = Packet::parse(&l) {
                    let _ = tx.send(In::Line(n, p));
                }
            }
            let _ = tx.send(In::Down(n));
        });
        let pair = if trust == Trust::Known { Pair::Paired } else { Pair::Stranger };
        self.links.push(Link { n, who: g.who, cert: g.cert, ip: g.ip, to: g.to, pair, trusted, refused: false });
        if trust == Trust::Known {
            self.paired(n);
        }
    }

    fn line(&mut self, n: u64, p: Packet) {
        let Some(l) = self.links.iter_mut().find(|l| l.n == n) else { return };
        let (id, name) = (l.who.id.clone(), l.who.name.clone());
        if p.pairs() {
            l.refused = false;
            let turn = l.pair.hear(&p, util::now());
            if l.pair != Pair::Paired {
                l.trusted.store(false, SeqCst);
                self.forget(&id);
            }
            match turn {
                Turn::Paired => self.paired(n),
                Turn::Refused => (self.post)(Event::Refused(name)),
                Turn::WrongClock => {
                    self.refuse(n);
                    (self.post)(Event::WrongClock(name));
                }
                Turn::Nothing | Turn::Wanted | Turn::Forgotten => {}
            }
            return;
        }
        if l.pair != Pair::Paired {
            if !std::mem::replace(&mut l.refused, true) {
                self.refuse(n);
            }
            return;
        }
        let from = (l.ip, l.cert.clone());
        match Heard::of(&p) {
            Some(Heard::File { name }) => self.receive(from, p.payload, name),
            Some(Heard::Note(note)) => self.note(id, from, p.payload, *note),
            Some(h) => {
                if let Heard::NoteGone(key) = &h {
                    self.icons.retain(|(_, i, k)| *i != id || k != key);
                }
                (self.post)(Event::Heard(id, h, None));
            }
            None => {}
        }
    }

    fn receive(&self, from: (Ipv4Addr, Vec<u8>), payload: Option<Payload>, name: String) {
        let Some(slot) = Slot::take(&self.moving, FILES_AT_ONCE) else { return (self.post)(Event::Lost(name)) };
        let (me, post, stop, dir) = (self.me.clone(), self.post.clone(), self.stop.clone(), self.places.downloads.clone());
        util::thread("phone-receive", move || {
            let _slot = slot;
            post(match receive(&me, from, payload, &dir, &name, &stop) {
                Ok(path) => Event::Received(path),
                Err(_) => Event::Lost(name),
            });
        });
    }

    fn note(&mut self, id: String, from: (Ipv4Addr, Vec<u8>), payload: Option<Payload>, note: Note) {
        self.icons.retain(|(_, i, k)| *i != id || *k != note.key);
        let path = note.icon.as_ref().map(|i| self.places.icons.join(format!("{i}.png")));
        let size = payload.and_then(|p| p.size).filter(|s| *s <= ICON_MOST);
        let slot = size.and_then(|_| Slot::take(&self.fetching, ICONS_AT_ONCE));
        let (Some(payload), Some(size), Some(slot), Some(path)) = (payload, size, slot, path.clone()) else {
            return (self.post)(Event::Heard(id, Heard::Note(Box::new(note)), path.filter(|p| p.exists())));
        };
        self.last += 1;
        let n = self.last;
        self.icons.push((n, id.clone(), note.key.clone()));
        let (me, tx, stop) = (self.me.clone(), self.tx.clone(), self.stop.clone());
        util::thread("phone-icon", move || {
            let _slot = slot;
            let mut b = vec![];
            let whole = fetch(&me, from.0, payload.port, &from.1).and_then(|mut r| copy(&mut r, &mut b, size, |_| !stop.load(SeqCst))).is_ok_and(|n| n == size);
            if whole && b.starts_with(PNG) && !path.exists() {
                let _ = store::write_atomic(&path, &b);
            }
            let path = path.exists().then_some(path);
            let _ = tx.send(In::Icon(n, id, note, path));
        });
    }
}

#[cfg(test)]
mod tests;
