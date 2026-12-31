//! When it is started, stopped, tried again and taken away. Nothing here
//! touches the computer: `Machine` does, and a test has a pretend one.

use super::heard::{Heard, Trouble};
use super::{Report, State};
use crate::os::way_in::Wall;

/// A start that failed is tried again after this, then twice as long, and so on.
const FIRST: u64 = 2;
const LONGEST: u64 = 300;
/// Without internet the next try is never far: a person has just put the
/// cable back.
const LONGEST_OFFLINE: u64 = 30;
/// It answered this long: what comes next is a new trouble, not the old one.
const STEADY: u64 = 600;
/// Up, and no answer for so long: started again. It finds its own way back
/// from most things, and is given the time.
const PATIENCE: u64 = 180;
/// The same after a sleep.
const PATIENCE_AWAKE: u64 = 30;
/// Two looks this far apart: the computer slept.
const SLEPT: u64 = 45;
/// A program that is not the one of the list is not asked for again and again.
const WRONG_AGAIN: u64 = 3600;
/// A visit that did not reach the front is spoken of this long.
const FRONT: u64 = 60;

/// What it was started with. With anything else it is started anew.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// Made anew with each key (`Wanted::turn`).
    pub wanted: String,
    /// The front's socket: one that was made again is another one.
    pub door: String,
}

/// Why the program is not there.
#[derive(Clone, Debug, PartialEq)]
pub enum NotBrought {
    /// What came is not what the list names.
    Wrong,
    Said(String),
}

pub trait Machine {
    /// Seconds, by the clock on the wall: another one may stand still while
    /// the computer sleeps.
    fn now(&self) -> u64;
    /// None: no address leads here.
    fn wanted(&self) -> Option<String>;
    fn door(&self) -> Option<String>;
    /// When an address was opened from outside and answered.
    fn opened(&self) -> Option<u64>;
    /// The list has a later one than is here.
    fn newer(&self) -> bool;
    /// The program, here and checked. Its version.
    fn bring(&mut self) -> Result<String, NotBrought>;
    fn start(&mut self, turn: &Turn) -> Result<(), String>;
    /// What it said since the last look.
    fn lines(&mut self) -> Vec<String>;
    fn runs(&mut self) -> bool;
    /// It does not run, because it asked for more memory than it gets.
    fn too_much(&self) -> bool;
    fn stop(&mut self) -> Result<(), String>;
    /// Anything of it is on this computer.
    fn there(&self) -> bool;
    /// Program, job and account gone.
    fn clear(&mut self) -> Result<(), String>;
}

struct Run {
    turn: Turn,
    heard: Heard,
    /// Since when it answers, or since when it does not.
    since: u64,
    answers: bool,
    /// The line it has stands since then at the earliest: the look before the one
    /// that saw it.
    line: u64,
    patience: u64,
    version: String,
    /// Until then the front is said not to answer.
    front: u64,
    shows: State,
}

/// What it does now, in the words of `Report`.
struct Rest {
    state: State,
    said: String,
    again: u64,
}

pub struct Keeper {
    run: Option<Run>,
    rest: Option<Rest>,
    /// How long the last wait was; 0 after a good run.
    wait: u64,
    /// When the last look was over.
    last: Option<u64>,
    newer_again: u64,
    /// The last look found that no address leads here.
    leaving: bool,
    wall: Wall,
}

/// What is said of one that ended for want of memory.
pub const TOO_MUCH: &str = "The way in from the internet was ended by too much at once: more visits \
                            than fit in the memory it gets. Your apps run on, and it is started again.";

pub fn words(state: State) -> &'static str {
    match state {
        State::Starting => "The way in from the internet is starting.",
        State::Connected => {
            "This computer is connected to Cloudflare. Whether your addresses answer from outside \
             was not tried since it connected."
        }
        State::Answering => "Your addresses on the internet lead to this computer.",
        State::OtherRules => {
            "This computer is connected to Cloudflare, but somebody changed there where this \
             tunnel leads. Daedalus did not do that: look at who can sign in to the Cloudflare \
             account."
        }
        State::FrontSilent => {
            "This computer is connected to Cloudflare, but Daedalus did not take the last visits. \
             It tries on."
        }
        State::Blocked => {
            "Nothing gets out to Cloudflare on port 7844, which the way in from the internet \
             needs: this network blocks it."
        }
        State::NeedsUpdate => {
            "Cloudflare asks for something that this version of Daedalus does not let out. The \
             way in from the internet needs an update of Daedalus."
        }
        State::Stopped => "The way in from the internet has stopped. It is started again.",
        State::WrongFile => {
            "The program for the way in from the internet is not the one Daedalus tested. It was \
             thrown away and not started."
        }
        State::NoWall => {
            "This system cannot keep the program for the way in away from your home network, so \
             it is not started."
        }
    }
}

fn why(trouble: Trouble) -> (State, &'static str) {
    match trouble {
        Trouble::Blocked => (State::Blocked, words(State::Blocked)),
        Trouble::AskingBlocked => (
            State::Blocked,
            "Nothing gets out to Cloudflare on port 443, where the way in from the internet has to \
             ask first: this network blocks it.",
        ),
        Trouble::AsksMore => (State::NeedsUpdate, words(State::NeedsUpdate)),
        Trouble::Closed => (
            State::NeedsUpdate,
            "This computer lets nothing out to where Cloudflare takes the way in from the internet \
             now. Either a firewall on it closes port 7844, or Daedalus needs an update.",
        ),
        Trouble::NoWall => (State::NoWall, words(State::NoWall)),
        Trouble::Offline => (
            State::Stopped,
            "This computer cannot find Cloudflare: it has no internet now, or this network does \
             not let it ask for names. The way in starts again when it can.",
        ),
        Trouble::Refused => (
            State::Stopped,
            "Cloudflare does not know this tunnel any more, or its key. Make the address again.",
        ),
        Trouble::NotNow => (
            State::Stopped,
            "Cloudflare did not let it in. It tries again.",
        ),
    }
}

/// How long to wait after a wait of `was`.
pub fn next_wait(was: u64, longest: u64) -> u64 {
    match was {
        0 => FIRST,
        w => w.saturating_mul(2),
    }
    .min(longest)
}

impl Keeper {
    pub fn new(wall: Wall) -> Self {
        Self {
            run: None,
            rest: None,
            wait: 0,
            last: None,
            newer_again: 0,
            leaving: false,
            wall,
        }
    }

    /// One look. None: nothing is wanted, and nothing is here.
    pub fn look(&mut self, m: &mut impl Machine) -> Option<Report> {
        let said = self.looked(m);
        // A look may take minutes, while the program comes: that is no sleep.
        self.last = Some(m.now());
        said
    }

    fn looked(&mut self, m: &mut impl Machine) -> Option<Report> {
        let now = m.now();
        let slept = self.last.is_some_and(|l| now > l + SLEPT || now < l);
        let first = self.last.is_none();
        let Some(wanted) = m.wanted() else {
            return self.away(m, now);
        };
        self.leaving = false;
        if first {
            // One from before the agent was started again: its door is gone.
            if let Err(why) = m.stop() {
                self.rest(State::Stopped, why, now, LONGEST);
            }
        }
        let Some(door) = m.door() else {
            self.end(m);
            self.rest = None;
            return Some(self.report(State::Starting, words(State::Starting)));
        };
        if slept {
            self.awake(now);
        }
        let turn = Turn { wanted, door };
        if self.run.as_ref().is_some_and(|r| r.turn != turn) {
            self.end(m);
            self.fresh();
        }
        self.follow(m, now);
        if self.run.is_none() && self.rest.as_ref().is_none_or(|r| now >= r.again) {
            self.begin(m, turn);
        }
        Some(self.said())
    }

    fn away(&mut self, m: &mut impl Machine, now: u64) -> Option<Report> {
        self.run = None;
        // What was waited for until now was a start.
        if !std::mem::replace(&mut self.leaving, true) {
            self.fresh();
        }
        if !m.there() {
            self.fresh();
            return None;
        }
        if self.rest.as_ref().is_none_or(|r| now >= r.again) {
            match m.clear() {
                Ok(()) => {
                    self.fresh();
                    return None;
                }
                Err(why) => self.rest(State::Stopped, why, now, LONGEST),
            }
        }
        Some(self.said())
    }

    /// Nothing that was waited for counts any more.
    fn fresh(&mut self) {
        (self.rest, self.wait) = (None, 0);
    }

    fn awake(&mut self, now: u64) {
        if !matches!(&self.rest, Some(r) if r.state == State::WrongFile) {
            self.fresh();
        }
        if let Some(r) = &mut self.run {
            // What is dead it notices itself, in seconds.
            r.patience = PATIENCE_AWAKE;
            if !r.answers {
                r.since = now;
            }
        }
    }

    fn end(&mut self, m: &mut impl Machine) {
        if self.run.take().is_some() {
            if let Err(why) = m.stop() {
                tracing::warn!(why, "the way in: it was not stopped");
            }
        }
    }

    fn rest(&mut self, state: State, said: String, now: u64, longest: u64) {
        self.wait = next_wait(self.wait, longest);
        let again = now + self.wait;
        self.rest = Some(Rest { state, said, again });
    }

    fn follow(&mut self, m: &mut impl Machine, now: u64) {
        let before = self.last.unwrap_or(now);
        let Some(r) = &mut self.run else { return };
        // Asked before its last lines are read, so that none is missed.
        let runs = m.runs();
        let had = r.heard.front_failed;
        m.lines().iter().for_each(|l| r.heard.line(l));
        let answers = runs && r.heard.answers();
        if r.heard.front_failed != had {
            r.front = now + FRONT;
        }
        if answers != r.answers {
            (r.answers, r.since) = (answers, now);
            if answers {
                r.patience = PATIENCE;
                r.line = before;
            }
        }
        // Opened before this line stood, it says nothing of now.
        let opened = m.opened().is_some_and(|at| at > r.line);
        r.shows = match () {
            () if !answers => State::Starting,
            () if r.heard.other_rules => State::OtherRules,
            () if now < r.front => State::FrontSilent,
            () if opened => State::Answering,
            () => State::Connected,
        };
        if answers && now >= r.since + STEADY {
            self.wait = 0;
        }
        let trouble = r.heard.trouble;
        let quiet = !answers && now >= r.since + r.patience;
        if runs && answers && now >= self.newer_again && m.newer() {
            // It goes on while the later one comes.
            match m.bring() {
                Ok(_) => {
                    self.end(m);
                    self.fresh();
                }
                Err(why) => {
                    tracing::warn!(?why, "the way in: the later version did not come");
                    self.newer_again = now + WRONG_AGAIN;
                }
            }
            return;
        }
        if runs && !quiet {
            return;
        }
        if runs {
            self.end(m);
        }
        self.run = None;
        let (state, said) = match trouble {
            _ if !runs && m.too_much() => (State::Stopped, TOO_MUCH),
            Some(trouble) => why(trouble),
            None => (State::Stopped, words(State::Stopped)),
        };
        let longest = match trouble {
            Some(Trouble::Offline) => LONGEST_OFFLINE,
            _ => LONGEST,
        };
        self.rest(state, said.into(), now, longest);
    }

    fn begin(&mut self, m: &mut impl Machine, turn: Turn) {
        let brought = m.bring();
        let now = m.now();
        let version = match brought {
            Ok(version) => version,
            Err(NotBrought::Wrong) => {
                self.rest(
                    State::WrongFile,
                    words(State::WrongFile).into(),
                    now,
                    LONGEST,
                );
                if let Some(r) = &mut self.rest {
                    r.again = now + WRONG_AGAIN;
                }
                return;
            }
            Err(NotBrought::Said(why)) => {
                return self.rest(State::Stopped, why, now, LONGEST);
            }
        };
        // What it says is read even if it did not start: the look at the wall
        // is before it.
        let started = m.start(&turn);
        let now = m.now();
        let mut heard = Heard::behind(self.wall);
        if let Err(why) = started {
            m.lines().iter().for_each(|l| heard.line(l));
            let (state, said) = match heard.trouble {
                Some(t) => (self::why(t).0, self::why(t).1.into()),
                None => {
                    tracing::warn!(why, "the way in: it did not start");
                    (State::Stopped, words(State::Stopped).into())
                }
            };
            return self.rest(state, said, now, LONGEST);
        }
        self.rest = None;
        self.run = Some(Run {
            turn,
            heard,
            since: now,
            answers: false,
            line: now,
            patience: PATIENCE,
            version,
            front: 0,
            shows: State::Starting,
        });
    }

    fn said(&self) -> Report {
        match (&self.run, &self.rest) {
            (Some(r), _) if r.answers => self.report(r.shows, words(r.shows)),
            (Some(r), _) => {
                let (state, said) = match r.heard.trouble {
                    Some(t) => why(t),
                    None => (State::Starting, words(State::Starting)),
                };
                self.report(state, said)
            }
            (None, Some(r)) => self.report(r.state, &r.said),
            (None, None) => self.report(State::Starting, words(State::Starting)),
        }
    }

    fn report(&self, state: State, said: &str) -> Report {
        Report {
            state,
            said: said.into(),
            version: self.run.as_ref().map(|r| r.version.clone()),
            wall: self.wall,
        }
    }
}
