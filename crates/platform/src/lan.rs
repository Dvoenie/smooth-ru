use crate::tls::{self, PATIENCE};
use crate::util;
use smooth_core::names::numbered;
use std::collections::HashMap;
use std::hash::Hash;
use std::io::{self, BufRead, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

const PLACES_MOST: usize = 256;
const NAMES_TRIED: usize = 1000;
const CHUNK: usize = 16 * 1024;
const ERRORS_MOST: usize = 50;
pub const DATAGRAM_MOST: usize = 64 * 1024;
pub const APART: Duration = Duration::from_secs(1);
pub const BIND_WAIT: Duration = Duration::from_millis(200);

pub struct Slot(Arc<AtomicUsize>);
impl Slot {
    pub fn take(of: &Arc<AtomicUsize>, most: usize) -> Option<Slot> {
        let slot = Slot(of.clone());
        (of.fetch_add(1, SeqCst) < most).then_some(slot)
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

pub struct Pace<K>(HashMap<K, Instant>);
impl<K> Default for Pace<K> {
    fn default() -> Self {
        Pace(HashMap::new())
    }
}
impl<K: Eq + Hash> Pace<K> {
    pub fn allows(&mut self, who: K) -> bool {
        let now = Instant::now();
        self.0.retain(|_, t| now - *t < APART);
        self.0.len() < PLACES_MOST && self.0.insert(who, now).is_none()
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().as_chunks::<2>().0.iter().map_while(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}
pub fn other(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}
pub fn random() -> io::Result<String> {
    let mut b = [0u8; 16];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(other)?;
    Ok(hex(&b))
}

pub fn listen(at: Ipv4Addr, ports: &RangeInclusive<u16>) -> io::Result<TcpListener> {
    ports.clone().find_map(|p| TcpListener::bind((at, p)).ok()).ok_or_else(|| other("no free port"))
}
pub fn accept(from: &TcpListener) -> io::Result<(TcpStream, SocketAddr)> {
    if tls::readable(from, PATIENCE) {
        from.accept()
    } else {
        Err(io::ErrorKind::TimedOut.into())
    }
}
pub fn v4(a: SocketAddr) -> Option<SocketAddrV4> {
    match a {
        SocketAddr::V4(a) => Some(a),
        SocketAddr::V6(_) => None,
    }
}
pub fn home(at: Ipv4Addr) -> Ipv4Addr {
    if at.is_unspecified() {
        Ipv4Addr::LOCALHOST
    } else {
        at
    }
}
pub fn knock(at: Ipv4Addr, port: u16) {
    let _ = TcpStream::connect_timeout(&(home(at), port).into(), PATIENCE);
}

fn until_stopped<T>(stop: &AtomicBool, mut next: impl FnMut() -> io::Result<T>, mut each: impl FnMut(T)) {
    let mut errors = 0;
    while errors < ERRORS_MOST {
        let got = next();
        if stop.load(SeqCst) {
            break;
        }
        match got {
            Ok(t) => {
                errors = 0;
                each(t);
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => {}
            Err(e) => {
                errors += usize::from(e.kind() != io::ErrorKind::ConnectionReset);
                std::thread::sleep(BIND_WAIT);
            }
        }
    }
}
pub fn hear(name: &str, ear: UdpSocket, stop: Arc<AtomicBool>, mut each: impl FnMut(&[u8], SocketAddrV4) + Send + 'static) {
    util::thread(name, move || {
        let mut b = vec![0u8; DATAGRAM_MOST];
        until_stopped(
            &stop,
            || ear.recv_from(&mut b).map(|(n, a)| (b[..n].to_vec(), a)),
            |(b, a)| {
                if let Some(a) = v4(a) {
                    each(&b, a);
                }
            },
        );
    });
}
pub fn host(name: &str, door: TcpListener, stop: Arc<AtomicBool>, mut each: impl FnMut(TcpStream, Ipv4Addr) + Send + 'static) {
    util::thread(name, move || {
        until_stopped(
            &stop,
            || door.accept(),
            |(sock, a)| {
                if let Some(a) = v4(a) {
                    each(sock, *a.ip());
                }
            },
        );
    });
}

pub fn line(from: &mut impl BufRead, most: usize) -> Option<Vec<u8>> {
    let mut b = vec![];
    from.take(most as u64 + 1).read_until(b'\n', &mut b).ok()?;
    (b.len() <= most && b.pop() == Some(b'\n')).then_some(b)
}

pub fn copy(from: &mut impl Read, to: &mut impl Write, most: u64, mut go_on: impl FnMut(&[u8]) -> bool) -> io::Result<u64> {
    let mut b = [0u8; CHUNK];
    let mut done = 0;
    while done < most {
        let want = (most - done).min(CHUNK as u64) as usize;
        let n = from.read(&mut b[..want])?;
        if n == 0 {
            break;
        }
        if !go_on(&b[..n]) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        to.write_all(&b[..n])?;
        done += n as u64;
    }
    Ok(done)
}

pub fn free<T>(dir: &Path, name: &str, make: impl Fn(&Path) -> io::Result<T>) -> io::Result<(PathBuf, T)> {
    (0..NAMES_TRIED)
        .find_map(|n| {
            let path = dir.join(numbered(name, n));
            match make(&path) {
                Ok(t) => Some(Ok((path, t))),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists || path.exists() => None,
                Err(e) => Some(Err(e)),
            }
        })
        .unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))
}
