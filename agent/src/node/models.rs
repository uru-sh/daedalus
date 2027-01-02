//! What the home opens on this computer's line: a visit to an app here
//! (front/), a request to the models here (`talk::MODEL`, card 11.8), its
//! list of what is to run here (`talk::LIST`, node/list.rs), or a question about
//! the addresses its apps have on the internet (`talk::ADDRESS`, address.rs).
//!
//! The models' way leads to this computer's own model server and nowhere
//! else: the home names a kind of provider, never an address. The owner's
//! word is asked here, before the way opens and again while it is open. What
//! passes is not read, kept or logged.

use std::io::{Read, Write};
use std::net::{Shutdown as Half, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use daedalus_core::net::line::{Asked, No};

use super::front;
use super::providers::lemonade_port;
use crate::core::allow::Offer;
use crate::core::shared::Shared;
use crate::line::talk;
use crate::net::Sock;

const DIAL: Duration = Duration::from_secs(2);
/// How often the owner's word is asked again.
const LOOK: Duration = Duration::from_millis(500);
/// The one kind an agent has (providers/).
pub const LEMONADE: &str = "lemonade";

/// Set before the first call home, so that no line is up without it.
/// `listed` takes the home's list, in today's words or those of before.
pub fn answer(shared: &Arc<Shared>, listed: impl Fn(Asked) + Send + Sync + 'static) {
    let here = Arc::downgrade(shared);
    shared.link.line.answer(Arc::new(move |asked| {
        let Some(shared) = here.upgrade() else {
            return;
        };
        match asked.about.talk.as_str() {
            talk::VISIT => front::heard(&shared.front, asked),
            talk::LIST | talk::RUN => listed(asked),
            talk::ADDRESS => super::address::heard(&shared.front, asked),
            talk::MODEL => {
                let port = lemonade_port(&shared.settings.policy().providers);
                let at = SocketAddr::from(([127, 0, 0, 1], port));
                heard(asked, at, &|| {
                    shared.settings.allow().permits(Offer::Models)
                });
            }
            _ => asked.no(No::Unknown, ""),
        }
    }));
}

fn heard(asked: Asked, at: SocketAddr, allowed: &dyn Fn() -> bool) {
    if !allowed() {
        return asked.no(No::NotAllowed, "");
    }
    let known = asked.about.to.as_deref() == Some(LEMONADE);
    let models = known.then(|| TcpStream::connect_timeout(&at, DIAL));
    let Some(Ok(models)) = models else {
        return asked.no(No::NotHere, "");
    };
    let Ok(home) = asked.yes() else {
        return;
    };
    let _ = models.set_nodelay(true);
    let _ = pass(Sock::Line(home), Sock::Tcp(models), allowed);
}

/// Both ways until each is done, or the owner says no.
fn pass(home: Sock, models: Sock, allowed: &dyn Fn() -> bool) -> std::io::Result<()> {
    let over = AtomicBool::new(false);
    let (up_from, up_to) = (home.try_clone()?, models.try_clone()?);
    let (down_from, down_to) = (models.try_clone()?, home.try_clone()?);
    std::thread::scope(|s| {
        s.spawn(|| one_way(up_from, up_to));
        s.spawn(|| {
            one_way(down_from, down_to);
            over.store(true, Ordering::Release);
        });
        while !over.load(Ordering::Acquire) {
            if !allowed() {
                let _ = home.shutdown(Half::Both);
                let _ = models.shutdown(Half::Both);
                break;
            }
            std::thread::park_timeout(LOOK);
        }
        // The answer is over: nothing more is asked on this way.
        let _ = models.shutdown(Half::Both);
        let _ = home.shutdown(Half::Read);
    });
    Ok(())
}

/// One direction, until it ends; an error ends the other one too.
fn one_way(mut from: Sock, mut to: Sock) {
    let mut part = vec![0; 16 << 10];
    loop {
        match from.read(&mut part) {
            Ok(0) => {
                let _ = to.shutdown(Half::Write);
                return;
            }
            Ok(n) if to.write_all(&part[..n]).is_ok() => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => break,
        }
    }
    let _ = to.shutdown(Half::Both);
    let _ = from.shutdown(Half::Both);
}
