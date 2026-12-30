use crate::names::{file_name, hidden};
use serde::de::{DeserializeOwned, Error, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::ops::RangeInclusive;

pub const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
pub const PORT: u16 = 53317;
pub const PORTS: RangeInclusive<u16> = PORT + 1..=PORT + 10;
pub const HELLO_MOST: usize = 16 * 1024;
pub const WISH_MOST: usize = 8 * 1024 * 1024;
pub const FILES_MOST: usize = 10_000;
pub const TEXT_MOST: usize = 1024 * 1024;
pub const PART: &str = ".smooth-";
const PART_END: &str = ".part";
const VERSION: &str = "2.1";
const MODEL: &str = "Windows";
const SECURE: &str = "https";
const NAME_MOST: usize = 40;
const ID_LENGTH: usize = 64;
const KEY_MOST: usize = 200;
const DEPTH_MOST: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Phone,
    Computer,
    Web,
    Server,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub model: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub id: String,
    pub cert: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    alias: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    device_model: Option<String>,
    #[serde(default)]
    device_type: Option<String>,
    fingerprint: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    protocol: String,
    #[serde(default)]
    download: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

fn json<T: Serialize>(v: &T) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_default()
}
fn read<T: DeserializeOwned>(b: &[u8]) -> Option<T> {
    serde_json::from_slice(b).ok()
}

pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !hidden(*c)).take(NAME_MOST).collect::<String>().trim().to_string()
}

impl Hello {
    pub fn new(id: &str, name: &str, port: u16, announce: Option<bool>) -> Hello {
        Hello {
            alias: Some(clean(name)).filter(|n| !n.is_empty()).unwrap_or(crate::APP.into()),
            version: VERSION.into(),
            device_model: Some(MODEL.into()),
            device_type: Some("desktop".into()),
            fingerprint: id.into(),
            port,
            protocol: SECURE.into(),
            download: false,
            announce,
        }
    }
    pub fn parse(b: &[u8]) -> Option<Hello> {
        Some(b).filter(|b| b.len() <= HELLO_MOST).and_then(read::<Hello>)?.sound().filter(|h| h.port > 0 && h.protocol == SECURE)
    }
    fn sound(mut self) -> Option<Hello> {
        self.alias = clean(&self.alias);
        self.fingerprint.make_ascii_uppercase();
        let id = &self.fingerprint;
        (!self.alias.is_empty() && id.len() == ID_LENGTH && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(self)
    }
    pub fn json(&self) -> Vec<u8> {
        json(self)
    }
    pub fn id(&self) -> &str {
        &self.fingerprint
    }
    pub fn device(&self) -> Device {
        Device {
            id: self.fingerprint.clone(),
            name: self.alias.clone(),
            model: clean(self.device_model.as_deref().unwrap_or("")),
            kind: match self.device_type.as_deref() {
                Some("mobile") => Kind::Phone,
                Some("web") => Kind::Web,
                Some("headless" | "server") => Kind::Server,
                _ => Kind::Computer,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub id: String,
    pub file_name: String,
    pub size: u64,
    #[serde(default)]
    pub file_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    pub info: Hello,
    #[serde(serialize_with = "by_id", deserialize_with = "in_order")]
    pub files: Vec<File>,
}

fn by_id<S: Serializer>(files: &[File], to: S) -> Result<S::Ok, S::Error> {
    to.collect_map(files.iter().map(|f| (&f.id, f)))
}
fn in_order<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<File>, D::Error> {
    struct Files;
    impl<'de> Visitor<'de> for Files {
        type Value = Vec<File>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("files by id")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Vec<File>, A::Error> {
            let mut all = vec![];
            while let Some((_, f)) = from.next_entry::<IgnoredAny, File>()? {
                if all.len() == FILES_MOST {
                    return Err(A::Error::custom("too many files"));
                }
                all.push(f);
            }
            Ok(all)
        }
    }
    from.deserialize_map(Files)
}

impl Wish {
    pub fn parse(b: &[u8]) -> Option<Wish> {
        let w: Wish = read(b)?;
        let mut ids = HashSet::new();
        let fine = !w.files.is_empty() && w.files.iter().all(|f| (1..=KEY_MOST).contains(&f.id.len()) && ids.insert(f.id.as_str()));
        let info = w.info.sound().filter(|_| fine && size(w.files.iter().map(|f| f.size)).is_some())?;
        Some(Wish { info, files: w.files })
    }
    pub fn json(&self) -> Vec<u8> {
        json(self)
    }
    pub fn text(&self) -> Option<&str> {
        match &self.files[..] {
            [f] if f.file_type.starts_with("text/") => f.preview.as_deref().filter(|t| !t.trim().is_empty()),
            _ => None,
        }
    }
}

pub fn size(all: impl IntoIterator<Item = u64>) -> Option<u64> {
    all.into_iter().try_fold(0u64, u64::checked_add)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Granted {
    pub session_id: String,
    pub files: HashMap<String, String>,
}
impl Granted {
    pub fn parse(b: &[u8]) -> Option<Granted> {
        read(b).filter(|g: &Granted| g.session_id.len() <= KEY_MOST && g.files.values().all(|t| t.len() <= KEY_MOST))
    }
    pub fn json(&self) -> Vec<u8> {
        json(self)
    }
}

pub fn part(session: &str, n: usize) -> String {
    format!("{PART}{}-{n}{PART_END}", session.get(..8).unwrap_or(session))
}
pub fn is_part(name: &str) -> bool {
    name.starts_with(PART) && name.ends_with(PART_END)
}

pub fn way(name: &str) -> Option<Vec<String>> {
    let drive = |p: &str| p.chars().count() == 2 && p.ends_with(':');
    let parts = name.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && !matches!(*p, "." | "..") && !drive(p));
    let parts: Vec<String> = parts.take(DEPTH_MOST + 1).map(file_name).collect();
    match parts.len() {
        0 => Some(vec![file_name("")]),
        n => (n <= DEPTH_MOST).then_some(parts),
    }
}

pub fn ask(path: &str, with: &[(&str, &str)]) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~".contains(&b);
    let coded = |s: &str| s.bytes().map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    let with: Vec<String> = with.iter().map(|(k, v)| format!("{k}={}", coded(v))).collect();
    format!("{path}{}{}", if with.is_empty() { "" } else { "?" }, with.join("&"))
}
pub fn asked(target: &str) -> (&str, HashMap<String, String>) {
    let (path, with) = target.split_once('?').unwrap_or((target, ""));
    (path, with.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (decoded(k), decoded(v))).collect())
}
fn decoded(s: &str) -> String {
    let (mut out, mut rest) = (vec![], s.as_bytes());
    while let [b, tail @ ..] = rest {
        let code = tail.get(..2).filter(|c| *b == b'%' && c.iter().all(u8::is_ascii_hexdigit));
        let code = code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok());
        out.push(code.unwrap_or(*b));
        rest = if code.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF";

    fn file(id: &str, name: &str, size: u64) -> File {
        File { id: id.into(), file_name: name.into(), size, file_type: "text/plain".into(), sha256: None, preview: None }
    }
    fn wish(files: Vec<File>) -> Option<Wish> {
        Wish::parse(&Wish { info: Hello::new(ID, "PC", 53317, None), files }.json())
    }

    #[test]
    fn a_device_says_who_it_is() {
        let said = format!(
            r#"{{"alias":" Nice\u202e Orange\n","version":"2.0","deviceModel":"Samsung","deviceType":"mobile","fingerprint":"{}","port":53317,"protocol":"https","download":true,"announce":true,"more":[1]}}"#,
            ID.to_lowercase()
        );
        let h = Hello::parse(said.as_bytes()).unwrap();
        assert_eq!(h.device(), Device { id: ID.into(), name: "Nice Orange".into(), model: "Samsung".into(), kind: Kind::Phone });
        assert_eq!((h.port, h.announce), (53317, Some(true)));
        for (from, to) in [("\"https\"", "\"http\""), ("53317", "0"), ("53317", "70000"), ("abcdef\"", "abcde/\""), ("abcdef\"", "\""), (" Nice\\u202e Orange\\n", "\\n")] {
            assert_eq!(Hello::parse(said.replace(from, to).as_bytes()), None, "{from} {to}");
        }
        assert_eq!(Hello::parse(said.replace("[1]", &format!("\"{}\"", "x".repeat(HELLO_MOST))).as_bytes()), None);
        assert_eq!(Hello::parse(said.replace("mobile", "fridge").replace("\"Samsung\"", "null").as_bytes()).unwrap().device().kind, Kind::Computer);
        assert_eq!(Hello::parse(&Hello::new(ID, "\n", 1, None).json()).unwrap().device().name, crate::APP);
    }
    #[test]
    fn a_wish_keeps_its_order_and_its_limits() {
        let w = wish(vec![file("z", "b/c.txt", 5), file("a", "a.txt", 0)]).unwrap();
        assert_eq!(w.files.iter().map(|f| f.file_name.as_str()).collect::<Vec<_>>(), ["b/c.txt", "a.txt"]);
        assert_eq!((w.info.id(), w.text()), (ID, None));
        assert!(wish(vec![]).is_none());
        assert!(wish(vec![file("a", "a", 1), file("a", "b", 1)]).is_none());
        assert!(wish(vec![file("", "a", 1)]).is_none());
        assert!(wish(vec![file("a", "a", u64::MAX), file("b", "b", 1)]).is_none());
        let many = |n: usize| wish((0..n).map(|i| file(&i.to_string(), "a", 1)).collect());
        assert!(many(FILES_MOST).is_some() && many(FILES_MOST + 1).is_none());
        let text = |t: &str| wish(vec![File { preview: Some(t.into()), ..file("a", "a.txt", 2) }]).unwrap().text().map(String::from);
        assert_eq!((text("Hi"), text(" ")), (Some("Hi".into()), None));
    }
    #[test]
    fn a_way_never_leaves_the_folder() {
        for (from, to) in [
            ("a.txt", &["a.txt"][..]),
            ("a/b/c.txt", &["a", "b", "c.txt"]),
            ("..\\..\\a.txt", &["a.txt"]),
            ("/etc/../a", &["etc", "a"]),
            ("C:\\Windows\\b.exe", &["Windows", "b.exe"]),
            ("C:b.exe", &["C_b.exe"]),
            ("\\\\?\\C:\\a", &["_", "a"]),
            ("a/CON/nul.txt", &["a", "_CON", "_nul.txt"]),
            ("a/. ./ .. /...", &["a", "_", "_"]),
            ("..", &["_"]),
            ("", &["_"]),
        ] {
            assert_eq!(way(from).unwrap(), to, "{from:?}");
        }
        assert!(way(&"a/".repeat(DEPTH_MOST)).is_some() && way(&"a/".repeat(DEPTH_MOST + 1)).is_none());
        assert!(way(&"b".repeat(5000)).unwrap()[0].len() < 200);
    }
    #[test]
    fn a_question_comes_back_as_it_was() {
        let to = ask("/upload", &[("token", "a b&c=ż%/\r\n"), ("pin", "1")]);
        assert_eq!(to, "/upload?token=a%20b%26c%3D%C5%BC%25%2F%0D%0A&pin=1");
        let (path, with) = asked(&to);
        assert_eq!((path, with["token"].as_str(), with["pin"].as_str()), ("/upload", "a b&c=ż%/\r\n", "1"));
        assert_eq!(asked("/a"), ("/a", HashMap::new()));
        assert_eq!(asked("/a?b=%zz%4&c").1["b"], "%zz%4");
        assert_eq!(ask("/a", &[]), "/a");
    }
}
