use crate::names::file_name;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::ops::RangeInclusive;

pub const PROTOCOL: i64 = 8;
pub const PORTS: RangeInclusive<u16> = 1716..=1764;
pub const FILE_PORTS: RangeInclusive<u16> = 1739..=1764;

pub const IDENTITY_MOST: usize = 8 * 1024;
pub const STRANGER_MOST: usize = 64 * 1024;
pub const LINE_MOST: usize = 4 * 1024 * 1024;
pub const ICON_MOST: u64 = 1024 * 1024;
pub const FILE_MOST: u64 = 64 << 30;
pub const NOTES_MOST: usize = 100;
const ACTIONS_MOST: usize = 5;
const NAME_MOST: usize = 32;
const LINE_TEXT: usize = 300;
const BODY_TEXT: usize = 4000;
const KEY_TEXT: usize = 1000;

const ASKED_FOR: i64 = 30;
const WANTED_FOR: i64 = 25;
const CLOCKS_APART: i64 = 1800;

mod kind {
    pub const IDENTITY: &str = "kdeconnect.identity";
    pub const PAIR: &str = "kdeconnect.pair";
    pub const NOTE: &str = "kdeconnect.notification";
    pub const NOTE_REQUEST: &str = "kdeconnect.notification.request";
    pub const NOTE_REPLY: &str = "kdeconnect.notification.reply";
    pub const NOTE_ACTION: &str = "kdeconnect.notification.action";
    pub const SHARE: &str = "kdeconnect.share.request";
    pub const CLIPBOARD: &str = "kdeconnect.clipboard";
    pub const RING: &str = "kdeconnect.findmyphone.request";
    pub const BATTERY: &str = "kdeconnect.battery";
    pub const CALL: &str = "kdeconnect.telephony";
    pub const MUTE: &str = "kdeconnect.telephony.request_mute";
}
const HEARS: [&str; 5] = [kind::NOTE, kind::SHARE, kind::CLIPBOARD, kind::BATTERY, kind::CALL];
const SAYS: [&str; 7] = [kind::NOTE_REQUEST, kind::NOTE_REPLY, kind::NOTE_ACTION, kind::SHARE, kind::CLIPBOARD, kind::RING, kind::MUTE];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Payload {
    pub size: Option<u64>,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    kind: String,
    body: Map<String, Value>,
    pub payload: Option<Payload>,
}

impl Packet {
    fn new(kind: &str, body: Value) -> Packet {
        let Value::Object(body) = body else { return Packet { kind: kind.into(), body: Map::new(), payload: None } };
        Packet { kind: kind.into(), body, payload: None }
    }
    pub fn parse(line: &[u8]) -> Option<Packet> {
        let Ok(Value::Object(mut v)) = serde_json::from_slice(line) else { return None };
        let Some(Value::Object(body)) = v.remove("body") else { return None };
        let kind = v.get("type")?.as_str()?.to_string();
        let payload = match v.get("payloadSize").and_then(Value::as_i64) {
            None | Some(0) => None,
            Some(n) => {
                let port = v.get("payloadTransferInfo")?.get("port")?.as_u64()?;
                Some(Payload { size: u64::try_from(n).ok(), port: u16::try_from(port).ok().filter(|p| *p > 0)? })
            }
        };
        Some(Packet { kind, body, payload })
    }
    pub fn line(&self, id: i64) -> Vec<u8> {
        let mut v = json!({ "id": id, "type": self.kind, "body": self.body });
        if let Some(Payload { size: Some(size), port }) = self.payload {
            v["payloadSize"] = size.into();
            v["payloadTransferInfo"] = json!({ "port": port });
        }
        let mut line = v.to_string().into_bytes();
        line.push(b'\n');
        line
    }
    pub fn pairs(&self) -> bool {
        self.kind == kind::PAIR
    }
    fn text(&self, key: &str, most: usize) -> String {
        self.body.get(key).and_then(Value::as_str).map_or(String::new(), |s| tidy(s, most))
    }
    fn exact(&self, key: &str) -> Option<String> {
        self.body.get(key).and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= KEY_TEXT).map(String::from)
    }
    fn copied(&self, key: &str) -> Option<Heard> {
        let text = self.body.get(key)?.as_str()?.replace('\0', "");
        (!text.trim().is_empty()).then_some(Heard::Copied(text))
    }
    fn truth(&self, key: &str) -> bool {
        match self.body.get(key) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s == "true",
            _ => false,
        }
    }
    fn number(&self, key: &str) -> Option<i64> {
        match self.body.get(key)? {
            Value::String(s) => s.parse().ok(),
            v => v.as_i64(),
        }
    }
}

fn tidy(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').take(most).collect::<String>().trim().to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub phone: bool,
    pub protocol: i64,
    pub port: Option<u16>,
    target: Option<String>,
    target_protocol: Option<i64>,
}

pub fn good_id(id: &str) -> bool {
    (32..=38).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn device_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() && !"\"',;:.!?()[]<>".contains(*c)).take(NAME_MOST).collect();
    s.trim().to_string()
}

impl Identity {
    pub fn parse(line: &[u8]) -> Option<Identity> {
        if line.len() > IDENTITY_MOST {
            return None;
        }
        let p = Packet::parse(line).filter(|p| p.kind == kind::IDENTITY)?;
        let id = p.exact("deviceId").filter(|i| good_id(i))?;
        let name = Some(device_name(&p.text("deviceName", LINE_TEXT))).filter(|n| !n.is_empty())?;
        let protocol = p.number("protocolVersion").filter(|v| *v >= PROTOCOL)?;
        Some(Identity {
            id,
            name,
            phone: matches!(p.text("deviceType", NAME_MOST).as_str(), "phone" | "tablet"),
            protocol,
            port: p.number("tcpPort").and_then(|n| u16::try_from(n).ok()),
            target: p.exact("targetDeviceId"),
            target_protocol: p.number("targetProtocolVersion"),
        })
    }
    pub fn meant_for(&self, id: &str) -> bool {
        self.target.as_deref().is_none_or(|t| t == id) && self.target_protocol.is_none_or(|v| v == PROTOCOL)
    }
    pub fn same(&self, sealed: &Identity) -> bool {
        self.id == sealed.id && self.protocol == sealed.protocol
    }
}

pub fn introduce(id: &str, name: &str, port: Option<u16>, to: Option<&Identity>) -> Packet {
    let name = Some(device_name(name)).filter(|n| !n.is_empty()).unwrap_or(crate::APP.into());
    let mut p =
        Packet::new(kind::IDENTITY, json!({ "deviceId": id, "deviceName": name, "deviceType": "desktop", "protocolVersion": PROTOCOL, "incomingCapabilities": HEARS, "outgoingCapabilities": SAYS }));
    if let Some(port) = port {
        p.body.insert("tcpPort".into(), port.into());
    }
    if let Some(to) = to {
        p.body.insert("targetDeviceId".into(), to.id.as_str().into());
        p.body.insert("targetProtocolVersion".into(), to.protocol.into());
    }
    p
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub cert: String,
    #[serde(default)]
    pub at: Option<std::net::Ipv4Addr>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub id: String,
    pub cert: String,
    pub known: Vec<Known>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Known,
    Stranger,
    Changed,
}

impl Kept {
    pub fn trust(&self, id: &str, cert: &str) -> Trust {
        match self.known.iter().find(|k| k.id == id) {
            None => Trust::Stranger,
            Some(k) if !cert.is_empty() && k.cert == cert => Trust::Known,
            Some(_) => Trust::Changed,
        }
    }
}

pub fn seal(a: &[u8], b: &[u8], stamp: i64) -> Vec<u8> {
    let (first, second) = if a < b { (b, a) } else { (a, b) };
    [first, second, stamp.to_string().as_bytes()].concat()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pair {
    #[default]
    Stranger,
    Asked {
        stamp: i64,
        until: i64,
    },
    Wanted {
        stamp: i64,
        until: i64,
    },
    Paired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Nothing,
    Wanted,
    Paired,
    Refused,
    Forgotten,
    WrongClock,
}

impl Pair {
    pub fn ask(&mut self, now: i64) -> Option<Packet> {
        (*self == Pair::Stranger).then(|| {
            *self = Pair::Asked { stamp: now, until: now + ASKED_FOR };
            Packet::new(kind::PAIR, json!({ "pair": true, "timestamp": now }))
        })
    }
    pub fn accept(&mut self, now: i64) -> Option<Packet> {
        matches!(*self, Pair::Wanted { until, .. } if now < until).then(|| {
            *self = Pair::Paired;
            Packet::new(kind::PAIR, json!({ "pair": true }))
        })
    }
    pub fn refuse(&mut self) -> Packet {
        *self = Pair::Stranger;
        Packet::new(kind::PAIR, json!({ "pair": false }))
    }
    pub fn stamp(&self) -> Option<i64> {
        match *self {
            Pair::Asked { stamp, .. } | Pair::Wanted { stamp, .. } => Some(stamp),
            _ => None,
        }
    }
    pub fn until(&self) -> Option<i64> {
        match *self {
            Pair::Asked { until, .. } | Pair::Wanted { until, .. } => Some(until),
            _ => None,
        }
    }
    pub fn expire(&mut self, now: i64) -> bool {
        let over = self.until().is_some_and(|u| now >= u);
        if over {
            *self = Pair::Stranger;
        }
        over
    }
    pub fn hear(&mut self, p: &Packet, now: i64) -> Turn {
        if !p.truth("pair") {
            return match std::mem::take(self) {
                Pair::Stranger => Turn::Nothing,
                Pair::Paired => Turn::Forgotten,
                _ => Turn::Refused,
            };
        }
        match *self {
            Pair::Asked { until, .. } if now < until => {
                *self = Pair::Paired;
                Turn::Paired
            }
            Pair::Wanted { until, .. } if now < until => Turn::Nothing,
            _ => {
                *self = Pair::Stranger;
                match p.number("timestamp") {
                    Some(stamp) if stamp.abs_diff(now) <= CLOCKS_APART as u64 => {
                        *self = Pair::Wanted { stamp, until: now + WANTED_FOR };
                        Turn::Wanted
                    }
                    _ => Turn::WrongClock,
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub key: String,
    pub app: String,
    pub title: String,
    pub text: String,
    pub at: Option<i64>,
    pub silent: bool,
    pub clearable: bool,
    pub reply: Option<String>,
    pub actions: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Note(Box<Note>),
    NoteGone(String),
    Battery { percent: Option<u8>, charging: bool },
    Call { who: String, ringing: bool },
    CallOver,
    File { name: String },
    Copied(String),
}

fn icon_name(s: String) -> Option<String> {
    (s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

impl Heard {
    pub fn of(p: &Packet) -> Option<Heard> {
        match p.kind.as_str() {
            kind::NOTE => {
                let key = p.exact("id")?;
                if p.truth("isCancel") {
                    return Some(Heard::NoteGone(key));
                }
                let (app, title, text) = (p.text("appName", LINE_TEXT), p.text("title", LINE_TEXT), p.text("text", BODY_TEXT));
                let ticker = || p.text("ticker", BODY_TEXT);
                let (title, text) = match (title.is_empty(), text.is_empty()) {
                    (true, true) => (ticker(), text),
                    (true, false) => (text, String::new()),
                    _ => (title, text),
                };
                Some(Heard::Note(Box::new(Note {
                    key,
                    app,
                    title,
                    text,
                    at: p.number("time").map(|ms| ms / 1000),
                    silent: p.truth("silent"),
                    clearable: p.truth("isClearable"),
                    reply: p.exact("requestReplyId"),
                    actions: p
                        .body
                        .get("actions")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .filter(|a| !a.trim().is_empty() && a.len() <= LINE_TEXT)
                        .take(ACTIONS_MOST)
                        .map(String::from)
                        .collect(),
                    icon: p.exact("payloadHash").and_then(icon_name),
                })))
            }
            kind::BATTERY => {
                let percent = p.number("currentCharge").and_then(|n| u8::try_from(n).ok()).filter(|n| *n <= 100);
                Some(Heard::Battery { percent, charging: p.truth("isCharging") })
            }
            kind::CALL => {
                let who = [p.text("contactName", LINE_TEXT), p.text("phoneNumber", LINE_TEXT)].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                match p.text("event", NAME_MOST).as_str() {
                    _ if p.truth("isCancel") => Some(Heard::CallOver),
                    "ringing" => Some(Heard::Call { who, ringing: true }),
                    "talking" => Some(Heard::Call { who, ringing: false }),
                    _ => None,
                }
            }
            kind::SHARE => match p.body.get("filename") {
                Some(name) => Some(Heard::File { name: file_name(name.as_str()?) }),
                None => p.copied("text").or_else(|| p.copied("url")),
            },
            kind::CLIPBOARD => p.copied("content"),
            _ => None,
        }
    }
}

pub fn all_notes() -> Packet {
    Packet::new(kind::NOTE_REQUEST, json!({ "request": true }))
}
pub fn dismiss(key: &str) -> Packet {
    Packet::new(kind::NOTE_REQUEST, json!({ "cancel": key }))
}
pub fn reply(to: &str, message: &str) -> Packet {
    Packet::new(kind::NOTE_REPLY, json!({ "requestReplyId": to, "message": message }))
}
pub fn press(key: &str, action: &str) -> Packet {
    Packet::new(kind::NOTE_ACTION, json!({ "key": key, "action": action }))
}
pub fn paste(text: &str) -> Packet {
    Packet::new(kind::CLIPBOARD, json!({ "content": text }))
}
pub fn ring() -> Packet {
    Packet::new(kind::RING, json!({}))
}
pub fn hush() -> Packet {
    Packet::new(kind::MUTE, json!({}))
}
pub fn file(name: &str, size: u64, port: u16) -> Packet {
    let body = json!({ "filename": name, "numberOfFiles": 1, "totalPayloadSize": size });
    Packet { payload: Some(Payload { size: Some(size), port }), ..Packet::new(kind::SHARE, body) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn packet(kind: &str, body: Value) -> Packet {
        Packet::parse(&Packet::new(kind, body).line(1)).unwrap()
    }
    fn pair(body: Value) -> Packet {
        packet(kind::PAIR, body)
    }

    #[test]
    fn a_payload_needs_a_size_and_a_port() {
        let of = |rest: &str| Packet::parse(format!(r#"{{"id":1,"type":"a","body":{{}}{rest}}}"#).as_bytes()).map(|p| p.payload);
        assert_eq!(of(""), Some(None));
        assert_eq!(of(r#","payloadSize":0"#), Some(None));
        assert_eq!(of(r#","payloadSize":5"#), None);
        assert_eq!(of(r#","payloadSize":5,"payloadTransferInfo":{"port":70000}"#), None);
        assert_eq!(of(r#","payloadSize":5,"payloadTransferInfo":{"port":1740}"#), Some(Some(Payload { size: Some(5), port: 1740 })));
        assert_eq!(of(r#","payloadSize":-1,"payloadTransferInfo":{"port":1740}"#), Some(Some(Payload { size: None, port: 1740 })));
        assert_eq!(Packet::parse(&file("a", 7, 1739).line(1)).unwrap().payload, Some(Payload { size: Some(7), port: 1739 }));
    }
    #[test]
    fn only_a_proper_identity_counts() {
        let line = |f: &dyn Fn(&mut Map<String, Value>)| {
            let mut p = introduce(ID, "Pixel", Some(1716), None);
            f(&mut p.body);
            Identity::parse(&p.line(1))
        };
        let me = line(&|_| {}).unwrap();
        assert_eq!((me.id.as_str(), me.name.as_str(), me.port, me.phone), (ID, "Pixel", Some(1716), false));
        assert!(line(&|b| drop(b.insert("deviceId".into(), "../../x".into()))).is_none());
        assert!(line(&|b| drop(b.insert("deviceName".into(), "?!".into()))).is_none());
        assert!(line(&|b| drop(b.insert("protocolVersion".into(), 7.into()))).is_none());
        assert!(line(&|b| drop(b.insert("more".into(), "x".repeat(IDENTITY_MOST).into()))).is_none());
        let to = Identity::parse(&introduce(ID, "PC", None, Some(&me)).line(1)).unwrap();
        assert!(to.meant_for(ID) && !to.meant_for("another") && to.same(&me));
    }
    #[test]
    fn both_sides_have_to_agree() {
        let yes = pair(json!({ "pair": true }));
        let mut p = Pair::default();
        assert_eq!(p.hear(&yes, 100), Turn::WrongClock);
        assert_eq!(p.accept(100), None);
        assert_eq!(p, Pair::Stranger);
        assert!(p.ask(100).is_some() && p.ask(101).is_none());
        assert_eq!(p.hear(&yes, 101), Turn::Paired);

        let mut late = Pair::default();
        late.ask(100);
        assert_eq!(late.hear(&yes, 100 + ASKED_FOR), Turn::WrongClock);
        assert_eq!(late, Pair::Stranger);

        let mut wanted = Pair::default();
        assert_eq!(wanted.hear(&pair(json!({ "pair": true, "timestamp": 100 + CLOCKS_APART + 1 })), 100), Turn::WrongClock);
        assert_eq!(wanted.hear(&pair(json!({ "pair": true, "timestamp": i64::MIN })), 100), Turn::WrongClock);
        assert_eq!(wanted.hear(&pair(json!({ "pair": true, "timestamp": 90 })), 100), Turn::Wanted);
        assert_eq!(wanted.hear(&pair(json!({ "pair": true, "timestamp": 95 })), 101), Turn::Nothing);
        assert_eq!(wanted.stamp(), Some(90));
        assert!(wanted.accept(100 + WANTED_FOR).is_none() && wanted.expire(100 + WANTED_FOR));

        let mut paired = Pair::Paired;
        assert_eq!(paired.hear(&pair(json!({ "pair": true, "timestamp": 100 })), 100), Turn::Wanted);
        assert_ne!(paired, Pair::Paired);
        assert_eq!(Pair::Paired.hear(&pair(json!({ "pair": false })), 100), Turn::Forgotten);
    }
    #[test]
    fn a_known_phone_keeps_its_certificate() {
        let kept = Kept { known: vec![Known { id: ID.into(), name: "Pixel".into(), cert: "aa".into(), at: None }], ..Kept::default() };
        assert_eq!([kept.trust(ID, "aa"), kept.trust(ID, "ab"), kept.trust(ID, ""), kept.trust("x", "aa")], [Trust::Known, Trust::Changed, Trust::Changed, Trust::Stranger]);
    }
    #[test]
    fn the_key_is_the_same_on_both_sides() {
        assert_eq!(seal(&[1, 200], &[1, 3], 12), [&[1, 200, 1, 3][..], b"12"].concat());
        assert_eq!(seal(&[1, 3], &[1, 200], 12), seal(&[1, 200], &[1, 3], 12));
    }
    #[test]
    fn what_a_phone_says() {
        let n = json!({ "id": "0|a|1", "appName": "Chat", "title": "Ada", "text": "Hi\u{0}", "time": "1700000000000", "isClearable": true, "requestReplyId": "r", "actions": ["Read", "", 5, "Mute"], "payloadHash": "../../../../../../../../../../../../" });
        let Some(Heard::Note(n)) = Heard::of(&packet(kind::NOTE, n)) else { panic!() };
        assert_eq!((n.text.as_str(), n.at, n.actions.len(), n.icon, n.clearable, n.silent), ("Hi", Some(1_700_000_000), 2, None, true, false));
        assert_eq!(Heard::of(&packet(kind::NOTE, json!({ "id": "k", "isCancel": true }))), Some(Heard::NoteGone("k".into())));
        assert_eq!(Heard::of(&packet(kind::NOTE, json!({ "title": "no key" }))), None);
        let copied = |t: &str| Some(Heard::Copied(t.into()));
        assert_eq!(Heard::of(&packet(kind::CLIPBOARD, json!({ "content": "DE89 3704\n0044 " }))), copied("DE89 3704\n0044 "));
        assert_eq!(Heard::of(&packet(kind::SHARE, json!({ "text": "Hi" }))), copied("Hi"));
        assert_eq!(Heard::of(&packet(kind::SHARE, json!({ "url": "https://example.com" }))), copied("https://example.com"));
        assert_eq!(Heard::of(&packet(kind::CLIPBOARD, json!({ "content": " \u{0}" }))), None);
        let call = |v| Heard::of(&packet(kind::CALL, v));
        assert_eq!(call(json!({ "event": "ringing", "phoneNumber": "1" })), Some(Heard::Call { who: "1".into(), ringing: true }));
        assert_eq!(call(json!({ "event": "ringing", "isCancel": "true" })), Some(Heard::CallOver));
        assert_eq!(Heard::of(&packet(kind::BATTERY, json!({ "currentCharge": 900 }))), Some(Heard::Battery { percent: None, charging: false }));
    }
}
