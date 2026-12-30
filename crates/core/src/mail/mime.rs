use super::charset::{self, Wide};

const DEEPEST: usize = 8;
const PARTS_MOST: usize = 100;
const FIELDS_MOST: usize = 1000;
const FIELD_MOST: usize = 16 * 1024;
pub const TEXT_MOST: usize = 20_000;
const HIDDEN: [&str; 4] = ["script", "style", "title", "template"];
const BREAKS: [&str; 17] = ["p", "div", "br", "tr", "li", "ul", "ol", "table", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "hr", "pre"];

pub fn split(raw: &[u8]) -> (&[u8], &[u8]) {
    let mut at = 0;
    while at < raw.len() {
        let end = raw[at..].iter().position(|c| *c == b'\n').map_or(raw.len(), |n| at + n + 1);
        if matches!(&raw[at..end], b"\n" | b"\r\n") {
            return (&raw[..at], &raw[end..]);
        }
        at = end;
    }
    (raw, &[])
}

#[derive(Default)]
pub struct Head(Vec<(String, Vec<u8>)>);
impl Head {
    pub fn parse(raw: &[u8]) -> Head {
        let mut all: Vec<(String, Vec<u8>)> = vec![];
        for l in raw.split(|c| *c == b'\n') {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            if l.starts_with(b" ") || l.starts_with(b"\t") {
                if let Some(last) = all.last_mut().filter(|f| f.1.len() + l.len() <= FIELD_MOST) {
                    last.1.extend_from_slice(l);
                }
            } else if let Some(at) = l.iter().position(|c| *c == b':') {
                if all.len() >= FIELDS_MOST {
                    break;
                }
                all.push((String::from_utf8_lossy(&l[..at]).trim().to_lowercase(), l[at + 1..].iter().take(FIELD_MOST).copied().collect::<Vec<_>>().trim_ascii().to_vec()));
            }
        }
        Head(all)
    }
    pub fn get(&self, name: &str) -> &[u8] {
        self.0.iter().find(|f| f.0 == name).map_or(&[], |f| &f.1)
    }
    fn plain(&self, name: &str) -> String {
        String::from_utf8_lossy(self.get(name)).into_owned()
    }
}

fn main(field: &str) -> String {
    field.split(';').next().unwrap_or("").trim().to_lowercase()
}
fn param(field: &str, name: &str) -> Option<String> {
    let mut rest = field.split_once(';')?.1;
    loop {
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('"') {
            Some(q) => q.split_once('"').unwrap_or((q, "")),
            None => after.split_at(after.find(';').unwrap_or(after.len())),
        };
        if key.trim_matches(|c: char| c == ';' || c.is_whitespace()).eq_ignore_ascii_case(name) {
            return Some(value.trim().into());
        }
        rest = next;
    }
}

fn base64(s: &[u8]) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    for c in s {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                n = 0;
                continue;
            }
            _ => continue,
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
pub fn to_base64(s: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    s.chunks(3)
        .flat_map(|c| {
            let v = (0..3).fold(0u32, |v, i| v << 8 | *c.get(i).unwrap_or(&0) as u32);
            (0..4).map(move |i| if i <= c.len() { LETTERS[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
        })
        .collect()
}
fn hex(a: Option<&u8>, b: Option<&u8>) -> Option<u8> {
    let d = |c: Option<&u8>| (*c? as char).to_digit(16);
    Some((d(a)? * 16 + d(b)?) as u8)
}
fn printable(s: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        if s[i] != b'=' {
            out.push(s[i]);
            i += 1;
        } else if let Some(b) = hex(s.get(i + 1), s.get(i + 2)) {
            out.push(b);
            i += 3;
        } else {
            let end = s[i + 1..].iter().position(|c| !matches!(c, b' ' | b'\t' | b'\r')).map_or(s.len(), |n| i + 1 + n);
            if end >= s.len() || s[end] == b'\n' {
                i = end + 1;
            } else {
                out.push(b'=');
                i += 1;
            }
        }
    }
    out
}

fn word(s: &[u8]) -> Option<(&[u8], bool, &[u8], usize)> {
    let mut at = s.strip_prefix(b"=?")?.splitn(4, |c| *c == b'?');
    let (set, how, text, rest) = (at.next()?, at.next()?, at.next()?, at.next()?);
    let set = set.split(|c| *c == b'*').next()?;
    let packed = match how {
        b"B" | b"b" => true,
        b"Q" | b"q" => false,
        _ => return None,
    };
    rest.first().filter(|c| **c == b'=')?;
    Some((set, packed, text, s.len() - rest.len() + 1))
}
pub fn words(s: &[u8], wide: Wide) -> String {
    let (mut out, mut plain) = (String::new(), vec![]);
    let mut run: Option<(&[u8], Vec<u8>)> = None;
    let mut i = 0;
    let set = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    while i < s.len() {
        let Some((name, packed, text, n)) = word(&s[i..]) else {
            plain.push(s[i]);
            i += 1;
            continue;
        };
        let gap = plain.iter().all(u8::is_ascii_whitespace);
        if !(run.as_ref().is_some_and(|r| r.0.eq_ignore_ascii_case(name)) && gap) {
            if let Some((name, bytes)) = run.take() {
                out += &charset::decode(&set(name), &bytes, wide);
                if gap {
                    plain.clear();
                }
            }
            out += &charset::decode("", &plain, wide);
        }
        plain.clear();
        let bytes = if packed { base64(text) } else { printable(&text.iter().map(|c| if *c == b'_' { b' ' } else { *c }).collect::<Vec<_>>()) };
        run.get_or_insert((name, vec![])).1.extend(bytes);
        i += n;
    }
    if let Some((name, bytes)) = run {
        out += &charset::decode(&set(name), &bytes, wide);
    }
    out += &charset::decode("", &plain, wide);
    clean(&out).replace('\n', " ")
}

pub fn sender(field: &[u8], wide: Wide) -> (String, String) {
    let (mut quoted, mut open, mut end) = (false, None, field.len());
    let mut i = 0;
    while i < field.len() {
        match field[i] {
            b'\\' if quoted => i += 1,
            b'"' => quoted = !quoted,
            b'<' if !quoted => open = Some(i),
            b'>' if !quoted && open.is_some() => {
                end = i;
                break;
            }
            b',' if !quoted && open.is_none() && field[..i].contains(&b'@') => {
                end = i;
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let (name, address) = match open {
        Some(o) => (&field[..o], &field[o + 1..end.max(o + 1)]),
        None => (&field[..0], &field[..end]),
    };
    let address = clean(&String::from_utf8_lossy(address)).trim().to_string();
    let name = name.trim_ascii();
    let bare: Vec<u8> = match name.strip_prefix(b"\"") {
        Some(q) => {
            let q = q.strip_suffix(b"\"").unwrap_or(q);
            q.iter().enumerate().filter(|(i, c)| **c != b'\\' || *i > 0 && q[i - 1] == b'\\').map(|x| *x.1).collect()
        }
        None => name.to_vec(),
    };
    let name = words(&bare, wide).trim().to_string();
    (if name.is_empty() { address.clone() } else { name }, address)
}

pub fn clean(s: &str) -> String {
    let odd = |c: char| matches!(c, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{2028}' | '\u{2029}');
    s.chars().filter(|c| *c == '\n' || !c.is_control() && !odd(*c) || *c == '\t').map(|c| if matches!(c, '\t' | '\u{A0}') { ' ' } else { c }).collect()
}
fn tidy(s: &str) -> String {
    let (mut out, mut empty) = (String::new(), 0);
    let mut n = 0;
    for l in clean(s).lines() {
        let l = l.trim_end();
        if l.trim().is_empty() {
            empty += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if empty > 0 { "\n\n" } else { "\n" });
        }
        empty = 0;
        for c in l.chars() {
            if n >= TEXT_MOST {
                out.push('…');
                return out;
            }
            out.push(c);
            n += 1;
        }
    }
    out
}

fn entity(s: &str) -> Option<(char, usize)> {
    const NAMED: [(&str, char); 22] = [
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
        ("nbsp", ' '),
        ("euro", '€'),
        ("copy", '©'),
        ("reg", '®'),
        ("ndash", '–'),
        ("mdash", '—'),
        ("hellip", '…'),
        ("bull", '•'),
        ("middot", '·'),
        ("lsquo", '‘'),
        ("rsquo", '’'),
        ("ldquo", '“'),
        ("rdquo", '”'),
        ("zwnj", '\u{200B}'),
        ("shy", '\u{AD}'),
        ("laquo", '«'),
        ("raquo", '»'),
    ];
    const LATIN: &str = "Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
    let end = s.bytes().take(12).position(|c| c == b';')?;
    let name = s.get(1..end)?;
    let c = match name.strip_prefix('#') {
        Some(n) => char::from_u32(n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?,
        None => {
            let latin = || LATIN.split(' ').zip('À'..='ÿ').find(|l| l.0 == name).map(|l| l.1);
            NAMED.iter().find(|e| e.0 == name).map(|e| e.1).or_else(latin)?
        }
    };
    Some((c, end + 1))
}

pub fn from_html(s: &str) -> String {
    let (mut out, mut i, mut space) = (String::new(), 0, true);
    let small = s.to_ascii_lowercase();
    let find = |from: usize, what: &str| small.get(from..).and_then(|r| r.find(what)).map(|n| from + n);
    while let Some(c) = s[i..].chars().next() {
        if c == '<' {
            if small[i..].starts_with("<!--") {
                i = find(i + 4, "-->").map_or(s.len(), |n| n + 3);
                continue;
            }
            let end = find(i, ">").map_or(s.len(), |n| n + 1);
            let closing = small[i + 1..].starts_with('/');
            let inside = &small[i + 1 + usize::from(closing)..end];
            let name = &inside[..inside.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(inside.len())];
            if name.is_empty() && !matches!(small.as_bytes().get(i + 1), Some(b'!' | b'?' | b'/')) {
                out.push('<');
                (i, space) = (i + 1, false);
                continue;
            }
            i = end;
            if HIDDEN.contains(&name) && !closing {
                i = find(end, &format!("</{name}")).unwrap_or(s.len());
            } else if BREAKS.contains(&name) {
                out.push('\n');
                space = true;
            } else if matches!(name, "td" | "th") && !space {
                out.push(' ');
                space = true;
            }
            continue;
        }
        let (c, n) = if c == '&' { entity(&s[i..]).unwrap_or((c, 1)) } else { (c, c.len_utf8()) };
        i += n;
        if c.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

enum Found {
    Plain(String),
    Html(String),
}
fn boundaries<'a>(body: &'a [u8], mark: &str) -> Vec<&'a [u8]> {
    let (open, mut parts, mut start, mut at) = (format!("--{mark}").into_bytes(), vec![], None, 0);
    while at < body.len() && parts.len() < PARTS_MOST {
        let end = body[at..].iter().position(|c| *c == b'\n').map_or(body.len(), |n| at + n + 1);
        if let Some(rest) = body[at..end].strip_prefix(open.as_slice()).map(<[u8]>::trim_ascii_end) {
            if rest.is_empty() || rest == b"--" {
                if let Some(from) = start.replace(end) {
                    parts.push(&body[from..at]);
                }
                if rest == b"--" {
                    return parts;
                }
            }
        }
        at = end;
    }
    if let Some(from) = start.filter(|_| parts.len() < PARTS_MOST) {
        parts.push(&body[from..]);
    }
    parts
}
fn find(head: &Head, body: &[u8], wide: Wide, deep: usize) -> Option<Found> {
    if main(&head.plain("content-disposition")) == "attachment" {
        return None;
    }
    let kind = head.plain("content-type");
    let name = main(&kind);
    if name.starts_with("multipart/") {
        if deep >= DEEPEST {
            return None;
        }
        let mut best = None;
        for part in boundaries(body, &param(&kind, "boundary")?) {
            let (h, b) = split(part);
            match find(&Head::parse(h), b, wide, deep + 1) {
                Some(Found::Plain(t)) if !t.trim().is_empty() => return Some(Found::Plain(t)),
                Some(Found::Html(t)) if best.is_none() => best = Some(Found::Html(t)),
                _ => {}
            }
        }
        return best;
    }
    if !(name.is_empty() || name.starts_with("text/")) {
        return None;
    }
    let bytes = match main(&head.plain("content-transfer-encoding")).as_str() {
        "base64" => base64(body),
        "quoted-printable" => printable(body),
        _ => body.to_vec(),
    };
    let text = charset::decode(&param(&kind, "charset").unwrap_or_default(), &bytes, wide);
    Some(if name == "text/html" { Found::Html(text) } else { Found::Plain(text) })
}
pub fn text(head: &Head, body: &[u8], wide: Wide) -> String {
    match find(head, body, wide, 0) {
        Some(Found::Plain(t)) => tidy(&t),
        Some(Found::Html(t)) => tidy(&from_html(&t)),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: u32, _: &[u8]) -> Option<String> {
        None
    }
    fn whole(s: &str) -> String {
        super::super::Mail::whole(s.replace('\n', "\r\n").as_bytes(), none)
    }
    #[test]
    fn headers_in_many_alphabets() {
        for (from, to) in [
            ("=?UTF-8?Q?Za=C5=BC=C3=B3=C5=82=C4=87_g=C4=99=C5=9Bl=C4=85?=", "Zażółć gęślą"),
            ("=?utf-8?B?w5xiZXI=?= =?utf-8?B?IHVucw==?=", "Über uns"),
            ("=?utf-8?B?4oI=?=\t=?UTF-8?B?rA==?=", "€"),
            ("=?iso-8859-1?q?Caf=E9?= today", "Café today"),
            ("a =?iso-8859-2?Q?=B1?= =?windows-1251?B?z/Do4uXy?= b", "a ąПривет b"),
            ("=?koi8-r?B?8NLJ18XU?=", "Привет"),
            ("=?windows-1254?Q?=DEi=FEli?=", "Şişli"),
            ("=?utf-8?X?abc?= =?utf-8?B?abc", "=?utf-8?X?abc?= =?utf-8?B?abc"),
            ("=?utf-8*en?Q?a=0D=0Ab=E2=80=AEc?=", "a bc"),
        ] {
            assert_eq!(words(from.as_bytes(), none), to, "{from}");
        }
        assert_eq!(words("Grüße".as_bytes(), none), "Grüße");
        assert_eq!(words(b"Gr\xfc\xdfe", none), "Grüße");
    }
    #[test]
    fn who_wrote() {
        for (from, name, address) in [
            ("\"Kowal, \\\"Ola\\\"\" <ola@example.com>", "Kowal, \"Ola\"", "ola@example.com"),
            ("=?utf-8?Q?J=C3=B6rg?= <j@example.com>, b@example.com", "Jörg", "j@example.com"),
            ("<a@example.com>", "a@example.com", "a@example.com"),
            ("a@example.com, b@example.com", "a@example.com", "a@example.com"),
            ("", "", ""),
        ] {
            assert_eq!(sender(from.as_bytes(), none), (name.into(), address.into()), "{from}");
        }
    }
    #[test]
    fn plain_text_wins_and_html_is_taken_apart() {
        let parts = "Content-Type: multipart/mixed; boundary=\"a b\"\n\nx\n--a b\nContent-Type: multipart/alternative;\n boundary=c\n\n--c\nContent-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\nHe=C3=\n=A4 = b\n--c\nContent-Type: text/html\n\n<b>no</b>\n--c--\n--a b\nContent-Type: text/plain\nContent-Disposition: attachment; filename=x\n\nfile\n--a b--\n";
        assert_eq!(whole(parts), "Heä = b");
        assert_eq!(whole(&parts.replace("He=C3=\n=A4 = b", "")), "no");
        let html = "Content-Type: text/html; charset=iso-8859-1\nContent-Transfer-Encoding: base64\n\n";
        let page = "<html><head><title>t</title><style>p{a:b}</style></head><body><!-- <p>c</p> --><p>1 &lt; 2 &amp;&#x20AC; &uuml;</p><script>x<y</script><table><tr><td>a</td><td>b</td></tr></table>3 < 4<br/>end";
        assert_eq!(whole(&(html.to_string() + &to_base64(page.as_bytes()))), "1 < 2 &€ ü\n\na b\n\n3 < 4\nend");
        assert_eq!(whole("Subject: a\n\nJust text\n\n\n\nmore  "), "Just text\n\nmore");
        assert_eq!(whole("Content-Type: application/pdf\n\nabc"), "");
    }
    #[test]
    fn a_mail_has_an_end() {
        let deep: String = (0..50).map(|i| format!("Content-Type: multipart/mixed; boundary=b{i}\n\n--b{i}\n")).collect();
        assert_eq!(whole(&(deep + "\nhello")), "");
        assert_eq!(whole(&format!("A: b\n\n{}", "x".repeat(TEXT_MOST * 2))).chars().count(), TEXT_MOST + 1);
    }
}
