//! Two ends on this computer, and somebody between them.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use iroh::endpoint::{presets, RecvStream, SendStream};

use super::*;
use crate::meeting::signed::{self, Bytes32};

const WAIT: Duration = Duration::from_secs(10);

pub(crate) struct Side {
    id: Identity,
    line: Line,
    up: Option<Receiver<Held>>,
}

fn setup() -> Setup {
    Setup {
        who: Who::Computer,
        address_key: *Identity::generate().seed(),
        port: Some(0),
        relays: vec![],
    }
}

pub(crate) fn side(protocols: &'static [&'static [u8]]) -> Side {
    let id = Identity::generate();
    let line = Line::speaking(&id, setup(), protocols).unwrap();
    Side { id, line, up: None }
}

impl Side {
    pub(crate) fn answering(mut self) -> Self {
        let (tx, rx) = channel();
        let speaks: Speaks = Arc::new(|_| Some(Who::Computer));
        let hear = move |held| drop(tx.send(held));
        self.line.answer(speaks, hear).unwrap();
        self.up = Some(rx);
        self
    }
    fn key(&self) -> [u8; 32] {
        self.id.public_key().to_bytes()
    }
    /// Its way, on this computer alone.
    fn way(&self) -> Way {
        let mut way = self.line.way();
        let port = way.direct[0].rsplit_once(':').unwrap().1.to_string();
        way.direct = vec![format!("127.0.0.1:{port}")];
        way
    }
    fn note(&self, ways: Vec<Way>) -> Address {
        let text = Address::sign(&self.id, 1, ways).unwrap();
        Address::open(&text, &self.key()).unwrap()
    }
    pub(crate) fn call(&self, to: &Side) -> Result<Held> {
        self.line.dial(&to.note(vec![to.way()]), WAIT)
    }
    pub(crate) fn heard(&self) -> Option<Held> {
        self.up.as_ref()?.recv_timeout(Duration::from_secs(2)).ok()
    }
}

pub(crate) const NEW: &[&[u8]] = PROTOCOLS;
/// One of next year, which still knows the one of now.
const NEXT: &[&[u8]] = &[b"line/4", b"line/3"];
const NOW: &[u8] = b"line/3";
/// Agent 0.51, and 0.50.
const V51: &[&[u8]] = &[b"line/2", b"line/1"];
const V50: &[&[u8]] = &[b"line/1"];
const FAR: &[&[u8]] = &[b"line/9"];

#[test]
fn two_computers_speak_the_best_that_both_know() {
    for (calls, answers, speak) in [
        (NEW, NEW, "line/3"),
        (NEXT, NEW, "line/3"),
        (NEW, NEXT, "line/3"),
        (NEXT, NEXT, "line/4"),
        (NEW, V51, "line/2"),
        (V51, NEW, "line/2"),
        (V50, NEW, "line/1"),
    ] {
        let (a, b) = (side(calls), side(answers).answering());
        let held = a.call(&b).unwrap();
        assert_eq!(held.peer, b.key());
        assert_eq!(held.protocol(), speak);
        assert_eq!(b.heard().unwrap().protocol(), speak);
    }
    let (a, b) = (side(NEW), side(FAR).answering());
    let e = format!("{:#}", a.call(&b).err().unwrap());
    assert!(e.contains("needs an update"), "{e}");
    assert!(b.heard().is_none());
}

#[test]
fn a_way_nobody_knows_is_no_hindrance_and_alone_is_none() {
    let (a, b) = (side(NEW), side(NEW).answering());
    let pigeon = Way {
        kind: "pigeon/1".into(),
        address: "the loft".into(),
        relays: vec![],
        direct: vec![],
    };
    let both = b.note(vec![pigeon.clone(), b.way()]);
    assert_eq!(a.line.dial(&both, WAIT).unwrap().peer, b.key());
    let e = a.line.dial(&b.note(vec![pigeon]), WAIT).err().unwrap();
    assert!(e.to_string().contains("needs an update"), "{e}");
    // Of a way it knows, what it cannot read is skipped.
    let mut odd = b.way();
    odd.relays = vec!["no address".into(), "https://not.ours.example".into()];
    odd.direct.insert(0, "[somewhere]:1".into());
    assert_eq!(a.line.dial(&b.note(vec![odd]), WAIT).unwrap().peer, b.key());
}

pub(super) fn talk_of(held: &Held, about: impl Into<About>) -> Result<Stream, NoTalk> {
    held.open(about, Duration::from_millis(1500))
}

#[test]
fn every_talk_gets_an_answer() {
    use std::io::{Read, Write};
    let (a, b) = (side(NEW), side(NEW).answering());
    let held = a.call(&b).unwrap();
    let theirs = b.heard().unwrap();
    let talks = theirs.talks().unwrap();
    let answers = std::thread::spawn(move || {
        while let Ok(mut asked) = talks.recv() {
            match asked.about.talk.as_str() {
                "echo" => {
                    let to = asked.about.to.clone().unwrap();
                    asked.wait().unwrap();
                    asked.yes().unwrap().write_all(to.as_bytes()).unwrap();
                }
                "full" => asked.no(No::Busy, "come back"),
                "asks" => {
                    asked.wait().unwrap();
                    std::thread::sleep(Duration::from_secs(2));
                }
                "drops" => drop(asked),
                "waits" => while asked.wait().is_ok() {},
                "sleeps" => std::thread::sleep(Duration::from_secs(2)),
                _ => asked.no(No::Unknown, ""),
            }
        }
    });
    let mut about = About::from("echo");
    about.to = Some("photos".into());
    let mut said = String::new();
    talk_of(&held, about)
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert_eq!(said, "photos");
    let no = |talk: &str| talk_of(&held, talk).err().unwrap();
    assert_eq!(no("full"), NoTalk::said(No::Busy, "come back"));
    assert_eq!(no("visit/2").no, Some(No::Unknown));
    assert_eq!(no("waits").no, Some(No::Other));
    assert_eq!(no("drops").no, None);
    assert_eq!(no("asks").no, Some(No::Asleep));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(no("sleeps").no, None);
    // Not one this side would even say.
    assert_eq!(no("Echo").no, None);

    // Bytes that are no `About` are answered too, and a beat is not.
    let raw = |bytes: &[u8]| {
        runtime().unwrap().block_on(async {
            let (mut tx, mut rx) = held.connection.open_bi().await.unwrap();
            tx.write_all(bytes).await.unwrap();
            rx.read_to_end(1024).await.unwrap()
        })
    };
    for bytes in [
        &b"\xff\xff"[..],
        b"\x00\x02{}",
        b"\x00\x03\xff\xff\xff",
        b"\x00\x05visit",
    ] {
        assert_eq!(raw(bytes), b"\x00\x10{\"no\":\"unknown\"}", "{bytes:?}");
    }
    assert_eq!(raw(&[0, 0]), b"");
    assert!(!held.ended());
    held.end();
    answers.join().unwrap();
}

/// In the last second it has to hear that it was removed: nothing it asks
/// comes through, and nothing is asked of it.
#[test]
fn a_removed_computer_has_no_talk_in_its_last_second() {
    let (removed, home) = (side(NEW), side(NEW));
    let speaks = Arc::new(AtomicBool::new(true));
    let (tx, up) = channel();
    let may = speaks.clone();
    let answer = Arc::new(move |_: &[u8; 32]| may.load(Ordering::Relaxed).then_some(Who::Computer));
    home.line
        .answer(answer, move |held| drop(tx.send(held)))
        .unwrap();
    let there = removed.call(&home).unwrap();
    let here = up.recv_timeout(WAIT).unwrap();
    let (asks, asked) = (here.talks().unwrap(), there.talks().unwrap());
    let yes = std::thread::spawn(move || {
        while let Ok(asked) = asked.recv() {
            let _ = asked.yes();
        }
    });
    drop(talk_of(&here, "run").unwrap());
    speaks.store(false, Ordering::Relaxed);
    let began = std::time::Instant::now();
    while !here.ended() {
        assert!(began.elapsed() < WAIT, "it still speaks");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(talk_of(&here, "run").err().unwrap().no, None);
    assert_eq!(talk_of(&there, "link").err().unwrap().no, None);
    assert!(asks.recv_timeout(Duration::from_millis(100)).is_err());
    yes.join().unwrap();
}

/// A note cannot send a computer to a relay its home did not name.
#[test]
fn only_the_homes_own_relays_are_called() {
    let (a, b) = (side(NEW), side(NEW));
    let mut way = b.way();
    way.direct.clear();
    way.relays = vec!["https://somebody.example".into()];
    let e = a.line.dial(&b.note(vec![way]), WAIT).err().unwrap();
    assert_eq!(e.to_string(), "no address to call");
}

/// An entry of another shape costs itself alone.
#[test]
fn a_list_of_relays_is_read_one_by_one() {
    #[derive(Deserialize)]
    struct Told {
        #[serde(deserialize_with = "relays")]
        relays: Vec<Relay>,
    }
    let told = serde_json::json!({"relays": [
        {"url": "https://a", "pass": {"kind": "token/1"}},
        {"kind": "relay/2", "at": "x"}, "https://b", 7, null,
        {"url": "https://c", "pass": "p", "token": "t"},
        {"url": "https://d"},
    ]});
    let told: Told = serde_json::from_value(told).unwrap();
    let relay = |url: &str, pass: Option<&str>| Relay {
        url: url.into(),
        pass: pass.map(Into::into),
    };
    assert_eq!(
        told.relays,
        [relay("https://c", Some("p")), relay("https://d", None)]
    );
}

async fn frame(rx: &mut RecvStream) -> Option<Vec<u8>> {
    let mut length = [0; 2];
    rx.read_exact(&mut length).await.ok()?;
    let mut all = length.to_vec();
    all.resize(2 + usize::from(u16::from_be_bytes(length)), 0);
    rx.read_exact(&mut all[2..]).await.ok()?;
    Some(all)
}

async fn pass_on(from: &mut RecvStream, to: &mut SendStream) -> bool {
    match frame(from).await {
        Some(all) => to.write_all(&all).await.is_ok(),
        None => false,
    }
}

async fn raw(key: SecretKey, protocols: &[&[u8]]) -> Endpoint {
    Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .alpns(protocols.iter().map(|p| p.to_vec()).collect())
        .relay_mode(iroh::RelayMode::Disabled)
        .bind_addr(("127.0.0.1", 0))
        .unwrap()
        .bind()
        .await
        .unwrap()
}

/// Somebody between the two who even has the home's transport key makes both
/// speak the older of the two protocols they know. That is all they get: each proof is for one
/// connection, and theirs are two.
#[test]
fn nobody_between_the_two_can_choose_for_them() {
    let (caller, home) = (side(NEXT), side(NEXT).answering());
    let home_key = SecretKey::from_bytes(&home.line.0.setup.address_key);
    let there = home.way();
    let runtime = runtime().unwrap();
    let (as_home, as_caller) = runtime.block_on(async {
        let new = SecretKey::from_bytes(&Identity::generate().seed());
        (raw(home_key.clone(), &[NOW]).await, raw(new, &[NOW]).await)
    });
    let at = as_home.bound_sockets()[0];
    let met = runtime.spawn(async move {
        let caller = as_home.accept().await.unwrap().await.unwrap();
        let to = EndpointAddr::new(home_key.public());
        let to = to.with_ip_addr(there.direct[0].parse().unwrap());
        let home = as_caller.connect(to, NOW).await.unwrap();
        // Both do speak it by now.
        assert_eq!((caller.alpn(), home.alpn()), (NOW, NOW));
        let (mut to_caller, mut from_caller) = caller.accept_bi().await.unwrap();
        let (mut to_home, mut from_home) = home.open_bi().await.unwrap();
        assert!(pass_on(&mut from_caller, &mut to_home).await);
        // The home hangs up without a word.
        assert!(!pass_on(&mut from_home, &mut to_caller).await);
    });
    let mut way = home.way();
    way.direct = vec![at.to_string()];
    let called = caller
        .line
        .dial(&home.note(vec![way]), Duration::from_secs(6));
    assert!(called.is_err());
    runtime.block_on(met).unwrap();
    assert!(home.heard().is_none());
}

/// A caller that proves itself on a `line/3` connection.
fn proves(home: &Side, name: &'static [u8], label: &'static [u8]) -> bool {
    let id = Identity::generate();
    let way = home.way();
    runtime().unwrap().block_on(async {
        let end = raw(SecretKey::from_bytes(&Identity::generate().seed()), &[]).await;
        let to = EndpointAddr::new(way.address.parse().unwrap());
        let to = to.with_ip_addr(way.direct[0].parse().unwrap());
        let on = end.connect(to, NOW).await.unwrap();
        let mut value = [0; 32];
        on.export_keying_material(&mut value, label, b"")
            .ok()
            .unwrap();
        let mut bound = vec![];
        crate::meeting::join(&mut bound, &[door::DIALS, &value]);
        let proof = serde_json::json!({"key": Bytes32(id.public_key().to_bytes())});
        let text = signed::sign(&id, name, &bound, &proof).unwrap();
        let (mut tx, mut rx) = on.open_bi().await.unwrap();
        tx.write_all(&(text.len() as u16).to_be_bytes())
            .await
            .unwrap();
        tx.write_all(text.as_bytes()).await.unwrap();
        frame(&mut rx).await.is_some()
    })
}

#[test]
fn a_proof_is_for_the_protocol_that_is_spoken() {
    let home = side(NEW).answering();
    assert!(proves(&home, NOW, NOW));
    assert!(!proves(&home, b"line/1", NOW));
    assert!(!proves(&home, NOW, b"line/1"));
    assert!(!proves(&home, b"line/2", b"line/2"));
    assert!(!proves(&home, b"line/1", b"line/1"));
}

#[test]
fn a_relay_that_cannot_be_read_is_skipped_and_a_gone_one_goes() {
    let relay = |url: &str, pass: &str| Relay {
        url: url.into(),
        pass: Some(pass.into()),
    };
    let all = [
        relay("no address", "1"),
        relay("https://one.example", "1"),
        relay("https://one.example/", "2"),
        relay("https://two.example", "1"),
    ];
    let read = Relay::readable(&all);
    assert_eq!(
        read,
        [
            relay("https://one.example/", "1"),
            relay("https://two.example/", "1")
        ]
    );
    let many: Vec<_> = (0..9)
        .map(|n| relay(&format!("https://{n}.example"), ""))
        .collect();
    assert_eq!(Relay::readable(&many).len(), address::RELAYS);

    let line = side(NEW).line;
    let relays = || line.way().relays;
    line.set_relays(&all).unwrap();
    assert_eq!(relays(), ["https://one.example/", "https://two.example/"]);
    assert!(!line.old_pass());
    line.set_relays(&all[3..]).unwrap();
    assert_eq!(relays(), ["https://two.example/"]);
    assert!(!line.old_pass());
    line.set_relays(&[relay("https://two.example", "2")])
        .unwrap();
    assert!(line.old_pass());
}

fn phone(protocols: &'static [&'static [u8]]) -> Side {
    let id = Identity::generate();
    let setup = Setup {
        who: Who::Phone,
        ..setup()
    };
    let line = match protocols {
        [] => Line::start(&id, setup),
        some => Line::speaking(&id, setup, some),
    };
    Side {
        id,
        line: line.unwrap(),
        up: None,
    }
}

/// `who` says what the caller is, as long as the test wants.
fn home_that_says(who: &Arc<Mutex<Option<Who>>>) -> Side {
    let (tx, rx) = channel();
    let mut home = side(NEW);
    let says = who.clone();
    let speaks: Speaks = Arc::new(move |_| *says.lock_ok());
    let hear = move |held| drop(tx.send(held));
    home.line.answer(speaks, hear).unwrap();
    home.up = Some(rx);
    home
}

#[test]
fn a_phone_speaks_the_newest_alone() {
    for before in [V50, V51] {
        let before = side(before).answering();
        let e = phone(&[]).call(&before).err().unwrap();
        assert!(before.heard().is_none(), "{e:#}");
    }
    let now = side(NEW).answering();
    assert_eq!(phone(&[]).call(&now).unwrap().protocol(), "line/3");
}

/// A key that is a phone's no longer, or a computer's from now on, has none of
/// the rights its line came with.
#[test]
fn a_line_ends_when_its_caller_is_something_else() {
    for then in [None, Some(Who::Computer)] {
        let who = Arc::new(Mutex::new(Some(Who::Phone)));
        let home = home_that_says(&who);
        let phone = phone(&[]);
        let there = phone.call(&home).unwrap();
        let here = home.heard().unwrap();
        assert_eq!(here.who, Who::Phone);
        std::thread::sleep(Duration::from_millis(1200));
        assert!(!here.ended());
        *who.lock_ok() = then;
        let began = std::time::Instant::now();
        while !there.ended() {
            assert!(began.elapsed() < Duration::from_secs(5), "{then:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(there.why(), Some(Why::Refused));
    }
}

/// What a line says while nobody uses it, in packets of both sides: a phone's
/// battery pays for each. A computer's shows that the count sees them.
#[test]
fn a_quiet_line_leaves_a_phone_alone() {
    let packets = |who: Who| {
        let home = home_that_says(&Arc::new(Mutex::new(Some(who))));
        let caller = match who {
            Who::Phone => phone(&[]),
            Who::Computer => side(NEW),
        };
        let held = caller.call(&home).unwrap();
        let _here = home.heard().unwrap();
        // Until both know every way there is.
        std::thread::sleep(Duration::from_secs(6));
        let count = || {
            let all = held.connection.stats();
            all.udp_tx.datagrams + all.udp_rx.datagrams
        };
        let before = count();
        std::thread::sleep(Duration::from_secs(12));
        count() - before
    };
    let (phone, computer): (u64, u64) = std::thread::scope(|s| {
        let both = [Who::Phone, Who::Computer].map(|who| s.spawn(move || packets(who)));
        both.map(|one| one.join().unwrap()).into()
    });
    println!("in 12 s: a phone {phone}, a computer {computer}");
    assert!(phone * 2 <= computer, "{phone}, {computer}");
    // It alone says something, and as seldom as holds the path.
    let [phone, computer] = [Who::Phone, Who::Computer].map(|who| end::quiet(who).0);
    assert!(computer < phone && phone < end::ANSWERING.0);
}
