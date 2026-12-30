use crate::date::{Date, DAY};

const KEYS: [&str; 6] = ["type:", "changed:", "size:", "sort:", "in:", "not:"];
const TYPES: [(&[&str], &[&str]); 6] = [
    (&["picture", "image", "photo"], &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg", "heic", "avif", "ico", "psd", "raw", "cr2", "nef", "arw", "dng", "exr", "tga"]),
    (&["video", "movie"], &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "mpg", "mpeg", "flv", "mts", "m2ts"]),
    (&["sound", "audio", "music"], &["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma", "opus", "aif", "aiff", "mid"]),
    (&["document", "doc", "text"], &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "epub"]),
    (&["program", "app"], &["exe", "msi", "msix", "appx", "bat", "cmd", "ps1", "lnk"]),
    (&["archive"], &["zip", "7z", "rar", "tar", "gz", "xz", "bz2", "zst", "tgz", "cab", "iso"]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Order {
    #[default]
    Best,
    New,
    Old,
    Large,
    Small,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Types {
    pub folders: bool,
    pub files: bool,
    pub ends: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sieve {
    pub order: Order,
    pub types: Option<Types>,
    pub changed: Option<(i64, i64)>,
    pub size: Option<(u64, u64)>,
    pub drive: Option<char>,
    pub inside: Vec<String>,
    pub not: Vec<String>,
}

impl Sieve {
    const OPEN: Sieve = Sieve { order: Order::Best, types: None, changed: None, size: None, drive: None, inside: vec![], not: vec![] };
    pub fn active(&self) -> bool {
        *self != Self::OPEN
    }
    pub fn fits(&self, folder: bool, size: u64, time: u32) -> bool {
        self.changed.is_none_or(|(from, to)| (from..to).contains(&(time as i64))) && self.size.is_none_or(|(least, most)| !folder && (least..=most).contains(&size))
    }
    pub fn fits_name(&self, folder: bool, name: &[u8]) -> bool {
        self.types.as_ref().is_none_or(|t| match folder {
            true => t.folders,
            false => t.files || name.iter().rposition(|c| *c == b'.').is_some_and(|at| t.ends.iter().any(|e| name[at + 1..].eq_ignore_ascii_case(e.as_bytes()))),
        })
    }
    pub fn rank(&self, score: i32, folder: bool, size: u64, time: u32, aside: bool) -> (bool, i64) {
        match self.order {
            Order::Best => (true, score as i64),
            Order::New => (!aside, time as i64),
            Order::Old => (!aside && time > 0, -(time as i64)),
            Order::Large => (!folder, size as i64),
            Order::Small => (!folder, -(size as i64)),
        }
    }
}

pub fn read(s: &str, now: i64, away: i64) -> (Vec<String>, Sieve) {
    let mut parts: Vec<String> = vec![];
    for (i, part) in s.split('"').enumerate() {
        match parts.last_mut().filter(|p| i % 2 == 1 && KEYS.iter().any(|k| p.eq_ignore_ascii_case(k))) {
            Some(key) => key.push_str(part),
            None if i % 2 == 1 => parts.push(part.into()),
            None => parts.extend(part.split_whitespace().map(String::from)),
        }
    }
    let (mut words, mut sieve) = (vec![], Sieve::OPEN);
    for p in parts {
        let Some(key) = KEYS.iter().find(|k| p.get(..k.len()).is_some_and(|s| s.eq_ignore_ascii_case(k))) else {
            words.push(p);
            continue;
        };
        let value = p[key.len()..].trim().to_lowercase();
        if value.is_empty() {
            continue;
        }
        match *key {
            "type:" => sieve.types = Some(types(&value)),
            "changed:" => sieve.changed = changed(&value, now, away).or(sieve.changed),
            "size:" => sieve.size = size(&value).or(sieve.size),
            "sort:" => {
                sieve.order = match value.as_str() {
                    "new" | "newest" => Order::New,
                    "old" | "oldest" => Order::Old,
                    "large" | "largest" | "big" => Order::Large,
                    "small" | "smallest" => Order::Small,
                    _ => sieve.order,
                }
            }
            "in:" => {
                for part in value.split(['\\', '/']).filter(|p| !p.is_empty()) {
                    match part.as_bytes() {
                        [c, b':'] => sieve.drive = Some(c.to_ascii_uppercase() as char),
                        _ => sieve.inside.push(part.into()),
                    }
                }
            }
            _ => sieve.not.push(value),
        }
    }
    (words, sieve)
}

pub fn plain(s: &str) -> String {
    read(s, 0, 0).0.join(" ")
}

fn types(s: &str) -> Types {
    let mut t = Types::default();
    for one in s.split(',').map(|p| p.trim_start_matches(['*', '.'])).filter(|p| !p.is_empty()) {
        match one.strip_suffix('s').unwrap_or(one) {
            "folder" => t.folders = true,
            "file" => t.files = true,
            name => match TYPES.iter().find(|k| k.0.contains(&name)) {
                Some(k) => t.ends.extend(k.1.iter().map(|e| e.to_string())),
                None => t.ends.push(one.into()),
            },
        }
    }
    t
}
fn changed(s: &str, now: i64, away: i64) -> Option<(i64, i64)> {
    let today = Date::of(now + away);
    let from = |d: Date| (d.at(0) - away, i64::MAX);
    let last = |days: i64| (now - days * DAY, i64::MAX);
    match s {
        "today" => Some(from(today)),
        "yesterday" => Some((from(today.add(-1)).0, from(today).0)),
        "week" => Some(last(7)),
        "month" => Some(last(30)),
        "year" => Some(from(Date::new(Date::of(now + away).y, 1, 1))),
        _ => match s.parse::<i32>() {
            Ok(y @ 1970..=2200) => Some((from(Date::new(y, 1, 1)).0, from(Date::new(y + 1, 1, 1)).0)),
            _ => s.strip_suffix('d').unwrap_or(s).parse::<u16>().ok().map(|d| last(d as i64)),
        },
    }
}
fn size(s: &str) -> Option<(u64, u64)> {
    let below = s.starts_with('<');
    let s = s.trim_start_matches(['<', '>', '=']);
    let at = s.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(s.len());
    let power = match s[at..].trim_end_matches('b') {
        "k" => 10,
        "m" => 20,
        "g" => 30,
        "t" => 40,
        "" if s.ends_with('b') => 0,
        "" => 20,
        _ => return None,
    };
    let n = (s[..at].replace(',', ".").parse::<f64>().ok()? * (1u64 << power) as f64) as u64;
    Some(if below { (0, n) } else { (n, u64::MAX) })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;

    #[test]
    fn words_and_wishes_are_told_apart() {
        let (words, s) = read(r#"garden "two words" type:pictures,.blend Sort:NEW in:"C:\My Work" not:old size: https://a.b"#, NOW, 0);
        assert_eq!(words, ["garden", "two words", "https://a.b"]);
        assert_eq!((s.order, s.drive, &s.inside[..], &s.not[..], s.size), (Order::New, Some('C'), &["my work".to_string()][..], &["old".to_string()][..], None));
        assert!(s.fits_name(false, b"a.PNG") && s.fits_name(false, b"b.blend") && !s.fits_name(false, b"png") && !s.fits_name(true, b"a.png"));
        assert!(!read("garden *.png", NOW, 0).1.active() && !read("size:abc sort:x changed:never", NOW, 0).1.active());
    }
    #[test]
    fn sizes_and_days() {
        assert_eq!(size(">1gb"), Some((1 << 30, u64::MAX)));
        assert_eq!((size("<1.5k"), size("100"), size("12b"), size(">x")), (Some((0, 1536)), Some((100 << 20, u64::MAX)), Some((12, u64::MAX)), None));
        let hour = 3600;
        let (from, _) = changed("today", NOW, 3 * hour).unwrap();
        assert!(from <= NOW && NOW - from < DAY && (from + 3 * hour) % DAY == 0);
        assert_eq!(changed("yesterday", NOW, 0).unwrap().1, changed("today", NOW, 0).unwrap().0);
        assert_eq!(changed("3d", NOW, 0), Some((NOW - 3 * DAY, i64::MAX)));
        assert_eq!(changed("1970", NOW, 0), Some((0, 365 * DAY)));
    }
}
