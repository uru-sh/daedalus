//! This side's line to its home.
//!
//! **What it needs.** The home says over the link, however that came up, how
//! it is called: its signed note, its relays and a pass to each (`told`). That is kept,
//! so the next start calls by the line at once. The note is believed only
//! when the key this computer trusts signed it and nothing newer is known.
//!
//! **In which order.** The line first: straight to the home where the
//! networks allow it, else through a relay of its. Where neither answers, the way
//! the link always went, and the line is tried again in the background; once
//! it answers the link moves over (`better`).

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::super::line::{
    About, Asked, Held, How, Line, No, NoTalk, Relay, Setup, Stream, Who, Why, KIND,
};
use super::{away, Ask, Before, Kept, Known, Mine, Store, Told};
use crate::identity::{digest, Identity};
use crate::link::talks::{Links, Over, LINK};
use crate::link::{Away, Way};
use crate::meeting::address::Address;
use crate::meeting::signed::Bytes32;
use crate::util::{LockExt, Shutdown};

/// How long the home has to answer a call. Through a relay without UDP the
/// first one takes about four seconds.
const CALL: Duration = Duration::from_secs(8);
/// How long a new talk may take on a line that is up.
const OPEN: Duration = Duration::from_secs(5);
/// Between two calls that failed, the shortest and the longest. A person waits
/// for these when a computer woke up: its line is gone, and the first call may
/// come before its network.
const AGAIN: Duration = Duration::from_secs(1);
const AGAIN_MAX: Duration = Duration::from_secs(60);
/// The home is asked again this often: its note may be newer, and a pass
/// runs a week.
const ASK_EVERY: Duration = Duration::from_secs(600);
/// The same while it never said: its line may have just come on.
const ASK_FIRST: Duration = Duration::from_secs(15);
/// How often this computer's own address is looked at.
const LOOK: Duration = Duration::from_secs(2);
/// A line that ended sooner than this waits before the next call, so that a
/// network which drops it again and again keeps the way of before.
const STEADY: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Now {
    open: Option<Open>,
    line: Option<Arc<Line>>,
    /// The line, and since when it is up.
    held: Option<(Up, Instant)>,
    /// Who answered there with another key than the trusted one.
    other: Option<Up>,
    mine: Option<Mine>,
    /// When the home was asked last on this link, and with which note.
    asked: Option<(Instant, Option<String>)>,
    looked: Option<Instant>,
    /// No call before this, and the wait after the next one that fails.
    not_before: Option<Instant>,
    wait: Duration,
    /// `Line::news` when that wait began: it is over with newer ones.
    news: u64,
    /// Why no line is up, once one was or was called.
    away: Option<Away>,
}

/// A line, and the links on it.
#[derive(Clone)]
struct Up {
    held: Held,
    links: Links,
}
impl Up {
    fn link(&self) -> Result<Over, NoTalk> {
        if self.held.old() {
            return self.held.open(LINK, OPEN).map(Over::Old);
        }
        Ok(Over::Talks(Box::new(self.links.begin(&self.held))))
    }
}

/// What the link's loop brings when it starts.
struct Open {
    store: Arc<dyn Store>,
    id: Identity,
    who: Who,
    kept: Kept,
}

/// Answers a talk, on a thread of its own.
pub type Answers = Arc<dyn Fn(Asked) + Send + Sync>;

#[derive(Default)]
pub struct NodeLine {
    /// What takes a talk the home opens.
    answers: OnceLock<Answers>,
    now: Mutex<Now>,
    /// One call at a time.
    calling: Mutex<()>,
}

impl NodeLine {
    /// The link's loop starts: `store` is where it is kept, `who`
    /// is this side.
    pub fn open(&self, store: Arc<dyn Store>, id: Identity, who: Who) {
        let kept = Kept::load(&*store);
        self.now.lock_ok().open = Some(Open {
            store,
            id,
            who,
            kept,
        });
    }

    /// The home this computer trusts is another, or none: nothing said by the
    /// last one is kept, and its line ends.
    pub fn forget(&self) {
        let mut now = self.now.lock_ok();
        now.end();
        let Some(open) = now.open.as_mut() else {
            return;
        };
        if open.kept.home.take().is_some() {
            open.keep();
        }
    }

    /// The home's key is `new` from now on (node/who.rs); where it is stays.
    pub fn follow(&self, new: &[u8; 32]) {
        let mut now = self.now.lock_ok();
        now.end();
        now.not_before = None;
        now.wait = AGAIN;
        let Some(open) = now.open.as_mut() else {
            return;
        };
        if let Some(home) = open.kept.home.as_mut().filter(|home| home.key.0 != *new) {
            let before = std::mem::replace(&mut home.key, Bytes32(*new));
            home.signed_by.get_or_insert(before);
            open.keep();
        }
    }

    /// What to ask the home now, if anything; `fresh` on a new link.
    pub fn ask(&self, fresh: bool) -> Option<Ask> {
        let mut now = self.now.lock_ok();
        now.open.as_ref()?;
        if fresh {
            now.asked = None;
            now.looked = None;
        }
        if now.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return None;
        }
        now.looked = Some(Instant::now());
        if let Err(e) = now.note() {
            tracing::warn!(
                error = format!("{e:#}"),
                "line: this computer's note was not made"
            );
            return None;
        }
        let ask = now.mine.as_ref().map(|mine| Ask {
            address: Some(mine.address.clone()),
            before: Before::new(mine.before.clone(), &[]),
        });
        let ask = ask.unwrap_or_default();
        let known = now.open.as_ref().is_some_and(|o| o.kept.home.is_some());
        let every = if known { ASK_EVERY } else { ASK_FIRST };
        let due = match &now.asked {
            None => true,
            Some((at, with)) => at.elapsed() >= every || *with != ask.address,
        };
        if !due {
            return None;
        }
        now.asked = Some((Instant::now(), ask.address.clone()));
        Some(ask)
    }

    /// The home's answer, over a link that proved `key`.
    pub fn told(&self, key: &[u8; 32], told: Told) {
        if let Err(e) = self.take(key, told) {
            tracing::warn!(error = format!("{e:#}"), "line: the home's answer");
        }
    }
    fn take(&self, key: &[u8; 32], told: Told) -> Result<()> {
        let mut locked = self.now.lock_ok();
        let now = &mut *locked;
        let open = now.open.as_mut().context("not started")?;
        let relays = match told.relays.is_empty() {
            true => told.before.relays(),
            false => told.relays,
        };
        let Some(address) = told.address.or(told.before.note.clone()) else {
            // The home has no line, or no longer.
            if open.kept.home.take().is_some() {
                open.keep();
            }
            return Ok(());
        };
        let new = Address::open(&address, key)?;
        // A note the key of before signed says nothing beside one of today's.
        let today = |h: &Known| h.key.0 == *key && h.signed_by.is_none();
        let before = open.kept.home.clone().filter(today);
        let mut known = Known {
            key: Bytes32(*key),
            signed_by: None,
            address,
            relays,
            before: told.before,
        };
        if let Some(before) = &before {
            // An older note says nothing: the one known stays.
            let held = Address::open(&before.address, key);
            if held.is_ok_and(|held| held != new && new.newer(&held).is_none()) {
                known.address = before.address.clone();
                known.before.note = before.before.note.clone();
            }
            for relay in known.relays.iter_mut().filter(|r| r.pass.is_none()) {
                let had = before.relays.iter().find(|had| had.url == relay.url);
                relay.pass = had.and_then(|had| had.pass.clone());
            }
        }
        if open.kept.home.as_ref() == Some(&known) {
            return Ok(());
        }
        let moved = before.is_none_or(|b| b.address != known.address || b.open().is_empty());
        let relays = known.open();
        open.kept.home = Some(known);
        open.keep();
        if moved {
            // Where to call is new: no waiting for the next try.
            now.not_before = None;
            now.wait = AGAIN;
        }
        match &now.line {
            Some(line) => line.set_relays(&relays),
            None => now.start().map(|_| ()),
        }
    }

    /// Whether the home whose key has the digest `pin` ever said how it is
    /// called.
    pub fn knows(&self, pin: &[u8; 32]) -> bool {
        let now = self.now.lock_ok();
        let home = now.open.as_ref().and_then(|open| open.kept.home.as_ref());
        home.is_some_and(|home| digest(&home.key.0) == *pin)
    }

    /// The link to that home, calling it first where no line is up; None
    /// where the line does not reach it.
    pub fn link(&self, pin: &[u8; 32]) -> Option<Over> {
        let up = self.call(pin)?;
        up.link()
            .map_err(|e| {
                tracing::info!(error = %e, "line: no talk");
                self.failed();
            })
            .ok()
    }

    /// The link to whoever answers the home's line with another key,
    /// and that key; once for each answer.
    pub fn other(&self) -> Option<(Over, [u8; 32])> {
        let other = self.now.lock_ok().other.take()?;
        Some((other.link().ok()?, other.held.peer))
    }

    /// Another talk to that home over the line that is up, if one is.
    pub fn talk(&self, pin: &[u8; 32], what: &str) -> Option<Stream> {
        let held = self.now.lock_ok().up()?.held;
        if digest(&held.peer) != *pin {
            return None;
        }
        held.open(what, OPEN).ok()
    }

    /// Another talk over the line that is up: to the home, whose line it is.
    pub fn any(&self, about: impl Into<About>, within: Duration) -> Result<Stream, NoTalk> {
        let up = self.now.lock_ok().up().ok_or_else(|| NoTalk {
            no: None,
            why: "no line is up".into(),
        })?;
        up.held.open(about, within)
    }

    /// What takes the talks the home opens, for every line from now on.
    pub fn answer(&self, answers: Answers) {
        let _ = self.answers.set(answers);
    }

    /// Whether this computer knows a home by its line; None before it looked.
    pub fn has_home(&self) -> Option<bool> {
        let now = self.now.lock_ok();
        now.open.as_ref().map(|open| open.kept.home.is_some())
    }

    /// Hears what the home opens on a line, until it ends.
    fn hear(&self, up: &Up) {
        let answers = self.answers.get().cloned();
        let links = up.links.clone();
        let talks = match up.held.talks() {
            Ok(talks) => talks,
            Err(e) => {
                tracing::warn!(error = format!("{e:#}"), "line: the home is not heard");
                return;
            }
        };
        let run = move || {
            while let Ok(asked) = talks.recv() {
                if asked.about.talk == LINK {
                    // Only this computer begins one.
                    links.take(asked, false);
                    continue;
                }
                let Some(answers) = answers.clone() else {
                    asked.no(No::Unknown, "");
                    continue;
                };
                let thread = std::thread::Builder::new().name("line-talk".into());
                if let Err(e) = thread.spawn(move || answers(asked)) {
                    tracing::warn!(error = %e, "line: no thread for a talk");
                }
            }
        };
        let _ = std::thread::Builder::new()
            .name("line-talks".into())
            .spawn(run);
    }

    /// The home refused what came over the line, or did not answer: the way
    /// of before is next, and the line waits.
    pub fn failed(&self) {
        let mut now = self.now.lock_ok();
        now.end();
        now.later();
    }

    /// The line that is up, or a new one if it is time to call.
    fn call(&self, pin: &[u8; 32]) -> Option<Up> {
        let _one = self.calling.lock_ok();
        let (line, to) = {
            let mut now = self.now.lock_ok();
            if let Some(up) = now.up() {
                return (digest(&up.held.peer) == *pin).then_some(up);
            }
            if now.waits() {
                return None;
            }
            let home = now.open.as_ref()?.kept.home.as_ref()?;
            if digest(&home.key.0) != *pin {
                return None;
            }
            let signer = home.signed_by.unwrap_or(home.key);
            let to = Address::open(&home.address, &signer.0).ok()?;
            // No relay lets anybody in without a pass.
            let direct = to.way(KIND).is_some_and(|way| !way.direct.is_empty());
            if home.open().is_empty() && !direct {
                return None;
            }
            let line = match &now.line {
                Some(line) if !line.old_pass() => line.clone(),
                _ => match now.start() {
                    Ok(line) => line,
                    Err(e) => {
                        tracing::warn!(error = format!("{e:#}"), "line: not started");
                        now.later();
                        return None;
                    }
                },
            };
            (line, to)
        };
        // Outside the lock: the link asks about the line meanwhile.
        let called = line.dial(&to, CALL).map(|held| Up {
            held,
            links: Links::default(),
        });
        let mut now = self.now.lock_ok();
        match called {
            Ok(up) if digest(&up.held.peer) != *pin => {
                tracing::info!("line: another key answers");
                self.hear(&up);
                now.other = Some(up);
                now.later();
                None
            }
            Ok(up) => {
                tracing::info!("line: up");
                self.hear(&up);
                now.held = Some((up.clone(), Instant::now()));
                now.away = None;
                Some(up)
            }
            Err(e) => {
                tracing::info!(error = format!("{e:#}"), "line: the home does not answer");
                now.away = Some(Away::NoAnswer);
                now.later();
                None
            }
        }
    }

    /// `Line::news`: whoever waits to call need not when it moves.
    pub fn news(&self) -> u64 {
        self.now.lock_ok().news()
    }

    /// Why no line is up.
    pub fn away(&self) -> Option<Away> {
        self.now.lock_ok().away
    }

    /// How the line that is up goes.
    pub fn way(&self) -> Option<Way> {
        way(&self.now.lock_ok().up()?.held)
    }

    /// Whether a line is up, for a link that goes the way of before.
    pub fn better(&self, pin: &[u8; 32]) -> bool {
        let held = self.now.lock_ok().up();
        held.is_some_and(|up| digest(&up.held.peer) == *pin)
    }

    /// Calls the home in the background while `wanted` says the link goes
    /// another way, until `stop`.
    pub fn keep_trying(&self, stop: &Shutdown, wanted: impl Fn() -> Option<[u8; 32]>) {
        loop {
            if let Some(pin) = wanted() {
                self.call(&pin);
            }
            if stop.wait(Duration::from_secs(1)) {
                return;
            }
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn running(&self) -> Option<Arc<Line>> {
        self.now.lock_ok().line.clone()
    }

    /// For good, until `open`: nobody calls any more.
    pub fn close(&self) {
        let line = {
            let mut now = self.now.lock_ok();
            now.open = None;
            now.end();
            now.line.take()
        };
        if let Some(line) = line {
            line.close();
        }
    }
}

/// How a line goes now; None between two paths.
pub fn way(held: &Held) -> Option<Way> {
    Some(match held.how()? {
        How::Direct => Way::Direct,
        How::Relay => Way::Relay,
    })
}

impl Open {
    fn keep(&self) {
        if let Err(e) = self.kept.keep(&*self.store) {
            tracing::warn!(error = format!("{e:#}"), "line: not kept");
        }
    }
}

impl Known {
    /// The relays that let this computer in.
    fn open(&self) -> Vec<Relay> {
        let open = self.relays.iter().filter(|r| r.pass.is_some());
        open.cloned().collect()
    }
}

impl Now {
    fn up(&mut self) -> Option<Up> {
        let (up, since) = self.held.as_ref()?;
        let held = &up.held;
        if !held.ended() {
            return Some(up.clone());
        }
        tracing::info!("line: down");
        self.away = away(held);
        // It ended for the sleep, not for its network.
        if since.elapsed() < STEADY && held.why() != Some(Why::Slept) {
            self.later();
        } else {
            self.not_before = None;
            self.wait = AGAIN;
        }
        self.held = None;
        None
    }

    fn end(&mut self) {
        if let Some(up) = self.other.take() {
            up.held.end();
        }
        if let Some((up, _)) = self.held.take() {
            up.held.end();
        }
    }

    fn news(&self) -> u64 {
        self.line.as_ref().map_or(0, |line| line.news())
    }

    fn waits(&self) -> bool {
        self.news == self.news() && self.not_before.is_some_and(|at| Instant::now() < at)
    }

    fn later(&mut self) {
        self.news = self.news();
        let wait = self.wait.clamp(AGAIN, AGAIN_MAX);
        self.not_before = Some(Instant::now() + wait);
        self.wait = wait * 2;
    }

    fn start(&mut self) -> Result<Arc<Line>> {
        if let Some(old) = self.line.take() {
            old.close();
        }
        let open = self.open.as_ref().context("not started")?;
        let home = open.kept.home.as_ref();
        let line = Arc::new(Line::start(
            &open.id,
            Setup {
                who: open.who,
                address_key: open.kept.address_key.0,
                port: Some(0),
                relays: home.map(Known::open).unwrap_or_default(),
                roots: vec![],
            },
        )?);
        // The address key is new where there was no file.
        open.keep();
        self.line = Some(line.clone());
        Ok(line)
    }

    /// Its own note, as true as now; none without a line.
    fn note(&mut self) -> Result<()> {
        match (&self.line, &self.open) {
            (Some(line), Some(open)) => {
                Mine::newest(&mut self.mine, &open.id, &*open.store, line.way())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line that is lost soon after it came up, and two calls nobody
    /// answers: seconds in all. One that never stays is called once a minute.
    #[test]
    fn a_computer_that_woke_calls_again_within_seconds() {
        let mut now = Now::default();
        let mut wait = || {
            now.later();
            now.not_before.unwrap() - Instant::now()
        };
        let first: Duration = (0..3).map(|_| wait()).sum();
        assert!(first < Duration::from_secs(10), "{first:?}");
        let last = (0..5).map(|_| wait()).last().unwrap();
        assert!(last > AGAIN_MAX - Duration::from_secs(5), "{last:?}");
    }
}
