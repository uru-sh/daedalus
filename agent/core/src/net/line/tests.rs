//! Two ends on this computer, and somebody between them.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use iroh::endpoint::{presets, RecvStream, SendStream};

use super::*;
use crate::meeting::signed::{self, Bytes32};

const WAIT: Duration = Duration::from_secs(10);

struct Side {
    id: Identity,
    line: Line,
    up: Option<Receiver<Held>>,
}

fn setup() -> Setup {
    Setup {
        address_key: *Identity::generate().seed(),
        port: Some(0),
        relays: vec![],
        roots: vec![],
    }
}

fn side(protocols: &'static [&'static [u8]]) -> Side {
    let id = Identity::generate();
    let line = Line::speaking(&id, setup(), protocols).unwrap();
    Side { id, line, up: None }
}

impl Side {
    fn answering(mut self) -> Self {
        let (tx, rx) = channel();
        let speaks: Speaks = Arc::new(|_| true);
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
    fn call(&self, to: &Side) -> Result<Held> {
        self.line.dial(&to.note(vec![to.way()]), WAIT)
    }
    fn heard(&self) -> Option<Held> {
        self.up.as_ref()?.recv_timeout(Duration::from_secs(2)).ok()
    }
}

const NEW: &[&[u8]] = PROTOCOLS;
const OLD: &[&[u8]] = &[before::LINE_1];
/// One of next year.
const NEXT: &[&[u8]] = &[b"line/3", b"line/2"];
const FAR: &[&[u8]] = &[b"line/9"];

#[test]
fn two_computers_speak_the_best_that_both_know() {
    for (calls, answers, speak) in [
        (NEW, NEW, "line/2"),
        (NEW, OLD, "line/1"),
        (OLD, NEW, "line/1"),
        (NEXT, NEW, "line/2"),
        (NEW, NEXT, "line/2"),
        (NEXT, NEXT, "line/3"),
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

fn talk_of(held: &Held, about: impl Into<About>) -> Result<Stream, NoTalk> {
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

/// The same talks where one end is of 0.50. That its bytes are what 0.50 says
/// the lab shows, with that agent's own code.
#[test]
fn a_talk_with_an_end_of_0_50_has_its_answers_too() {
    use std::io::{Read, Write};
    let (a, b) = (side(OLD), side(NEW).answering());
    let held = a.call(&b).unwrap();
    let theirs = b.heard().unwrap();
    let talks = theirs.talks().unwrap();
    let answers = std::thread::spawn(move || {
        while let Ok(mut asked) = talks.recv() {
            let what = asked.about.clone();
            match (what.talk.as_str(), what.to.as_deref(), what.at) {
                ("visit", Some("photos"), Some(_)) => {
                    asked.wait().unwrap();
                    asked.yes().unwrap().write_all(b"hello").unwrap();
                }
                ("visit", _, _) => asked.no(No::NotHere, "not said to it"),
                ("run" | "link", ..) => asked.yes().unwrap().write_all(b"hello").unwrap(),
                _ => asked.no(No::Unknown, ""),
            }
        }
    });
    let mut visit = About::from("visit");
    visit.to = Some("photos".into());
    visit.at = Some("3f".into());
    for about in [visit.clone(), "run".into(), "link".into()] {
        let mut said = String::new();
        talk_of(&held, about)
            .unwrap()
            .read_to_string(&mut said)
            .unwrap();
        assert_eq!(said, "hello");
    }
    visit.at = None;
    visit.to = Some("notes".into());
    assert_eq!(talk_of(&held, visit).err().unwrap().no, Some(No::NotHere));
    assert!(!held.ended());
    held.end();
    answers.join().unwrap();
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
/// speak the old protocol. That is all they get: each proof is for one
/// connection, and theirs are two.
#[test]
fn nobody_between_the_two_can_choose_for_them() {
    let (caller, home) = (side(NEW), side(NEW).answering());
    let home_key = SecretKey::from_bytes(&home.line.0.setup.address_key);
    let there = home.way();
    let runtime = runtime().unwrap();
    let (as_home, as_caller) = runtime.block_on(async {
        let new = SecretKey::from_bytes(&Identity::generate().seed());
        (raw(home_key.clone(), OLD).await, raw(new, OLD).await)
    });
    let at = as_home.bound_sockets()[0];
    let met = runtime.spawn(async move {
        let caller = as_home.accept().await.unwrap().await.unwrap();
        let to = EndpointAddr::new(home_key.public());
        let to = to.with_ip_addr(there.direct[0].parse().unwrap());
        let home = as_caller.connect(to, before::LINE_1).await.unwrap();
        // Both do speak it by now.
        assert_eq!(caller.alpn(), before::LINE_1);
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

/// A caller that proves itself on a `line/2` connection.
fn proves(home: &Side, name: &'static [u8], label: &'static [u8]) -> bool {
    let id = Identity::generate();
    let way = home.way();
    runtime().unwrap().block_on(async {
        let end = raw(SecretKey::from_bytes(&Identity::generate().seed()), &[]).await;
        let to = EndpointAddr::new(way.address.parse().unwrap());
        let to = to.with_ip_addr(way.direct[0].parse().unwrap());
        let on = end.connect(to, b"line/2").await.unwrap();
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
    assert!(proves(&home, b"line/2", b"line/2"));
    assert!(!proves(&home, b"line/1", b"line/2"));
    assert!(!proves(&home, b"line/2", b"line/1"));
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
