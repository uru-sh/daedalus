//! The home's end of the direct lines (crate::line): it answers its
//! computers, and tells each over the link how to call.
//!
//! **When it is on.** From the first time the meeting server answers, and
//! then for good, with or without that server: on the home's own network a
//! line needs nobody else. `[controller] line = false` keeps it off, and the
//! computers forget it with their next question.
//!
//! **The meeting server knows the home by its key.** After a rotation the home
//! says its words there (`who::Words`), and again whenever a relay turns it away,
//! since that server keeps them in memory alone.
//!
//! **Several relays** are in the note, in this order, and every computer gets a
//! pass to each. A computer is at the one that answers it first, and goes to
//! another when that one is gone.
//!
//! **Who may speak** is one question, `Registry::speaks`. It is asked
//! before anything a caller says is read, and again while its line is open.
//!
//! **What a line carries** is one of `talk`'s names: the messages of the link, which
//! goes through the same admission as over TCP, the session host's own
//! connection, which the home only passes on, and visits to the apps of its
//! other computers (visits.rs). A phone may begin two of them (`may_begin`).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::Shutdown as Half;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{ensure, Context, Result};
use daedalus_core::link::talks::Links;
use daedalus_core::meeting::address::Address;
use daedalus_core::meeting::pass::{For, Pass, LINE_LIFE};
use daedalus_core::net::line::{About, Asked, Held, Line, No, Relay, Setup, Who, KIND};

use super::link::Registry;
use super::rotation::Keys;
use super::visits::Visits;
use crate::identity::{node_id_of, Identity};
use crate::line::{talk, Ask, Before, Files, Kept, Mine, Told};
use crate::meeting::Server;
use crate::net::{Dialer, Sock};
use crate::node::front::{self, FrontReport};
use crate::util::{LockExt, Shutdown};

pub const FILE: &str = "home-line.json";
/// How often the meeting server is asked whether it is there, until it was
/// once.
const HEALTH: Duration = Duration::from_secs(60);
/// A pass runs a week; it is made anew after a day, in seconds of the clock,
/// which goes on while a computer sleeps.
const PASS_FRESH: i64 = 24 * 3600;
/// How often the home's words are said to a server that did not take them.
const SAY_AGAIN: Duration = Duration::from_secs(30);
const SESSION_DIAL: Duration = Duration::from_secs(10);

pub struct Place {
    pub keys: Arc<Keys>,
    pub registry: Weak<Registry>,
    /// The meeting servers whose relays it uses, the first one first.
    pub relays: Vec<Server>,
    /// Where its files are.
    pub dir: PathBuf,
    /// The UDP port computers on the same network call: the link's own
    /// number, which the host's firewall lets in. `None` is by the relay
    /// alone.
    pub port: Option<u16>,
    /// The way to the home's apps.
    pub visits: Arc<Visits>,
}

#[derive(Default)]
struct Now {
    on: Option<On>,
    /// The line of each computer, by its key.
    held: HashMap<[u8; 32], Held>,
    /// Each computer's newest note.
    notes: HashMap<[u8; 32], Address>,
}

/// While it answers.
struct On {
    line: Arc<Line>,
    id: Identity,
    /// The time of the pass it showed first (`Line::old_pass`).
    since: i64,
    mine: Option<Mine>,
    /// By the relay's name and the address it lets in.
    passes: HashMap<(String, String), (String, i64)>,
}

/// What one meeting server was told of who holds the settings, and when.
#[derive(Default)]
struct Said {
    words: Option<String>,
    at: Option<Instant>,
}

pub struct HomeLine {
    place: Place,
    now: Mutex<Now>,
    stop: Shutdown,
}

/// A phone tells its home how it is, and opens apps.
fn may_begin(who: Who, about: &About) -> bool {
    match who {
        Who::Computer => true,
        Who::Phone => matches!(about.talk.as_str(), talk::LINK | talk::VISIT),
    }
}

/// The home's lines, open while held.
pub struct Open(Arc<HomeLine>, Option<std::thread::JoinHandle<()>>);
impl Drop for Open {
    fn drop(&mut self) {
        self.0.stop.stop();
        if let Some(thread) = self.1.take() {
            let _ = thread.join();
        }
        self.0.off();
    }
}

fn unix() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |t| t.as_secs() as i64)
}

impl HomeLine {
    /// Starts it, or waits for the meeting server to be there.
    pub fn open(place: Place) -> Result<Open> {
        let this = Arc::new(Self {
            place,
            now: Mutex::default(),
            stop: Shutdown::new(),
        });
        if let Some(registry) = this.place.registry.upgrade() {
            registry.answer_line(&this);
        }
        let run = this.clone();
        let thread = std::thread::Builder::new()
            .name("home-line".into())
            .spawn(move || run.run())?;
        Ok(Open(this, Some(thread)))
    }

    fn files(&self) -> Files {
        Files(self.place.dir.join(FILE))
    }

    fn run(self: Arc<Self>) {
        let files = self.files();
        let mut kept = Kept::load(&files);
        let mut asked: Option<Instant> = None;
        let mut said: Vec<_> = self.place.relays.iter().map(|_| Said::default()).collect();
        while !self.stop.is_stopped() {
            if !kept.on && asked.is_none_or(|at| at.elapsed() >= HEALTH) {
                asked = Some(Instant::now());
                if self.place.relays.iter().any(Server::on) {
                    kept.on = true;
                    if let Err(e) = kept.keep(&files) {
                        tracing::warn!(error = format!("{e:#}"), "line: not kept");
                    }
                }
            }
            if kept.on {
                if let Err(e) = self.keep_up(&kept) {
                    tracing::warn!(error = format!("{e:#}"), "line: the home's end");
                }
            }
            for (server, said) in self.place.relays.iter().zip(&mut said) {
                self.say_who(server, said);
            }
            self.now.lock_ok().held.retain(|_, held| !held.ended());
            if self.stop.wait(Duration::from_secs(5)) {
                return;
            }
        }
    }

    fn say_who(&self, server: &Server, said: &mut Said) {
        let registry = self.place.registry.upgrade();
        let words = registry.and_then(|r| r.who()?.words());
        let Some(words) = words else {
            return;
        };
        let refused = {
            let now = self.now.lock_ok();
            now.on.as_ref().is_some_and(|on| on.line.refused())
        };
        let known = said.words.as_ref() == Some(&words);
        if (known && !refused) || said.at.is_some_and(|at| at.elapsed() < SAY_AGAIN) {
            return;
        }
        said.at = Some(Instant::now());
        match server.say_who(&words) {
            Ok(()) => said.words = Some(words),
            Err(e) => {
                tracing::warn!(
                    server = server.name,
                    error = format!("{e:#}"),
                    "line: the meeting server does not know this home's new key"
                );
            }
        }
    }

    /// Its line under the key the home has now (a rotation moves it), with a
    /// pass that has not ended.
    fn keep_up(self: &Arc<Self>, kept: &Kept) -> Result<()> {
        let id = self.place.keys.forward();
        let held = {
            let now = self.now.lock_ok();
            now.on.as_ref().map(|on| {
                (
                    on.line.clone(),
                    on.id.public_key() == id.public_key(),
                    on.since,
                )
            })
        };
        let line = match held {
            // One that the relay turned away for a pass that ended starts
            // again with the new one.
            Some((line, true, since))
                if !(line.old_pass() && (line.refused() || unix() - since >= LINE_LIFE)) =>
            {
                line
            }
            old => {
                if old.is_some() {
                    self.off();
                }
                self.start(kept, id)?
            }
        };
        let mine = line.address();
        let relays = {
            let mut now = self.now.lock_ok();
            let on = now.on.as_mut().context("just stopped")?;
            on.relays(&self.place.relays, Some(&mine))?
        };
        line.set_relays(&relays)
    }

    fn start(self: &Arc<Self>, kept: &Kept, id: Identity) -> Result<Arc<Line>> {
        let line = Arc::new(Line::start(
            &id,
            Setup {
                who: Who::Computer,
                address_key: kept.address_key.0,
                port: self.place.port,
                relays: vec![],
            },
        )?);
        let registry = self.place.registry.clone();
        let speaks = move |key: &[u8; 32]| registry.upgrade()?.speaks(key);
        let this = Arc::downgrade(self);
        line.answer(Arc::new(speaks), move |held| {
            let this = this.clone();
            let spawned = std::thread::Builder::new()
                .name("line".into())
                .spawn(move || {
                    if let Some(this) = this.upgrade() {
                        this.serve(held);
                    }
                });
            if let Err(e) = spawned {
                tracing::warn!(error = %e, "line: no thread for a computer");
            }
        })?;
        tracing::info!(
            port = self.place.port,
            "line: the home answers its computers"
        );
        self.now.lock_ok().on = Some(On {
            line: line.clone(),
            id,
            since: unix(),
            mine: None,
            passes: HashMap::new(),
        });
        Ok(line)
    }

    fn off(&self) {
        let on = {
            let mut now = self.now.lock_ok();
            for (_, held) in now.held.drain() {
                held.end();
            }
            now.on.take()
        };
        if let Some(on) = on {
            on.line.close();
        }
    }

    /// One computer's line, or a phone's, until it ends.
    fn serve(self: &Arc<Self>, held: Held) {
        let peer = held.peer;
        let node = node_id_of(&peer);
        let talks = match held.talks() {
            Ok(talks) => talks,
            Err(e) => {
                tracing::warn!(%node, error = format!("{e:#}"), "line: not heard");
                return;
            }
        };
        tracing::info!(%node, who = ?held.who, "line: up");
        if !held.old() && held.who == Who::Computer {
            if let Some(registry) = self.place.registry.upgrade() {
                registry.talks(&peer);
            }
        }
        // The newest is its line: it calls again when the last one is lost.
        if let Some(old) = self.now.lock_ok().held.insert(peer, held.clone()) {
            old.end();
        }
        let links = Links::default();
        while let Ok(asked) = talks.recv() {
            let Some(registry) = self.place.registry.upgrade() else {
                break;
            };
            if !may_begin(held.who, &asked.about) {
                asked.no(No::NotAllowed, "");
                continue;
            }
            // A message of a link goes to the thread that has the link.
            if asked.about.talk == talk::LINK && !held.whole_link() {
                if let Some(new) = links.take(asked, true) {
                    let (keys, stop) = (self.place.keys.clone(), self.stop.clone());
                    let spawned = std::thread::Builder::new()
                        .name("link-conn".into())
                        .spawn(move || super::link::serve_talks(new, &registry, &keys, &stop));
                    if let Err(e) = spawned {
                        tracing::warn!(error = %e, "line: no thread for a link");
                    }
                }
                continue;
            }
            let (keys, stop) = (self.place.keys.clone(), self.stop.clone());
            let (node, this) = (node.clone(), self.clone());
            let spawned = std::thread::Builder::new()
                .name("line-talk".into())
                .spawn(move || match asked.about.talk.clone().as_str() {
                    talk::LINK => super::link::serve_line(asked, &registry, &keys, &stop),
                    talk::APPS => this.place.visits.tell(asked, &registry, &peer, &node),
                    // Its request says which app.
                    talk::VISIT if asked.held().who == Who::Phone => {
                        if let Ok(visitor) = asked.yes() {
                            this.phone(Sock::Line(visitor), false);
                        }
                    }
                    talk::VISIT => {
                        this.place.visits.visit(asked, &this, &registry, &peer, &node);
                    }
                    talk::ASK => this.place.visits.asked(asked, &registry, &peer, &node),
                    talk::SESSIONS => {
                        let address = registry.sessions_for(&peer);
                        if let Err(e) = sessions(asked, address) {
                            tracing::info!(%node, error = format!("{e:#}"), "line: the session host");
                        }
                    }
                    _ => {
                        tracing::debug!(%node, "line: a talk this home does not know");
                        asked.no(No::Unknown, "");
                    }
                });
            if let Err(e) = spawned {
                tracing::warn!(error = %e, "line: no thread for a talk");
            }
        }
        held.end();
        tracing::info!(%node, "line: over");
    }

    /// The link's `line`, asked by an approved computer over its link. An
    /// error while there is no line yet: the computer keeps what it knows and
    /// asks again. A home that has none at all says so (`Told::default`). An
    /// address without the relays, which a line gets a moment after it starts
    /// (`keep_up`), would take the place of a good one, so it is not said.
    pub fn tell(&self, key: &[u8; 32], ask: &Ask) -> Result<Told> {
        let mut now = self.now.lock_ok();
        let on = now.on.as_mut().context("no line yet")?;
        let way = on.line.way();
        let whole = self.place.relays.is_empty() || !way.relays.is_empty();
        ensure!(whole, "no line yet");
        Mine::newest(&mut on.mine, &on.id, &self.files(), way)?;
        let theirs = ask.address.as_ref().or(ask.before.note.as_ref());
        // One this home cannot read, of a newer kind perhaps, is as none.
        let theirs = theirs.and_then(|note| {
            let read = Address::open(note, key);
            let node = node_id_of(key);
            read.inspect_err(
                |e| tracing::warn!(%node, error = format!("{e:#}"), "line: a computer's note"),
            )
            .ok()
        });
        let at = theirs.as_ref().and_then(|theirs| theirs.way(KIND));
        let relays = on.relays(&self.place.relays, at.map(|way| way.address.as_str()))?;
        let mine = on.mine.as_ref().context("no note")?;
        let told = Told {
            address: Some(mine.address.clone()),
            before: Before::new(mine.before.clone(), &relays),
            relays,
        };
        if let Some(theirs) = theirs {
            let newest = match now.notes.get(key) {
                Some(known) => theirs.newer(known),
                None => Some(theirs),
            };
            if let Some(newest) = newest {
                now.notes.insert(*key, newest);
            }
        }
        Ok(told)
    }

    /// The line to the computer with this key, if it is up.
    pub fn held(&self, key: &[u8; 32]) -> Option<Held> {
        let held = self.now.lock_ok().held.get(key).cloned();
        held.filter(|held| !held.ended())
    }

    /// The addresses the apps of this computer have on every other one.
    pub fn addresses(&self, id: &str, report: &mut FrontReport) {
        if let Some(registry) = self.place.registry.upgrade() {
            let there = self.place.visits.all(&registry, "");
            front::addresses(&there, id, report);
        }
    }

    /// A request from a phone (link/accept.rs), to its end.
    pub fn phone(&self, visitor: Sock, joins: bool) {
        let Some(registry) = self.place.registry.upgrade() else {
            return;
        };
        self.place.visits.phone(visitor, joins, self, &registry);
    }

    /// Where the computer with this key said it is reached.
    pub fn note(&self, key: &[u8; 32]) -> Option<Address> {
        self.now.lock_ok().notes.get(key).cloned()
    }
}

impl On {
    /// The home's relays, each with its pass for this address, if there is one.
    fn relays(&mut self, all: &[Server], address: Option<&str>) -> Result<Vec<Relay>> {
        let relay = |server: &Server| {
            let pass = address.map(|address| self.pass(server, address));
            Ok(Relay {
                url: server.url().into(),
                pass: pass.transpose()?,
            })
        };
        all.iter().map(relay).collect()
    }

    /// The home's word to a relay for this address, a day old at most.
    fn pass(&mut self, server: &Server, address: &str) -> Result<String> {
        let now = unix();
        self.passes
            .retain(|_, (_, at)| (0..PASS_FRESH).contains(&(now - *at)));
        let at = (server.name.clone(), address.to_string());
        if let Some((pass, _)) = self.passes.get(&at) {
            return Ok(pass.clone());
        }
        let line = For::Line(address.into());
        let pass = Pass::sign(&self.id, &server.name, line, now)?;
        self.passes.insert(at, (pass.clone(), now));
        Ok(pass)
    }
}

/// Passes a talk on to the session host, which proves itself to the caller
/// and checks the caller's key: nothing here is read.
fn sessions(mut asked: Asked, address: Option<String>) -> Result<()> {
    let Some(address) = address else {
        asked.no(No::NotHere, "");
        anyhow::bail!("not for this computer, or none runs here");
    };
    asked.wait()?;
    let host = match Dialer::Direct.connect(&address, SESSION_DIAL) {
        Ok(host) => host,
        Err(e) => {
            asked.no(No::NotHere, "");
            anyhow::bail!(e);
        }
    };
    host.set_nodelay()?;
    both(Sock::Line(asked.yes()?), host)?;
    Ok(())
}

/// What each side says, to the other, until both are done.
pub(super) fn both(a: Sock, b: Sock) -> std::io::Result<()> {
    let (back_from, back_to) = (b.try_clone()?, a.try_clone()?);
    let back = std::thread::Builder::new()
        .name("line-talk".into())
        .spawn(move || carry(back_from, back_to))?;
    carry(a, b);
    let _ = back.join();
    Ok(())
}

/// One direction, until it ends; an error ends the other one too.
fn carry(mut from: Sock, mut to: Sock) {
    let mut part = vec![0; 16 * 1024];
    let whole = loop {
        match from.read(&mut part) {
            Ok(0) => break true,
            Ok(n) if to.write_all(&part[..n]).is_ok() => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => break false,
        }
    };
    if whole {
        let _ = to.shutdown(Half::Write);
    } else {
        let _ = to.shutdown(Half::Both);
        let _ = from.shutdown(Half::Both);
    }
}

#[cfg(all(test, not(windows)))]
mod tests;
