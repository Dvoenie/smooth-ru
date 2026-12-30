use super::*;

pub(super) fn disk(letter: char, free: u64) -> os::stats::Disk {
    os::stats::Disk { letter, label: String::new(), free: free << 30, total: 1000 << 30, busy: 0.0 }
}
pub(super) const FOUND: [(&str, &str, u64); 7] = [
    ("Garden in spring.png", r"C:\Pictures\2026", 4800),
    ("Garden plan.png", r"D:\Projects\House", 1900),
    ("garden-gate.png", r"D:\Projects\House\Doors", 730),
    ("Rose garden.png", r"C:\Pictures\2025", 5200),
    ("Winter garden.png", r"C:\Pictures\2025", 3900),
    ("roof.png", r"D:\Projects\Garden shed", 860),
    ("front view.png", r"D:\Projects\Garden shed", 1240),
];
pub(super) fn file((name, dir, size): &(&str, &str, u64)) -> smooth_core::index::Found {
    smooth_core::index::Found { name: name.to_string(), path: format!(r"{dir}\{name}"), folder: false, size: size << 10, time: 1_781_000_000, score: 800, rank: (true, 800) }
}
pub(super) fn scenery(n: usize) -> Rc<Bitmap> {
    const SIDE: u32 = 96;
    const SKY: [u32; 4] = [0x7fb8ff, 0xffb27f, 0xb9a5ff, 0x8fe0ea];
    const LAND: [u32; 3] = [0x3f9a54, 0x6fae3c, 0x2f7f6b];
    let (sky, land) = (rgb(SKY[n % SKY.len()]), rgb(LAND[n % LAND.len()]));
    let at = |x: u32, y: u32| {
        let (u, v) = (x as f32 / SIDE as f32, y as f32 / SIDE as f32);
        let hill = |high: f32, wide: f32| v > high + 0.12 * (u * wide + n as f32 * 1.7).sin();
        let sun = (u - 0.72).hypot(v - 0.24) < 0.1;
        match () {
            _ if hill(0.76, 4.0) => land,
            _ if hill(0.6, 6.0) => land.mix(sky, 0.35),
            _ if sun => rgb(0xfff3c4),
            _ => sky.mix(Color::WHITE, v * 0.6),
        }
    };
    let px = |i: u32| {
        let c = at(i % SIDE, i / SIDE);
        [c.b, c.g, c.r, 1.0].map(|v| (v * 255.0).round() as u8)
    };
    Bitmap::new(SIDE, SIDE, (0..SIDE * SIDE).flat_map(px).collect())
}
const PILES: [Pile; 11] = [
    &[("Games", 0, 1), ("Users", 0, 2), ("Program Files", 0, 3), ("Windows", 0, 4), ("pagefile.sys", 32, 0)],
    &[("Harbour", 0, 5), ("Night Train", 0, 6), ("Orchard", 0, 6)],
    &[("Videos", 0, 7), ("Documents", 0, 8), ("Pictures", 0, 9), ("Music", 0, 9)],
    &[("Studio", 0, 10), ("Editor", 0, 9), ("Browser", 0, 9)],
    &[("System32", 0, 9), ("WinSxS", 0, 9), ("Installer", 6, 0)],
    &[("world.pak", 84, 0), ("textures.pak", 46, 0), ("sound.pak", 22, 0), ("video.pak", 12, 0), ("shaders", 0, 9)],
    &[("levels.pak", 38, 0), ("music.pak", 14, 0), ("characters.pak", 11, 0), ("ui.pak", 3, 0)],
    &[("Holiday.mp4", 41, 0), ("Concert.mp4", 28, 0), ("Interview.mov", 19, 0), ("Garden.mp4", 9, 0)],
    &[("Archive.zip", 24, 0), ("Drawings", 0, 9), ("Letters", 0, 9)],
    &[("2026", 5, 0), ("2025", 4, 0), ("2024", 3, 0), ("2023", 2, 0), ("2022", 1, 0), ("2021", 1, 0), ("2020", 1, 0)],
    &[("Assets", 31, 0), ("Plugins", 0, 9), ("Cache", 17, 0)],
];
struct Made;
impl Folders for Made {
    fn size(&self, folder: u32) -> u64 {
        PILES[folder as usize].iter().map(|p| if p.2 > 0 { self.size(p.2 as u32) } else { p.1 << 30 }).sum()
    }
    fn kids(&self, folder: u32, _: u64) -> Vec<Kid> {
        let kid = |(i, p): (usize, &(&str, u64, usize))| Kid { place: i as u32, size: if p.2 > 0 { self.size(p.2 as u32) } else { p.1 << 30 }, folder: Some(p.2 as u32).filter(|f| *f > 0) };
        PILES[folder as usize].iter().enumerate().map(kid).collect()
    }
    fn name(&self, folder: u32, place: u32) -> String {
        PILES[folder as usize][place as usize].0.into()
    }
}
pub(super) const FREE: u64 = 312;
pub(super) fn storage(ctx: Ctx) -> os::index::Map {
    let size = Made.size(0);
    let extra = [(Part::Free, FREE << 30), (Part::Other, ((1000 - FREE) << 30) - size)];
    let blocks = layout(&Made, 0, "C:\\", views::storage::map_area(ctx), &extra);
    os::index::Map { letter: 'C', path: "C:\\".into(), size, disks: vec![], blocks }
}
pub(super) fn unread(size: u32) -> Rc<Bitmap> {
    let half = size as f32 / 2.0;
    let edge = |x: u32, y: u32| (half - (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half)).clamp(0.0, 1.0);
    let px = (0..size * size).flat_map(|i| {
        let a = edge(i % size, i / size);
        [0x45, 0x42, 0xff, 0xff].map(|v| (v as f32 * a) as u8)
    });
    Bitmap::new(size, size, px.collect())
}
