use crate::stats::{self, Disk};
use crate::util::{data_dir, now, reg_keys, reg_text, thread, PACKAGES};
use crate::Post;
use smooth_core::index::{self, Content, Found, Kind, Query, Scan, Stamp, Volume, ROOT};
use smooth_core::storage::{join, layout, Block, Part};
use smooth_core::Rect;
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

const READ_JOURNAL: u32 = 0x000903ab;
const ROOT_ID: u64 = 0x0005_0000_0000_0005;
const SURROGATE: u32 = 0x2000_0000;
const SPARE: u32 =
    FILE_ATTRIBUTE_SPARSE_FILE.0 | FILE_ATTRIBUTE_COMPRESSED.0 | FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_SYSTEM.0;
const STORE: &str = "WindowsApps";
const REASONS: u32 = USN_REASON_DATA_EXTEND | USN_REASON_DATA_TRUNCATION | USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME;

const MOST: usize = 200;
const SLICE: Duration = Duration::from_millis(20);
const REST: Duration = Duration::from_secs(2);
const ROUND: Duration = Duration::from_secs(300);
const TELL: Duration = Duration::from_millis(250);
const TOO_MANY: usize = 40_000;
const HEAVY: usize = 150_000;
const FAR: i64 = 5;
const CALM: u32 = 3600;
const PAUSE: Duration = Duration::from_secs(3600);
const STALE: u32 = 6 * 3600;

fn open(path: &str, access: u32) -> Result<Owned<HANDLE>> {
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    unsafe { CreateFileW(&HSTRING::from(path), access, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).map(|h| Owned::new(h)) }
}

struct Mapped {
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    len: usize,
}
unsafe impl Send for Mapped {}
unsafe impl Sync for Mapped {}
impl Mapped {
    fn open(path: &std::path::Path) -> Option<Mapped> {
        let len = std::fs::metadata(path).ok()?.len() as usize;
        let file = open(&path.to_string_lossy(), GENERIC_READ.0).ok()?;
        unsafe {
            let map = Owned::new(CreateFileMappingW(*file, None, PAGE_READONLY, 0, 0, None).ok()?);
            let view = MapViewOfFile(*map, FILE_MAP_READ, 0, 0, 0);
            (!view.Value.is_null()).then_some(Mapped { view, len })
        }
    }
}
impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.view.Value as *const u8, self.len) }
    }
}
impl Drop for Mapped {
    fn drop(&mut self) {
        let _ = unsafe { UnmapViewOfFile(self.view) };
    }
}

fn list(path: &str, buf: &mut [u64], name: &mut String) -> Option<(Vec<u64>, Content, u64)> {
    let h = open(&format!(r"\\?\{path}"), FILE_LIST_DIRECTORY.0).ok()?;
    let (mut ids, mut content, mut bytes) = (vec![], Content::default(), 0);
    unsafe {
        while GetFileInformationByHandleEx(*h, FileIdBothDirectoryInfo, buf.as_mut_ptr() as _, size_of_val(buf) as u32).is_ok() {
            let mut at = buf.as_ptr() as *const u8;
            loop {
                let e = &*(at as *const FILE_ID_BOTH_DIR_INFO);
                let text = std::slice::from_raw_parts(e.FileName.as_ptr(), e.FileNameLength as usize / 2);
                name.clear();
                name.extend(char::decode_utf16(text.iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
                if name != "." && name != ".." {
                    let time = (e.LastWriteTime / 10_000_000 - crate::util::EPOCH).clamp(0, u32::MAX as i64) as u32;
                    let has = |a: FILE_FLAGS_AND_ATTRIBUTES| e.FileAttributes & a.0 != 0;
                    let kind = match has(FILE_ATTRIBUTE_DIRECTORY) {
                        true if has(FILE_ATTRIBUTE_REPARSE_POINT) && e.EaSize & SURROGATE != 0 => Kind::Link,
                        true => Kind::Folder(e.FileId as u64),
                        false => Kind::File(if e.FileAttributes & SPARE != 0 { e.AllocationSize } else { e.EndOfFile }.max(0) as u64),
                    };
                    if content.push(name, time, kind) {
                        match kind {
                            Kind::Folder(id) => ids.push(id),
                            Kind::File(size) => bytes += size,
                            Kind::Link => {}
                        }
                    }
                }
                if e.NextEntryOffset == 0 {
                    break;
                }
                at = at.add(e.NextEntryOffset as usize);
            }
        }
    }
    Some((ids, content, bytes))
}
const BUFFER: usize = 8192;

struct Reader {
    buf: Vec<u64>,
    name: String,
}
impl Reader {
    fn new() -> Reader {
        Reader { buf: vec![0; BUFFER], name: String::new() }
    }
    fn list(&mut self, path: &str) -> Option<(Vec<u64>, Content, u64)> {
        list(path, &mut self.buf, &mut self.name).or_else(|| store_apps(path))
    }
}
fn store_apps(path: &str) -> Option<(Vec<u64>, Content, u64)> {
    if !path.ends_with(STORE) {
        return None;
    }
    let (mut ids, mut content) = (vec![], Content::default());
    for key in reg_keys(HKEY_CURRENT_USER, PACKAGES) {
        let Some(root) = reg_text(HKEY_CURRENT_USER, &format!(r"{PACKAGES}\{key}"), "PackageRootFolder") else { continue };
        let Some((dir, name)) = root.rsplit_once('\\') else { continue };
        if !dir.eq_ignore_ascii_case(path) {
            continue;
        }
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        if open(&root, FILE_READ_ATTRIBUTES.0).and_then(|h| unsafe { GetFileInformationByHandle(*h, &mut i) }).is_err() {
            continue;
        }
        let id = (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64;
        if content.push(name, 0, Kind::Folder(id)) {
            ids.push(id);
        }
    }
    (!ids.is_empty()).then_some((ids, content, 0))
}

fn walk(letter: char, threads: usize, calm: &AtomicBool, seen: &AtomicU64) -> Scan {
    let (queue, more) = (Mutex::new(vec![(ROOT, format!("{letter}:\\"))]), Condvar::new());
    let open = AtomicUsize::new(1);
    let scan = Mutex::new(Scan::new(ROOT_ID));
    let work = || {
        let pace = |p| unsafe { drop(SetThreadPriority(GetCurrentThread(), p)) };
        pace(THREAD_PRIORITY_BELOW_NORMAL);
        let (mut reader, mut slow) = (Reader::new(), false);
        loop {
            let mut q = queue.lock().unwrap();
            let next = loop {
                match q.pop() {
                    Some(n) => break Some(n),
                    None if open.load(SeqCst) == 0 => break None,
                    None => q = more.wait(q).unwrap(),
                }
            };
            drop(q);
            let Some((folder, path)) = next else { break };
            if calm.load(SeqCst) != slow {
                slow = !slow;
                pace(if slow { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_MODE_BACKGROUND_END });
            }
            if let Some((ids, content, bytes)) = reader.list(&path) {
                seen.fetch_add(bytes, SeqCst);
                let names: Vec<String> = content.folders().map(|n| join(&path, n)).collect();
                let first = scan.lock().unwrap().put(folder, &ids, content);
                if !names.is_empty() {
                    open.fetch_add(names.len(), SeqCst);
                    queue.lock().unwrap().extend(names.into_iter().enumerate().map(|(i, n)| (first + i as u32, n)));
                    more.notify_all();
                }
            }
            if open.fetch_sub(1, SeqCst) == 1 {
                let _q = queue.lock().unwrap();
                more.notify_all();
            }
        }
    };
    std::thread::scope(|s| (0..threads).for_each(|_| drop(s.spawn(work))));
    scan.into_inner().unwrap()
}

struct Journal {
    id: u64,
    first: i64,
    next: i64,
    size: i64,
}
fn root(letter: char) -> Result<Owned<HANDLE>> {
    open(&format!("{letter}:\\"), FILE_LIST_DIRECTORY.0)
}
fn ask<I, O: Default>(h: &Owned<HANDLE>, code: u32, input: Option<&I>) -> Result<O> {
    let (mut out, mut n) = (O::default(), 0);
    let given = input.map(|i| i as *const I as *const _);
    unsafe { DeviceIoControl(**h, code, given, if input.is_some() { size_of::<I>() as u32 } else { 0 }, Some(&mut out as *mut O as _), size_of::<O>() as u32, Some(&mut n), None)? };
    Ok(out)
}
fn journal(h: &Owned<HANDLE>) -> Option<Journal> {
    let j: USN_JOURNAL_DATA_V0 = ask::<(), _>(h, FSCTL_QUERY_USN_JOURNAL, None).ok()?;
    Some(Journal { id: j.UsnJournalID, first: j.FirstUsn, next: j.NextUsn, size: j.MaximumSize as i64 })
}
fn changed(h: &Owned<HANDLE>, id: u64, from: i64) -> Option<(HashSet<u64>, i64)> {
    let (mut at, mut out, mut buf) = (from, HashSet::new(), vec![0u64; 1 << 15]);
    loop {
        let q = READ_USN_JOURNAL_DATA_V0 { StartUsn: at, ReasonMask: REASONS, UsnJournalID: id, ..Default::default() };
        let mut n = 0;
        unsafe { DeviceIoControl(**h, READ_JOURNAL, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(buf.as_mut_ptr() as _), size_of_val(&buf[..]) as u32, Some(&mut n), None).ok()? };
        let (next, base) = (buf[0] as i64, buf.as_ptr() as *const u8);
        let mut o = 8;
        while o + size_of::<USN_RECORD_V2>() <= n as usize {
            let r = unsafe { &*(base.add(o) as *const USN_RECORD_V2) };
            out.insert(r.ParentFileReferenceNumber);
            if r.RecordLength == 0 {
                break;
            }
            o += r.RecordLength as usize;
        }
        if n <= 8 || next == at {
            return Some((out, next.max(at)));
        }
        at = next;
    }
}
fn serial(letter: char) -> u32 {
    let mut n = 0;
    let _ = unsafe { GetVolumeInformationW(&HSTRING::from(format!("{letter}:\\")), None, Some(&mut n), None, None, None) };
    n
}
fn turns(letter: char) -> bool {
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let r = open(&format!(r"\\.\{letter}:"), 0).and_then(|h| ask::<_, DEVICE_SEEK_PENALTY_DESCRIPTOR>(&h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q)));
    r.is_ok_and(|d| d.IncursSeekPenalty)
}

fn place(letter: char) -> PathBuf {
    data_dir().join("index").join(format!("{letter}.idx"))
}
fn load(letter: char) -> Option<Volume> {
    let v = Volume::open(letter, Arc::new(Mapped::open(&place(letter))?))?;
    (v.stamp.serial == serial(letter)).then_some(v)
}
fn keep(path: &std::path::Path, write: impl FnOnce(&mut dyn Write) -> std::io::Result<()>) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    let mut out = BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?);
    let done = write(&mut out).and_then(|()| out.flush());
    drop(out);
    done.inspect_err(|_| drop(std::fs::remove_file(path)))
}
fn read(letter: char, calm: &AtomicBool, seen: &AtomicU64) -> Option<PathBuf> {
    let j = root(letter).ok().and_then(|h| journal(&h));
    let stamp = Stamp { serial: serial(letter), time: now() as u32, journal: j.as_ref().map_or(0, |j| j.id), usn: j.map_or(0, |j| j.next) };
    let threads = (cores() / 2).clamp(2, 8);
    let scan = walk(letter, threads, calm, seen);
    let path = place(letter).with_extension("new");
    if scan.is_empty() || serial(letter) != stamp.serial || root(letter).is_err() {
        return None;
    }
    keep(&path, |out| index::save(&scan, stamp, out)).ok().map(|_| path)
}
fn cores() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub letter: char,
    pub path: String,
    pub area: Rect,
}
#[derive(Debug)]
pub enum Cmd {
    Start,
    Stop,
    Look,
    Find(String, u64),
    Map(Wanted),
    Again,
    Changed(String),
    MapClosed,
    Ready(char, Option<PathBuf>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub letter: char,
    pub path: String,
    pub size: u64,
    pub disks: Vec<Disk>,
    pub blocks: Vec<Block>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub files: usize,
    pub drives: Vec<char>,
    pub reading: Option<char>,
}
pub enum Event {
    Found(String, Vec<Found>, usize),
    NotReady(String),
    Map(Map),
    Disks(Vec<Disk>),
    Reading(char, u64),
    Status(Status),
}

#[derive(Clone)]
pub struct Index {
    to: Sender<Cmd>,
    turn: Arc<AtomicU64>,
}
impl Index {
    pub fn send(&self, c: Cmd) {
        let _ = self.to.send(c);
    }
    pub fn find(&self, query: String) {
        self.send(Cmd::Find(query, self.turn.fetch_add(1, SeqCst) + 1));
    }
}

struct Open {
    v: Volume,
    todo: Vec<u32>,
    reach: i64,
    room: i64,
    looked: Option<Instant>,
    sums: Option<Vec<u64>>,
}

struct Service {
    to: Sender<Cmd>,
    post: Post<Event>,
    turn: Arc<AtomicU64>,
    disks: HashMap<char, Open>,
    waiting: Vec<char>,
    reading: Option<char>,
    wanted: Option<Wanted>,
    map_due: bool,
    find_due: Option<(String, u64)>,
    status: Status,
    reader: Reader,
    calm: Arc<AtomicBool>,
    failed: HashMap<char, Instant>,
    on: bool,
}

pub fn start(post: Post<Event>) -> Index {
    let (to, rx) = channel();
    let turn = Arc::new(AtomicU64::new(0));
    let me = Index { to: to.clone(), turn: turn.clone() };
    thread("index", move || Service::new(to, post, turn).run(rx));
    me
}

impl Service {
    fn new(to: Sender<Cmd>, post: Post<Event>, turn: Arc<AtomicU64>) -> Service {
        Service {
            to,
            post,
            turn,
            disks: HashMap::new(),
            waiting: vec![],
            reading: None,
            wanted: None,
            map_due: false,
            find_due: None,
            status: Status::default(),
            reader: Reader::new(),
            calm: Arc::default(),
            failed: HashMap::new(),
            on: false,
        }
    }
    fn run(mut self, rx: Receiver<Cmd>) {
        loop {
            let busy = self.disks.values().any(|d| !d.todo.is_empty());
            let next = match busy {
                true => rx.try_recv().map_err(|e| if e == std::sync::mpsc::TryRecvError::Empty { RecvTimeoutError::Timeout } else { RecvTimeoutError::Disconnected }),
                false => rx.recv_timeout(ROUND),
            };
            match next {
                Ok(c) => self.take(c),
                Err(RecvTimeoutError::Timeout) if busy => self.catch_up(),
                Err(RecvTimeoutError::Timeout) => {
                    self.look();
                    self.tidy();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
    fn take(&mut self, c: Cmd) {
        match c {
            Cmd::Start => {
                self.on = true;
                stats::fixed().into_iter().for_each(|l| self.need(l));
                self.look();
            }
            Cmd::Stop => {
                self.on = false;
                self.waiting.clear();
                let kept = self.wanted_letter();
                for l in stats::fixed().into_iter().filter(|l| Some(*l) != kept) {
                    self.disks.remove(&l);
                    let _ = std::fs::remove_file(place(l));
                }
                self.tell();
            }
            Cmd::Look => self.look(),
            Cmd::Find(q, turn) => {
                if !self.on {
                    self.take(Cmd::Start);
                }
                self.find(&q, turn);
                if self.disks.values().any(|d| d.looked.is_none_or(|t| t.elapsed() > REST)) {
                    self.look();
                }
                self.find_due = Some((q, turn));
            }
            Cmd::Map(w) => {
                let new = self.wanted.as_ref().is_none_or(|o| o.letter != w.letter);
                if new {
                    (self.post)(Event::Disks(stats::disks()));
                }
                self.need(w.letter);
                self.wanted = Some(w);
                self.pace();
                self.map();
                if new {
                    let l = self.wanted_letter();
                    self.disks.iter_mut().filter(|d| Some(*d.0) == l).for_each(|d| d.1.todo.push(ROOT));
                    self.look();
                    self.map_due = true;
                }
            }
            Cmd::Changed(path) => {
                let letter = path.chars().next().unwrap_or_default().to_ascii_uppercase();
                if let Some(d) = self.disks.get_mut(&letter) {
                    let f = d.v.folder_at(&path).0;
                    d.todo.push(f);
                }
                self.look();
                self.map_due = true;
            }
            Cmd::Again => {
                let silent = self.wanted_letter().filter(|l| self.disks.get(l).is_some_and(|d| d.v.stamp.journal == 0));
                if let Some(l) = silent {
                    self.read(l);
                }
                if let Some(l) = self.wanted_letter() {
                    self.need(l);
                }
                self.look();
                self.map_due = true;
                if self.idle() {
                    self.finish();
                }
            }
            Cmd::MapClosed => {
                (self.wanted, self.map_due) = (None, false);
                self.pace();
                self.disks.values_mut().for_each(|d| d.sums = None);
                if !self.on {
                    self.disks.clear();
                }
            }
            Cmd::Ready(letter, path) => self.ready(letter, path),
        }
    }
    fn need(&mut self, letter: char) {
        if self.disks.contains_key(&letter) || self.reading == Some(letter) || self.waiting.contains(&letter) {
            return;
        }
        match load(letter) {
            Some(v) => self.opened(v),
            None => self.read(letter),
        }
    }
    fn opened(&mut self, v: Volume) {
        let reach = v.stamp.usn;
        self.failed.remove(&v.letter);
        let places = [STORE.to_string(), format!(r"Program Files\{STORE}")].map(|p| v.folder_at(&format!(r"{}:\{p}", v.letter)));
        let todo = places.into_iter().filter(|p| p.1).map(|p| p.0).collect();
        self.disks.insert(v.letter, Open { v, todo, reach, room: i64::MAX, looked: None, sums: None });
        self.tell();
    }
    fn read(&mut self, letter: char) {
        if self.reading.is_some() {
            if self.reading != Some(letter) && !self.waiting.contains(&letter) {
                self.waiting.push(letter);
                self.waiting.sort_by_key(|l| std::cmp::Reverse(turns(*l)));
            }
            return;
        }
        self.reading = Some(letter);
        self.tell();
        self.pace();
        let calm = self.calm.clone();
        let (to, post, seen) = (self.to.clone(), self.post.clone(), Arc::new(AtomicU64::new(0)));
        thread("index read", move || {
            let (done, watch) = (Arc::new(AtomicBool::new(false)), seen.clone());
            let ended = done.clone();
            thread("index tell", move || {
                while !ended.load(SeqCst) {
                    post(Event::Reading(letter, watch.load(SeqCst)));
                    std::thread::sleep(TELL);
                }
            });
            let path = read(letter, &calm, &seen);
            done.store(true, SeqCst);
            let _ = to.send(Cmd::Ready(letter, path));
        });
    }
    fn wanted_letter(&self) -> Option<char> {
        self.wanted.as_ref().map(|w| w.letter)
    }
    fn pace(&self) {
        let Some(l) = self.reading else { return };
        let wanted = self.wanted_letter() == Some(l);
        self.calm.store(!wanted && (self.disks.contains_key(&l) || turns(l)), SeqCst);
    }
    fn ready(&mut self, letter: char, path: Option<PathBuf>) {
        self.reading = None;
        let wanted = self.wanted_letter();
        match path {
            Some(new) if self.on || wanted == Some(letter) => self.swap(letter, &new),
            Some(new) => drop(std::fs::remove_file(new)),
            None => drop(self.failed.insert(letter, Instant::now())),
        }
        if wanted == Some(letter) && !self.disks.contains_key(&letter) {
            let path = format!("{letter}:\\");
            (self.post)(Event::Map(Map { letter, path, size: 0, disks: stats::disks(), blocks: vec![] }));
        }
        let next = self.waiting.iter().position(|l| Some(*l) == wanted).map(|i| self.waiting.remove(i));
        if let Some(next) = next.or_else(|| self.waiting.pop()) {
            self.read(next);
        }
        self.tell();
        self.look();
        self.map();
    }
    fn swap(&mut self, letter: char, new: &std::path::Path) {
        self.disks.remove(&letter);
        let done = std::fs::rename(new, place(letter));
        if let Some(v) = load(letter) {
            self.opened(v);
        }
        if done.is_err() || !self.disks.contains_key(&letter) {
            self.failed.insert(letter, Instant::now());
        }
    }
    fn tell(&mut self) {
        let mut drives: Vec<char> = self.disks.keys().copied().collect();
        drives.sort_unstable();
        let s = Status { files: self.disks.values().map(|d| d.v.len()).sum(), drives, reading: self.reading };
        if s != self.status {
            self.status = s.clone();
            (self.post)(Event::Status(s));
        }
    }

    fn look(&mut self) {
        let mut stale = vec![];
        let there = stats::fixed();
        self.disks.retain(|l, _| there.contains(l));
        if self.on {
            for l in there {
                if !self.gave_up(l) {
                    self.need(l);
                }
            }
        }
        for (letter, d) in &mut self.disks {
            d.looked = Some(Instant::now());
            let Ok(h) = root(*letter) else { continue };
            if serial(*letter) != d.v.stamp.serial {
                stale.push(*letter);
                continue;
            }
            let news = journal(&h).filter(|j| d.v.stamp.journal == j.id && d.reach >= j.first).and_then(|j| {
                d.room = j.size / 8 * FAR;
                if j.next == d.reach {
                    Some((HashSet::new(), j.next))
                } else {
                    changed(&h, j.id, d.reach)
                }
            });
            match news {
                Some((ids, next)) => {
                    d.reach = next;
                    d.todo.extend(ids.iter().filter_map(|id| d.v.known(*id)).filter(|f| d.v.alive(*f)));
                    d.todo.sort_by_cached_key(|f| std::cmp::Reverse((d.v.depth(*f), *f)));
                    d.todo.dedup();
                    if d.todo.len() > TOO_MANY {
                        d.todo.clear();
                        stale.push(*letter);
                    }
                }
                None if d.v.stamp.journal != 0 || (now() as u32).saturating_sub(d.v.stamp.time) > STALE => stale.push(*letter),
                None => {}
            }
        }
        for l in stale {
            if !self.gave_up(l) {
                self.read(l);
            }
        }
        self.tell();
        if self.idle() {
            self.finish();
        }
    }
    fn gave_up(&self, letter: char) -> bool {
        self.failed.get(&letter).is_some_and(|t| t.elapsed() < PAUSE)
    }
    fn idle(&self) -> bool {
        self.disks.values().all(|d| d.todo.is_empty())
    }
    fn catch_up(&mut self) {
        let start = Instant::now();
        for d in self.disks.values_mut() {
            while let Some(f) = d.todo.pop() {
                if d.v.alive(f) {
                    let (ids, content, _) = self.reader.list(&d.v.path(f)).unwrap_or_default();
                    d.todo.extend(d.v.replace(f, &ids, content));
                    d.sums = None;
                }
                if start.elapsed() > SLICE {
                    return;
                }
            }
        }
        self.finish();
    }
    fn finish(&mut self) {
        for d in self.disks.values_mut() {
            d.v.settle();
        }
        if let Some((q, turn)) = self.find_due.take() {
            self.find(&q, turn);
        }
        if std::mem::take(&mut self.map_due) {
            self.map();
        }
    }
    fn tidy(&mut self) {
        let old = |d: &Open| (now() as u32).saturating_sub(d.v.stamp.time) > CALM;
        let heavy = |d: &Open| d.todo.is_empty() && (d.v.changes() > HEAVY || d.reach - d.v.stamp.usn > d.room && old(d));
        let list: Vec<char> = self.disks.iter().filter(|(_, d)| heavy(d)).map(|(l, _)| *l).collect();
        for l in list {
            let new = place(l).with_extension("new");
            let d = &self.disks[&l];
            let stamp = Stamp { usn: d.reach, time: now() as u32, ..d.v.stamp };
            if keep(&new, |out| d.v.save(stamp, out)).is_ok() {
                self.swap(l, &new);
            }
        }
    }

    fn find(&mut self, q: &str, turn: u64) {
        let go_on = || self.turn.load(SeqCst) == turn;
        if !go_on() {
            return;
        }
        if self.disks.is_empty() {
            return (self.post)(Event::NotReady(q.into()));
        }
        let query = Query::new(q, now(), crate::util::to_local(now()) - now());
        let (mut all, mut count) = (vec![], 0);
        for d in self.disks.values_mut() {
            d.v.settle();
            let (found, n) = d.v.find(&query, MOST, now() as u32, (cores() / 2).clamp(1, 8), &go_on);
            all.extend(found);
            count += n;
        }
        if go_on() {
            all.sort_by_key(|f| std::cmp::Reverse((f.rank, f.score, f.time)));
            all.truncate(MOST);
            (self.post)(Event::Found(q.into(), all, count));
        }
    }
    fn map(&mut self) {
        let Some(w) = &self.wanted else { return };
        let Some(d) = self.disks.get_mut(&w.letter) else { return };
        d.v.settle();
        let sums = d.sums.get_or_insert_with(|| d.v.sums());
        let (folder, _) = d.v.folder_at(&w.path);
        let path = d.v.path(folder);
        let disks = stats::disks();
        let size = sums.get(folder as usize).copied().unwrap_or(0);
        let mut extra = vec![];
        if let Some(x) = disks.iter().find(|x| x.letter == w.letter && folder == ROOT) {
            extra.push((Part::Free, x.free));
            extra.push((Part::Other, (x.total - x.free).saturating_sub(size)));
        }
        let blocks = layout(&d.v.counted(sums), folder, &path, w.area, &extra);
        (self.post)(Event::Map(Map { letter: w.letter, path, size, disks, blocks }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_is_read_as_it_is() {
        let dir = std::env::temp_dir().join(format!("smooth-index-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        std::fs::write(dir.join("żółw.txt"), [0; 1234]).unwrap();
        let (ids, content, bytes) = Reader::new().list(&dir.to_string_lossy()).unwrap();
        assert_eq!((ids.len(), content.len(), bytes), (1, 2, 1234));
        assert_eq!(content.folders().collect::<Vec<_>>(), ["in"]);
        for gone in ["nowhere", STORE] {
            assert!(Reader::new().list(&dir.join(gone).to_string_lossy()).is_none());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_drive_that_cannot_be_read_is_not_tried_again_at_once() {
        let (to, _rx) = channel();
        let (said, heard) = channel();
        let said = Mutex::new(said);
        let post: Post<Event> = Arc::new(move |e| drop(said.lock().unwrap().send(e)));
        let mut s = Service::new(to, post, Arc::default());
        s.wanted = Some(Wanted { letter: '?', path: "?:\\".into(), area: Rect::default() });
        s.reading = Some('?');
        s.ready('?', None);
        assert!(s.gave_up('?') && !s.gave_up('C') && s.reading.is_none());
        assert!(heard.try_iter().any(|e| matches!(e, Event::Map(m) if m.letter == '?' && m.blocks.is_empty())));
    }
    #[test]
    fn half_a_file_is_not_left_behind() {
        let f = std::env::temp_dir().join(format!("smooth-half-{}", std::process::id()));
        let full = |out: &mut dyn Write| out.write_all(b"half").and(Err(std::io::ErrorKind::StorageFull.into()));
        assert!(keep(&f, full).is_err() && !f.exists());
        assert!(keep(&f, |out| out.write_all(b"all")).is_ok() && f.exists());
        std::fs::remove_file(f).unwrap();
    }
}
