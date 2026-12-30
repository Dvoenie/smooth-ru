use crate::search::fold;
use crate::sieve::{self, Sieve};
use crate::storage::{Folders, Kid};
use memchr::memchr2_iter;
use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

pub const ROOT: u32 = 0;
const NONE: u32 = u32::MAX;
const MAGIC: [u8; 8] = *b"SMIDX001";
const HEAD: usize = 64;
const FOLDER: u64 = 1 << 63;
const DEEPEST: usize = 512;
const LARGEST: u64 = 1 << 50;
const MOST_WORDS: usize = 8;
const NO_ID: u64 = 0;

fn is_own_folder(code: u64) -> bool {
    code & FOLDER != 0 && code != Kind::Link.code()
}

#[derive(Default, Clone)]
pub struct Content {
    names: String,
    rows: Vec<Row>,
}
#[derive(Clone, Copy)]
struct Row {
    size: u64,
    end: u32,
    time: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    File(u64),
    Link,
    Folder(u64),
}
impl Kind {
    fn code(self) -> u64 {
        match self {
            Kind::File(size) => size.min(LARGEST),
            Kind::Link => FOLDER | NONE as u64,
            Kind::Folder(id) => FOLDER | id,
        }
    }
}
#[derive(Clone, Copy)]
struct Entry<'a> {
    name: &'a str,
    time: u32,
    code: u64,
}
impl Entry<'_> {
    fn is_folder(&self) -> bool {
        self.code & FOLDER != 0
    }
    fn folder(&self) -> Option<u32> {
        Some(self.code as u32).filter(|d| self.is_folder() && *d != NONE)
    }
}

impl Content {
    pub fn push(&mut self, name: &str, time: u32, kind: Kind) -> bool {
        if name.contains('\0') {
            return false;
        }
        self.names.push_str(name);
        self.rows.push(Row { size: kind.code(), end: self.names.len() as u32, time });
        true
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        self.iter().filter(|e| is_own_folder(e.code)).map(|e| e.name)
    }
    fn get(&self, i: usize) -> Option<Entry<'_>> {
        let r = self.rows.get(i)?;
        let from = if i == 0 { 0 } else { self.rows[i - 1].end as usize };
        Some(Entry { name: &self.names[from..r.end as usize], time: r.time, code: r.size })
    }
    fn iter(&self) -> impl Iterator<Item = Entry<'_>> {
        (0..self.rows.len()).filter_map(|i| self.get(i))
    }
}

pub struct Scan {
    ids: Vec<u64>,
    lists: Vec<Content>,
}
impl Scan {
    pub fn new(root: u64) -> Scan {
        Scan { ids: vec![root], lists: vec![Content::default()] }
    }
    pub fn put(&mut self, folder: u32, ids: &[u64], mut c: Content) -> u32 {
        let first = self.ids.len() as u32;
        let folders = c.rows.iter_mut().filter(|r| is_own_folder(r.size));
        for (next, r) in (first..).zip(folders) {
            r.size = FOLDER | next as u64;
        }
        self.ids.extend(ids);
        self.lists.resize_with(self.ids.len(), Content::default);
        self.lists[folder as usize] = c;
        first
    }
    pub fn len(&self) -> usize {
        self.lists.iter().map(Content::len).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp {
    pub serial: u32,
    pub time: u32,
    pub journal: u64,
    pub usn: i64,
}

trait Drive {
    fn folders(&self) -> usize;
    fn id(&self, folder: u32) -> u64;
    fn each(&self, folder: u32, f: &mut dyn FnMut(Entry));
}
impl Drive for Scan {
    fn folders(&self) -> usize {
        self.ids.len()
    }
    fn id(&self, folder: u32) -> u64 {
        self.ids[folder as usize]
    }
    fn each(&self, folder: u32, f: &mut dyn FnMut(Entry)) {
        self.lists[folder as usize].iter().for_each(f);
    }
}

pub fn save(scan: &Scan, stamp: Stamp, out: &mut dyn Write) -> io::Result<()> {
    write(scan, stamp, out)
}

fn write(d: &dyn Drive, stamp: Stamp, out: &mut dyn Write) -> io::Result<()> {
    let mut place = vec![NONE; d.folders()];
    place[ROOT as usize] = 0;
    let (mut order, mut parents, mut own, mut first) = (vec![ROOT], vec![NONE], vec![NONE], vec![]);
    let (mut entries, mut odd, mut i) = (0u32, vec![], 0);
    while i < order.len() {
        first.push(entries);
        d.each(order[i], &mut |e| {
            if let Some(f) = e.folder().filter(|f| place.get(*f as usize) == Some(&NONE)) {
                place[f as usize] = order.len() as u32;
                order.push(f);
                parents.push(i as u32);
                own.push(entries);
            }
            if !e.name.is_ascii() {
                odd.push(entries);
            }
            entries += 1;
        });
        i += 1;
    }
    first.push(entries);
    let ids: Vec<u64> = order.iter().map(|f| d.id(*f)).collect();
    let mut by_id: Vec<u32> = (0..ids.len() as u32).collect();
    by_id.sort_unstable_by_key(|f| ids[*f as usize]);
    let mut head = MAGIC.to_vec();
    for n in [stamp.serial, stamp.time, order.len() as u32, entries, odd.len() as u32, 0] {
        head.extend(n.to_le_bytes());
    }
    head.extend(stamp.journal.to_le_bytes());
    head.extend(stamp.usn.to_le_bytes());
    head.resize(HEAD, 0);
    out.write_all(&head)?;
    let mut result = Ok(());
    let mut put = |out: &mut dyn Write, b: &[u8]| {
        if result.is_ok() {
            result = out.write_all(b);
        }
    };
    ids.iter().for_each(|n| put(out, &n.to_le_bytes()));
    let (mut from, mut taken) = (0, vec![false; order.len()]);
    for f in &order {
        d.each(*f, &mut |e| {
            let code = match e.folder().map(|x| place[x as usize]) {
                Some(p) if own[p as usize] == from && !std::mem::replace(&mut taken[p as usize], true) => FOLDER | p as u64,
                Some(_) => Kind::Link.code(),
                None => e.code,
            };
            put(out, &code.to_le_bytes());
            from += 1;
        });
    }
    for list in [&parents, &own, &first] {
        list.iter().for_each(|n| put(out, &n.to_le_bytes()));
    }
    order.iter().for_each(|f| d.each(*f, &mut |e| put(out, &e.time.to_le_bytes())));
    order.iter().enumerate().for_each(|(i, f)| d.each(*f, &mut |_| put(out, &(i as u32).to_le_bytes())));
    let mut end = 0u32;
    put(out, &end.to_le_bytes());
    for f in &order {
        d.each(*f, &mut |e| {
            end += e.name.len() as u32 + 1;
            put(out, &end.to_le_bytes());
        });
    }
    for list in [&by_id, &odd] {
        list.iter().for_each(|n| put(out, &n.to_le_bytes()));
    }
    for f in &order {
        d.each(*f, &mut |e| {
            put(out, e.name.as_bytes());
            put(out, &[0]);
        });
    }
    result
}

#[derive(Clone, Copy, Default)]
struct Places {
    folders: usize,
    entries: usize,
    odd: usize,
    ids: usize,
    sizes: usize,
    parents: usize,
    own: usize,
    first: usize,
    times: usize,
    inside: usize,
    names: usize,
    by_id: usize,
    odds: usize,
    text: usize,
}
#[derive(Clone, Copy)]
struct Base<'a> {
    b: &'a [u8],
    p: &'a Places,
}
impl<'a> Base<'a> {
    fn small(&self, list: usize, i: usize) -> u32 {
        let at = list + i * 4;
        self.b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    fn big(&self, list: usize, i: usize) -> u64 {
        let at = list + i * 8;
        self.b.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
    }
    fn bytes(&self, i: usize) -> &'a [u8] {
        let (from, to) = (self.small(self.p.names, i) as usize, self.small(self.p.names, i + 1) as usize);
        self.b.get(self.p.text + from..(self.p.text + to).saturating_sub(1)).unwrap_or_default()
    }
    fn entry(&self, i: usize) -> Entry<'a> {
        Entry { name: std::str::from_utf8(self.bytes(i)).unwrap_or_default(), time: self.small(self.p.times, i), code: self.code(i) }
    }
    fn code(&self, i: usize) -> u64 {
        match self.big(self.p.sizes, i) {
            c if c & FOLDER != 0 && c as u32 as usize >= self.p.folders => Kind::Link.code(),
            c if c & FOLDER == 0 => c.min(LARGEST),
            c => c,
        }
    }
    fn parent(&self, folder: usize) -> u32 {
        match self.small(self.p.parents, folder) {
            _ if folder == ROOT as usize => NONE,
            p if p as usize >= folder => ROOT,
            p => p,
        }
    }
    fn inside(&self, i: usize) -> u32 {
        self.small(self.p.inside, i)
    }
    fn range(&self, folder: u32) -> std::ops::Range<usize> {
        let at = |i| (self.small(self.p.first, i) as usize).min(self.p.entries);
        at(folder as usize)..at(folder as usize + 1)
    }
}

pub type Bytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

struct Fresh {
    id: u64,
    parent: u32,
    name: Box<str>,
}

const REPLACED: u8 = 1;
const GONE: u8 = 2;
const DEAD: u8 = 4;
const QUIET: u8 = 8;
const HIDDEN: u8 = 16;
const SHIPPED: u8 = 32;

pub struct Volume {
    pub letter: char,
    pub stamp: Stamp,
    base: Bytes,
    places: Places,
    state: Vec<u8>,
    fresh: Vec<Fresh>,
    ids: HashMap<u64, u32>,
    moved: HashMap<u32, (u32, Box<str>)>,
    lists: HashMap<u32, Content>,
    settled: bool,
}

impl Drive for Volume {
    fn folders(&self) -> usize {
        self.places.folders + self.fresh.len()
    }
    fn id(&self, folder: u32) -> u64 {
        match self.added(folder) {
            Some(f) => f.id,
            None => self.base().big(self.places.ids, folder as usize),
        }
    }
    fn each(&self, folder: u32, f: &mut dyn FnMut(Entry)) {
        match self.lists.get(&folder) {
            Some(l) => l.iter().for_each(f),
            None if (folder as usize) < self.places.folders => {
                let b = self.base();
                b.range(folder).for_each(|i| f(b.entry(i)));
            }
            None => {}
        }
    }
}

const NOISE: [&str; 13] =
    ["appdata", "windows", "programdata", "node_modules", ".git", "winsxs", "intermediate", "deriveddatacache", "__pycache__", ".cache", "windowsapps", "site-packages", "system volume information"];
const BOUGHT: [&str; 6] = ["program files", "program files (x86)", "steamapps", "epic games", "thirdparty", "vendor"];
const UNSEEN: [&str; 3] = ["$recycle.bin", "start menu", "recent"];

impl Volume {
    pub fn open(letter: char, base: Bytes) -> Option<Volume> {
        let b = (*base).as_ref();
        if b.len() < HEAD || b[..8] != MAGIC {
            return None;
        }
        let small = |i: usize| u32::from_le_bytes(b[8 + i * 4..12 + i * 4].try_into().unwrap());
        let big = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let stamp = Stamp { serial: small(0), time: small(1), journal: big(32), usn: big(40) as i64 };
        let (folders, entries, odd) = (small(2) as usize, small(3) as usize, small(4) as usize);
        let mut at = HEAD;
        let mut take = |n: usize, size: usize| {
            let from = at;
            at += n * size;
            from
        };
        let p = Places {
            folders,
            entries,
            odd,
            ids: take(folders, 8),
            sizes: take(entries, 8),
            parents: take(folders, 4),
            own: take(folders, 4),
            first: take(folders + 1, 4),
            times: take(entries, 4),
            inside: take(entries, 4),
            names: take(entries + 1, 4),
            by_id: take(folders, 4),
            odds: take(odd, 4),
            text: take(0, 1),
        };
        if folders == 0 || b.len() < p.text || b.len() - p.text != (Base { b, p: &p }).small(p.names, entries) as usize {
            return None;
        }
        let mut v = Volume { letter, stamp, places: p, state: vec![0; folders], fresh: vec![], ids: HashMap::new(), moved: HashMap::new(), lists: HashMap::new(), settled: true, base: base.clone() };
        for f in 1..folders as u32 {
            v.state[f as usize] = v.manner(f);
        }
        Some(v)
    }
    fn base(&self) -> Base<'_> {
        Base { b: (*self.base).as_ref(), p: &self.places }
    }
    fn parent(&self, folder: u32) -> u32 {
        if let Some(m) = self.moved.get(&folder) {
            return m.0;
        }
        match self.added(folder) {
            Some(f) => f.parent,
            None => self.base().parent(folder as usize),
        }
    }
    fn folder_name(&self, folder: u32) -> &str {
        if let Some(m) = self.moved.get(&folder) {
            return &m.1;
        }
        match self.added(folder) {
            Some(f) => &f.name,
            None if folder == ROOT => "",
            None => {
                let b = self.base();
                b.entry(b.small(b.p.own, folder as usize) as usize).name
            }
        }
    }
    fn added(&self, folder: u32) -> Option<&Fresh> {
        self.fresh.get((folder as usize).wrapping_sub(self.places.folders))
    }
    fn manner(&self, folder: u32) -> u8 {
        let above = self.state.get(self.parent(folder) as usize).map_or(0, |s| s & (QUIET | HIDDEN | SHIPPED));
        let name = self.folder_name(folder);
        let is = |list: &[&str]| list.iter().any(|n| n.eq_ignore_ascii_case(name));
        above | if is(&NOISE) || name.starts_with('.') { QUIET } else { 0 } | if is(&UNSEEN) { HIDDEN } else { 0 } | if is(&BOUGHT) { SHIPPED } else { 0 }
    }
    fn way(&self, folder: u32) -> Vec<u32> {
        let up = |f: &u32| Some(self.parent(*f)).filter(|p| *f != ROOT && *p != NONE);
        let mut v: Vec<u32> = std::iter::successors(Some(folder), up).take(DEEPEST).collect();
        v.reverse();
        v
    }
    pub fn path(&self, folder: u32) -> String {
        let mut s = format!("{}:", self.letter);
        for f in self.way(folder).into_iter().skip(1) {
            s.push('\\');
            s.push_str(self.folder_name(f));
        }
        if folder == ROOT {
            s.push('\\');
        }
        s
    }
    pub fn depth(&self, folder: u32) -> usize {
        self.way(folder).len()
    }
    pub fn known(&self, id: u64) -> Option<u32> {
        if let Some(f) = self.ids.get(&id) {
            return Some(*f);
        }
        let b = self.base();
        let (mut low, mut high) = (0, self.places.folders);
        while low < high {
            let mid = (low + high) / 2;
            let f = b.small(b.p.by_id, mid).min(self.places.folders as u32 - 1);
            match b.big(b.p.ids, f as usize).cmp(&id) {
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
                std::cmp::Ordering::Equal => return Some(f),
            }
        }
        None
    }
    pub fn alive(&self, folder: u32) -> bool {
        self.state.get(folder as usize).is_some_and(|s| s & (GONE | DEAD) == 0)
    }
    pub fn folder_at(&self, path: &str) -> (u32, bool) {
        let mut at = ROOT;
        for part in path.split('\\').skip(1).filter(|p| !p.is_empty()) {
            let low = part.to_lowercase();
            let mut next = None;
            self.each(at, &mut |e| {
                if next.is_none() && e.name.len() == part.len() && e.name.to_lowercase() == low {
                    next = e.folder();
                }
            });
            match next {
                Some(n) => at = n,
                None => return (at, false),
            }
        }
        (at, true)
    }

    pub fn replace(&mut self, folder: u32, ids: &[u64], mut c: Content) -> Vec<u32> {
        let mut before = vec![];
        self.each(folder, &mut |e| before.extend(e.folder()));
        let (mut ids, mut now, mut new) = (ids.iter(), vec![], vec![]);
        let mut from = 0;
        for i in 0..c.rows.len() {
            let r = c.rows[i];
            let name = &c.names[from..r.end as usize];
            from = r.end as usize;
            if !is_own_folder(r.size) {
                continue;
            }
            let Some(id) = ids.next() else { break };
            let known = match *id {
                NO_ID => before.iter().copied().find(|f| self.parent(*f) == folder && self.folder_name(*f) == name),
                id => self.known(id),
            };
            let f = match known {
                Some(f) => {
                    if self.parent(f) != folder || self.folder_name(f) != name {
                        self.moved.insert(f, (folder, name.into()));
                        self.settled = false;
                    }
                    if self.state[f as usize] & GONE != 0 {
                        self.state[f as usize] &= !GONE;
                        self.settled = false;
                    }
                    f
                }
                None => {
                    let f = self.folders() as u32;
                    self.fresh.push(Fresh { id: *id, parent: folder, name: name.into() });
                    if *id != NO_ID {
                        self.ids.insert(*id, f);
                    }
                    self.state.push(REPLACED);
                    self.state[f as usize] |= self.manner(f);
                    new.push(f);
                    f
                }
            };
            c.rows[i].size = FOLDER | f as u64;
            now.push(f);
        }
        now.sort_unstable();
        for f in before.into_iter().filter(|f| now.binary_search(f).is_err()) {
            if self.parent(f) == folder {
                self.state[f as usize] |= GONE;
                self.settled = false;
            }
        }
        self.state[folder as usize] |= REPLACED;
        self.lists.insert(folder, c);
        new
    }
    pub fn settle(&mut self) {
        if std::mem::replace(&mut self.settled, true) {
            return;
        }
        for s in &mut self.state {
            *s &= !DEAD;
        }
        let mut seen = vec![false; self.folders()];
        seen[ROOT as usize] = true;
        let mut open = vec![];
        for f in 0..self.folders() as u32 {
            let mut at = f;
            while !seen[at as usize] {
                seen[at as usize] = true;
                open.push(at);
                at = self.parent(at);
                if at as usize >= seen.len() {
                    break;
                }
            }
            for f in open.drain(..).rev() {
                let dead = self.state[f as usize] & GONE != 0 || self.state.get(self.parent(f) as usize).is_none_or(|s| s & DEAD != 0);
                let kept = self.state[f as usize] & (REPLACED | GONE);
                self.state[f as usize] = kept | self.manner(f) | if dead { DEAD } else { 0 };
            }
        }
    }
    pub fn len(&self) -> usize {
        self.places.entries
    }
    pub fn is_empty(&self) -> bool {
        self.places.entries == 0
    }
    pub fn changes(&self) -> usize {
        self.lists.values().map(Content::len).sum::<usize>() + self.lists.len()
    }
    pub fn save(&self, stamp: Stamp, out: &mut dyn Write) -> io::Result<()> {
        write(self, stamp, out)
    }

    pub fn sums(&self) -> Vec<u64> {
        let mut sums = vec![0; self.folders()];
        let mut seen = vec![false; self.folders()];
        seen[ROOT as usize] = true;
        let (mut order, mut i) = (vec![(ROOT, ROOT)], 0);
        while i < order.len() {
            let (f, _) = order[i];
            let mut own = 0;
            self.each(f, &mut |e| match e.folder() {
                Some(k) if !std::mem::replace(&mut seen[k as usize], true) => order.push((k, f)),
                None if !e.is_folder() => own += taken(e.code),
                _ => {}
            });
            sums[f as usize] = own;
            i += 1;
        }
        for (f, parent) in order.into_iter().skip(1).rev() {
            sums[parent as usize] += sums[f as usize];
        }
        sums
    }
    pub fn counted<'a>(&'a self, sums: &'a [u64]) -> Counted<'a> {
        Counted { v: self, sums }
    }
}

const CLUSTER: u64 = 4096;
const TINY: u64 = 700;
fn taken(size: u64) -> u64 {
    if size < TINY {
        size
    } else {
        size.div_ceil(CLUSTER) * CLUSTER
    }
}

pub struct Counted<'a> {
    v: &'a Volume,
    sums: &'a [u64],
}
impl Folders for Counted<'_> {
    fn size(&self, folder: u32) -> u64 {
        self.sums.get(folder as usize).copied().unwrap_or(0)
    }
    fn kids(&self, folder: u32, least: u64) -> Vec<Kid> {
        let (mut out, mut place) = (vec![], 0);
        self.v.each(folder, &mut |e| {
            let size = match e.folder() {
                Some(f) => self.size(f),
                None if e.is_folder() => 0,
                None => taken(e.code),
            };
            if size >= least.max(1) {
                out.push(Kid { place, size, folder: e.folder() });
            }
            place += 1;
        });
        out
    }
    fn name(&self, folder: u32, place: u32) -> String {
        let e = match self.v.lists.get(&folder) {
            Some(l) => l.get(place as usize),
            None => {
                let b = self.v.base();
                b.range(folder).nth(place as usize).map(|i| b.entry(i))
            }
        };
        e.map_or(String::new(), |e| e.name.into())
    }
}

struct Word {
    text: Vec<u8>,
    rare: usize,
    glob: Option<Vec<u8>>,
}
pub struct Query {
    words: Vec<Word>,
    inside: Vec<Word>,
    not: Vec<Word>,
    pub sieve: Sieve,
}
struct Above {
    words: Vec<Vec<bool>>,
    inside: Vec<Vec<bool>>,
    not: Vec<Vec<bool>>,
}
fn has(folders: &[bool], folder: u32) -> bool {
    folders.get(folder as usize) == Some(&true)
}

fn plain(s: &str) -> String {
    s.chars().map(fold).collect()
}
fn rarity(b: u8) -> usize {
    b"etaoinsrlcdhupmgfybwkvxjqz".iter().position(|c| *c == b).unwrap_or(match b {
        b'.' | b'_' | b'-' | b'0'..=b'2' => 6,
        _ => 14,
    })
}

impl Query {
    pub fn new(s: &str, now: i64, away: i64) -> Query {
        let (words, sieve) = sieve::read(s, now, away);
        let word = |w: &String| {
            let w = plain(w);
            let wild = w.contains(['*', '?']);
            let text = w.split(['*', '?']).max_by_key(|p| p.len())?.as_bytes().to_vec();
            let rare = (0..text.len()).max_by_key(|i| rarity(text[*i]))?;
            Some(Word { text, rare, glob: wild.then(|| w.into_bytes()) })
        };
        let all = |v: &[String]| v.iter().filter_map(word).take(MOST_WORDS).collect();
        Query { words: all(&words), inside: all(&sieve.inside), not: all(&sieve.not), sieve }
    }
}

fn glob(p: &[u8], s: &[u8]) -> bool {
    let (mut i, mut k, mut star) = (0, 0, None);
    while k < s.len() {
        match p.get(i) {
            Some(b'*') => {
                star = Some((i, k));
                i += 1;
            }
            Some(c) if *c == b'?' || c.eq_ignore_ascii_case(&s[k]) => (i, k) = (i + 1, k + 1),
            _ => match star {
                Some((si, sk)) => {
                    star = Some((si, sk + 1));
                    (i, k) = (si + 1, sk + 1);
                }
                None => return false,
            },
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}

impl Word {
    fn place(&self, name: &[u8]) -> Option<usize> {
        let n = self.text.len();
        let last = name.len().checked_sub(n)?;
        let c = self.text[self.rare];
        let at = memchr2_iter(c, c.to_ascii_uppercase(), &name[self.rare..=last + self.rare]).find(|i| name[*i..*i + n].eq_ignore_ascii_case(&self.text))?;
        self.glob.as_ref().is_none_or(|g| glob(g, name)).then_some(at)
    }
    fn worth(&self, name: &[u8], at: usize) -> i32 {
        let end = at + self.text.len();
        if self.glob.is_some() {
            return 500;
        }
        let stem = name.iter().rposition(|c| *c == b'.').unwrap_or(name.len());
        let start =
            at == 0 || !name[at - 1].is_ascii_alphanumeric() || name[at - 1].is_ascii_lowercase() && name[at].is_ascii_uppercase() || name[at].is_ascii_digit() != name[at - 1].is_ascii_digit();
        match (at, start) {
            (0, _) if end == name.len() => 1000,
            (0, _) if end == stem => 960,
            (0, _) => 800,
            (_, true) => 600,
            _ => 300,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub time: u32,
    pub score: i32,
    pub rank: (bool, i64),
}
#[derive(Clone, Copy)]
struct Hit {
    rank: (bool, i64),
    score: i32,
    time: u32,
    folder: u32,
    entry: u32,
}

const PART: usize = 1 << 15;

struct Best {
    hits: Vec<Hit>,
    count: usize,
    max: usize,
}
impl Best {
    fn new(max: usize) -> Best {
        Best { hits: vec![], count: 0, max }
    }
    fn add(&mut self, h: Hit) {
        self.count += 1;
        self.hits.push(h);
        if self.hits.len() > self.max * 8 {
            self.cut();
        }
    }
    fn cut(&mut self) {
        self.hits.sort_unstable_by_key(|h| std::cmp::Reverse((h.rank, h.score, h.time, h.folder, h.entry)));
        self.hits.truncate(self.max);
    }
}

impl Volume {
    pub fn find(&self, q: &Query, max: usize, now: u32, threads: usize, go_on: &(dyn Fn() -> bool + Sync)) -> (Vec<Found>, usize) {
        if q.words.is_empty() && !q.sieve.active() || q.sieve.drive.is_some_and(|d| d != self.letter) {
            return (vec![], 0);
        }
        let above = std::thread::scope(|s| {
            let words = if q.words.len() > 1 { &q.words[..] } else { &[] };
            let all = [words, &q.inside, &q.not].map(|v| v.iter().map(|w| s.spawn(|| self.under(w))).collect::<Vec<_>>());
            let [words, inside, not] = all.map(|v| v.into_iter().map(|t| t.join().unwrap_or_default()).collect());
            Above { words, inside, not }
        });
        let next = AtomicUsize::new(0);
        let b = self.base();
        let parts = self.places.entries.div_ceil(PART);
        let work = || {
            let mut best = Best::new(max);
            loop {
                let n = next.fetch_add(1, Relaxed);
                if n >= parts || !go_on() {
                    break;
                }
                let range = n * PART..((n + 1) * PART).min(self.places.entries);
                if q.words.is_empty() {
                    self.every(b, range.clone(), q, &above, now, &mut best);
                }
                for w in 0..q.words.len() {
                    self.part(b, range.clone(), q, w, &above, now, &mut best);
                }
            }
            best
        };
        let mut best = Best::new(max);
        std::thread::scope(|s| {
            let all: Vec<_> = (1..threads.min(parts)).map(|_| s.spawn(work)).collect();
            for part in std::iter::once(work()).chain(all.into_iter().filter_map(|t| t.join().ok())) {
                best.count += part.count;
                best.hits.extend(part.hits);
            }
        });
        let mut look = |f: u32, i: usize, e: Entry| {
            let name = plain(e.name);
            if let Some(h) = self.weigh(q, &above, (f, i), name.as_bytes(), e, now, None) {
                best.add(h);
            }
        };
        for i in (0..self.places.odd).map(|i| b.small(b.p.odds, i) as usize) {
            let f = b.inside(i);
            if self.state.get(f as usize).is_some_and(|s| s & REPLACED == 0) {
                look(f, i, b.entry(i));
            }
        }
        for (f, l) in &self.lists {
            l.iter().enumerate().for_each(|(i, e)| look(*f, i, e));
        }
        best.cut();
        let found = best.hits.iter().filter_map(|h| {
            let e = match self.lists.get(&h.folder) {
                Some(l) => l.get(h.entry as usize)?,
                None => b.entry(h.entry as usize),
            };
            let path = crate::storage::join(&self.path(h.folder), e.name);
            Some(Found { name: e.name.into(), path, folder: e.is_folder(), size: if e.is_folder() { 0 } else { e.code }, time: e.time, score: h.score, rank: h.rank })
        });
        (found.collect(), best.count)
    }
    #[allow(clippy::too_many_arguments)]
    fn part(&self, b: Base, range: std::ops::Range<usize>, q: &Query, w: usize, above: &Above, now: u32, best: &mut Best) {
        let start = |i: usize| b.small(b.p.names, i) as usize;
        let (from, to) = (start(range.start), start(range.end));
        let Some(text) = b.b.get(b.p.text + from..b.p.text + to) else { return };
        let word = &q.words[w];
        let (c, n) = (word.text[word.rare], word.text.len());
        let mut entry = range.start;
        let mut done = 0;
        for at in memchr2_iter(c, c.to_ascii_uppercase(), text) {
            if at < done + word.rare {
                continue;
            }
            let at = at - word.rare;
            if !text.get(at..at + n).is_some_and(|t| t.eq_ignore_ascii_case(&word.text)) {
                continue;
            }
            let mut step = 1;
            while entry + step < range.end && start(entry + step).saturating_sub(from) <= at {
                entry += step;
                step *= 2;
            }
            let (mut low, mut high) = (entry, (entry + step).min(range.end));
            while high - low > 1 {
                let mid = (low + high) / 2;
                if start(mid).saturating_sub(from) <= at {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            entry = low;
            done = start(entry + 1).saturating_sub(from);
            let Some(name) = text.get(start(entry).saturating_sub(from)..done.saturating_sub(1)) else { continue };
            let f = b.inside(entry);
            if !name.is_ascii() || self.state.get(f as usize).is_none_or(|s| s & REPLACED != 0) {
                continue;
            }
            let e = Entry { name: "", time: b.small(b.p.times, entry), code: b.code(entry) };
            if let Some(h) = self.weigh(q, above, (f, entry), name, e, now, Some(w)) {
                best.add(h);
            }
        }
    }
    fn every(&self, b: Base, range: std::ops::Range<usize>, q: &Query, above: &Above, now: u32, best: &mut Best) {
        for entry in range {
            let e = Entry { name: "", time: b.small(b.p.times, entry), code: b.code(entry) };
            if !q.sieve.fits(e.is_folder(), e.code, e.time) {
                continue;
            }
            let (f, name) = (b.inside(entry), b.bytes(entry));
            if !name.is_ascii() || self.state.get(f as usize).is_none_or(|s| s & REPLACED != 0) {
                continue;
            }
            if let Some(h) = self.weigh(q, above, (f, entry), name, e, now, None) {
                best.add(h);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn weigh(&self, q: &Query, above: &Above, (folder, entry): (u32, usize), name: &[u8], e: Entry, now: u32, by: Option<usize>) -> Option<Hit> {
        let state = *self.state.get(folder as usize)?;
        if state & (DEAD | GONE | HIDDEN) != 0 || !q.sieve.fits(e.is_folder(), e.code, e.time) || !q.sieve.fits_name(e.is_folder(), name) {
            return None;
        }
        if !above.inside.iter().all(|a| has(a, folder)) || above.not.iter().any(|a| has(a, folder)) || q.not.iter().any(|w| w.place(name).is_some()) {
            return None;
        }
        let words = &q.words;
        let (mut sum, mut first) = (0, None);
        for (i, w) in words.iter().enumerate() {
            sum += match w.place(name) {
                Some(at) => {
                    first = first.or(Some(i));
                    w.worth(name, at)
                }
                None if above.words.get(i).is_some_and(|a| has(a, folder)) => 250,
                None => return None,
            };
        }
        if first.is_none() && !words.is_empty() || by.is_some_and(|w| first != Some(w)) {
            return None;
        }
        const DAY: u32 = 86400;
        let fresh = match now.saturating_sub(e.time) / DAY {
            _ if e.is_folder() => 40,
            0 => 120,
            1..=7 => 90,
            8..=31 => 60,
            32..=366 => 25,
            _ => 0,
        };
        let quiet = match state {
            s if s & QUIET != 0 => 400,
            s if s & SHIPPED != 0 => 150,
            _ => 0,
        };
        let score = sum / words.len().max(1) as i32 + fresh - quiet - name.len() as i32 / 4;
        let rank = q.sieve.rank(score, e.is_folder(), e.code, e.time, quiet > 0);
        Some(Hit { rank, score, time: e.time, folder, entry: entry as u32 })
    }
    fn under(&self, w: &Word) -> Vec<bool> {
        let n = self.folders();
        let mut known = vec![None; n];
        known[ROOT as usize] = Some(false);
        let mut open = vec![];
        for f in 0..n as u32 {
            let mut at = f;
            let yes = loop {
                match known.get(at as usize) {
                    Some(None) if open.len() < DEEPEST => {
                        open.push(at);
                        let name = self.folder_name(at);
                        let hit = if name.is_ascii() { w.place(name.as_bytes()) } else { w.place(plain(name).as_bytes()) };
                        if hit.is_some() {
                            break true;
                        }
                        at = self.parent(at);
                    }
                    Some(Some(x)) => break *x,
                    _ => break false,
                }
            };
            for f in open.drain(..) {
                known[f as usize] = Some(yes);
            }
        }
        known.into_iter().map(|k| k == Some(true)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;
    use crate::storage::{layout, Part};

    const NOW: u32 = 1_800_000_000;
    const OLD: u32 = 1_000_000_000;

    fn content(rows: &[(&str, u32, Kind)]) -> (Vec<u64>, Content) {
        let mut c = Content::default();
        assert!(rows.iter().all(|r| c.push(r.0, r.1, r.2)) && !c.push("a\0b", 0, Kind::Link));
        (rows.iter().filter_map(|r| if let Kind::Folder(id) = r.2 { Some(id) } else { None }).collect(), c)
    }
    fn volume(bytes: Vec<u8>) -> Option<Volume> {
        Volume::open('C', Arc::new(bytes))
    }
    fn sample() -> Volume {
        let mut s = Scan::new(5);
        let (ids, c) = content(&[("Work", OLD, Kind::Folder(50)), ("Windows", OLD, Kind::Folder(20)), ("report.txt", OLD, Kind::File(10)), ("Loop", OLD, Kind::Link)]);
        let first = s.put(ROOT, &ids, c);
        let (ids, c) = content(&[("Quarterly Report.docx", NOW, Kind::File(100)), ("żółw.png", OLD, Kind::File(7)), ("Old", OLD, Kind::Folder(9))]);
        let old = s.put(first, &ids, c);
        let (ids, c) = content(&[("report.txt", NOW, Kind::File(1000)), ("scene.blend", OLD, Kind::File(3))]);
        s.put(first + 1, &ids, c);
        let (ids, c) = content(&[("budget report 2.xlsx", OLD, Kind::File(500))]);
        s.put(old, &ids, c);
        let mut out = vec![];
        save(&s, Stamp { serial: 7, time: NOW, journal: 3, usn: -4 }, &mut out).unwrap();
        volume(out).unwrap()
    }
    fn paths(v: &Volume, q: &str) -> Vec<String> {
        v.find(&Query::new(q, NOW as i64, 0), 50, NOW, 4, &|| true).0.into_iter().map(|f| f.path).collect()
    }
    #[test]
    fn a_search_can_sort_and_leave_out() {
        let v = sample();
        assert!(paths(&v, "").is_empty());
        assert_eq!(paths(&v, "type:file sort:large")[..2], [r"C:\Windows\report.txt", r"C:\Work\Old\budget report 2.xlsx"]);
        assert_eq!(paths(&v, "type:file sort:new")[0], r"C:\Work\Quarterly Report.docx", "one's own comes before what programs brought");
        assert_eq!(paths(&v, "type:picture"), [r"C:\Work\żółw.png"]);
        assert_eq!(paths(&v, "report in:work changed:today"), [r"C:\Work\Quarterly Report.docx"]);
        assert_eq!(paths(&v, "report not:windows size:<200b type:txt"), [r"C:\report.txt"]);
        assert_eq!(paths(&v, "report in:C: type:xlsx"), [r"C:\Work\Old\budget report 2.xlsx"]);
        assert!(paths(&v, "report in:D:").is_empty());
        assert_eq!(paths(&v, "type:folder in:work"), [r"C:\Work\Old"]);
    }
    fn again(v: &Volume) -> Volume {
        let mut out = vec![];
        v.save(v.stamp, &mut out).unwrap();
        volume(out).unwrap()
    }

    #[test]
    fn what_was_saved_can_be_read() {
        let v = sample();
        assert_eq!((v.stamp, v.len()), (Stamp { serial: 7, time: NOW, journal: 3, usn: -4 }, 10));
        assert_eq!(v.path(v.known(9).unwrap()), r"C:\Work\Old");
        assert_eq!(v.path(ROOT), "C:\\");
        assert_eq!(v.known(77), None);
        assert_eq!(v.folder_at(r"c:\work\OLD"), (v.known(9).unwrap(), true));
        assert_eq!(v.folder_at(r"C:\Work\Nowhere"), (v.known(50).unwrap(), false));
    }
    #[test]
    fn a_drive_without_numbers_for_its_folders_is_followed_by_name() {
        let mut s = Scan::new(5);
        let (ids, c) = content(&[("One", OLD, Kind::Folder(0)), ("Two", OLD, Kind::Folder(0))]);
        let first = s.put(ROOT, &ids, c);
        s.put(first, &[], content(&[("a.txt", OLD, Kind::File(1))]).1);
        s.put(first + 1, &[], content(&[("b.txt", OLD, Kind::File(2))]).1);
        let mut out = vec![];
        save(&s, Stamp::default(), &mut out).unwrap();
        let mut v = volume(out).unwrap();
        let (ids, c) = content(&[("Two", OLD, Kind::Folder(0)), ("Three", OLD, Kind::Folder(0)), ("Four", OLD, Kind::Folder(0))]);
        let new = v.replace(ROOT, &ids, c);
        assert_eq!(new.len(), 2);
        v.replace(new[0], &[], content(&[("c.txt", OLD, Kind::File(4))]).1);
        v.settle();
        for v in [&v, &again(&v)] {
            let mut found = paths(v, "txt");
            found.sort();
            assert_eq!(found, [r"C:\Three\c.txt", r"C:\Two\b.txt"]);
            assert_eq!(v.sums()[ROOT as usize], 6);
        }
    }
    #[test]
    fn own_files_come_before_what_programs_brought() {
        let mut s = Scan::new(5);
        let (ids, c) = content(&[("Program Files", OLD, Kind::Folder(1)), ("AppData", OLD, Kind::Folder(2)), ("Work", OLD, Kind::Folder(3))]);
        let first = s.put(ROOT, &ids, c);
        for i in 0..3 {
            s.put(first + i, &[], content(&[("notes.txt", OLD, Kind::File(1))]).1);
        }
        let mut out = vec![];
        save(&s, Stamp::default(), &mut out).unwrap();
        assert_eq!(paths(&volume(out).unwrap(), "notes"), [r"C:\Work\notes.txt", r"C:\Program Files\notes.txt", r"C:\AppData\notes.txt"]);
    }
    #[test]
    fn a_broken_file_is_refused_or_harmless() {
        let mut good = vec![];
        sample().save(Stamp::default(), &mut good).unwrap();
        assert!(volume(vec![]).is_none() && volume(good[..good.len() - 1].to_vec()).is_none() && volume(vec![0; 500]).is_none());
        for at in 8..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0xff;
            if let Some(v) = volume(bad) {
                paths(&v, "report work");
                paths(&v, "o");
                v.folder_at(r"C:\Work\Old");
                [5, 9, 20, 50].iter().filter_map(|id| v.known(*id)).for_each(|f| drop(v.path(f)));
                let sums = v.sums();
                layout(&v.counted(&sums), ROOT, "C:\\", rect(0.0, 0.0, 900.0, 600.0), &[]);
                v.save(v.stamp, &mut vec![]).unwrap();
            }
        }
    }
    #[test]
    fn the_best_file_comes_first() {
        let v = sample();
        assert_eq!(paths(&v, "report"), [r"C:\report.txt", r"C:\Work\Quarterly Report.docx", r"C:\Windows\report.txt", r"C:\Work\Old\budget report 2.xlsx"]);
        assert_eq!(paths(&v, "REPORT quarterly"), [r"C:\Work\Quarterly Report.docx"]);
        assert_eq!(paths(&v, "\"budget report\""), [r"C:\Work\Old\budget report 2.xlsx"]);
        assert_eq!(paths(&v, "old report"), [r"C:\Work\Old\budget report 2.xlsx"]);
        assert_eq!(paths(&v, "*.blend"), [r"C:\Windows\scene.blend"]);
        assert_eq!(paths(&v, "r?port.*").len(), 2);
        assert_eq!(paths(&v, "zolw"), [r"C:\Work\żółw.png"]);
        assert_eq!(paths(&v, "Żółw"), [r"C:\Work\żółw.png"]);
        assert_eq!(paths(&v, "work"), [r"C:\Work"]);
        assert!(paths(&v, "").is_empty() && paths(&v, "*").is_empty() && paths(&v, "txtLoop").is_empty());
        assert!(v.find(&Query::new("report", 0, 0), 50, NOW, 4, &|| false).0.is_empty());
        assert_eq!(v.find(&Query::new("report", 0, 0), 1, NOW, 1, &|| true).1, 4);
    }
    #[test]
    fn changes_are_seen_at_once_and_after_saving() {
        let mut v = sample();
        let (work, old) = (v.known(50).unwrap(), v.known(9).unwrap());
        let (ids, c) = content(&[("Report final.docx", NOW, Kind::File(100)), ("New", NOW, Kind::Folder(60))]);
        let new = v.replace(work, &ids, c);
        assert_eq!(new.len(), 1);
        let (ids, c) = content(&[("Older", OLD, Kind::Folder(9)), ("report draft.txt", NOW, Kind::File(1))]);
        assert!(v.replace(new[0], &ids, c).is_empty());
        v.settle();
        assert_eq!(v.path(old), r"C:\Work\New\Older");
        let check = |v: &Volume| {
            let mut p = paths(v, "report");
            p.sort();
            assert_eq!(p, [r"C:\Windows\report.txt", r"C:\Work\New\Older\budget report 2.xlsx", r"C:\Work\New\report draft.txt", r"C:\Work\Report final.docx", r"C:\report.txt"]);
            assert_eq!(v.sums()[ROOT as usize], 10 + CLUSTER + 3 + 100 + 1 + 500);
        };
        check(&v);
        let w = again(&v);
        check(&w);
        assert_eq!((w.changes(), w.known(60).is_some()), (0, true));
        v.replace(work, &[], Content::default());
        v.settle();
        assert_eq!(paths(&v, "report").len(), 2);
        assert!(!v.alive(old) && v.alive(work));
        assert_eq!(v.sums()[ROOT as usize], 10 + CLUSTER + 3);
        assert_eq!(again(&v).known(9), None);
        let (ids, c) = content(&[("Back", OLD, Kind::Folder(9))]);
        v.replace(work, &ids, c);
        v.settle();
        assert_eq!(paths(&v, "budget"), [r"C:\Work\Back\budget report 2.xlsx"]);
    }
    #[test]
    fn the_map_is_drawn_from_it() {
        let v = sample();
        let sums = v.sums();
        let all = layout(&v.counted(&sums), ROOT, "C:\\", rect(0.0, 0.0, 900.0, 600.0), &[(Part::Free, 400)]);
        let names: Vec<&str> = all.iter().filter(|b| b.depth == 1).map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Windows", "Work", "", "report.txt"]);
        assert!(all.iter().any(|b| b.path == r"C:\Work\Old\budget report 2.xlsx" && b.size == 500 && b.part == Part::File));
    }
}
