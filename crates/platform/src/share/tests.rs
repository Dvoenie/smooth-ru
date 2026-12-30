use super::*;
use crate::tls::{self, Roots};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

const HOME: Ipv4Addr = Ipv4Addr::LOCALHOST;
const PORTS_HERE: RangeInclusive<u16> = 36000..=41999;
const SOON: Duration = Duration::from_secs(20);
const HUGE: u64 = 1 << 30;

fn group() -> SocketAddrV4 {
    SocketAddrV4::new(GROUP, UdpSocket::bind((HOME, 0)).unwrap().local_addr().unwrap().port())
}
fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("smooth-share-{}-{name}", std::process::id()))
}

struct Side {
    service: Option<Service>,
    rx: mpsc::Receiver<Event>,
    dir: PathBuf,
}
impl Side {
    fn new(name: &str, group: SocketAddrV4) -> Side {
        let dir = folder(name);
        fs::create_dir_all(dir.join("downloads")).unwrap();
        let (tx, rx) = mpsc::channel();
        let places = Places { kept: dir.join("share.json"), downloads: dir.join("downloads") };
        let service = start(Net { at: HOME, group, tcp: PORTS_HERE }, places, name.into(), vec![], Arc::new(move |e| drop(tx.send(e))));
        Side { service: Some(service), rx, dir }
    }
    fn tell(&self, c: Cmd) {
        self.service.as_ref().unwrap().tell(c);
    }
    fn send(&self, to: &str, load: Load) {
        self.tell(Cmd::Send { to: to.into(), load, pin: None });
    }
    fn wait<T>(&self, f: impl Fn(&Event) -> Option<T>) -> T {
        let until = Instant::now() + SOON;
        loop {
            let e = self.rx.recv_timeout(until.saturating_duration_since(Instant::now())).expect("no such event");
            if let Some(t) = f(&e) {
                return t;
            }
            assert!(!matches!(e, Event::Failed), "{e:?}");
        }
    }
    fn sees(&self, name: &str) -> Device {
        self.wait(|e| if let Event::Devices(d) = e { d.iter().find(|d| d.name == name).cloned() } else { None })
    }
    fn asked(&self) -> Offer {
        self.wait(|e| if let Event::Asked(o) = e { Some(o.clone()) } else { None })
    }
    fn first_move(&self) -> Move {
        self.wait(|e| if let Event::Moves(m) = e { Some(m.clone()) } else { None })
    }
    fn over(&self) -> (End, Vec<PathBuf>, Option<String>) {
        self.wait(|e| if let Event::Over { end, paths, text, .. } = e { Some((*end, paths.clone(), text.clone())) } else { None })
    }
    fn downloads(&self) -> PathBuf {
        self.dir.join("downloads")
    }
    fn names(&self) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(self.downloads()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.dir.join("out").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }
    fn huge(&self) -> PathBuf {
        let path = self.file("huge.bin", b"");
        fs::File::options().write(true).open(&path).unwrap().set_len(HUGE).unwrap();
        path
    }
}
impl Drop for Side {
    fn drop(&mut self) {
        self.service = None;
        while self.rx.recv_timeout(SOON).is_ok() {}
        forget_key(&self.dir.join("share.json"));
        let _ = fs::remove_dir_all(&self.dir);
    }
}

struct Key(String, Cert);
impl Key {
    fn new() -> Key {
        let id = random().unwrap();
        let cert = key::make(&id, &key::SHARE).unwrap();
        Key(id, cert)
    }
    fn id(&self) -> String {
        fingerprint(&self.1.der())
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        key::remove(&self.0, &key::SHARE);
    }
}

fn announce(group: SocketAddrV4, id: &str, name: &str, port: u16) {
    let from = UdpSocket::bind((HOME, 0)).unwrap();
    unsafe { setsockopt(SOCKET(from.as_raw_socket() as usize), IPPROTO_IP.0, IP_MULTICAST_IF, Some(&HOME.octets())) };
    from.send_to(&Hello::new(id, name, port, Some(false)).json(), group).unwrap();
}

struct Stranger {
    key: Key,
    at: SocketAddrV4,
    claims: String,
}
impl Stranger {
    fn new(group: SocketAddrV4) -> Stranger {
        let ear = ear(&Net { at: HOME, group, tcp: PORTS_HERE }).unwrap();
        ear.join_multicast_v4(&GROUP, &HOME).unwrap();
        ear.set_read_timeout(Some(SOON)).unwrap();
        let mut b = vec![0; HELLO_MOST];
        let (n, from) = ear.recv_from(&mut b).unwrap();
        let hello = Hello::parse(&b[..n]).unwrap();
        let key = Key::new();
        Stranger { claims: key.id(), key, at: SocketAddrV4::new(lan::v4(from).map(|a| *a.ip()).unwrap(), hello.port) }
    }
    fn wire(&self) -> (Wire, Vec<u8>) {
        let sock = TcpStream::connect(self.at).unwrap();
        let sure = Arc::new(sock.try_clone().unwrap());
        Wire::connect(sock, sure, self.at, &self.key.1).unwrap()
    }
    fn wish(&self, files: &[(&str, u64)]) -> Wish {
        let file = |(i, (name, size)): (usize, &(&str, u64))| File { id: i.to_string(), file_name: name.to_string(), size: *size, file_type: BYTES.into(), sha256: None, preview: None };
        Wish { info: Hello::new(&self.claims, "Stranger", 1, None), files: files.iter().enumerate().map(file).collect() }
    }
    fn ask(&self, w: Wish) -> std::thread::JoinHandle<(u16, Option<Granted>)> {
        let mut wire = self.wire().0;
        std::thread::spawn(move || wire.post(&route("prepare-upload", &[]), &w.json(), SOON).map(|(s, b)| (s, Granted::parse(&b))).unwrap())
    }
    fn agreed(&self, to: &Side, w: Wish) -> Granted {
        let answer = self.ask(w);
        let offer = to.asked();
        to.tell(Cmd::Answer(offer.id, true));
        let (status, granted) = answer.join().unwrap();
        assert_eq!(status, 200);
        granted.unwrap()
    }
    fn way(g: &Granted, id: &str) -> String {
        route("upload", &[("sessionId", &g.session_id), ("fileId", id), ("token", &g.files[id])])
    }
    fn give(&self, g: &Granted, id: &str, data: &[u8]) -> u16 {
        self.wire().0.post(&Self::way(g, id), data, SOON).map_or(0, |a| a.0)
    }
}

#[test]
fn files_folders_and_text_arrive() {
    let group = group();
    let (a, b) = (Side::new("Ada", group), Side::new("Bob", group));
    let (bob, ada) = (a.sees("Bob"), b.sees("Ada"));
    assert_eq!((bob.kind, bob.model.as_str(), bob.id.len()), (Kind::Computer, "Windows", 64));

    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let files = vec![a.file("żółw.bin", &data), a.file("empty", b""), a.file("Trip/one.txt", b"1").parent().unwrap().to_path_buf()];
    a.file("Trip/deep/two.txt", b"22");
    fs::write(b.downloads().join("żółw.bin"), "mine").unwrap();
    fs::create_dir(b.downloads().join("Trip")).unwrap();
    a.send(&bob.id, Load::Files(files.clone()));
    let first = a.first_move();
    assert_eq!((first.out, first.done, first.name.as_str(), first.files, &first.with), (true, 0, "żółw.bin", 3, &bob));

    let offer = b.asked();
    assert_eq!((offer.proven, &offer.from, offer.text), (true, &ada, None));
    let mut names = offer.files.clone();
    names.sort();
    assert_eq!(names, [("Trip/deep/two.txt".into(), 2), ("Trip/one.txt".into(), 1), ("empty".into(), 0), ("żółw.bin".into(), 300_000)]);
    b.tell(Cmd::Answer(offer.id, true));
    let first = b.first_move();
    assert_eq!((first.id, first.out, first.done, first.all, first.files, first.file), (offer.id, false, 0, 300_003, 4, 1));
    let (end, mut paths, _) = b.over();
    paths.sort();
    assert_eq!((end, paths), (End::Arrived, ["Trip (1)", "empty", "żółw (1).bin"].map(|n| b.downloads().join(n)).to_vec()));
    assert_eq!(a.over(), (End::Arrived, vec![], None));
    let read = |n: &str| fs::read(b.downloads().join(n)).unwrap();
    assert!(read("żółw (1).bin") == data && read("żółw.bin") == b"mine" && read("empty").is_empty());
    assert_eq!((read("Trip (1)/one.txt"), read("Trip (1)/deep/two.txt")), (b"1".to_vec(), b"22".to_vec()));
    assert_eq!(b.names(), ["Trip", "Trip (1)", "empty", "żółw (1).bin", "żółw.bin"]);
    use std::os::windows::fs::MetadataExt;
    assert_eq!(b.downloads().join("empty").metadata().unwrap().file_attributes() & FILE_ATTRIBUTE_HIDDEN.0, 0);

    a.send(&bob.id, Load::Text("Hi\n\"ż\"".into()));
    let offer = b.asked();
    assert_eq!((offer.text.as_deref(), offer.files.len()), (Some("Hi\n\"ż\""), 0));
    b.tell(Cmd::Answer(offer.id, true));
    assert_eq!(b.over(), (End::Arrived, vec![], Some("Hi\n\"ż\"".into())));
    assert_eq!(a.over().0, End::Arrived);

    let long = "x".repeat(TEXT_MOST + 1);
    a.send(&bob.id, Load::Text(long.clone()));
    let offer = b.asked();
    assert_eq!((offer.text, offer.files.len()), (None, 1));
    b.tell(Cmd::Answer(offer.id, true));
    let (end, paths, _) = b.over();
    assert!(end == End::Arrived && fs::read_to_string(&paths[0]).unwrap() == long);
    assert_eq!(a.over().0, End::Arrived);

    b.tell(Cmd::Trust(vec![ada.id.to_lowercase()]));
    a.send(&bob.id, Load::Files(vec![files[1].clone()]));
    let e = b.wait(|e| matches!(e, Event::Asked(_) | Event::Moves(_)).then(|| e.clone()));
    assert!(matches!(e, Event::Moves(_)), "{e:?}");
    assert_eq!((b.over().0, a.over().0), (End::Arrived, End::Arrived));

    let many: Vec<PathBuf> = (0..60).map(|i| a.file(&format!("Many/{i}"), &[i])).collect();
    a.send(&bob.id, Load::Files(vec![many[0].parent().unwrap().into()]));
    assert_eq!(b.over(), (End::Arrived, vec![b.downloads().join("Many")], None));
    assert_eq!(a.over().0, End::Arrived);
    assert!((0..60).all(|i| fs::read(b.downloads().join(format!("Many/{i}"))).unwrap() == [i]));

    a.tell(Cmd::Name("Eva".into()));
    std::thread::sleep(APART);
    a.tell(Cmd::Look);
    assert_eq!(b.sees("Eva").id, ada.id);
}

#[test]
fn either_side_may_say_no() {
    let group = group();
    let (a, b) = (Side::new("Ann", group), Side::new("Ben", group));
    let ben = a.sees("Ben").id;
    b.sees("Ann");
    let small = a.file("a.txt", b"abc");
    let huge = a.huge();

    a.send(&ben, Load::Files(vec![small.clone()]));
    let id = b.asked().id;
    a.send(&ben, Load::Text("me too".into()));
    assert_eq!(a.over().0, End::Busy);
    b.tell(Cmd::Answer(id + 100, true));
    b.tell(Cmd::Answer(id, false));
    b.wait(|e| (*e == Event::Withdrawn(id)).then_some(()));
    assert_eq!(a.over().0, End::Declined);

    a.send(&ben, Load::Files(vec![small.clone()]));
    let mine = a.first_move();
    let id = b.asked().id;
    assert_eq!((mine.done, mine.out), (0, true));
    a.tell(Cmd::Cancel(mine.id));
    assert_eq!(a.over().0, End::Cancelled);
    b.wait(|e| (*e == Event::Withdrawn(id)).then_some(()));

    for ours in [true, false] {
        a.send(&ben, Load::Files(vec![small.clone(), huge.clone()]));
        let mine = a.first_move().id;
        let theirs = b.asked().id;
        b.tell(Cmd::Answer(theirs, true));
        b.wait(|e| matches!(e, Event::Moves(m) if m.done > 1 << 20 && m.all == HUGE + 3).then_some(()));
        if ours {
            a.tell(Cmd::Cancel(mine));
        } else {
            b.tell(Cmd::Cancel(theirs));
        }
        assert_eq!(a.over().0, End::Cancelled);
        let (end, paths, _) = b.over();
        assert_eq!((end, paths.len()), (End::Cancelled, 1));
    }
    std::thread::sleep(GRACE * 2);
    assert_eq!(b.names(), ["a (1).txt", "a.txt"]);
}

#[test]
fn every_send_ends_once() {
    let group = group();
    let a = Side::new("Amy", group);
    let ends = |id: &str, load: Load, cancel: bool| {
        a.send(id, load);
        let first = a.first_move();
        assert_eq!((first.done, first.out, first.with.id.as_str()), (0, true, id));
        if cancel {
            a.tell(Cmd::Cancel(first.id));
        }
        let end = a.wait(|e| match e {
            Event::Over { id: n, out: true, with, end, .. } if *n == first.id && with.id == id => Some(*end),
            _ => None,
        });
        let until = Instant::now() + GRACE * 2;
        while let Ok(e) = a.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            assert!(!matches!(e, Event::Over { .. } | Event::Moves(_)), "{e:?}");
        }
        end
    };
    let text = || Load::Text("Hi".into());
    assert_eq!(ends("nobody", text(), false), End::Lost);

    let key = Key::new();
    let id = key.id();
    let door = TcpListener::bind((HOME, 0)).unwrap();
    let port = door.local_addr().unwrap().port();
    std::thread::sleep(APART);
    announce(group, &id, "Wall", port);
    assert_eq!(a.sees("Wall").id, id);
    assert_eq!(ends(&id, Load::Files(vec![]), false), End::Lost);
    assert_eq!(ends(&id, Load::Files(vec![a.dir.join("no such file")]), false), End::Lost);
    let locked = a.file("locked", b"abc");
    let empty = a.dir.join("empty");
    fs::create_dir(&empty).unwrap();
    assert_eq!(ends(&id, Load::Files(vec![empty]), false), End::Lost);
    assert_eq!(ends(&id, text(), true), End::Cancelled, "the other side never answers the handshake");

    let _held = fs::File::options().read(true).share_mode(0).open(&locked).unwrap();
    let server = std::thread::spawn({
        let id = id.clone();
        move || {
            let granted = Granted { session_id: "s".into(), files: [("0".to_string(), "t".to_string())].into() };
            for sock in door.incoming().take(20) {
                let Ok((mut w, peer)) = Wire::serve(sock.unwrap(), &key.1) else { continue };
                assert!(peer.is_some());
                let Some(a) = w.asked() else { continue };
                let said = w.from.whole(WISH_MOST).unwrap();
                match a.path.rsplit('/').next().unwrap() {
                    "prepare-upload" if a.with.get("pin").is_some_and(|p| p == "1 2") => w.reply(200, &granted.json()).unwrap(),
                    "prepare-upload" => {
                        assert_eq!(Wish::parse(&said).unwrap().text(), Some("Hi"));
                        w.reply(401, b"{}").unwrap()
                    }
                    "cancel" if a.with.is_empty() => w.reply(200, b"{}").unwrap(),
                    "cancel" => {
                        assert_eq!(a.with["sessionId"], "s");
                        return w.reply(200, b"{}").unwrap();
                    }
                    _ => {}
                }
                w.finish();
            }
            panic!("nobody told {id} that it is over");
        }
    });
    assert_eq!(ends(&id, text(), false), End::Pin);
    a.tell(Cmd::Send { to: id.clone(), load: Load::Files(vec![locked.clone()]), pin: Some("1 2".into()) });
    assert_eq!(a.over().0, End::Lost);
    server.join().unwrap();

    assert_eq!(ends(&id, text(), false), End::Lost, "gone");
    a.send(&id, text());
    assert_eq!(a.over().0, End::Lost);
}

#[test]
fn nothing_is_sent_to_another_certificate() {
    let group = group();
    let a = Side::new("Abe", group);
    let (real, thief) = (Key::new(), Key::new());
    let door = TcpListener::bind((HOME, 0)).unwrap();
    std::thread::sleep(APART);
    announce(group, &real.id(), "Real", door.local_addr().unwrap().port());
    a.sees("Real");
    a.send(&real.id(), Load::Text("secret".into()));
    let (mut wire, _) = Wire::serve(door.accept().unwrap().0, &thief.1).unwrap();
    assert!(wire.asked().is_none());
    assert_eq!(a.over().0, End::Lost);
    a.tell(Cmd::Look);
    a.tell(Cmd::Send { to: real.id(), load: Load::Text("secret".into()), pin: None });
    assert_eq!(a.over().0, End::Lost);
    door.set_nonblocking(true).unwrap();
    assert!(door.accept().is_err(), "it left the list");
}

#[test]
fn strangers_get_nowhere() {
    let group = group();
    let ear = std::thread::spawn(move || Stranger::new(group));
    std::thread::sleep(APART);
    let b = Side::new("Bea", group);
    let mut s = ear.join().unwrap();

    b.tell(Cmd::Trust(vec!["AB".repeat(32)]));
    s.claims = "AB".repeat(32);
    let answer = s.ask(s.wish(&[("a", 1)]));
    let offer = b.asked();
    assert_eq!((offer.proven, offer.from.id.as_str()), (false, s.claims.as_str()));
    b.tell(Cmd::Answer(offer.id, false));
    assert_eq!(answer.join().unwrap().0, 403);
    s.claims = s.key.id();

    let long = "l".repeat(5000);
    let tricks = ["..\\..\\up.txt", "C:\\Windows\\drive.txt", "CON", "/root.txt", "a/../../b.txt", "x:stream", long.as_str()];
    let g = s.agreed(&b, s.wish(&tricks.map(|t| (t, 1))));
    for i in 0..tricks.len() {
        assert_eq!(s.give(&g, &i.to_string(), b"1"), 200, "{i}");
    }
    let (end, paths, _) = b.over();
    assert_eq!((end, paths.len()), (End::Arrived, tricks.len()));
    assert_eq!(b.names(), ["Windows".into(), "_CON".into(), "a".into(), "l".repeat(180), "root.txt".into(), "up.txt".into(), "x_stream".into()] as [String; 7]);
    assert!(b.downloads().join("a/b.txt").is_file());
    assert_eq!(fs::read_dir(&b.dir).unwrap().count(), 2);

    let mut w = s.wish(&[("many", 3), ("few", 3), ("sum", 3), ("good", 3), ("cut", 3), ("top/late", 3)]);
    w.files[2].sha256 = Some("00".repeat(32));
    w.files[3].sha256 = Some("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD".into());
    let g = s.agreed(&b, w);
    assert!(g.files.len() == 6 && b.downloads().join("top").is_dir());
    assert_eq!(s.ask(s.wish(&[("a", 1)])).join().unwrap().0, 409);
    let wrong = Granted { files: g.files.keys().map(|k| (k.clone(), "0".repeat(32))).collect(), ..g.clone() };
    assert_eq!((s.give(&wrong, "0", b"abc"), s.give(&Granted { session_id: "x".into(), ..g.clone() }, "0", b"abc")), (403, 403));
    let chunked = |id: &str, body: &str| {
        let mut wire = s.wire().0;
        let head = format!("POST {} HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n{body}", Stranger::way(&g, id));
        wire.to.write_all(head.as_bytes()).unwrap();
        wire.answer(SOON).map_or(0, |a| a.0)
    };
    assert_eq!(chunked("0", "3\r\nabc\r\n1\r\nd\r\n0\r\n\r\n"), 500);
    assert_eq!(s.give(&g, "0", b"abc"), 403, "only once");
    assert_eq!(chunked("1", "2\r\nab\r\n0\r\n\r\n"), 500);
    assert_eq!(s.give(&g, "2", b"abc"), 422);
    assert_eq!(chunked("3", "1\r\na\r\n2\r\nbc\r\n0\r\n\r\n"), 200);
    {
        let mut wire = s.wire().0;
        wire.start(&Stranger::way(&g, "4"), BYTES, 3).unwrap();
        wire.to.write_all(b"ab").unwrap();
        wire.to.cut();
    }
    assert_eq!(s.give(&g, "5", b"abcd"), 500);
    let (end, paths, _) = b.over();
    assert_eq!((end, paths), (End::Lost, vec![b.downloads().join("good")]));
    assert!(!b.names().iter().any(|n| is_part(n) || ["many", "few", "sum", "cut", "top"].contains(&n.as_str())), "{:?}", b.names());

    let post = |path: &str, body: &[u8]| s.wire().0.post(&route(path, &[]), body, SOON).unwrap().0;
    assert_eq!([post("prepare-upload", b"{"), post("prepare-upload", b""), post("upload", b""), post("nothing", b""), post("register", b"[]")], [400, 400, 400, 404, 200]);
    assert_eq!(post("register", &vec![b' '; HELLO_MOST + 1]), 400);
    assert_eq!(s.ask(s.wish(&[(&"d/".repeat(99), 1)])).join().unwrap().0, 400);
    let answer = s.ask(s.wish(&[("big", u64::MAX / 2)]));
    let id = b.asked().id;
    b.tell(Cmd::Answer(id, true));
    assert_eq!(answer.join().unwrap().0, 500);
    assert_eq!(b.over().0, End::Lost);

    let (_, theirs) = s.wire();
    let theirs = Cert::read(&theirs).unwrap();
    let kept: Kept = store::load(&b.dir.join("share.json"));
    let (mut from, mut to) = tls::open_checked(TcpStream::connect(s.at).unwrap(), &kept.id, &Roots::only(&theirs).unwrap()).unwrap();
    let wish = Wish { files: vec![File { preview: Some("Hi".into()), file_type: TEXT.into(), ..s.wish(&[("a.txt", 2)]).files.remove(0) }], ..s.wish(&[]) }.json();
    to.write_all(&[format!("POST {} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", route("prepare-upload", &[]), wish.len()).as_bytes(), &wish].concat()).unwrap();
    let offer = b.asked();
    assert_eq!((offer.proven, offer.text.as_deref()), (false, Some("Hi")));
    b.tell(Cmd::Answer(offer.id, true));
    let mut said = String::new();
    from.read_to_string(&mut said).unwrap();
    assert!(said.starts_with("HTTP/1.1 204 "), "{said}");
    assert_eq!(b.over().2.as_deref(), Some("Hi"));

    let answer = s.ask(s.wish(&[("a", 1)]));
    let id = b.asked().id;
    b.tell(Cmd::Answer(id, false));
    assert_eq!(answer.join().unwrap().0, 403);
    assert_eq!(s.ask(s.wish(&[("a", 1)])).join().unwrap().0, 429, "asked too often");

    let idle: Vec<_> = (0..GUESTS_EACH).map(|_| TcpStream::connect(s.at).unwrap()).collect();
    std::thread::sleep(GRACE);
    let mut more = TcpStream::connect(s.at).unwrap();
    more.set_read_timeout(Some(SOON)).unwrap();
    assert!(more.read(&mut [0]).map_or(true, |n| n == 0), "too many at once");
    drop(idle);
}

#[test]
#[ignore = "takes 100 seconds"]
fn time_runs_out() {
    let group = group();
    let ear = std::thread::spawn(move || Stranger::new(group));
    std::thread::sleep(APART);
    let b = Side::new("Bill", group);
    let s = ear.join().unwrap();
    let mut wire = s.wire().0;
    let wish = s.wish(&[("a", 1)]);
    let json = wish.json();
    let from = Instant::now();
    let answer = std::thread::spawn(move || wire.post(&route("prepare-upload", &[]), &json, QUESTION * 2).unwrap().0);
    let id = b.asked().id;
    assert_eq!((answer.join().unwrap(), from.elapsed().as_secs()), (403, QUESTION.as_secs()));
    b.wait(|e| (*e == Event::Withdrawn(id)).then_some(()));

    announce(group, &s.key.id(), "Quiet", 1);
    b.sees("Quiet");
    b.tell(Cmd::Look);
    s.agreed(&b, wish);
    let from = Instant::now();
    let gone = || matches!(b.rx.recv_timeout(STALL * 2), Ok(Event::Devices(d)) if d.is_empty());
    while !gone() {}
    assert_eq!(b.over().0, End::Lost);
    assert!(from.elapsed() < STALL + GRACE * 4);
}

#[test]
#[ignore = "uses the real network: SMOOTH_SHARE_TO, SMOOTH_SHARE_FILE, SMOOTH_SHARE_TEXT, SMOOTH_SHARE_PIN, SMOOTH_SHARE_ACCEPT, SMOOTH_SHARE_SECONDS, SMOOTH_SHARE_AT"]
fn on_the_real_network() {
    let of = |key: &str| std::env::var(format!("SMOOTH_SHARE_{key}")).ok();
    let dir = folder("real");
    fs::create_dir_all(dir.join("downloads")).unwrap();
    let (tx, rx) = mpsc::channel();
    let places = Places { kept: dir.join("share.json"), downloads: dir.join("downloads") };
    println!("downloads: {}", places.downloads.display());
    let net = Net { at: of("AT").and_then(|a| a.parse().ok()).unwrap_or(Ipv4Addr::UNSPECIFIED), ..Net::default() };
    let service = start(net, places, "Smooth test".into(), vec![], Arc::new(move |e| drop(tx.send(e))));
    let mut load = of("FILE").map(|f| Load::Files(vec![f.into()])).or(of("TEXT").map(Load::Text));
    let until = Instant::now() + Duration::from_secs(of("SECONDS").and_then(|s| s.parse().ok()).unwrap_or(20));
    let mut look = Instant::now() + SOON / 4;
    while Instant::now() < until {
        if look <= Instant::now() {
            service.tell(Cmd::Look);
            look += SOON / 4;
        }
        let Ok(e) = rx.recv_timeout(GRACE) else { continue };
        println!("{e:?}");
        match e {
            Event::Devices(d) => {
                let to = of("TO").and_then(|n| d.into_iter().find(|d| d.name.eq_ignore_ascii_case(&n)));
                if let Some((to, load)) = to.and_then(|to| Some((to, load.take()?))) {
                    service.tell(Cmd::Send { to: to.id, load, pin: of("PIN") });
                }
            }
            Event::Asked(o) => service.tell(Cmd::Answer(o.id, of("ACCEPT").is_some())),
            _ => {}
        }
    }
    drop(service);
    while rx.recv_timeout(GRACE * 3).is_ok() {}
    forget_key(&dir.join("share.json"));
}
