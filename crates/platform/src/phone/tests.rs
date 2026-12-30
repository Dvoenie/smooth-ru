use super::*;
use std::sync::mpsc;

const HOME: Ipv4Addr = Ipv4Addr::LOCALHOST;
const PHONE: &str = "phone00000000000000000000000000000";
const THIEF: &str = "thief00000000000000000000000000000";
const PORTS_HERE: RangeInclusive<u16> = 42000..=48000;

struct Gone(PathBuf, Vec<String>);
impl Drop for Gone {
    fn drop(&mut self) {
        let kept: Kept = store::load(&self.0.join("phone.json"));
        self.1.iter().chain([&kept.id]).for_each(|id| key::remove(id, &key::OURS));
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Fake {
    from: BufReader<Reader>,
    to: Writer,
    cert: Vec<u8>,
}
impl Fake {
    fn new(cert: &Cert, pc: &Identity) -> Fake {
        let hello = |to| String::from_utf8(introduce(PHONE, "Pixel", None, to).line(1)).unwrap().replace("\"desktop\"", "\"phone\"").into_bytes();
        let mut sock = TcpStream::connect((HOME, pc.port.unwrap())).unwrap();
        sock.write_all(&hello(Some(pc))).unwrap();
        let (from, mut to, peer) = tls::open(sock, Role::Server, cert).unwrap();
        to.write_all(&hello(None)).unwrap();
        let mut from = BufReader::new(from);
        assert!(pc.same(&Identity::parse(&line(&mut from, IDENTITY_MOST).unwrap()).unwrap()));
        Fake { from, to, cert: peer }
    }
    fn say(&mut self, json: &str) {
        self.to.write_all(format!("{json}\n").as_bytes()).unwrap();
    }
    fn hear(&mut self) -> (String, Packet) {
        let l = line(&mut self.from, LINE_MOST).unwrap();
        (String::from_utf8(l.clone()).unwrap(), Packet::parse(&l).unwrap())
    }
    fn give(&mut self, cert: &Cert, name: &str, data: &[u8]) {
        let door = listen(HOME, &PORTS_HERE).unwrap();
        let p = file(name, data.len() as u64, door.local_addr().unwrap().port());
        self.to.write_all(&p.line(1)).unwrap();
        let (_from, mut to, peer) = tls::open(accept(&door).unwrap().0, Role::Server, cert).unwrap();
        assert_eq!(peer, self.cert);
        to.write_all(data).unwrap();
        to.finish();
    }
}

fn wait<T>(rx: &mpsc::Receiver<Event>, f: impl Fn(&Event) -> Option<T>) -> T {
    let until = Instant::now() + PATIENCE;
    loop {
        let e = rx.recv_timeout(until.saturating_duration_since(Instant::now())).expect("no such event");
        if let Some(t) = f(&e) {
            return t;
        }
        assert!(!matches!(e, Event::Failed | Event::Heard(..)), "{e:?}");
    }
}

#[test]
fn a_phone_pairs_and_only_with_its_own_certificate() {
    let dir = std::env::temp_dir().join(format!("smooth-phone-{}", std::process::id()));
    let _gone = Gone(dir.clone(), vec![PHONE.into(), THIEF.into()]);
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let ear = UdpSocket::bind((HOME, 0)).unwrap();
    ear.set_read_timeout(Some(PATIENCE)).unwrap();
    let net = Net { at: HOME, udp: 0, tcp: PORTS_HERE, files: PORTS_HERE, everyone: ear.local_addr().unwrap() };
    let (tx, rx) = mpsc::channel();
    let places = Places { kept: dir.join("phone.json"), icons: dir.join("icons"), downloads: downloads.clone() };
    let pc = start(net, places, Arc::new(move |e| drop(tx.send(e))));

    pc.tell(Cmd::Look(true));
    let mut b = vec![0; DATAGRAM_MOST];
    let n = ear.recv(&mut b).unwrap();
    let who = Identity::parse(&b[..n]).unwrap();
    let cert = key::make(PHONE, &key::PHONES).unwrap();
    let mut phone = Fake::new(&cert, &who);
    wait(&rx, |e| matches!(e, Event::Phones(p) if p.len() == 1 && p[0].here && !p[0].paired).then_some(()));

    phone.say(r#"{"id":1,"type":"kdeconnect.notification","body":{"id":"a","title":"Too early"}}"#);
    assert!(phone.hear().0.contains(r#""pair":false"#));

    let now = util::now();
    phone.say(&format!(r#"{{"id":1,"type":"kdeconnect.pair","body":{{"pair":true,"timestamp":{now}}}}}"#));
    let key = wait(&rx, |e| match e {
        Event::Phones(p) if p[0].wanted => p[0].key.clone(),
        _ => None,
    });
    let both = seal(&cert.public().unwrap(), &Cert::read(&phone.cert).unwrap().public().unwrap(), now);
    assert_eq!(key, util::sha256(&both)[..8].to_uppercase());
    pc.tell(Cmd::Accept(PHONE.into()));
    assert!(phone.hear().0.contains(r#""pair":true"#));
    assert!(phone.hear().0.contains(r#""request":true"#));

    phone.say("not a packet");
    phone.say(r#"{"id":1,"type":"kdeconnect.notification","body":{"id":"a","title":"Hi"}}"#);
    wait(&rx, |e| matches!(e, Event::Heard(id, Heard::Note(n), None) if id == PHONE && n.title == "Hi").then_some(()));

    let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    for name in ["a.txt", "a (1).txt"] {
        phone.give(&cert, "../a.txt", &data);
        let path = wait(&rx, |e| if let Event::Received(p) = e { Some(p.clone()) } else { None });
        assert_eq!(path, downloads.join(name));
        assert_eq!(std::fs::read(path).unwrap(), data);
    }

    pc.tell(Cmd::Send(PHONE.into(), downloads.join("a.txt")));
    let p = phone.hear().1.payload.unwrap();
    let sock = TcpStream::connect((HOME, p.port)).unwrap();
    let (mut from, to, peer) = tls::open(sock, Role::Client, &cert).unwrap();
    let mut got = vec![];
    from.read_to_end(&mut got).unwrap();
    to.cut();
    assert!(peer == phone.cert && got == data);
    wait(&rx, |e| matches!(e, Event::Sent(_, true)).then_some(()));

    std::thread::sleep(APART);
    let thief = key::make(THIEF, &key::PHONES).unwrap();
    let _other = Fake::new(&thief, &who);
    wait(&rx, |e| matches!(e, Event::Changed(_)).then_some(()));
    pc.tell(Cmd::Say(PHONE.into(), ring()));
    assert!(phone.hear().0.contains("findmyphone"));

    drop(pc);
    assert!(line(&mut phone.from, LINE_MOST).is_none());
    while rx.recv_timeout(PATIENCE).is_ok() {}
    assert!(TcpStream::connect_timeout(&(HOME, who.port.unwrap()).into(), APART * 3).is_err());
}
