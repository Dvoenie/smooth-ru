use crate::date::Date;
use std::io::{self, BufRead, Read};

const LINE_MOST: usize = 1024 * 1024;
const LITERAL_MOST: usize = 2 * 1024 * 1024;
const REPLY_MOST: usize = 4 * 1024 * 1024;
const DEEPEST: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Word(String),
    Text(Vec<u8>),
    List(Vec<Item>),
}
impl Item {
    fn word(&self) -> &str {
        match self {
            Item::Word(w) => w,
            _ => "",
        }
    }
    fn number(&self) -> Option<u32> {
        self.word().parse().ok()
    }
    fn bytes(self) -> Vec<u8> {
        match self {
            Item::Text(t) => t,
            _ => vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Ok,
    No,
    Bad,
    Bye,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    More,
    Said { tag: Option<String>, verdict: Verdict, code: String },
    Data(Vec<Item>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fetched {
    pub uid: u32,
    pub seen: bool,
    pub deleted: bool,
    pub at: i64,
    pub head: Vec<u8>,
    pub text: Vec<u8>,
    pub whole: Vec<u8>,
}

fn broken(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn line(from: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut b = vec![];
    from.take(LINE_MOST as u64).read_until(b'\n', &mut b)?;
    if b.is_empty() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    if b.pop() != Some(b'\n') {
        return Err(broken("a line without an end"));
    }
    if b.last() == Some(&b'\r') {
        b.pop();
    }
    Ok(b)
}
fn literal(line: &[u8]) -> Option<(usize, usize)> {
    let open = line.iter().rposition(|c| *c == b'{')?;
    let n = std::str::from_utf8(line.get(open + 1..)?).ok()?.strip_suffix('}')?;
    Some((open, n.strip_suffix('+').unwrap_or(n).parse().ok()?))
}

struct Tree(Vec<Vec<Item>>);
impl Tree {
    fn push(&mut self, i: Item) {
        if let Some(l) = self.0.last_mut() {
            l.push(i);
        }
    }
    fn read(&mut self, s: &[u8]) -> io::Result<()> {
        let mut i = 0;
        while i < s.len() {
            match s[i] {
                b' ' => i += 1,
                b'(' => {
                    if self.0.len() >= DEEPEST {
                        return Err(broken("too deep"));
                    }
                    self.0.push(vec![]);
                    i += 1;
                }
                b')' => {
                    if self.0.len() > 1 {
                        let l = self.0.pop().unwrap_or_default();
                        self.push(Item::List(l));
                    }
                    i += 1;
                }
                b'"' => {
                    let mut t = vec![];
                    i += 1;
                    while i < s.len() && s[i] != b'"' {
                        i += usize::from(s[i] == b'\\' && i + 1 < s.len());
                        t.push(s[i]);
                        i += 1;
                    }
                    i += 1;
                    self.push(Item::Text(t));
                }
                _ => {
                    let (from, mut inside) = (i, false);
                    while i < s.len() && (inside || !matches!(s[i], b' ' | b'(' | b')')) {
                        inside = s[i] == b'[' || inside && s[i] != b']';
                        i += 1;
                    }
                    self.push(Item::Word(String::from_utf8_lossy(&s[from..i]).into_owned()));
                }
            }
        }
        Ok(())
    }
}

fn said(tag: Option<&str>, rest: &str) -> Option<Reply> {
    let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let verdict = match word.to_ascii_uppercase().as_str() {
        "OK" | "PREAUTH" => Verdict::Ok,
        "NO" => Verdict::No,
        "BAD" => Verdict::Bad,
        "BYE" => Verdict::Bye,
        _ => return None,
    };
    let code = rest.strip_prefix('[').and_then(|r| r.split_once(']')).map_or(String::new(), |c| c.0.to_ascii_uppercase());
    Some(Reply::Said { tag: tag.map(String::from), verdict, code })
}

pub fn read(from: &mut impl BufRead) -> io::Result<Reply> {
    let first = line(from)?;
    if first.first() == Some(&b'+') {
        return Ok(Reply::More);
    }
    let shown = String::from_utf8_lossy(&first);
    let (tag, rest) = shown.split_once(' ').ok_or_else(|| broken("not IMAP"))?;
    let tag = (tag != "*").then_some(tag);
    if let Some(r) = said(tag, rest) {
        return Ok(r);
    }
    if tag.is_some() {
        return Err(broken("not IMAP"));
    }
    let mut tree = Tree(vec![vec![]]);
    let (mut piece, mut total) = (first[2..].to_vec(), first.len());
    while let Some((at, n)) = literal(&piece) {
        if n > LITERAL_MOST || total + n > REPLY_MOST {
            return Err(broken("too long"));
        }
        total += n;
        tree.read(&piece[..at])?;
        let mut b = vec![];
        from.take(n as u64).read_to_end(&mut b)?;
        if b.len() != n {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        tree.push(Item::Text(b));
        piece = line(from)?;
        total += piece.len();
    }
    tree.read(&piece)?;
    while tree.0.len() > 1 {
        let l = tree.0.pop().unwrap_or_default();
        tree.push(Item::List(l));
    }
    Ok(Reply::Data(tree.0.pop().unwrap_or_default()))
}

fn time(s: &[u8]) -> Option<i64> {
    const MONTHS: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
    let s = std::str::from_utf8(s).ok()?;
    let mut parts = s.split_whitespace();
    let (day, clock, zone) = (parts.next()?, parts.next()?, parts.next()?);
    let mut d = day.split('-');
    let (day, month, year): (u8, String, i32) = (d.next()?.parse().ok()?, d.next()?.to_lowercase(), d.next()?.parse().ok()?);
    let month = MONTHS.find(&month).filter(|m| month.len() == 3 && m % 3 == 0)? / 3 + 1;
    let mut c = clock.split(':').map(|x| x.parse::<i64>().ok().filter(|n| (0..=60).contains(n)));
    let (h, m, sec) = (c.next()??, c.next()??, c.next()??);
    let shift: i64 = zone.parse().ok().filter(|z| (-2400..=2400).contains(z))?;
    let date = Date::new(year, month as u8, day);
    ((1..=31).contains(&day) && (1970..=9999).contains(&year)).then(|| date.at(h * 60 + m) + sec - (shift / 100 * 60 + shift % 100) * 60)
}

pub fn fetched(items: Vec<Item>) -> Option<Fetched> {
    let mut items = items.into_iter();
    items.next()?.number()?;
    items.next().filter(|w| w.word().eq_ignore_ascii_case("FETCH"))?;
    let Some(Item::List(all)) = items.next() else { return None };
    let (mut f, mut all) = (Fetched::default(), all.into_iter());
    while let (Some(name), Some(value)) = (all.next(), all.next()) {
        let name = name.word().to_ascii_uppercase();
        match name.as_str() {
            "UID" => f.uid = value.number()?,
            "FLAGS" => {
                if let Item::List(flags) = &value {
                    let has = |x: &str| flags.iter().any(|i| i.word().eq_ignore_ascii_case(x));
                    (f.seen, f.deleted) = (has("\\Seen"), has("\\Deleted"));
                }
            }
            "INTERNALDATE" => f.at = time(&value.bytes()).unwrap_or(0),
            _ if name.starts_with("BODY[HEADER") => f.head = value.bytes(),
            _ if name.starts_with("BODY[TEXT]") => f.text = value.bytes(),
            _ if name.starts_with("BODY[]") => f.whole = value.bytes(),
            _ => {}
        }
    }
    (f.uid > 0).then_some(f)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Count {
    Exists(u32),
    Gone,
}
pub fn count(items: &[Item]) -> Option<Count> {
    let [n, what] = items else { return None };
    match (n.number()?, what.word().to_ascii_uppercase().as_str()) {
        (n, "EXISTS") => Some(Count::Exists(n)),
        (_, "EXPUNGE") => Some(Count::Gone),
        _ => None,
    }
}
pub fn listed<'a>(items: &'a [Item], what: &str) -> Option<impl Iterator<Item = &'a str>> {
    let (first, rest) = items.split_first()?;
    first.word().eq_ignore_ascii_case(what).then(|| rest.iter().map(Item::word).filter(|w| !w.is_empty()))
}
pub fn is_fetch(items: &[Item]) -> bool {
    items.get(1).is_some_and(|w| w.word().eq_ignore_ascii_case("FETCH"))
}

pub fn quoted(s: &str) -> String {
    let inside: String = s.chars().filter(|c| !c.is_control()).flat_map(|c| matches!(c, '"' | '\\').then_some('\\').into_iter().chain([c])).collect();
    format!("\"{inside}\"")
}
pub fn for_now(code: &str) -> bool {
    ["UNAVAILABLE", "INUSE", "LIMIT", "SERVERBUG"].contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(s: &[u8]) -> Vec<Reply> {
        let mut from = s;
        std::iter::from_fn(|| read(&mut from).ok()).collect()
    }
    #[test]
    fn a_mail_comes_with_its_parts() {
        let s = b"* 12 FETCH (UID 7 FLAGS (\\Seen $x) INTERNALDATE \" 3-May-2026 02:04:05 +0200\" BODY[HEADER.FIELDS (FROM SUBJECT)] {8}\r\nA: (b)\r\n BODY[TEXT]<0> \"a \\\"b\\\"\")\r\nA1 OK [READ-WRITE] it's (done {5}\r\n";
        let r = all(s);
        let Reply::Data(items) = r[0].clone() else { panic!() };
        assert!(is_fetch(&items));
        let f = fetched(items).unwrap();
        assert_eq!((f.uid, f.seen, f.deleted, f.at), (7, true, false, Date::new(2026, 5, 3).at(4) + 5));
        assert_eq!((f.head.as_slice(), f.text.as_slice()), (&b"A: (b)\r\n"[..], &b"a \"b\""[..]));
        assert_eq!(r[1], Reply::Said { tag: Some("A1".into()), verdict: Verdict::Ok, code: "READ-WRITE".into() });
    }
    #[test]
    fn counts_and_lists() {
        let r = all(b"* 3 EXISTS\r\n* 2 EXPUNGE\r\n* SEARCH 4 5 9\r\n* SEARCH\r\n+ idling\r\n* CAPABILITY IMAP4rev1 IDLE\r\n");
        let data = |i: usize| if let Reply::Data(d) = &r[i] { d.clone() } else { panic!() };
        assert_eq!((count(&data(0)), count(&data(1))), (Some(Count::Exists(3)), Some(Count::Gone)));
        assert_eq!((listed(&data(2), "search").unwrap().count(), listed(&data(3), "SEARCH").unwrap().count()), (3, 0));
        assert_eq!(r[4], Reply::More);
        assert!(listed(&data(5), "CAPABILITY").unwrap().any(|c| c == "IDLE"));
    }
    #[test]
    fn nothing_grows_without_end() {
        let long = [b"* ".to_vec(), vec![b'a'; LINE_MOST + 10]].concat();
        assert!(read(&mut long.as_slice()).is_err());
        assert!(read(&mut &b"* 1 FETCH (BODY[] {99999999999}\r\n"[..]).is_err());
        assert!(read(&mut &b"* 1 FETCH (BODY[] {3000000}\r\n"[..]).is_err());
        assert!(read(&mut [&b"* 1 "[..], &[b'('; 5000], b"\r\n"].concat().as_slice()).is_err());
    }
    #[test]
    fn quotes_stay_inside() {
        assert_eq!(quoted("a\"b\\c\r\nd"), r#""a\"b\\cd""#);
    }
}
