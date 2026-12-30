mod http;

use crate::key::{self, Cert};
use crate::lan::{self, copy, free, listen, other, random, Pace, Slot, APART};
use crate::tls::PATIENCE;
use crate::{util, Post};
use http::{Asked, Wire};
use smooth_core::share::*;
pub use smooth_core::share::{Device, Kind};
use smooth_core::store;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream, UdpSocket};
use std::ops::RangeInclusive;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, AsRawSocket, FromRawSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRROW_XP, MIB_IPADDR_DELETED, MIB_IPADDR_DISCONNECTED};
use windows::Win32::Networking::WinSock::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::{FileBasicInfo, GetDiskFreeSpaceExW, SetFileInformationByHandle, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO};
use windows::Win32::System::Registry::HKEY_CLASSES_ROOT;

const API: &str = "/api/localsend/v2/";
const BYTES: &str = "application/octet-stream";
const TEXT: &str = "text/plain";
const TEXT_NAME: &str = "text.txt";
const GUESTS_MOST: usize = 32;
const GUESTS_EACH: usize = 8;
const GREETINGS_MOST: usize = 8;
const DEVICES_MOST: usize = 64;
const SENDS_MOST: usize = 8;
const BIG_WISHES: usize = 2;
const FILES_AT_ONCE: usize = 2;
const QUESTIONS_MOST: usize = 6;
const QUESTIONS_IN: Duration = Duration::from_secs(60);
const QUESTION: Duration = Duration::from_secs(60);
const ANSWER: Duration = Duration::from_secs(5 * 60);
const SILENT: Duration = Duration::from_secs(30);
const STALL: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(1);
const MOVES_APART: Duration = Duration::from_millis(200);
const STILL_THERE: Duration = Duration::from_millis(500);
const TICK_LEAST: Duration = Duration::from_millis(50);
const EAR_WAKES: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    pub at: Ipv4Addr,
    pub group: SocketAddrV4,
    pub tcp: RangeInclusive<u16>,
}
impl Default for Net {
    fn default() -> Self {
        Net { at: Ipv4Addr::UNSPECIFIED, group: SocketAddrV4::new(GROUP, PORT), tcp: PORTS }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    pub kept: PathBuf,
    pub downloads: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Files(Vec<PathBuf>),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Look,
    Name(String),
    Trust(Vec<String>),
    Send { to: String, load: Load, pin: Option<String> },
    Answer(u64, bool),
    Cancel(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: u64,
    pub from: Device,
    pub proven: bool,
    pub files: Vec<(String, u64)>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub id: u64,
    pub out: bool,
    pub with: Device,
    pub name: String,
    pub file: usize,
    pub files: usize,
    pub done: u64,
    pub all: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Arrived,
    Declined,
    Busy,
    Pin,
    Cancelled,
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Devices(Vec<Device>),
    Asked(Offer),
    Withdrawn(u64),
    Moves(Move),
    Over { id: u64, out: bool, with: Device, end: End, paths: Vec<PathBuf>, text: Option<String> },
    Failed,
}

enum In {
    Cmd(Cmd),
    Heard(Hello, SocketAddrV4),
    Met(Hello, SocketAddrV4),
    Deaf(String, SocketAddrV4),
    Gone(String, SocketAddrV4),
    Question(Box<Question>),
    Left(u64),
    CalledOff(Ipv4Addr, Option<String>),
    Stop,
}

struct Question {
    offer: Offer,
    at: SocketAddrV4,
    all: u64,
    until: Instant,
    turn: Option<Slot>,
    reply: Sender<Verdict>,
}
enum Verdict {
    No(u16),
    Took,
    Yes(Arc<Job>),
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

pub fn start(net: Net, places: Places, name: String, trusted: Vec<String>, post: Post<Event>) -> Service {
    let (tx, rx) = channel();
    let own = tx.clone();
    util::thread("share", move || {
        if Hub::open(net, places, name, trusted, post.clone(), own).map(|h| h.run(rx)).is_err() {
            post(Event::Failed);
        }
    });
    Service(tx)
}

pub fn forget_key(at: &Path) {
    key::remove(&store::load::<Kept>(at).id, &key::SHARE);
}

fn fingerprint(der: &[u8]) -> String {
    util::sha256(der).to_uppercase()
}
fn route(name: &str, with: &[(&str, &str)]) -> String {
    ask(&format!("{API}{name}"), with)
}
fn tidy(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| is_part(&e.file_name().to_string_lossy())) {
        let _ = std::fs::remove_file(e.path());
    }
}
fn room(dir: &Path) -> io::Result<u64> {
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None) }.map_err(other)?;
    Ok(free)
}
fn unhide(file: &std::fs::File) -> io::Result<()> {
    let plain = FILE_BASIC_INFO { FileAttributes: FILE_ATTRIBUTE_NORMAL.0, ..Default::default() };
    unsafe { SetFileInformationByHandle(HANDLE(file.as_raw_handle()), FileBasicInfo, &plain as *const _ as _, size_of_val(&plain) as u32) }.map_err(other)
}

fn homes(at: Ipv4Addr) -> Vec<Ipv4Addr> {
    if !at.is_unspecified() {
        return vec![at];
    }
    let mut n = 0;
    unsafe { GetIpAddrTable(None, &mut n, false) };
    let mut b = vec![0u32; (n as usize).div_ceil(4) + 1];
    if unsafe { GetIpAddrTable(Some(b.as_mut_ptr() as _), &mut n, false) } != 0 {
        return vec![];
    }
    let most = (b.len() - 1) * 4 / size_of::<MIB_IPADDRROW_XP>();
    let rows = unsafe { std::slice::from_raw_parts(b.as_ptr().add(1) as *const MIB_IPADDRROW_XP, most.min(b[0] as usize)) };
    let up = rows.iter().filter(|r| r.wType as u32 & (MIB_IPADDR_DELETED | MIB_IPADDR_DISCONNECTED) == 0);
    up.map(|r| Ipv4Addr::from(r.dwAddr.to_ne_bytes())).filter(|a| !a.is_loopback() && !a.is_unspecified()).collect()
}
fn ear(net: &Net) -> io::Result<UdpSocket> {
    let at = SOCKADDR_IN::from(SocketAddrV4::new(net.at, net.group.port()));
    let udp = unsafe {
        let s = WSASocketW(AF_INET.0 as i32, SOCK_DGRAM.0, IPPROTO_UDP.0, None, 0, WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT).map_err(other)?;
        let udp = UdpSocket::from_raw_socket(s.0 as _);
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, Some(&1i32.to_ne_bytes()));
        if bind(s, &at as *const _ as _, size_of_val(&at) as i32) != 0 {
            return Err(io::Error::from_raw_os_error(WSAGetLastError().0));
        }
        udp
    };
    udp.set_read_timeout(Some(EAR_WAKES))?;
    Ok(udp)
}

struct Sum(BCRYPT_HASH_HANDLE);
impl Sum {
    fn new() -> io::Result<Sum> {
        let mut h = BCRYPT_HASH_HANDLE::default();
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, None, None, 0) }.ok().map_err(other)?;
        Ok(Sum(h))
    }
    fn add(&mut self, b: &[u8]) -> bool {
        unsafe { BCryptHashData(self.0, b, 0) }.is_ok()
    }
    fn is(self, hex: &str) -> bool {
        let mut b = [0u8; 32];
        unsafe { BCryptFinishHash(self.0, &mut b, 0) }.is_ok() && lan::hex(&b).eq_ignore_ascii_case(hex)
    }
}
impl Drop for Sum {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

struct Live {
    over: bool,
    session: String,
    now: Move,
    started: usize,
    told: Option<Instant>,
    last: Instant,
    socks: Vec<Weak<TcpStream>>,
    paths: Vec<PathBuf>,
    tops: Vec<PathBuf>,
    turn: Option<Slot>,
}
struct Job {
    id: u64,
    out: bool,
    with: Device,
    at: SocketAddrV4,
    post: Post<Event>,
    live: Mutex<Live>,
}
impl Job {
    fn new(now: Move, at: SocketAddrV4, turn: Option<Slot>, post: Post<Event>) -> Arc<Job> {
        let live = Live { over: false, session: String::new(), now: now.clone(), started: 0, told: None, last: Instant::now(), socks: vec![], paths: vec![], tops: vec![], turn };
        let job = Arc::new(Job { id: now.id, out: now.out, with: now.with, at, post, live: Mutex::new(live) });
        job.tell(&mut job.live.lock().unwrap());
        job
    }
    fn tell(&self, l: &mut Live) {
        if !l.over && l.told.is_none_or(|t| t.elapsed() >= MOVES_APART) {
            l.told = Some(Instant::now());
            (self.post)(Event::Moves(l.now.clone()));
        }
    }
    fn agreed(&self, session: &str, files: usize, all: u64) -> bool {
        let mut l = self.live.lock().unwrap();
        l.session = session.into();
        (l.now.files, l.now.all) = (files, all);
        !l.over
    }
    fn next(&self, name: &str) {
        let mut l = self.live.lock().unwrap();
        l.started += 1;
        (l.now.file, l.now.name) = (l.started, name.into());
        self.tell(&mut l);
    }
    fn moved(&self, n: usize) -> bool {
        let mut l = self.live.lock().unwrap();
        l.now.done += n as u64;
        l.last = Instant::now();
        self.tell(&mut l);
        !l.over
    }
    fn arrived(&self, place: impl FnOnce() -> io::Result<PathBuf>) -> io::Result<()> {
        let mut l = self.live.lock().unwrap();
        if l.over {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let path = place()?;
        if !(l.tops.contains(&path) && l.paths.contains(&path)) {
            l.paths.push(path);
        }
        Ok(())
    }
    fn hold(&self, sock: &Arc<TcpStream>) -> io::Result<()> {
        let mut l = self.live.lock().unwrap();
        if l.over {
            return Err(io::ErrorKind::Interrupted.into());
        }
        l.socks.retain(|s| s.strong_count() > 0);
        l.socks.push(Arc::downgrade(sock));
        Ok(())
    }
    fn over(&self) -> bool {
        self.live.lock().unwrap().over
    }
    fn stalled(&self) -> bool {
        !self.out && self.live.lock().unwrap().last.elapsed() > STALL
    }
    fn stop(&self, end: Option<End>) -> bool {
        let mut l = self.live.lock().unwrap();
        if std::mem::replace(&mut l.over, true) {
            return false;
        }
        for s in l.socks.drain(..).filter_map(|s| s.upgrade()) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        for top in l.tops.drain(..) {
            let _ = std::fs::remove_dir(top);
        }
        l.turn = None;
        if let Some(end) = end {
            (self.post)(Event::Over { id: self.id, out: self.out, with: self.with.clone(), end, paths: std::mem::take(&mut l.paths), text: None });
        }
        true
    }
    fn end(&self, end: End) -> bool {
        self.stop(Some(end))
    }
}

struct Sending(Arc<Job>);
impl Drop for Sending {
    fn drop(&mut self) {
        self.0.end(End::Lost);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Going,
    Arrived,
    Failed,
}
struct Piece {
    id: String,
    token: String,
    way: Vec<String>,
    size: u64,
    sha256: Option<String>,
    state: State,
}
struct Coming {
    job: Arc<Job>,
    session: String,
    downloads: PathBuf,
    tops: HashMap<String, PathBuf>,
    pieces: Mutex<Vec<Piece>>,
}
struct Leftover(PathBuf);
impl Drop for Leftover {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Coming {
    fn new(job: &Arc<Job>, downloads: &Path, files: Vec<File>) -> io::Result<Coming> {
        std::fs::create_dir_all(downloads)?;
        let all = size(files.iter().map(|f| f.size)).ok_or(io::ErrorKind::InvalidInput)?;
        if all > room(downloads)? {
            return Err(io::ErrorKind::StorageFull.into());
        }
        let mut pieces = vec![];
        for f in files {
            let way = way(&f.file_name).ok_or(io::ErrorKind::InvalidInput)?;
            pieces.push(Piece { id: f.id, token: random()?, way, size: f.size, sha256: f.sha256, state: State::Waiting });
        }
        let session = random()?;
        let mut tops = HashMap::new();
        for p in pieces.iter().filter(|p| p.way.len() > 1) {
            if !tops.contains_key(&p.way[0]) {
                let top = free(downloads, &p.way[0], |p| std::fs::create_dir(p))?.0;
                job.live.lock().unwrap().tops.push(top.clone());
                tops.insert(p.way[0].clone(), top);
            }
        }
        if !job.agreed(&session, pieces.len(), all) {
            tops.values().for_each(|t| drop(std::fs::remove_dir(t)));
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(Coming { job: job.clone(), session, downloads: downloads.into(), tops, pieces: Mutex::new(pieces) })
    }
    fn granted(&self) -> Vec<u8> {
        let files = self.pieces.lock().unwrap().iter().map(|p| (p.id.clone(), p.token.clone())).collect();
        Granted { session_id: self.session.clone(), files }.json()
    }
    fn begin(&self, id: &str, token: &str) -> Option<usize> {
        let mut all = self.pieces.lock().unwrap();
        let going = all.iter().filter(|p| p.state == State::Going).count();
        let i = all.iter().position(|p| p.id == id && p.token == token && p.state == State::Waiting).filter(|_| going < FILES_AT_ONCE)?;
        all[i].state = State::Going;
        Some(i)
    }
    fn receive(&self, i: usize, wire: &mut Wire) -> io::Result<()> {
        let (way, size, sha256) = {
            let p = &self.pieces.lock().unwrap()[i];
            (p.way.clone(), p.size, p.sha256.clone())
        };
        let Some((name, dirs)) = way.split_last() else { return Err(io::ErrorKind::InvalidInput.into()) };
        self.job.hold(&wire.sock)?;
        self.job.next(name);
        if wire.from.length().is_some_and(|n| n != size) {
            return Err(other("another size"));
        }
        wire.unhurried(STALL)?;
        let part = Leftover(self.downloads.join(part(&self.session, i)));
        let mut file = std::fs::File::options().write(true).create_new(true).attributes(FILE_ATTRIBUTE_HIDDEN.0).open(&part.0)?;
        let mut sum = sha256.as_ref().map(|_| Sum::new()).transpose()?;
        let done = copy(&mut wire.from, &mut file, size, |b| sum.as_mut().is_none_or(|s| s.add(b)) && self.job.moved(b.len()))?;
        if done != size || !wire.from.ended()? {
            return Err(other("another size"));
        }
        if sum.zip(sha256).is_some_and(|(s, hex)| !s.is(&hex)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        unhide(&file)?;
        drop(file);
        self.job.arrived(|| {
            let top = dirs.first().and_then(|d| self.tops.get(d));
            let dir = top.map_or(self.downloads.clone(), |t| dirs[1..].iter().fold(t.clone(), |d, n| d.join(n)));
            std::fs::create_dir_all(&dir)?;
            let (path, _) = free(&dir, name, |p| std::fs::File::create_new(p).map(drop))?;
            std::fs::rename(&part.0, &path).inspect_err(|_| drop(std::fs::remove_file(&path)))?;
            Ok(top.cloned().unwrap_or(path))
        })
    }
    fn finish(&self, i: usize, state: State) {
        let mut all = self.pieces.lock().unwrap();
        all[i].state = state;
        if all.iter().all(|p| matches!(p.state, State::Arrived | State::Failed)) {
            let whole = all.iter().all(|p| p.state == State::Arrived);
            self.job.live.lock().unwrap().socks.clear();
            self.job.end(if whole { End::Arrived } else { End::Lost });
        }
    }
}

enum Source {
    File(PathBuf),
    Text(String),
}
struct Item {
    file: File,
    from: Source,
}

fn pack(load: Load) -> io::Result<Vec<Item>> {
    let mut all = vec![];
    let mut add = |name: String, size: u64, file_type: String, preview: Option<String>, from: Source| {
        all.push(Item { file: File { id: all.len().to_string(), file_name: name, size, file_type, sha256: None, preview }, from });
        if all.len() > FILES_MOST {
            Err(other("too many files"))
        } else {
            Ok(())
        }
    };
    match load {
        Load::Text(t) => add(TEXT_NAME.into(), t.len() as u64, TEXT.into(), (t.len() <= TEXT_MOST).then(|| t.clone()), Source::Text(t))?,
        Load::Files(paths) => {
            let mut left: VecDeque<(String, PathBuf, bool)> = VecDeque::new();
            for p in paths {
                let name = p.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
                let dir = p.metadata()?.is_dir();
                left.push_back((name, p, dir));
            }
            while let Some((name, path, dir)) = left.pop_front() {
                if !dir {
                    let end = path.extension().map(|e| format!(".{}", e.to_string_lossy()));
                    let kind = end.and_then(|e| util::reg_text(HKEY_CLASSES_ROOT, &e, "Content Type")).filter(|k| k.contains('/')).unwrap_or(BYTES.into());
                    add(name, path.metadata()?.len(), kind, None, Source::File(path))?;
                    continue;
                }
                for e in std::fs::read_dir(&path)? {
                    let e = e?;
                    let kind = e.file_type()?;
                    if !kind.is_symlink() {
                        left.push_back((format!("{name}/{}", e.file_name().to_string_lossy()), e.path(), kind.is_dir()));
                    }
                }
            }
        }
    }
    if all.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(all)
}

struct Guest(Arc<Mutex<Vec<Ipv4Addr>>>, Ipv4Addr);
impl Guest {
    fn enter(all: &Arc<Mutex<Vec<Ipv4Addr>>>, ip: Ipv4Addr) -> Option<Guest> {
        let mut l = all.lock().unwrap();
        if l.len() >= GUESTS_MOST || l.iter().filter(|g| **g == ip).count() >= GUESTS_EACH {
            return None;
        }
        l.push(ip);
        Some(Guest(all.clone(), ip))
    }
}
impl Drop for Guest {
    fn drop(&mut self) {
        let mut l = self.0.lock().unwrap();
        if let Some(i) = l.iter().position(|g| *g == self.1) {
            l.swap_remove(i);
        }
    }
}

struct Base {
    places: Places,
    post: Post<Event>,
    tx: Sender<In>,
    cert: Cert,
    id: String,
    port: u16,
    name: Mutex<String>,
    last: AtomicU64,
    stop: Arc<AtomicBool>,
    coming: Mutex<Option<Arc<Coming>>>,
    big: Arc<AtomicUsize>,
}
impl Base {
    fn hello(&self, announce: Option<bool>) -> Hello {
        Hello::new(&self.id, &self.name.lock().unwrap(), self.port, announce)
    }
    fn next(&self) -> u64 {
        self.last.fetch_add(1, SeqCst) + 1
    }
    fn say(&self, m: In) {
        let _ = self.tx.send(m);
    }

    fn reach(&self, at: SocketAddrV4, id: &str, job: Option<&Job>) -> io::Result<Wire> {
        let sock = TcpStream::connect_timeout(&at.into(), PATIENCE)?;
        sock.set_nodelay(true)?;
        let sure = Arc::new(sock.try_clone()?);
        job.map_or(Ok(()), |j| j.hold(&sure))?;
        let (wire, peer) = Wire::connect(sock, sure, at, &self.cert)?;
        if fingerprint(&peer) != id {
            return Err(other("another certificate"));
        }
        wire.sock.set_write_timeout(Some(STALL))?;
        Ok(wire)
    }
    fn greet(&self, h: &Hello, at: SocketAddrV4) -> io::Result<()> {
        match self.reach(at, h.id(), None)?.post(&route("register", &[]), &self.hello(None).json(), PATIENCE)?.0 {
            200 => Ok(()),
            _ => Err(other("no welcome")),
        }
    }
    fn call_off(self: &Arc<Self>, job: &Arc<Job>) {
        let (base, job) = (self.clone(), job.clone());
        util::thread("share-cancel", move || {
            let session = job.live.lock().unwrap().session.clone();
            let with: &[(&str, &str)] = if session.is_empty() { &[] } else { &[("sessionId", &session)] };
            let _ = base.reach(job.at, &job.with.id, None).and_then(|mut w| w.post(&route("cancel", with), &[], PATIENCE));
        });
    }

    fn send(self: &Arc<Self>, job: &Arc<Job>, items: &[Item], pin: Option<String>) -> io::Result<End> {
        let mut wire = self.reach(job.at, &job.with.id, Some(job)).inspect_err(|_| {
            if !job.over() {
                self.say(In::Gone(job.with.id.clone(), job.at));
            }
        })?;
        let wish = Wish { info: self.hello(None), files: items.iter().map(|i| i.file.clone()).collect() };
        let pin: Vec<(&str, &str)> = pin.iter().map(|p| ("pin", p.as_str())).collect();
        let (status, said) = wire.post(&route("prepare-upload", &pin), &wish.json(), ANSWER)?;
        let granted = match status {
            200 => Granted::parse(&said).ok_or(io::ErrorKind::InvalidData)?,
            204 if wish.text().is_some() => return Ok(End::Arrived),
            204 | 403 => return Ok(End::Declined),
            401 => return Ok(End::Pin),
            409 | 429 => return Ok(End::Busy),
            _ => return Ok(End::Lost),
        };
        let wanted: Vec<(&Item, &String)> = items.iter().filter_map(|i| Some((i, granted.files.get(&i.file.id)?))).collect();
        if wanted.is_empty() {
            return Ok(End::Declined);
        }
        job.agreed(&granted.session_id, wanted.len(), wanted.iter().map(|w| w.0.file.size).sum());
        let next = AtomicUsize::new(0);
        let work = |first: Option<Wire>| {
            self.deliver(job, &granted.session_id, &wanted, &next, first).inspect_err(|_| {
                std::thread::sleep(GRACE);
                if job.end(End::Lost) {
                    self.call_off(job);
                }
            })
        };
        let first = wire.keeps().then_some(wire);
        std::thread::scope(|s| {
            let second = if wanted.len() > 1 { std::thread::Builder::new().name("share-send".into()).spawn_scoped(s, || work(None)).ok() } else { None };
            let one = work(first);
            let two = second.map_or(Ok(()), |t| t.join().unwrap_or_else(|_| Err(other("no thread"))));
            one.and(two)
        })?;
        Ok(End::Arrived)
    }
    fn deliver(&self, job: &Job, session: &str, wanted: &[(&Item, &String)], next: &AtomicUsize, mut wire: Option<Wire>) -> io::Result<()> {
        while let Some((item, token)) = wanted.get(next.fetch_add(1, SeqCst)) {
            let mut w = match wire.take() {
                Some(w) => w,
                None => self.reach(job.at, &job.with.id, Some(job))?,
            };
            let f = &item.file;
            job.next(f.file_name.rsplit('/').next().unwrap_or(""));
            w.start(&route("upload", &[("sessionId", session), ("fileId", &f.id), ("token", token)]), &f.file_type, f.size)?;
            let go_on = |b: &[u8]| job.moved(b.len());
            let done = match &item.from {
                Source::File(p) => copy(&mut std::fs::File::open(p)?, &mut w.to, f.size, go_on)?,
                Source::Text(t) => copy(&mut t.as_bytes(), &mut w.to, f.size, go_on)?,
            };
            if done != f.size || w.answer(STALL)?.0 != 200 {
                return Err(other("not taken"));
            }
            wire = w.keeps().then_some(w);
        }
        Ok(())
    }

    fn host(&self, sock: TcpStream, ip: Ipv4Addr) -> io::Result<()> {
        sock.set_nodelay(true)?;
        let (mut wire, peer) = Wire::serve(sock, &self.cert)?;
        let peer = peer.map(|c| fingerprint(&c));
        while !self.stop.load(SeqCst) {
            let Some(a) = wire.asked() else { break };
            let told = self.hello(None).json();
            match (a.post, a.path.strip_prefix(API).unwrap_or("")) {
                (false, "info") => wire.reply(200, &told)?,
                (true, "register") => match wire.from.whole(HELLO_MOST) {
                    Ok(b) => {
                        if let Some(h) = Hello::parse(&b) {
                            let at = SocketAddrV4::new(ip, h.port);
                            self.say(In::Met(h, at));
                        }
                        wire.reply(200, &told)?;
                    }
                    Err(_) => wire.reply(400, b"{}")?,
                },
                (true, "prepare-upload") => self.prepare(&mut wire, ip, peer.as_deref())?,
                (true, "upload") => {
                    let status = self.take(&mut wire, &a, ip);
                    wire.reply(status, b"{}")?;
                }
                (true, "cancel") => {
                    self.say(In::CalledOff(ip, a.with.get("sessionId").cloned()));
                    wire.reply(200, b"{}")?;
                }
                _ => wire.reply(404, b"{}")?,
            }
            if !wire.keeps() {
                break;
            }
        }
        wire.finish();
        Ok(())
    }

    fn prepare(&self, wire: &mut Wire, ip: Ipv4Addr, peer: Option<&str>) -> io::Result<()> {
        let small = wire.from.length().is_some_and(|n| n <= HELLO_MOST as u64);
        let turn = if small { None } else { Slot::take(&self.big, BIG_WISHES) };
        if !small && turn.is_none() {
            return wire.reply(409, b"{}");
        }
        wire.within(STALL)?;
        let Some(wish) = wire.from.whole(WISH_MOST).ok().and_then(|b| Wish::parse(&b)) else { return wire.reply(400, b"{}") };
        drop(turn);
        let named = wish.files.iter().map(|f| Some((way(&f.file_name)?.join("/"), f.size))).collect::<Option<Vec<_>>>();
        let (Some(named), Some(all)) = (named, size(wish.files.iter().map(|f| f.size))) else { return wire.reply(400, b"{}") };
        let text = wish.text().map(|t| t.replace('\0', ""));
        let files = if text.is_some() { vec![] } else { named };
        let id = self.next();
        let offer = Offer { id, from: wish.info.device(), proven: peer == Some(wish.info.id()), files, text };
        let (reply, verdict) = channel();
        let at = SocketAddrV4::new(ip, wish.info.port);
        self.say(In::Question(Box::new(Question { offer, at, all, until: Instant::now() + QUESTION, turn: None, reply })));
        let verdict = loop {
            match verdict.recv_timeout(STILL_THERE) {
                Ok(v) => break v,
                Err(RecvTimeoutError::Timeout) if wire.quiet() => {}
                Err(_) => {
                    self.say(In::Left(id));
                    return Err(io::ErrorKind::ConnectionAborted.into());
                }
            }
        };
        match verdict {
            Verdict::No(status) => wire.reply(status, b"{}"),
            Verdict::Took => wire.reply(204, &[]),
            Verdict::Yes(job) => match Coming::new(&job, &self.places.downloads, wish.files) {
                Ok(c) => {
                    let granted = c.granted();
                    *self.coming.lock().unwrap() = Some(Arc::new(c));
                    wire.reply(200, &granted).inspect_err(|_| {
                        job.end(End::Lost);
                    })
                }
                Err(_) => {
                    job.end(End::Lost);
                    wire.reply(500, b"{}")
                }
            },
        }
    }

    fn take(&self, wire: &mut Wire, a: &Asked, ip: Ipv4Addr) -> u16 {
        let of = |key: &str| a.with.get(key).map(String::as_str);
        let (Some(session), Some(id), Some(token)) = (of("sessionId"), of("fileId"), of("token")) else { return 400 };
        let coming = self.coming.lock().unwrap().clone().filter(|c| c.session == session && *c.job.at.ip() == ip && !c.job.over());
        let Some((c, i)) = coming.and_then(|c| c.begin(id, token).map(|i| (c, i))) else { return 403 };
        match c.receive(i, wire) {
            Ok(()) => {
                c.finish(i, State::Arrived);
                200
            }
            Err(e) => {
                let wrong = e.kind() == io::ErrorKind::InvalidData;
                if !wrong && !c.job.over() {
                    std::thread::sleep(GRACE);
                }
                c.finish(i, State::Failed);
                if wrong {
                    422
                } else {
                    500
                }
            }
        }
    }
}

struct Seen {
    who: Device,
    at: SocketAddrV4,
    due: Option<Instant>,
}

struct Hub {
    net: Net,
    base: Arc<Base>,
    udp: UdpSocket,
    trusted: Vec<String>,
    seen: Vec<Seen>,
    shown: Vec<Device>,
    pace: Pace<SocketAddrV4>,
    asks: VecDeque<(Ipv4Addr, Instant)>,
    question: Option<Box<Question>>,
    jobs: Vec<Arc<Job>>,
    turn: Arc<AtomicUsize>,
    greeting: Arc<AtomicUsize>,
}

impl Hub {
    fn open(net: Net, places: Places, name: String, trusted: Vec<String>, post: Post<Event>, tx: Sender<In>) -> io::Result<Hub> {
        let mut kept: Kept = store::load(&places.kept);
        let (cert, new) = key::own(&mut kept.id, &mut kept.cert, &key::SHARE)?;
        if new {
            store::save(&places.kept, &kept)?;
        }
        tidy(&places.downloads);
        let door = listen(net.at, &net.tcp)?;
        let udp = ear(&net)?;
        let stop = Arc::new(AtomicBool::new(false));
        let base = Arc::new(Base {
            places,
            post,
            tx,
            id: fingerprint(&cert.der()),
            cert,
            port: door.local_addr()?.port(),
            name: Mutex::new(name),
            last: AtomicU64::new(0),
            stop: stop.clone(),
            coming: Mutex::default(),
            big: Arc::default(),
        });
        {
            let base = base.clone();
            lan::hear("share-udp", udp.try_clone()?, stop.clone(), move |b, from| {
                if let Some(h) = Hello::parse(b).filter(|h| h.id() != base.id) {
                    let at = SocketAddrV4::new(*from.ip(), h.port);
                    base.say(In::Heard(h, at));
                }
            });
        }
        {
            let (base, guests) = (base.clone(), Arc::default());
            lan::host("share-tcp", door, stop, move |sock, ip| {
                let Some(guest) = Guest::enter(&guests, ip) else { return };
                let base = base.clone();
                util::thread("share-guest", move || {
                    let _guest = guest;
                    let _ = base.host(sock, ip);
                });
            });
        }
        Ok(Hub { net, base, udp, trusted, seen: vec![], shown: vec![], pace: Pace::default(), asks: VecDeque::new(), question: None, jobs: vec![], turn: Arc::default(), greeting: Arc::default() })
    }

    fn run(mut self, rx: Receiver<In>) {
        self.shout(true);
        loop {
            let watch = self.jobs.iter().any(|j| !j.out).then(|| Instant::now() + APART);
            let due = self.seen.iter().filter_map(|s| s.due).chain(self.question.as_ref().map(|q| q.until)).chain(watch).min();
            let next = match due {
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now()).max(TICK_LEAST)),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(In::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(m) => self.take(m),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.base.stop.store(true, SeqCst);
        for j in &self.jobs {
            j.stop(None);
        }
        *self.base.coming.lock().unwrap() = None;
        self.shout(false);
        lan::knock(self.net.at, self.base.port);
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.seen.retain(|s| s.due.is_none_or(|d| d > now));
        if self.question.as_ref().is_some_and(|q| q.until <= now) {
            self.withdraw(403);
        }
        for j in self.jobs.iter().filter(|j| j.stalled()) {
            if j.end(End::Lost) {
                self.base.call_off(j);
            }
        }
        self.jobs.retain(|j| !j.over());
        let mut coming = self.base.coming.lock().unwrap();
        if coming.as_ref().is_some_and(|c| c.job.over()) {
            *coming = None;
        }
        drop(coming);
        let all: Vec<Device> = self.seen.iter().map(|s| s.who.clone()).collect();
        if all != self.shown {
            self.shown.clone_from(&all);
            (self.base.post)(Event::Devices(all));
        }
    }

    fn shout(&self, announce: bool) {
        let hello = self.base.hello(Some(announce)).json();
        for ip in homes(self.net.at) {
            let _ = self.udp.join_multicast_v4(self.net.group.ip(), &ip);
            unsafe { setsockopt(SOCKET(self.udp.as_raw_socket() as usize), IPPROTO_IP.0, IP_MULTICAST_IF, Some(&ip.octets())) };
            let _ = self.udp.send_to(&hello, self.net.group);
        }
    }
    fn met(&mut self, h: &Hello, at: SocketAddrV4) {
        let who = h.device();
        if let Some(s) = self.seen.iter_mut().find(|s| s.who.id == who.id) {
            *s = Seen { who, at, due: None };
        } else if self.seen.len() < DEVICES_MOST && who.id != self.base.id {
            self.seen.push(Seen { who, at, due: None });
        }
    }
    fn lose(&mut self, id: &str, at: SocketAddrV4) {
        self.seen.retain(|s| s.who.id != id || s.at != at);
    }
    fn withdraw(&mut self, status: u16) {
        if let Some(q) = self.question.take() {
            let _ = q.reply.send(Verdict::No(status));
            (self.base.post)(Event::Withdrawn(q.offer.id));
        }
    }

    fn take(&mut self, m: In) {
        match m {
            In::Cmd(c) => self.obey(c),
            In::Heard(h, at) => {
                if !self.pace.allows(at) {
                    return;
                }
                if h.announce != Some(true) {
                    return self.met(&h, at);
                }
                let Some(slot) = Slot::take(&self.greeting, GREETINGS_MOST) else { return };
                let base = self.base.clone();
                util::thread("share-hello", move || {
                    let _slot = slot;
                    let met = base.greet(&h, at);
                    base.say(if met.is_ok() { In::Met(h, at) } else { In::Deaf(h.id().into(), at) });
                });
            }
            In::Met(h, at) => self.met(&h, at),
            In::Deaf(id, at) => {
                self.lose(&id, at);
                self.shout(false);
            }
            In::Gone(id, at) => self.lose(&id, at),
            In::Question(q) => self.ask(q),
            In::Left(id) => {
                if self.question.as_ref().is_some_and(|q| q.offer.id == id) {
                    self.withdraw(403);
                }
                if let Some(j) = self.jobs.iter().find(|j| j.id == id) {
                    j.end(End::Cancelled);
                }
            }
            In::CalledOff(ip, session) => match session {
                None if self.question.as_ref().is_some_and(|q| *q.at.ip() == ip) => self.withdraw(403),
                None => {}
                Some(s) => {
                    if let Some(j) = self.jobs.iter().find(|j| *j.at.ip() == ip && !s.is_empty() && j.live.lock().unwrap().session == s) {
                        j.end(End::Cancelled);
                    }
                }
            },
            In::Stop => {}
        }
    }

    fn ask(&mut self, mut q: Box<Question>) {
        let no = |status| drop(q.reply.send(Verdict::No(status)));
        let Some(turn) = Slot::take(&self.turn, 1) else { return no(409) };
        let sure = q.offer.proven && self.trusted.iter().any(|t| t.eq_ignore_ascii_case(&q.offer.from.id));
        if !sure {
            let ip = *q.at.ip();
            while self.asks.front().is_some_and(|a| a.1.elapsed() > QUESTIONS_IN) {
                self.asks.pop_front();
            }
            if self.asks.iter().filter(|a| a.0 == ip).count() >= QUESTIONS_MOST {
                return no(429);
            }
            self.asks.push_back((ip, Instant::now()));
        }
        q.turn = Some(turn);
        if sure {
            return self.accept(*q);
        }
        (self.base.post)(Event::Asked(q.offer.clone()));
        self.question = Some(q);
    }
    fn accept(&mut self, q: Question) {
        let Offer { id, from, files, text, .. } = q.offer;
        if text.is_some() {
            let _ = q.reply.send(Verdict::Took);
            return (self.base.post)(Event::Over { id, out: false, with: from, end: End::Arrived, paths: vec![], text });
        }
        let name = files.first().and_then(|f| f.0.rsplit('/').next()).unwrap_or("").to_string();
        let now = Move { id, out: false, with: from, name, file: 1, files: files.len(), done: 0, all: q.all };
        let job = Job::new(now, q.at, q.turn, self.base.post.clone());
        self.jobs.push(job.clone());
        if q.reply.send(Verdict::Yes(job.clone())).is_err() {
            job.end(End::Cancelled);
        }
    }

    fn obey(&mut self, c: Cmd) {
        match c {
            Cmd::Look => {
                let due = Instant::now() + SILENT;
                self.seen.iter_mut().for_each(|s| s.due = s.due.or(Some(due)));
                self.shout(true);
            }
            Cmd::Name(name) => {
                *self.base.name.lock().unwrap() = name;
                self.shout(true);
            }
            Cmd::Trust(ids) => self.trusted = ids,
            Cmd::Send { to, load, pin } => self.send(to, load, pin),
            Cmd::Answer(id, yes) => match self.question.take_if(|q| yes && q.offer.id == id) {
                Some(q) => self.accept(*q),
                None if self.question.as_ref().is_some_and(|q| q.offer.id == id) => self.withdraw(403),
                None => {}
            },
            Cmd::Cancel(id) => {
                if let Some(j) = self.jobs.iter().find(|j| j.id == id) {
                    if j.end(End::Cancelled) {
                        self.base.call_off(j);
                    }
                }
            }
        }
    }

    fn send(&mut self, to: String, load: Load, pin: Option<String>) {
        let id = self.base.next();
        let found = self.seen.iter().find(|s| s.who.id == to).map(|s| (s.who.clone(), s.at));
        let (with, at) = found.clone().unwrap_or((Device { id: to, name: String::new(), model: String::new(), kind: Kind::Computer }, self.net.group));
        let (name, files) = match &load {
            Load::Text(_) => (TEXT_NAME.into(), 1),
            Load::Files(f) => (f.first().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned(), f.len()),
        };
        let job = Job::new(Move { id, out: true, with, name, file: 1, files, done: 0, all: 0 }, at, None, self.base.post.clone());
        if found.is_none() || self.jobs.iter().filter(|j| j.out).count() >= SENDS_MOST {
            job.end(End::Lost);
            return;
        }
        self.jobs.push(job.clone());
        let (base, sending) = (self.base.clone(), Sending(job));
        util::thread("share-send", move || {
            let end = pack(load).and_then(|items| {
                sending.0.agreed("", items.len(), size(items.iter().map(|i| i.file.size)).ok_or(io::ErrorKind::InvalidInput)?);
                base.send(&sending.0, &items, pin)
            });
            sending.0.end(end.unwrap_or(End::Lost));
        });
    }
}

#[cfg(test)]
mod tests;
