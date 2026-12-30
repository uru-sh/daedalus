//! Agents 0.50 and 0.51, whose link is one talk on the line: a computer of theirs
//! at this home, and this computer at a home of theirs.
//!
//! **Goes** with the files called `before.rs` (core/src/net/SPEC.md, Agents 0.50 and
//! 0.51), and `Line::speaking` is no longer public then.

use daedalus_core::meeting::address::Address;
use daedalus_core::meeting::signed::Bytes32;
use serde_json::json;

use super::*;
use crate::ipc::rpc::{ApiError, ErrorCode, Request, Response};
use crate::line::{talk, Known};
use crate::link::tls::{server_config, Client, Recv, Tls};
use crate::link::wire::{self, name, Incoming};
use crate::net::Sock;

const V50: &[&[u8]] = &[b"line/1"];
const V51: &[&[u8]] = &[b"line/2", b"line/1"];
const SOON: Duration = Duration::from_secs(10);

fn line_of(id: &Identity, protocols: &'static [&'static [u8]]) -> Line {
    let setup = Setup {
        who: Who::Computer,
        address_key: *Identity::generate().seed(),
        port: Some(0),
        relays: vec![],
    };
    Line::speaking(id, setup, protocols).unwrap()
}

fn next(tls: &mut Tls) -> String {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        match tls.recv().unwrap() {
            Recv::Line(line) => return String::from_utf8(line.to_vec()).unwrap(),
            Recv::Idle => {}
            Recv::Closed => panic!("it hung up"),
        }
    }
    panic!("nothing was said");
}

/// They drop a link that is silent, whatever its line does.
fn beats(tls: &mut Tls) {
    while !next(tls).contains(wire::HB_LINE) {}
}

#[test]
fn a_computer_of_before_keeps_its_link_on_the_line() {
    for (protocols, says) in [(V50, None), (V51, Some("line_beats"))] {
        let world = World::new("computer-before");
        let id = one();
        let mut home = world.home();
        home.tell(&format!("known {}", id.public_key_hex()));
        // How the home is called, as a new one hears it.
        let (_, stop) = attempt(&world, &id, world.at().parse().unwrap(), true);
        let file = Files(world.dir.join("attempt").join(crate::line::FILE));
        until("told", 20, || Kept::load(&file).home.is_some());
        stop.stop();
        let note = Kept::load(&file).home.unwrap().address;
        let note = Address::open(&note, &world.home.public_key().to_bytes()).unwrap();

        let line = line_of(&id, protocols);
        let held = line.dial(&note, SOON).unwrap();
        let link = held.open(talk::LINK, SOON).unwrap();
        let client = Client::new(&id).unwrap();
        let mut tls = client
            .connect(Sock::Line(link), pin(&world.home), SOON)
            .unwrap();
        let hello = crate::node::link::hello_of(&Config::default(), &id, &facts());
        let mut hello = serde_json::to_value(hello).unwrap();
        // Of its words for what it offers, only the old.
        assert!(hello["capabilities"].is_array());
        for ours in ["line_talks", "offers"] {
            hello.as_object_mut().unwrap().remove(ours).unwrap();
        }
        if let Some(says) = says {
            hello[says] = json!(true);
        }
        tls.send(&wire::request(1, name::HELLO, &hello)).unwrap();
        let welcome = next(&mut tls);
        assert!(welcome.contains(r#""state":"approved""#), "{welcome}");
        beats(&mut tls);
        assert!(!held.ended());
        home.wait("linked", "1", 2);
    }
}

#[test]
fn a_home_of_before_keeps_the_link_on_its_line() {
    for protocols in [V50, V51] {
        let world = World::new("home-before");
        let id = one();
        let line = line_of(&world.home, protocols);
        let (up, came) = std::sync::mpsc::channel();
        let hear = move |held| drop(up.send(held));
        line.answer(Arc::new(|_| Some(Who::Computer)), hear)
            .unwrap();
        // What this computer kept of it.
        let dir = world.dir.join("attempt");
        std::fs::create_dir_all(&dir).unwrap();
        let file = Files(dir.join(crate::line::FILE));
        let mut kept = Kept::load(&file);
        kept.home = Some(Known {
            key: Bytes32(world.home.public_key().to_bytes()),
            signed_by: None,
            address: Address::sign(&world.home, 1, vec![line.way()]).unwrap(),
            relays: vec![],
            before: Default::default(),
        });
        kept.keep(&file).unwrap();
        let (node, stop) = attempt(&world, &id, NOWHERE.parse().unwrap(), true);

        let held: Held = came.recv_timeout(SOON).unwrap();
        let asked = held.talks().unwrap().recv().unwrap();
        assert_eq!(asked.about, talk::LINK.into());
        let config = server_config(&world.home).unwrap();
        let mut tls = Tls::server(Sock::Line(asked.yes().unwrap()), config, SOON).unwrap();
        let said = |tls: &mut Tls| match Incoming::parse(next(tls).as_bytes()) {
            Ok(Incoming::Request(Request { id, m, .. })) => Some((id, m)),
            _ => None,
        };
        let (hello, m) = said(&mut tls).unwrap();
        assert_eq!(m, name::HELLO);
        let welcome = json!({
            "proto": wire::PROTO, "node_id": id.node_id(), "state": "approved",
            "controller": wire::ControllerId::default(),
        });
        let answer = Response::ok(hello, &welcome);
        tls.send(&serde_json::to_string(&answer).unwrap()).unwrap();
        // To the rest it says what it says to every method it does not know.
        for _ in 0..2 {
            let Some((id, _)) = said(&mut tls) else {
                continue;
            };
            let no = ApiError::new(ErrorCode::UnknownMethod, "no");
            let answer: Response = Response::err(Some(id), no);
            tls.send(&serde_json::to_string(&answer).unwrap()).unwrap();
        }
        beats(&mut tls);
        assert!(node.link.linked() && !held.ended());
        assert_eq!(node.link.status().unwrap().way, Some(Way::Direct));
        stop.stop();
    }
}
