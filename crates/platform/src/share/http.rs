use crate::key::Cert;
use crate::lan::{line, other};
use crate::tls::{self, AnyCert, Reader, Role, Writer, PATIENCE};
use smooth_core::share::asked;
use std::collections::HashMap;
use std::io::{self, BufReader, Read, Write};
use std::net::{SocketAddrV4, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

const HEAD_MOST: usize = 16 * 1024;
const SIZE_MOST: usize = 256;
const ANSWER_MOST: usize = 4 * 1024 * 1024;
const LINGER_MOST: u64 = 1024 * 1024;
const LINGER: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Left {
    Nothing,
    Bytes(u64),
    Size,
    Chunk(u64),
    UntilClosed,
}

pub struct Incoming<R> {
    from: BufReader<R>,
    left: Left,
    keep: bool,
}
impl<R: Read> Incoming<R> {
    fn new(from: R) -> Self {
        Incoming { from: BufReader::new(from), left: Left::Nothing, keep: true }
    }
    fn line(&mut self, room: &mut usize) -> Option<String> {
        let l = line(&mut self.from, *room)?;
        *room -= l.len() + 1;
        String::from_utf8(l).ok().map(|s| s.trim_end_matches('\r').into())
    }
    fn head(&mut self, answer: bool) -> Option<String> {
        if self.left != Left::Nothing {
            return None;
        }
        let mut room = HEAD_MOST;
        let first = self.line(&mut room)?;
        let (mut length, mut chunked) = (None, false);
        self.keep = first.contains("HTTP/1.1");
        loop {
            let l = self.line(&mut room)?;
            if l.is_empty() {
                break;
            }
            let (name, value) = l.split_once(':').map(|(n, v)| (n.to_ascii_lowercase(), v.trim()))?;
            match name.as_str() {
                "content-length" => length = Some(value.parse::<u64>().ok()?),
                "transfer-encoding" if value.eq_ignore_ascii_case("chunked") => chunked = true,
                "transfer-encoding" => return None,
                "connection" => self.keep &= !value.eq_ignore_ascii_case("close"),
                _ => {}
            }
        }
        self.left = match length {
            _ if answer && first.split(' ').nth(1) == Some("204") => Left::Nothing,
            _ if chunked => Left::Size,
            Some(0) => Left::Nothing,
            Some(n) => Left::Bytes(n),
            None if answer => Left::UntilClosed,
            None => Left::Nothing,
        };
        self.keep &= self.left != Left::UntilClosed;
        Some(first)
    }
    pub fn length(&self) -> Option<u64> {
        match self.left {
            Left::Nothing => Some(0),
            Left::Bytes(n) => Some(n),
            _ => None,
        }
    }
    pub fn whole(&mut self, most: usize) -> io::Result<Vec<u8>> {
        let mut b = vec![];
        self.take(most as u64 + 1).read_to_end(&mut b)?;
        if b.len() > most {
            return Err(other("too long"));
        }
        Ok(b)
    }
    pub fn ended(&mut self) -> io::Result<bool> {
        Ok(self.read(&mut [0u8])? == 0)
    }
    fn keeps(&self) -> bool {
        self.keep && self.left == Left::Nothing
    }
    fn next_size(&mut self) -> Option<Left> {
        let mut room = SIZE_MOST;
        let l = self.line(&mut room)?;
        let size = u64::from_str_radix(l.split(';').next()?.trim(), 16).ok()?;
        if size > 0 {
            return Some(Left::Chunk(size));
        }
        while !self.line(&mut room)?.is_empty() {}
        Some(Left::Nothing)
    }
}
impl<R: Read> Read for Incoming<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.left == Left::Size {
            self.left = self.next_size().ok_or(io::ErrorKind::InvalidData)?;
        }
        let most = match self.left {
            Left::Bytes(n) | Left::Chunk(n) => n.min(out.len() as u64) as usize,
            Left::UntilClosed => out.len(),
            _ => 0,
        };
        if most == 0 {
            return Ok(0);
        }
        let n = self.from.read(&mut out[..most])?;
        self.left = match self.left {
            Left::UntilClosed if n == 0 => Left::Nothing,
            Left::UntilClosed => Left::UntilClosed,
            _ if n == 0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            Left::Bytes(all) if all > n as u64 => Left::Bytes(all - n as u64),
            Left::Chunk(all) if all > n as u64 => Left::Chunk(all - n as u64),
            Left::Chunk(_) => self.line(&mut 2).filter(|l| l.is_empty()).map(|_| Left::Size).ok_or(io::ErrorKind::InvalidData)?,
            _ => Left::Nothing,
        };
        Ok(n)
    }
}

pub struct Asked {
    pub post: bool,
    pub path: String,
    pub with: HashMap<String, String>,
}

pub struct Wire {
    pub from: Incoming<Reader<AnyCert>>,
    pub to: Writer<AnyCert>,
    pub sock: Arc<TcpStream>,
    host: String,
}
impl Wire {
    pub fn connect(sock: TcpStream, sure: Arc<TcpStream>, to: SocketAddrV4, cert: &Cert) -> io::Result<(Wire, Vec<u8>)> {
        let (from, out, peer) = tls::open_unchecked(sock, Role::Client, cert)?;
        Ok((Wire { from: Incoming::new(from), to: out, sock: sure, host: to.to_string() }, peer))
    }
    pub fn serve(sock: TcpStream, cert: &Cert) -> io::Result<(Wire, Option<Vec<u8>>)> {
        let sure = Arc::new(sock.try_clone()?);
        let ((from, to), peer) = tls::serve(sock, cert)?;
        Ok((Wire { from: Incoming::new(from), to, sock: sure, host: String::new() }, peer))
    }
    pub fn within(&mut self, t: Duration) -> io::Result<()> {
        self.from.from.get_mut().deadline(Some(Instant::now() + t));
        self.from.from.get_ref().patience(Some(t))
    }
    pub fn unhurried(&mut self, each: Duration) -> io::Result<()> {
        self.from.from.get_mut().deadline(None);
        self.from.from.get_ref().patience(Some(each))
    }
    pub fn quiet(&self) -> bool {
        self.from.from.buffer().is_empty() && self.from.from.get_ref().quiet()
    }
    pub fn keeps(&self) -> bool {
        self.from.keeps()
    }

    pub fn start(&mut self, path: &str, kind: &str, length: u64) -> io::Result<()> {
        let head = format!("POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\r\n", self.host);
        self.to.write_all(head.as_bytes())
    }
    pub fn answer(&mut self, within: Duration) -> io::Result<(u16, Vec<u8>)> {
        self.within(within)?;
        let first = self.from.head(true).ok_or(io::ErrorKind::InvalidData)?;
        let status = first.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or(io::ErrorKind::InvalidData)?;
        self.within(PATIENCE)?;
        Ok((status, self.from.whole(ANSWER_MOST)?))
    }
    pub fn post(&mut self, path: &str, json: &[u8], within: Duration) -> io::Result<(u16, Vec<u8>)> {
        self.start(path, "application/json", json.len() as u64)?;
        self.to.write_all(json)?;
        self.answer(within)
    }

    pub fn asked(&mut self) -> Option<Asked> {
        self.within(PATIENCE).ok()?;
        let first = self.from.head(false)?;
        let mut words = first.split(' ');
        let (method, target) = (words.next()?, words.next()?);
        let (path, with) = asked(target);
        Some(Asked { post: method == "POST", path: path.into(), with })
    }
    pub fn reply(&mut self, status: u16, json: &[u8]) -> io::Result<()> {
        let length = if status == 204 { String::new() } else { format!("Content-Type: application/json\r\nContent-Length: {}\r\n", json.len()) };
        let close = if self.keeps() { "" } else { "Connection: close\r\n" };
        self.to.write_all(&[format!("HTTP/1.1 {status} \r\n{length}{close}\r\n").as_bytes(), json].concat())
    }
    pub fn finish(mut self) {
        self.to.finish();
        if self.within(LINGER).is_ok() {
            let _ = io::copy(&mut self.from.from.take(LINGER_MOST), &mut io::sink());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(answer: bool, said: &str) -> Option<(String, Option<String>, bool)> {
        let mut i = Incoming::new(said.as_bytes());
        let first = i.head(answer)?;
        let body = i.whole(20).ok().and_then(|b| String::from_utf8(b).ok());
        Some((first, body, i.keeps()))
    }

    #[test]
    fn bodies_end_where_they_say() {
        let of = |said: &str| read(false, &format!("POST /a HTTP/1.1\r\n{said}")).map(|(_, b, k)| (b, k));
        let text = |s: &str, keep| Some((Some(s.to_string()), keep));
        assert_eq!(of("\r\nmore"), text("", true));
        assert_eq!(of("Content-Length: 3\r\n\r\nabcd"), text("abc", true));
        assert_eq!(of("content-length:3\r\nConnection: Close\r\n\r\nabc"), text("abc", false));
        assert_eq!(of("Transfer-Encoding: chunked\r\n\r\n3;x=y\r\nabc\r\nA\r\n0123456789\r\n0\r\nTrailer: x\r\n\r\n"), text("abc0123456789", true));
        for broken in ["Content-Length: 4\r\n\r\nabc", "Content-Length: 22\r\n\r\n0123456789012345678901"] {
            assert_eq!(of(broken), Some((None, false)), "{broken}");
        }
        for broken in ["3\r\nabcd\r\n0\r\n\r\n", "3\r\nabc\r\n", "-1\r\n", "fffffffffffffffff\r\na", "x\r\n", "\r\n", "ffffffffffffffff\r\nabc"] {
            assert_eq!(of(&format!("Transfer-Encoding: chunked\r\n\r\n{broken}")), Some((None, false)), "{broken}");
        }
        for broken in ["Content-Length: -3\r\n\r\n", "Content-Length: 99999999999999999999\r\n\r\n", "Transfer-Encoding: gzip\r\n\r\n", "no colon\r\n\r\n", "A: b\r\n"] {
            assert_eq!(of(broken), None, "{broken}");
        }
        assert_eq!(of(&format!("A: {}\r\n\r\n", "x".repeat(HEAD_MOST))), None);
        assert_eq!(of(&format!("{}\r\n", "A: b\r\n".repeat(HEAD_MOST / 6))), None);
    }
    #[test]
    fn answers_may_go_on_until_the_end() {
        assert_eq!(read(true, "HTTP/1.1 200 OK\r\n\r\nabc").unwrap().1.as_deref(), Some("abc"));
        assert_eq!(read(true, "HTTP/1.1 204 No Content\r\n\r\nabc").unwrap(), ("HTTP/1.1 204 No Content".into(), Some("".into()), true));
        assert_eq!(read(true, ""), None);
    }
}
