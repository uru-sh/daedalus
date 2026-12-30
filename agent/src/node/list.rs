//! The home's list (crate::list), at the computer that makes itself like it.
//!
//! **Whose.** Signed for this computer by the key that holds the home's
//! settings, as this computer knows it (node/who.rs). A home that no longer
//! holds them is not listened to, whatever it can still sign.
//!
//! **What was meant is on disk first** (`Kept`): the values where the app's
//! secrets are, then the list, then the work, then how it went. An agent cut
//! anywhere finds the line at its next start and goes on with it, which starts
//! nothing twice (`Containers::carry`). One line is worked on at a time, the
//! oldest first.
//!
//! **What stops.** An app the list has no line for any more, and no other: one
//! the home never named here is not the home's to stop.
//!
//! **It gives up** at the first no that waiting does not change, and when it was
//! cut off three times. Then the line is stuck until it changes.
//!
//! **The owner's word.** Nothing is run while apps are off here, and a list
//! never turns them on. What the home put here comes back when they are
//! turned on again (`Kept::runs`); that goes with the home (`forget`).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use daedalus_core::net::line::Asked;
use daedalus_plan::document::Plan;
use daedalus_plan::rows;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::shared::Shared;
use crate::line::talk;
use crate::list::before::{Order, Said, ORDER};
use crate::list::{
    step, Answer, Here, Images, Is, Line, List, Seen, Values, Wants, Why, Word, LIST,
};
use crate::net::Sock;
use crate::node::containers::{self, Ask, Carry};
use crate::node::front::{line, one_line};
use crate::util::{write_atomic, Access, LockExt, Shutdown};

/// Its name from when it had one order in it.
pub const FILE: &str = "orders.json";
const LOOK: Duration = Duration::from_millis(300);
/// How often a home that waits hears that it is still being done.
const ALIVE: Duration = Duration::from_secs(5);
/// How long the home has to say its list.
const SAY: Duration = Duration::from_secs(60);
/// A line that is cut off this often is given up.
const TRIES: u32 = 3;

const OFF: &str = "Its owner did not let it run apps. That is turned on at the computer itself.";
const LATER: &str = "Its data is deleted when that computer may run apps again.";

/// What became of a thing that was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    /// With what the computer says of it; may be empty.
    Done(String),
    /// It does not get there by itself.
    Not(Why),
    /// It gets there when it can.
    Waits(Why),
    /// Somebody asked something else since, so nobody knows.
    Unknown,
}

/// What the list asks of this computer.
pub trait Runs: Send + Sync {
    /// Its owner lets it run apps; since when.
    fn on(&self) -> Option<SystemTime>;
    /// It can take something to do now.
    fn free(&self) -> bool;
    fn ask(&self, carry: Carry) -> Result<u32, String>;
    /// What became of it, once it is done.
    fn answer(&self, id: u32) -> Option<Did>;
    fn doing(&self) -> Option<String>;
    /// It looked, and runs no app at all.
    fn bare(&self) -> bool;
    /// The images of an app that runs here.
    fn images(&self, app: &str) -> Option<Images>;
    /// Keep a value; whether there was none before.
    fn put_secret(&self, app: &str, name: &str, lines: &str) -> Result<bool, String>;
    fn drop_secret(&self, app: &str, name: &str);
    /// The app has folders here.
    fn keeps(&self, app: &str) -> bool;
}

/// The containers here.
pub struct Local(pub Arc<Shared>);

impl Runs for Local {
    fn on(&self) -> Option<SystemTime> {
        containers::said_on()
    }
    fn free(&self) -> bool {
        self.0.containers.free()
    }
    fn ask(&self, carry: Carry) -> Result<u32, String> {
        self.0.containers.ask(Ask::Carry(carry))
    }
    fn answer(&self, id: u32) -> Option<Did> {
        let report = self.0.containers.get().filter(|r| r.doing.is_none())?;
        let last = report.last.filter(|l| l.id >= id)?;
        Some(match (last.id == id, last.ok, last.waits) {
            (false, ..) => Did::Unknown,
            (_, true, _) => Did::Done(last.said),
            (_, _, true) => Did::Waits(Word::NoInternet.says(last.said)),
            _ => Did::Not(Word::Failed.says(last.said)),
        })
    }
    fn doing(&self) -> Option<String> {
        self.0.containers.get()?.doing
    }
    fn bare(&self) -> bool {
        self.free()
            && (self.0.containers.get()).is_some_and(|r| r.problem.is_none() && r.apps.is_empty())
    }
    fn images(&self, app: &str) -> Option<Images> {
        let report = self.0.containers.get()?;
        let app = report.apps.into_iter().find(|a| a.id == app)?;
        Some(app.images())
    }
    fn put_secret(&self, app: &str, name: &str, lines: &str) -> Result<bool, String> {
        let new = containers::secret(app, name)?.is_none();
        containers::put_secret(app, name, lines).map(|()| new)
    }
    fn drop_secret(&self, app: &str, name: &str) {
        containers::drop_secret(app, name);
    }
    fn keeps(&self, app: &str) -> bool {
        containers::keeps(app)
    }
}

/// A line of the list, and how far it is.
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    thing: String,
    since: u64,
    is: Is,
    /// Why it is stuck or waits; beside `runs`, why the last change did not come.
    #[serde(default)]
    why: Option<Why>,
    #[serde(default)]
    next: Option<String>,
    /// What is to run, until it does.
    #[serde(default)]
    plan: Option<Plan>,
    #[serde(default)]
    forget: bool,
    /// The list has no line for it any more.
    #[serde(default)]
    gone: bool,
    #[serde(default)]
    had: Option<Images>,
    /// It has another version than the line said: a person chose it here.
    #[serde(default)]
    version: Option<Images>,
    /// It never was here.
    #[serde(default)]
    fresh: bool,
    /// The values that came with it and were not here before: gone again when
    /// it does not start.
    #[serde(default)]
    brought: BTreeSet<String>,
    #[serde(default)]
    tries: u32,
}

impl Entry {
    fn new(thing: &str, since: u64, is: Is) -> Self {
        Self {
            thing: thing.into(),
            since,
            is,
            why: None,
            next: None,
            plan: None,
            forget: false,
            gone: false,
            had: None,
            version: None,
            fresh: false,
            brought: BTreeSet::new(),
            tries: 0,
        }
    }
    /// It was asked for, so something of it may be there already.
    fn begun(&self) -> bool {
        self.is.moves() && self.why.is_none() && self.tries > 0
    }
    /// It is its turn when no other is before it.
    fn due(&self) -> bool {
        self.is.moves() && self.why.is_none()
    }
    fn waits_for_internet(&self) -> bool {
        let word = self.why.as_ref().map(|w| w.word);
        self.is == Is::Coming && word == Some(Word::NoInternet)
    }
    fn carry(&self, app: &str) -> Carry {
        let this = |yes: bool| yes.then(|| app.to_string()).into_iter().collect();
        Carry {
            put: self.plan.clone().unwrap_or_else(|| containers::nothing("")),
            going: this(self.plan.is_none()),
            delete: this(self.forget),
            fresh: this(self.fresh),
            gone: this(self.gone),
            had: (self.had.clone().map(|had| (app.to_string(), had)))
                .into_iter()
                .collect(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The last list that was taken.
    number: u64,
    /// The last thing a person did here to an app of the home.
    acts: u64,
    /// Of those, what they took off and the home does not know yet.
    off: BTreeMap<String, u64>,
    /// By app.
    lines: BTreeMap<String, Entry>,
    /// What the home put here and nobody took off.
    runs: Option<Plan>,
}

impl Kept {
    fn has(&self, app: &str) -> bool {
        self.runs.as_ref().is_some_and(|p| p.apps.contains_key(app))
    }
    fn runs_not(&mut self, app: &str) {
        if let Some(plan) = &mut self.runs {
            plan.apps.remove(app);
            plan.leaves(app);
        }
        self.runs = self.runs.take().filter(|p| !p.apps.is_empty());
    }
}

/// What the home said, in a list or in the words of before.
#[derive(Clone)]
struct Heard {
    number: u64,
    heard: u64,
    /// It names all there is to be.
    whole: bool,
    lines: Vec<Line>,
    values: Values,
}

pub struct Lines {
    dir: PathBuf,
    /// This computer's key.
    me: [u8; 32],
    runs: Box<dyn Runs>,
    now: Mutex<Result<Kept, String>>,
}

static HERE: OnceLock<Arc<Lines>> = OnceLock::new();

/// The home is gone (containers/mod.rs): nothing of its list stays. The
/// file goes, and the running `Lines` reads that there is none.
pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
    if let Some(all) = HERE.get().filter(|o| o.dir == dir) {
        *all.now.lock_ok() = Ok(Kept::default());
    }
}

/// A person takes `app` off here (containers/goes.rs). What the home put here
/// is not started again before the home knows of it and says so.
pub fn taken_off(app: &str) -> Result<(), String> {
    if let Some(all) = HERE.get() {
        return all.taken_off(app);
    }
    // Before the home was listened to: `open` reads what is written now.
    let dir = containers::dir();
    match read(&dir).ok().and_then(|kept| without(&kept, app)) {
        Some(next) => write(&dir, &next),
        None => Ok(()),
    }
}

/// What a person took off here of what the home put, for the home.
pub fn off_here() -> BTreeMap<String, u64> {
    HERE.get().map(|all| all.off()).unwrap_or_default()
}

/// A name a file can have.
fn plain(name: &str) -> bool {
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"-_".contains(&b);
    (1..=64).contains(&name.len()) && name.bytes().all(fine)
}

fn read(dir: &Path) -> Result<Kept, String> {
    match std::fs::read(dir.join(FILE)) {
        Ok(b) => serde_json::from_slice(&b)
            .map_err(|e| format!("its record of what it was asked cannot be read: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(format!("its record of what it was asked: {e}")),
    }
}

fn write(dir: &Path, kept: &Kept) -> Result<(), String> {
    let text = serde_json::to_vec(kept).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir)
        .and_then(|()| write_atomic(&dir.join(FILE), &text, Access::Private))
        .map_err(|e| format!("the list was not kept: {e}"))
}

/// What there is once a person took `app` off here; None when the home did not
/// put it here.
fn without(kept: &Kept, app: &str) -> Option<Kept> {
    let mut next = kept.clone();
    if !kept.has(app) && !kept.lines.contains_key(app) {
        return None;
    }
    next.runs_not(app);
    next.acts = kept.number.max(kept.acts + 1);
    next.off.insert(app.into(), next.acts);
    if let Some(e) = next.lines.get_mut(app) {
        *e = Entry::new(&e.thing, e.since, Is::Off);
    }
    Some(next)
}

impl Lines {
    pub fn open(dir: PathBuf, me: [u8; 32], runs: Box<dyn Runs>) -> Arc<Self> {
        let now = Mutex::new(read(&dir));
        Arc::new(Self { dir, me, runs, now })
    }

    /// Those of this computer's containers.
    pub fn here(shared: &Arc<Shared>, me: [u8; 32]) -> Arc<Self> {
        let open = || Self::open(containers::dir(), me, Box::new(Local(shared.clone())));
        HERE.get_or_init(open).clone()
    }

    pub fn me(&self) -> &[u8; 32] {
        &self.me
    }

    /// What a person took off here of what the home put, and the home does not
    /// know yet.
    pub fn off(&self) -> BTreeMap<String, u64> {
        let now = self.now.lock_ok();
        now.as_ref().map(|k| k.off.clone()).unwrap_or_default()
    }

    fn keep(&self, kept: &Kept) -> Result<(), String> {
        step();
        write(&self.dir, kept)?;
        step();
        Ok(())
    }

    /// `app` was taken off by a person here. A record that cannot be read
    /// starts nothing either.
    pub fn taken_off(&self, app: &str) -> Result<(), String> {
        let mut now = self.now.lock_ok();
        let Ok(kept) = &mut *now else { return Ok(()) };
        if let Some(next) = without(kept, app) {
            self.keep(&next)?;
            *kept = next;
        }
        Ok(())
    }

    /// A list as it came, from the home whose key is `holder`. None: it is no
    /// list for this computer.
    fn take(&self, text: &str, holder: Option<[u8; 32]>) -> Option<Answer> {
        let list = match List::open(text, &self.me) {
            Ok(l) if l.computer.0 == self.me => l,
            Ok(_) => return None,
            Err(e) => {
                tracing::warn!(error = format!("{e:#}"), "list: not one");
                return None;
            }
        };
        let from = list.home.0;
        let heard = Heard {
            number: list.number,
            heard: list.heard,
            whole: true,
            lines: list.lines,
            values: list.values,
        };
        Some(self.hear_from(from, heard, holder))
    }

    /// Takes what a home said, unless it is not this computer's or not the last
    /// it said; and how all of it stands.
    fn hear_from(&self, from: [u8; 32], said: Heard, holder: Option<[u8; 32]>) -> Answer {
        let number = said.number;
        let no = |word: Word, says: &str, seen| Answer {
            number,
            why: Some(word.says(says)),
            seen,
        };
        if holder != Some(from) {
            tracing::warn!(
                number,
                "list: signed by a key that does not hold the settings"
            );
            let says = "It listens to another home, or does not know this one's new key yet.";
            return no(Word::Stranger, says, vec![]);
        }
        let mut now = self.now.lock_ok();
        let kept = match &mut *now {
            Ok(kept) => kept,
            Err(why) => return no(Word::NotRead, &format!("{why}."), vec![]),
        };
        if number < kept.number {
            let says = "It was asked something newer since. Nothing was changed.";
            return no(Word::Old, says, self.seen(kept));
        }
        if number > kept.number && kept.lines.values().any(Entry::begun) {
            let says = "It is still busy with what it was asked before.";
            return no(Word::Busy, says, self.seen(kept));
        }
        let again = number == kept.number && said.whole;
        if again && !kept.lines.values().any(Entry::waits_for_internet) {
            let (why, seen) = (None, self.seen(kept));
            return Answer { number, why, seen };
        }
        let (next, unused) = self.with(kept, said);
        if let Err(why) = self.keep(&next) {
            return no(Word::Other, &why, self.seen(kept));
        }
        *kept = next;
        // The record first: cut in between, a value nobody uses stays.
        self.drop_all(&unused);
        Answer {
            number,
            why: None,
            seen: self.seen(kept),
        }
    }

    /// `kept` once it knows what was said, and the values nobody needs then.
    fn with(&self, kept: &Kept, said: Heard) -> (Kept, Vec<(String, String)>) {
        let mut next = kept.clone();
        let mut unused = Vec::new();
        next.number = said.number;
        next.off.retain(|_, act| *act > said.heard);
        let mut named = BTreeSet::new();
        for line in &said.lines {
            let Some(app) = rows::app_of(&line.thing).filter(|app| plain(app)) else {
                tracing::warn!(thing = line.thing, "list: not an app");
                continue;
            };
            named.insert(app.to_string());
            if !said.whole {
                // An order was given by somebody who saw how it stands here.
                next.off.remove(app);
            }
            if let Some(runs) = next.runs.as_mut().filter(|p| p.apps.contains_key(app)) {
                if line.home > 0 {
                    runs.lives(app, line.home);
                }
            }
            let had = kept.lines.get(app);
            // Done here since, or worked on: a line counts once.
            if had.is_some_and(|h| h.since >= line.since && !h.waits_for_internet()) {
                continue;
            }
            let mut entry = match next.off.contains_key(app) {
                true => Entry::new(&line.thing, line.since, Is::Off),
                false => self.entry(kept, app, line, said.values.get(app)),
            };
            if entry.plan.is_none() {
                let mut brought = std::mem::take(&mut entry.brought);
                brought.extend(had.into_iter().flat_map(|h| h.brought.clone()));
                unused.extend(brought.into_iter().map(|name| (app.to_string(), name)));
            }
            next.lines.insert(app.into(), entry);
        }
        let lost: Vec<_> = match said.whole {
            true => kept.lines.keys().filter(|a| !named.contains(*a)).collect(),
            false => vec![],
        };
        for app in lost {
            let had = &kept.lines[app];
            unused.extend(had.brought.iter().map(|name| (app.clone(), name.clone())));
            if !kept.has(app) && !self.runs.keeps(app) {
                next.lines.remove(app);
            } else if !(had.gone && had.is.moves()) {
                let mut entry = Entry::new(&had.thing, said.number, Is::Leaving);
                entry.gone = true;
                next.lines.insert(app.clone(), entry);
            }
        }
        (next, unused)
    }

    /// What a line of the list that is new here asks.
    fn entry(
        &self,
        kept: &Kept,
        app: &str,
        line: &Line,
        values: Option<&BTreeMap<String, String>>,
    ) -> Entry {
        let had = kept.lines.get(app);
        let mut e = Entry::new(&line.thing, line.since, Is::Off);
        let asked = match &line.wants {
            Wants::Plan(plan) => plan,
            Wants::Stays => {
                e.is = if kept.has(app) { Is::Runs } else { Is::Off };
                return e;
            }
            Wants::Off => {
                e.is = Is::Leaving;
                e.forget = line.forget;
                return e;
            }
        };
        e.is = Is::Stuck;
        let plan = match may(app, asked, kept.runs.as_ref(), values) {
            Ok(mut plan) => {
                if line.home > 0 {
                    plan.lives(app, line.home);
                }
                plan
            }
            Err(why) => {
                e.why = Some(Word::Failed.says(why));
                return self.stands_as(kept, app, e);
            }
        };
        if self.runs.on().is_none() {
            e.why = Some(Word::NotAllowed.says(OFF));
            return self.stands_as(kept, app, e);
        }
        e.brought = had.map(|h| h.brought.clone()).unwrap_or_default();
        for (name, lines) in values.into_iter().flatten() {
            step();
            match self.runs.put_secret(app, name, lines) {
                Ok(true) => drop(e.brought.insert(name.clone())),
                Ok(false) => {}
                Err(why) => {
                    e.why = Some(Word::Failed.says(why));
                    return self.stands_as(kept, app, e);
                }
            }
        }
        e.is = Is::Coming;
        e.plan = Some(plan);
        e.had = line.had.clone();
        e.fresh = !self.runs.keeps(app) || had.is_some_and(|h| h.is.moves() && h.fresh);
        e
    }

    /// What did not start leaves what ran before it as it runs.
    fn stands_as(&self, kept: &Kept, app: &str, mut e: Entry) -> Entry {
        e.is = if kept.has(app) { Is::Runs } else { Is::Stuck };
        e
    }

    fn drop_all(&self, values: &[(String, String)]) {
        for (app, name) in values {
            self.runs.drop_secret(app, name);
        }
    }

    /// How every line stands. One that is gone from the list is not the home's
    /// any more, so nothing is said of it.
    fn seen(&self, kept: &Kept) -> Vec<Seen> {
        let all = kept.lines.iter().filter(|(_, e)| !e.gone);
        let seen = |(app, e): (&String, &Entry)| {
            let next = match e.begun() {
                true => self.runs.doing(),
                false => e.next.clone(),
            };
            let off = kept.off.get(app).map(|act| Here::Off(*act));
            Seen {
                thing: e.thing.clone(),
                of: e.since,
                is: e.is,
                next: next.or_else(|| e.is.moves().then(|| "Waiting".into())),
                why: e.why.clone(),
                here: off.or_else(|| e.version.clone().map(Here::Version)),
                keeps: self.runs.keeps(app),
            }
        };
        all.map(seen).collect()
    }

    /// The home opened a talk about what is to run here.
    pub fn asked(&self, asked: Asked, holder: Option<[u8; 32]>) {
        match asked.about.talk.as_str() {
            talk::RUN => self.talk_before(asked, holder),
            _ => self.talk(asked, holder),
        }
    }

    /// Its list, and how it stands until it is done.
    fn talk(&self, asked: Asked, holder: Option<[u8; 32]>) {
        let Ok(talk) = asked.yes() else {
            return;
        };
        let mut sock = Sock::Line(talk);
        let _ = sock.set_write_timeout(Some(SAY));
        let Ok(text) = line(&mut sock, LIST, SAY) else {
            return;
        };
        self.hear(&text, holder, &mut |answer| {
            sock.write_all(&one_line(answer)).is_ok()
        });
    }

    /// The same from a home that knows no list: one order, in its own words
    /// (list/before.rs).
    fn talk_before(&self, asked: Asked, holder: Option<[u8; 32]>) {
        let Ok(talk) = asked.yes() else {
            return;
        };
        let mut sock = Sock::Line(talk);
        let _ = sock.set_write_timeout(Some(SAY));
        let Ok(text) = line(&mut sock, ORDER, SAY) else {
            return;
        };
        let mut order = match Order::open(&text, &self.me) {
            Ok(order) => order,
            Err(e) => {
                tracing::warn!(error = format!("{e:#}"), "list: not an order");
                return;
            }
        };
        let heard = Heard {
            number: order.number,
            heard: 0,
            whole: false,
            lines: order.lines(),
            values: std::mem::take(&mut order.values),
        };
        let take = || Some(self.hear_from(order.by.0, heard.clone(), holder));
        self.follow(&take, &mut |answer| {
            let said = Said::of(&heard.lines, answer);
            sock.write_all(&one_line(&said)).is_ok()
        });
    }

    /// Takes a list and says how it stands, until nothing is left to do or
    /// nobody listens (`tell`).
    pub fn hear(
        &self,
        text: &str,
        holder: Option<[u8; 32]>,
        tell: &mut dyn FnMut(&Answer) -> bool,
    ) {
        self.follow(&|| self.take(text, holder), tell);
    }

    fn follow(&self, take: &dyn Fn() -> Option<Answer>, tell: &mut dyn FnMut(&Answer) -> bool) {
        let mut busy = true;
        let mut last: Option<(Answer, Instant)> = None;
        loop {
            // A busy computer takes it as soon as it can.
            let answer = match &last {
                Some((last, _)) if !busy => self.answer(last.number),
                _ => take(),
            };
            let Some(answer) = answer else { return };
            busy = answer.why.as_ref().is_some_and(|w| w.word == Word::Busy);
            let new = last
                .as_ref()
                .is_none_or(|(said, at)| *said != answer || at.elapsed() >= ALIVE);
            if new {
                step();
                if !tell(&answer) || !answer.goes_on() {
                    return;
                }
                last = Some((answer, Instant::now()));
            }
            std::thread::sleep(LOOK);
        }
    }

    /// How the list with this number stands; None once there is another.
    fn answer(&self, number: u64) -> Option<Answer> {
        let now = self.now.lock_ok();
        let kept = now.as_ref().ok().filter(|k| k.number == number)?;
        let (why, seen) = (None, self.seen(kept));
        Some(Answer { number, why, seen })
    }

    /// The line of `app` is done, will not be, or has to wait.
    fn finish(&self, app: &str, since: u64, did: Did) {
        let mut now = self.now.lock_ok();
        let Ok(kept) = &mut *now else { return };
        let had = kept.lines.get(app);
        let Some(had) = had.filter(|e| e.since == since && e.is.moves()) else {
            return;
        };
        let mut next = kept.clone();
        let mut e = Entry::new(&had.thing, since, had.is);
        let done = matches!(did, Did::Done(_));
        match did {
            Did::Done(said) => match &had.plan {
                Some(plan) => {
                    let mut all = plan.clone();
                    if let Some(runs) = &kept.runs {
                        all.stays(runs, &BTreeSet::new());
                    }
                    let asked = plan.apps.get(app).map(containers::images);
                    let has = self.runs.images(app);
                    e.version = has.filter(|has| Some(has) != asked.as_ref());
                    (e.is, next.runs) = (Is::Runs, Some(all));
                    e.next = Some(said).filter(|s| !s.is_empty());
                }
                None => {
                    e.is = Is::Off;
                    next.runs_not(app);
                }
            },
            Did::Not(why) => {
                e.gone = had.gone;
                e.why = Some(why);
                e = self.stands_as(kept, app, e);
            }
            Did::Waits(why) => {
                e = had.clone();
                (e.tries, e.brought) = (0, BTreeSet::new());
                e.why = Some(why);
            }
            Did::Unknown => return,
        }
        if done && had.gone {
            next.lines.remove(app);
        } else {
            next.lines.insert(app.into(), e);
        }
        // The answer first: cut in between, a value nobody uses stays.
        if let Err(e) = self.keep(&next) {
            tracing::warn!(error = %e, "list");
            return;
        }
        // The home has them until it runs, and brings them again.
        let ran = done && had.plan.is_some();
        let unused = had.brought.iter().filter(|_| !ran);
        let unused: Vec<_> = unused.map(|name| (app.to_string(), name.clone())).collect();
        *kept = next;
        self.drop_all(&unused);
    }

    /// Changes the line of `app` that has this number, on disk before it is so.
    fn note(&self, app: &str, since: u64, how: impl FnOnce(&mut Entry)) -> bool {
        let mut now = self.now.lock_ok();
        let Ok(kept) = &mut *now else { return false };
        let mut next = kept.clone();
        match next.lines.get_mut(app).filter(|e| e.since == since) {
            Some(e) => how(e),
            None => return false,
        }
        let done = self.keep(&next).is_ok();
        if done {
            *kept = next;
        }
        done
    }

    /// The oldest line there is something to do for, as far as it can be done
    /// with apps `on` or off.
    fn due(&self, kept: &Kept, on: bool) -> Option<(String, Entry)> {
        let waits = |e: &Entry| e.forget || e.gone;
        for (app, e) in &kept.lines {
            let word = e.why.as_ref().map(|w| w.word);
            // Its folders are the apps' user's, who is only there with apps on.
            if e.is == Is::Leaving && waits(e) && on != word.is_none() {
                let why = (!on).then(|| Word::NotAllowed.says(LATER));
                self.note(app, e.since, |e| (e.why, e.tries) = (why, 0));
            }
        }
        let due = kept
            .lines
            .iter()
            .filter(|(_, e)| e.due() && (on || !waits(e)));
        let (app, e) = due.min_by_key(|(_, e)| e.since)?;
        Some((app.clone(), e.clone()))
    }

    /// Makes this computer like the list, and goes on with what an agent before
    /// this one left.
    pub fn run(&self, stop: &Shutdown) {
        // The line it was asked for, and the runner's number of it.
        let mut asked: Option<(String, u64, u32)> = None;
        // The switch it brought the home's apps back for.
        let mut brought_back = None;
        while !stop.wait(LOOK) {
            let kept = match &*self.now.lock_ok() {
                Ok(kept) => kept.clone(),
                Err(_) => continue,
            };
            let on = self.runs.on();
            let Some((app, e)) = self.due(&kept, on.is_some()) else {
                asked = None;
                let runs = kept.runs.filter(|p| !p.apps.is_empty());
                if let Some(put) = runs.filter(|_| on.is_some() && brought_back != on) {
                    if self.runs.free() {
                        if self.runs.bare() {
                            tracing::info!("list: the home's apps are started again");
                            let _ = self.runs.ask(again(put));
                        }
                        brought_back = on;
                    }
                }
                continue;
            };
            if on.is_none() {
                let did = match e.plan {
                    Some(_) => Did::Not(Word::NotAllowed.says(OFF)),
                    // Nothing of it runs while apps are off.
                    None => Did::Done(String::new()),
                };
                self.finish(&app, e.since, did);
                continue;
            }
            let this = |(a, since, _): &&(String, u64, u32)| *a == app && *since == e.since;
            match asked.as_ref().filter(this).map(|(.., id)| *id) {
                Some(id) => {
                    if let Some(did) = self.runs.answer(id) {
                        // The agent goes, and the line stays for the next one.
                        if !stop.is_stopped() {
                            self.finish(&app, e.since, did);
                        }
                        asked = None;
                    }
                }
                None if !self.runs.free() => {}
                None if e.tries >= TRIES => {
                    let why = "It was cut off three times while it started. Try it again.";
                    self.finish(&app, e.since, Did::Not(Word::CutOff.says(why)));
                }
                None => {
                    if !self.note(&app, e.since, |e| e.tries += 1) {
                        continue;
                    }
                    match self.runs.ask(e.carry(&app)) {
                        Ok(id) => asked = Some((app, e.since, id)),
                        Err(why) => self.finish(&app, e.since, Did::Not(Word::Failed.says(why))),
                    }
                }
            }
        }
    }
}

/// What the home put here, as it ran.
fn again(put: Plan) -> Carry {
    let none = |app: &String| (app.clone(), Images::new());
    Carry {
        // Another version than the list said is what a person chose.
        had: put.apps.keys().map(none).collect(),
        put,
        ..Carry::default()
    }
}

/// The plan of `app` alone, when it is one that can be asked at all.
fn may(
    app: &str,
    plan: &Value,
    here: Option<&Plan>,
    values: Option<&BTreeMap<String, String>>,
) -> Result<Plan, String> {
    let plan = Plan::heard(plan, here)
        .map_err(|e| format!("{e}. Daedalus there may be older than at home."))?;
    if !plan.apps.keys().eq([app]) {
        return Err("the line has not the plan of its own app".into());
    }
    if !values.into_iter().flatten().all(|(name, _)| plain(name)) {
        return Err("the list names what cannot be a value".into());
    }
    Ok(plan)
}
