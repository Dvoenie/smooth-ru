use super::*;
use crate::key;
use crate::tls::{AnyCert, Cert, Reader, Writer};
use std::io::{BufRead, Read};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc};

const HOST: &str = "imap.example.com";
const STRANGE: [&str; 2] = ["mail.example.com", "other.example.com"];
const GOOD: &str = "right \"one\"";

struct Key(&'static str, Cert);
impl Key {
    fn new(host: &'static str) -> Key {
        Key(host, key::make(host, &key::OURS).unwrap())
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        key::remove(self.0, &key::OURS);
    }
}

fn client(at: SocketAddr, host: &str, roots: Roots, password: &Arc<std::sync::Mutex<&'static str>>) -> (Service, mpsc::Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    let account = Account::new("ada@example.com", host).unwrap();
    let password = password.clone();
    let net = Net { at: Some(at), roots, password: Box::new(move |a| Some(a.password(*password.lock().unwrap()))) };
    (start(account, net, Arc::new(move |e| drop(tx.send(e)))), rx)
}
fn wait<T>(rx: &mpsc::Receiver<Event>, f: impl Fn(&Event) -> Option<T>) -> T {
    loop {
        let e = rx.recv_timeout(PATIENCE * 2).expect("no such event");
        if let Some(t) = f(&e) {
            return t;
        }
    }
}
fn status(rx: &mpsc::Receiver<Event>, s: Status) {
    wait(rx, |e| matches!(e, Event::Status(x) if *x == s).then_some(()));
}

#[test]
fn a_wrong_certificate_never_sees_the_password() {
    let (ours, other) = (Key::new(STRANGE[0]), Key::new(STRANGE[1]));
    let cases = [(&ours, Roots::windows()), (&other, Roots::only(&other.1).unwrap()), (&ours, Roots::only(&other.1).unwrap())];
    for (key, roots) in cases {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (_mail, rx) = client(door.local_addr().unwrap(), STRANGE[0], roots, &Arc::new(std::sync::Mutex::new(GOOD)));
        let heard = tls::serve(door.accept().unwrap().0, &key.1).map(|((mut from, mut to), _)| {
            let _ = to.write_all(b"* OK hello\r\n");
            let mut b = vec![];
            let _ = from.read_to_end(&mut b);
            b
        });
        assert!(heard.is_ok_and(|b| b.is_empty()));
        status(&rx, Status::Stranger);
    }
}

struct Fake {
    from: BufReader<Reader<AnyCert>>,
    to: Writer<AnyCert>,
    mails: Vec<(u32, bool, String)>,
}
impl Fake {
    fn say(&mut self, s: &str) {
        self.to.write_all(format!("{s}\r\n").as_bytes()).unwrap();
    }
    fn serve(&mut self) {
        self.say("* OK hello");
        let mut pushed = false;
        let mut l = String::new();
        while {
            l.clear();
            self.from.read_line(&mut l).is_ok_and(|n| n > 0)
        } {
            let (tag, what) = l.trim_end().split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((String::new(), l.trim_end().into()));
            let mut done = "OK done".to_string();
            if what.starts_with("CAPABILITY") {
                self.say("* CAPABILITY IMAP4rev1 IDLE");
            } else if what.starts_with("LOGIN") {
                if what != r#"LOGIN "ada@example.com" "right \"one\"""# {
                    done = "NO [AUTHENTICATIONFAILED] no".into();
                }
            } else if what == "SELECT INBOX" {
                self.say(&format!("* {} EXISTS\r\n* OK [UIDVALIDITY 9] ok", self.mails.len()));
            } else if what.starts_with("FETCH 1:* (UID FLAGS)") {
                for (i, (uid, seen, _)) in self.mails.clone().into_iter().enumerate() {
                    self.say(&format!("* {} FETCH (UID {uid} FLAGS ({}))", i + 1, if seen { "\\Seen" } else { "" }));
                }
            } else if let Some(rest) = what.strip_prefix("UID FETCH ") {
                let uids = rest.split(' ').next().unwrap().to_string();
                for (uid, _, raw) in self.mails.clone().into_iter().filter(|m| uids.split(',').any(|u| u == m.0.to_string())) {
                    if rest.contains("BODY.PEEK[]") {
                        self.say(&format!("* 1 FETCH (UID {uid} BODY[]<0> {{{}}}\r\n{raw})", raw.len()));
                    } else {
                        let (head, text) = raw.split_once("\r\n\r\n").unwrap();
                        self.say(&format!(
                            "* 1 FETCH (UID {uid} INTERNALDATE \"24-Dec-2026 10:00:00 +0000\" BODY[HEADER.FIELDS (FROM)] {{{}}}\r\n{head} BODY[TEXT]<0> {{{}}}\r\n{text})",
                            head.len(),
                            text.len()
                        ));
                    }
                }
            } else if what == "UID SEARCH UNSEEN" {
                let unseen: String = self.mails.iter().filter(|m| !m.1).map(|m| format!(" {}", m.0)).collect();
                self.say(&format!("* SEARCH{unseen}"));
            } else if let Some(rest) = what.strip_prefix("UID STORE ") {
                let uid = rest.split(' ').next().unwrap().to_string();
                let seen = rest.contains("+FLAGS");
                self.mails.iter_mut().filter(|m| m.0.to_string() == uid).for_each(|m| m.1 = seen);
            } else if what == "IDLE" {
                self.say("+ idling");
                if !std::mem::replace(&mut pushed, true) {
                    self.mails.push((8, false, "From: Bo <bo@example.com>\r\nSubject: New\r\n\r\nYour code is 482913".into()));
                    self.say(&format!("* {} EXISTS", self.mails.len()));
                }
                l.clear();
                if self.from.read_line(&mut l).unwrap_or(0) == 0 {
                    return;
                }
                assert_eq!(l, "DONE\r\n");
            } else {
                done = "BAD what".into();
            }
            self.say(&format!("{tag} {done}"));
        }
    }
}

#[test]
fn a_mailbox_is_read_and_a_wrong_password_is_tried_once() {
    let key = Key::new(HOST);
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let password = Arc::new(std::sync::Mutex::new("wrong"));
    let (mail, rx) = client(door.local_addr().unwrap(), HOST, Roots::only(&key.1).unwrap(), &password);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let sock = door.accept().unwrap().0;
            counted.fetch_add(1, SeqCst);
            let ((from, to), _) = tls::serve(sock, &key.1).unwrap();
            from.patience(None).unwrap();
            let first = "From: =?utf-8?Q?J=C3=B6rg?= <j@example.com>\r\nSubject: Hi\r\nContent-Type: text/html\r\n\r\n<p>Hello <b>you</b></p>";
            Fake { from: BufReader::new(from), to, mails: vec![(7, false, first.into())] }.serve();
        }
    });
    status(&rx, Status::Refused);
    mail.tell(Cmd::Wake);
    mail.tell(Cmd::Text(7));
    assert!(wait(&rx, |e| if let Event::Text(7, t) = e { Some(t.is_none()) } else { None }));
    std::thread::sleep(SETTLE);
    assert_eq!(calls.load(SeqCst), 1);

    *password.lock().unwrap() = GOOD;
    mail.tell(Cmd::Password);
    let list = |n: usize| wait(&rx, |e| if let Event::List { mails, unread, fresh } = e { (mails.len() == n).then(|| (mails.clone(), *unread, fresh.clone())) } else { None });
    let (mails, unread, fresh) = list(1);
    assert_eq!((mails[0].from.as_str(), mails[0].subject.as_str(), mails[0].words.as_str(), unread, fresh.len()), ("Jörg", "Hi", "Hello you", 1, 0));
    assert_eq!(mails[0].at, smooth_core::date::Date::new(2026, 12, 24).at(600));
    let (mails, unread, fresh) = list(2);
    assert_eq!((mails[0].subject.as_str(), unread, fresh), ("New", 2, vec![8]));
    mail.tell(Cmd::Text(7));
    assert_eq!(wait(&rx, |e| if let Event::Text(7, t) = e { t.clone() } else { None }), "Hello you");
    mail.tell(Cmd::Seen(7, true));
    let (mails, unread, fresh) = list(2);
    assert_eq!((mails[1].seen, unread, fresh.len()), (true, 1, 0));
    drop(mail);
    server.join().unwrap();
    assert_eq!(calls.load(SeqCst), 2);
}

#[test]
fn windows_keeps_a_password_until_it_is_told_not_to() {
    struct Gone;
    impl Drop for Gone {
        fn drop(&mut self) {
            vault::forget("test", "ada@example.com");
        }
    }
    let _gone = Gone;
    let s = Account::default().password("ż one");
    vault::keep("test", "ada@example.com", &s).unwrap();
    assert_eq!(vault::recall("test", "ada@example.com").as_ref(), Some(&s));
    vault::forget("test", "ada@example.com");
    assert_eq!(vault::recall("test", "ada@example.com"), None);

    vault::keep("test", "ada@example.com", &s).unwrap();
    vault::keep("test-kept", "ada@example.com", &s).unwrap();
    vault::forget_all("test");
    let left = (vault::recall("test", "ada@example.com"), vault::recall("test-kept", "ada@example.com"));
    vault::forget("test-kept", "ada@example.com");
    assert_eq!(left, (None, Some(s)));
}
