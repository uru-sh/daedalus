//! A home for the phone's cases. It knows this one phone and has one app. The agent's
//! own needs a store and an owner, and is tried with the same phone in
//! agent/src/controller/link/tests/phone.rs and in nix/tests/first-minutes/.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use daedalus_core::identity::Identity;
use daedalus_core::link::conn::Conn;
use daedalus_core::link::stream::Stream;
use daedalus_core::link::talks::{Links, LINK};
use daedalus_core::link::tls::{server_config, Recv, Tls};
use daedalus_core::link::wire;
use daedalus_core::meeting::address::Address;
use daedalus_core::net::home::{Ask, Before, Memory, Mine, Told};
use daedalus_core::net::line::{Held, Line, No, Relay, Who, KIND};
use serde_json::{json, Value};

use crate::peer::{at_relay, in_the_clear, key, pass, relays, PORT, WORD};

struct Home {
    id: Identity,
    phone: [u8; 32],
    line: Line,
    store: Memory,
    mine: Mutex<Option<Mine>>,
    held: Mutex<Option<Held>>,
}

/// It answers at its address and on its line.
pub fn home(dir: &Path) -> Result<()> {
    let id = key(dir, "home")?;
    let phone = key(dir, "node")?.public_key().to_bytes();
    in_the_clear();
    let line = at_relay(dir, &id, "home.address")?;
    let tls = server_config(&id)?;
    let home = Arc::new(Home {
        id,
        phone,
        line,
        store: Memory::new(""),
        mine: Mutex::default(),
        held: Mutex::default(),
    });
    let speaks = move |key: &[u8; 32]| (*key == phone).then_some(Who::Phone);
    let this = home.clone();
    home.line.answer(Arc::new(speaks), move |held| {
        let this = this.clone();
        spawn(move || this.answers(held));
    })?;
    home.line.online(Duration::from_secs(20));
    // The address its router gives it.
    sleep(Duration::from_millis(1500));

    let listener = TcpListener::bind(("0.0.0.0", PORT))?;
    std::fs::write(dir.join("home.ready"), "")?;
    for socket in listener.incoming() {
        let (tls, this) = (tls.clone(), home.clone());
        spawn(move || {
            let tls = Tls::server(socket?, tls, Duration::from_secs(5))?;
            ensure!(tls.peer_key() == Some(this.phone), "a stranger");
            this.address(tls)
        });
    }
    Ok(())
}

impl Home {
    fn answers(self: Arc<Self>, held: Held) {
        // The newest is its line. Beside one that is dead iroh has no way for it.
        if let Some(old) = self.held.lock().unwrap().replace(held.clone()) {
            old.end();
        }
        let Ok(talks) = held.talks() else { return };
        let links = Links::default();
        while let Ok(asked) = talks.recv() {
            let this = self.clone();
            match asked.about.talk.as_str() {
                LINK => {
                    if let Some(new) = links.take(asked, true) {
                        spawn(move || this.link(Box::new(new).into(), None));
                    }
                }
                wire::name::VISIT => {
                    spawn(move || page(asked.yes()?));
                }
                _ => asked.no(No::NotAllowed, ""),
            }
        }
    }

    /// A link, or a visit to the app: the first message says which.
    fn address(&self, mut tls: Tls) -> Result<()> {
        let first = Instant::now();
        let line = loop {
            match tls.recv()? {
                Recv::Line(line) => break line,
                Recv::Idle => ensure!(first.elapsed() < Duration::from_secs(5), "it says nothing"),
                Recv::Closed => return Ok(()),
            }
        };
        let asked: Value = serde_json::from_slice(&line)?;
        if asked["m"] == wire::name::VISIT {
            tls.send(&json!({"id": asked["id"], "ok": {}}).to_string())?;
            return page(Stream::new(tls)?);
        }
        self.link(tls.into(), Some(asked))
    }

    fn link(&self, mut conn: Conn, mut first: Option<Value>) -> Result<()> {
        loop {
            let asked = match first.take() {
                Some(asked) => asked,
                None => match conn.recv()? {
                    Recv::Line(line) => serde_json::from_slice(&line)?,
                    Recv::Idle => continue,
                    Recv::Closed => return Ok(()),
                },
            };
            let answer = match asked["m"].as_str() {
                Some(wire::name::HELLO) => json!({
                    "proto": wire::PROTO, "node_id": asked["p"]["node_id"], "state": "approved",
                    "controller": {"version": "0.0.0", "hostname": "home", "fingerprint": ""},
                    "phone_line": true,
                }),
                Some(wire::name::LINE) => json!(self.tell(&asked["p"])?),
                Some(_) => return Ok(()),
                // What the phone says of itself.
                None => continue,
            };
            conn.send(&json!({"id": asked["id"], "ok": answer}).to_string())?;
        }
    }

    /// As agent/src/controller/line.rs, `tell`.
    fn tell(&self, asked: &Value) -> Result<Told> {
        let ask: Ask = serde_json::from_value(asked.clone())?;
        let theirs = ask.address.map(|note| Address::open(&note, &self.phone));
        let theirs = theirs.transpose()?;
        let theirs = theirs.as_ref().and_then(|note| note.way(KIND));
        let relay = |name: &&str| {
            let pass = theirs.map(|way| pass(&self.id, name, &way.address));
            anyhow::Ok(Relay {
                url: format!("https://{name}"),
                pass: pass.transpose()?,
            })
        };
        let relays = relays().iter().map(relay).collect::<Result<Vec<_>>>()?;
        let mut mine = self.mine.lock().unwrap();
        Mine::newest(&mut mine, &self.id, &self.store, self.line.way())?;
        let mine = mine.as_ref().context("no note")?;
        Ok(Told {
            address: Some(mine.address.clone()),
            before: Before::new(mine.before.clone(), &relays),
            relays,
        })
    }
}

/// The app.
fn page(mut visitor: impl Read + Write) -> Result<()> {
    let mut asked = vec![];
    while !asked.ends_with(b"\r\n\r\n") {
        let mut one = [0; 512];
        let n = visitor.read(&mut one)?;
        ensure!(n > 0 && asked.len() < 4096, "half a request");
        asked.extend_from_slice(&one[..n]);
    }
    let length = WORD.len();
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    visitor.write_all((head + WORD).as_bytes())?;
    // Its end, or the page would be cut.
    let _ = visitor.read(&mut [0; 16]);
    Ok(())
}
