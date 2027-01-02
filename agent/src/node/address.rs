//! What this computer does when its home speaks of the addresses its apps have
//! on the internet (crate::address). The front holds who may come in, the way in
//! holds the tunnel; the home is asked neither.
//!
//! `Gone` and `Agree` wait for a program to end, minutes at worst. Each talk has
//! a thread of its own, so nothing else waits with it.

use std::time::Duration;

use daedalus_core::net::line::Asked;

use super::front::{line, one_line, Front};
use super::way_in::{self, Agreed};
use crate::address::{Ask, Leads, Said, LONGEST};
use crate::net::Sock;
use crate::os::way_in::Wall;

/// How long the home has to say what it asks.
const SAY: Duration = Duration::from_secs(20);

/// One question over the line, and its answer.
pub fn heard(front: &Front, asked: Asked) {
    let Ok(talk) = asked.yes() else {
        return;
    };
    let mut sock = Sock::Line(talk);
    let _ = sock.set_write_timeout(Some(SAY));
    let Ok(text) = line(&mut sock, LONGEST, SAY) else {
        return;
    };
    let said = match serde_json::from_str(&text) {
        Ok(ask) => answer(front, &ask),
        // Nothing of what was said: a key may be in it.
        Err(_) => Said {
            no: Some("This computer does not know that question. Update Daedalus on it.".into()),
            ..Said::default()
        },
    };
    use std::io::Write;
    let _ = sock.write_all(&one_line(&said));
}

pub fn answer(front: &Front, ask: &Ask) -> Said {
    let mut said = Said::default();
    let done = match ask {
        Ask::Look => Ok(()),
        Ask::Open { app } => front.open_address(app).map(|k| said.key = Some(k)),
        Ask::Close { app } => front.close_address(app),
        Ask::NewKey { app } => front.new_key(app).map(|k| said.key = Some(k)),
        Ask::Key { app } => {
            said.key = front.key(app);
            (said.key.is_some())
                .then_some(())
                .ok_or_else(|| "It has no key on this computer.".into())
        }
        Ask::Keep { tunnel, key } => way_in::keep(tunnel, key),
        Ask::Gone => way_in::gone(),
        Ask::Agree { leads } => {
            let by = match leads {
                Leads::None => None,
                Leads::By(tunnel) => Some(tunnel.as_str()),
            };
            way_in::agree(by).map(|a| said.needs_key = a == Agreed::NeedsKey)
        }
        Ask::Opened { well } => way_in::opened(*well),
    };
    said.no = done.err();
    said.apps = front.addresses();
    said.way = way_in::report().unwrap_or_default();
    said.cannot = way_in::can().err();
    said.by_port = crate::os::way_in::WALL == Wall::Ports;
    said
}
