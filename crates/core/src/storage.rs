use crate::{rect, Rect};

pub struct Kid {
    pub place: u32,
    pub size: u64,
    pub folder: Option<u32>,
}
pub trait Folders {
    fn size(&self, folder: u32) -> u64;
    fn kids(&self, folder: u32, least: u64) -> Vec<Kid>;
    fn name(&self, folder: u32, place: u32) -> String;
}

pub fn guarded(path: &str, windows: &str) -> bool {
    let low = |s: &str| s.trim_end_matches('\\').to_lowercase();
    let (path, windows) = (low(path), low(windows));
    let parts: Vec<&str> = path.split('\\').collect();
    let within = |dir: &str| path.strip_prefix(dir).is_some_and(|r| r.is_empty() || r.starts_with('\\'));
    const KEPT: [&str; 11] = ["users", "program files", "program files (x86)", "programdata", "recovery", "boot", "efi", "pagefile.sys", "swapfile.sys", "hiberfil.sys", "documents and settings"];
    match parts[..] {
        [] | [_] => true,
        _ if parts.contains(&"windowsapps") => true,
        [_, top] if KEPT.contains(&top) => true,
        [_, "users", _] => true,
        [_, "$recycle.bin" | "system volume information", ..] => true,
        _ => within(&windows),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    File,
    Folder,
    Free,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub part: Part,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub r: Rect,
    pub depth: usize,
    pub hue: usize,
    pub leaf: bool,
}

const ALONE: f64 = 0.9;
pub const HEAD: f32 = 18.0;
const GAP: f32 = 1.5;
const PAD: f32 = 2.5;
const SMALLEST: f32 = 3.0;
const FRAME: (f32, f32) = (34.0, 32.0);

struct Item {
    part: Part,
    size: u64,
    place: u32,
    folder: Option<u32>,
}

struct Plan<'a> {
    source: &'a dyn Folders,
    out: Vec<Block>,
}

pub fn layout(source: &dyn Folders, at: u32, path: &str, area: Rect, extra: &[(Part, u64)]) -> Vec<Block> {
    let mut plan = Plan { source, out: vec![] };
    let total = source.size(at) + extra.iter().map(|e| e.1).sum::<u64>();
    let area = area.inset(-GAP / 2.0, -GAP / 2.0);
    let mut items = plan.items(at, total, area);
    items.extend(extra.iter().map(|(part, size)| Item { part: *part, size: *size, place: 0, folder: None }));
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    let mut rank = 0;
    for (i, r) in squarify(items, total, area) {
        let mine = own_hue(&i, source.size(at), rank);
        rank += matches!(i.part, Part::File | Part::Folder) as usize;
        plan.nest(i, at, path, r, 1, mine);
    }
    plan.out
}
fn own_hue(i: &Item, of: u64, rank: usize) -> Option<usize> {
    (i.part != Part::Folder || (i.size as f64) < of as f64 * ALONE).then_some(rank)
}

pub fn join(dir: &str, name: &str) -> String {
    format!("{}\\{name}", dir.trim_end_matches('\\'))
}

impl Plan<'_> {
    fn items(&self, folder: u32, total: u64, area: Rect) -> Vec<Item> {
        let least = (total as f64 * (SMALLEST * SMALLEST) as f64 / (area.w * area.h).max(1.0) as f64) as u64;
        let part = |k: &Kid| if k.folder.is_some() { Part::Folder } else { Part::File };
        let mut v: Vec<Item> = self.source.kids(folder, least).into_iter().map(|k| Item { part: part(&k), size: k.size, place: k.place, folder: k.folder }).collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.size));
        v
    }
    fn nest(&mut self, i: Item, inside: u32, path: &str, r: Rect, depth: usize, hue: Option<usize>) {
        let r = r.inset(GAP / 2.0, GAP / 2.0);
        if r.w < SMALLEST || r.h < SMALLEST {
            return;
        }
        let name = if matches!(i.part, Part::File | Part::Folder) { self.source.name(inside, i.place) } else { String::new() };
        let path = if name.is_empty() { String::new() } else { join(path, &name) };
        let area = rect(r.x + PAD, r.y + HEAD, r.w - 2.0 * PAD, r.h - HEAD - PAD);
        let kids = match i.folder.filter(|_| r.w >= FRAME.0 && r.h >= FRAME.1) {
            Some(f) => self.items(f, i.size, area),
            None => vec![],
        };
        self.out.push(Block { part: i.part, name, path: path.clone(), size: i.size, r, depth, hue: hue.unwrap_or(0), leaf: kids.is_empty() });
        for (rank, (k, r)) in squarify(kids, i.size, area).into_iter().enumerate() {
            let hue = hue.or_else(|| own_hue(&k, i.size, rank));
            self.nest(k, i.folder.unwrap_or_default(), &path, r, depth + 1, hue);
        }
    }
}

fn squarify(items: Vec<Item>, total: u64, mut a: Rect) -> Vec<(Item, Rect)> {
    let mut out = vec![];
    let scale = a.w as f64 * a.h as f64 / total.max(1) as f64;
    let mut left = items.into_iter().peekable();
    while let Some(big) = left.peek().map(|i| i.size as f64 * scale) {
        if a.w < SMALLEST || a.h < SMALLEST || big < (SMALLEST * SMALLEST) as f64 {
            break;
        }
        let side = a.w.min(a.h) as f64;
        let (mut sum, mut worst, mut row) = (0.0, f64::MAX, vec![]);
        while let Some(i) = left.peek() {
            let small = i.size as f64 * scale;
            let next = sum + small;
            let ratio = (side * side * big / (next * next)).max(next * next / (side * side * small.max(1e-9)));
            if !row.is_empty() && ratio > worst {
                break;
            }
            (sum, worst) = (next, ratio);
            row.extend(left.next());
        }
        let across = a.w < a.h;
        let depth = (sum / side) as f32;
        let mut strip = if across { a.cut_top(depth) } else { a.cut_left(depth) };
        for i in row {
            let long = (i.size as f64 * scale / sum * side) as f32;
            out.push((i, if across { strip.cut_left(long) } else { strip.cut_top(long) }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Made(Vec<Vec<(&'static str, u64, Option<u32>)>>);
    impl Folders for Made {
        fn size(&self, folder: u32) -> u64 {
            self.0[folder as usize].iter().map(|k| k.1).sum()
        }
        fn kids(&self, folder: u32, least: u64) -> Vec<Kid> {
            self.0[folder as usize].iter().enumerate().filter(|(_, k)| k.1 >= least).map(|(i, k)| Kid { place: i as u32, size: k.1, folder: k.2 }).collect()
        }
        fn name(&self, folder: u32, place: u32) -> String {
            self.0[folder as usize][place as usize].0.into()
        }
    }

    #[test]
    fn every_block_has_the_area_it_deserves() {
        let t = Made(vec![vec![("Games", 800, Some(1)), ("Documents", 200, Some(2))], vec![("sound.pak", 200, None), ("levels.pak", 600, None)], vec![("a.docx", 200, None)]]);
        let area = rect(10.0, 20.0, 1000.0, 600.0);
        let all = layout(&t, 0, "C:\\", area, &[(Part::Free, 1000)]);
        let of = |path: &str| all.iter().find(|b| b.path == path).cloned().unwrap();
        let share = |b: &Block| (b.r.w + GAP) * (b.r.h + GAP) / ((area.w + GAP) * (area.h + GAP));
        assert!((share(&of("")) - 0.5).abs() < 0.01 && of("").part == Part::Free);
        let (outer, inner) = (of(r"C:\Games"), of(r"C:\Games\levels.pak"));
        assert!((share(&outer) - 0.4).abs() < 0.01);
        assert!(all.iter().all(|b| b.r.x >= 9.9 && b.r.y >= 19.9 && b.r.right() <= 1010.1 && b.r.bottom() <= 620.1));
        assert!(!outer.leaf && inner.leaf && inner.depth == 2 && inner.hue == outer.hue && inner.size == 600);
        assert!(of(r"C:\Documents").hue != outer.hue);
        assert!(inner.r.y >= outer.r.y + HEAD - 0.1 && inner.r.right() <= outer.r.right());
        for (i, a) in all.iter().enumerate() {
            for b in all[i + 1..].iter().filter(|b| b.depth == a.depth) {
                let apart = a.r.right() <= b.r.x + 0.1 || b.r.right() <= a.r.x + 0.1 || a.r.bottom() <= b.r.y + 0.1 || b.r.bottom() <= a.r.y + 0.1;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }
    #[test]
    fn dust_and_empty_folders_are_no_trouble() {
        let area = rect(0.0, 0.0, 300.0, 200.0);
        let t = Made(vec![vec![("many", 50_000, Some(1)), ("empty", 0, Some(2))], vec![("x", 1, None); 50_000], vec![]]);
        assert!(layout(&t, 0, "D:\\", area, &[]).len() < 10);
        assert!(layout(&t, 2, r"D:\empty", area, &[]).is_empty());
    }
    #[test]
    fn windows_and_its_files_stay() {
        let kept = |p: &str| guarded(p, r"C:\Windows");
        for p in [
            r"C:\",
            r"C:\Windows",
            r"c:\windows\System32\x.dll",
            r"C:\Users",
            r"C:\Users\Someone",
            r"C:\Program Files\",
            r"C:\pagefile.sys",
            r"C:\$Recycle.Bin\S-1",
            r"C:\Program Files\WindowsApps\Notes_1.0",
            "D:",
        ] {
            assert!(kept(p), "{p}");
        }
        for p in [r"C:\Windows.old", r"C:\Games", r"C:\Users\Someone\Downloads", r"C:\Program Files\Old Game", r"D:\pagefiles\x"] {
            assert!(!kept(p), "{p}");
        }
    }
}
