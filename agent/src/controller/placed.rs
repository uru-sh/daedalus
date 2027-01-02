//! Which app a person wants on which computer, how it stands there, and the
//! list each computer gets of it (crate::list, Daedalus 1.0 card 18.7).
//!
//! **One home.** An app is on one computer, the one a person picked. While it
//! runs there, or its data is there, or its computer may have heard of it and
//! not answered, it is put on no other (`put`). Nothing here moves an app.
//!
//! **Where it lives** is a row of the home's table (homes.rs), and only what
//! that says is asked for: just before a computer hears for the first time that
//! it gets an app, the row says so. A choice nobody heard moves nothing, and may
//! wait for weeks: the app can live somewhere else by then, so what was asked at
//! the choice is asked once more (`may_go`). What runs or keeps its data
//! somewhere has its row there too: this record knows it first, and
//! `written_down` sees to it, but takes no app from a computer that has it.
//!
//! **What is kept** is one private file of the home's, `placed.json`: for each
//! app what is wanted of it and what its computer last said of it, for each
//! computer the number of its list, and whose each app is. A choice is on disk
//! before anything is said, and marked as sent before it is: a home cut
//! anywhere says the list again, with the same number, and the computer acts
//! on it once. A row is settled once its computer said how that choice ended.
//!
//! **What a person entered** for an app is in that file until the app runs with
//! it at the computer, and then here no more.
//!
//! **The computer that keeps the home** has a list like any other. It is said
//! to its own loop without a line (say.rs), and what it is to run is made from
//! the home's folders (own.rs). NixOS makes its own computer, so there is no
//! such list there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use daedalus_core::meeting::signed::Bytes32;
use daedalus_folders::From as Whose;
use daedalus_plan::document::Plan;
use daedalus_plan::kept;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::address::{Addresses, Opened};
use super::homes::{self, Homes, DAEDALUS};
use super::link::Registry;
use super::questions::Answers;
use crate::api::wire::NodeSummary;
use crate::list::{before, step, Answer, Disks, Here, Images, Is, Seen, Why, Word};
use crate::meeting::number;
use crate::node::containers::{self, needs_mb, ContainersReport};
use crate::node::list::Lines;
use crate::util::{write_atomic, Access, LockExt};

mod computers;
pub mod disks;
mod lives;
mod own;
mod say;
use computers::{called, foreign, is, says, summary, version};
use lives::runs_already;
pub use lives::{has, stays_on};
pub use own::Folder;

pub const FILE: &str = "placed.json";
const NUMBER: &str = "order-number";

/// The computer a person picked. The one that keeps the home is `first`
/// (homes.rs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Computer {
    pub id: String,
    pub key: Bytes32,
    pub name: String,
}

impl Computer {
    fn is_first(&self) -> bool {
        self.id == homes::FIRST
    }
}

/// What is wanted of an app, and how it stands. No `Debug`: it has what a
/// person entered.
#[derive(Clone, Serialize, Deserialize)]
struct Row {
    name: String,
    on: Computer,
    /// The person whose computers alone it may be on.
    #[serde(default)]
    only: Option<i64>,
    /// It is to run there.
    wanted: bool,
    /// As this. None where only the computer knows it (list/before.rs).
    #[serde(default)]
    plan: Option<Plan>,
    /// What it kept goes with it.
    #[serde(default)]
    delete: bool,
    #[serde(default)]
    values: BTreeMap<String, String>,
    /// Who chose it, and the number of its home then.
    #[serde(default)]
    by: String,
    #[serde(default)]
    home: Option<u32>,
    /// The number of the list this was chosen in.
    since: u64,
    /// Its computer may have heard it.
    #[serde(default)]
    sent: bool,
    /// The list is said without it: it waits, or this home refused it itself.
    #[serde(default)]
    held_back: bool,
    /// The number of the last choice whose end its computer said, and all
    /// below is how that was.
    #[serde(default)]
    done: u64,
    is: Is,
    #[serde(default)]
    why: Option<Why>,
    #[serde(default)]
    next: Option<String>,
    /// Something it kept may be there.
    #[serde(default)]
    data: bool,
    /// What runs there.
    #[serde(default)]
    images: Option<Images>,
    /// Which of its secrets a person entered and the computer has.
    #[serde(default)]
    entered: BTreeSet<String>,
    /// What it runs, to see that the catalog has another now (`mark`).
    #[serde(default)]
    mark: String,
    /// What a person said yes or no to, as it runs there; of one that does not
    /// run, what was said last.
    #[serde(default)]
    answers: Answers,
    /// The disks picked for what people bring to it, as said last.
    #[serde(default)]
    disks: Disks,
    /// The MB it says it needs; of one that is off, what it did.
    #[serde(default)]
    memory: u64,
    /// What was said since, until its computer said how that ended.
    #[serde(default)]
    asked: Option<Answers>,
    /// The plan it ran with, until then: one that is refused is not said again.
    #[serde(default)]
    was: Option<Plan>,
    /// What runs there was sent with the word that holds it back. False for all
    /// that was put there before there was one.
    #[serde(default)]
    held: bool,
    /// Its folder is not in this home any more (own.rs), so its line says no
    /// more than that.
    #[serde(default)]
    gone: bool,
}

impl Row {
    fn settled(&self) -> bool {
        self.done >= self.since
    }
    fn runs(&self) -> bool {
        self.is == Is::Runs
    }
    /// It is at its computer, or may be.
    fn is_there(&self) -> bool {
        self.runs() || self.data || (self.sent && !self.settled())
    }
    /// What was said last, whether it runs so or not.
    fn said(&self) -> &Answers {
        self.asked.as_ref().unwrap_or(&self.answers)
    }
    /// It was not started, and nothing of it is there.
    fn is_nowhere(&self) -> bool {
        self.settled() && self.is == Is::Stuck && !self.data
    }
    fn choose(&mut self, number: u64) {
        (self.since, self.sent, self.held_back) = (number, false, false);
    }
}

/// The list of one computer.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Told {
    number: u64,
    /// The last number it did all of.
    #[serde(default)]
    done: u64,
    /// Who it is for, also when nothing is in it.
    #[serde(default)]
    on: Option<Computer>,
    /// The apps the home has no more to do with there, each with the number of
    /// the list that said so first, until that computer knows.
    #[serde(default)]
    gone: BTreeMap<String, u64>,
    /// The last thing done at the computer itself that is in here.
    #[serde(default)]
    heard: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    version: u32,
    /// By the computer's ID.
    lists: BTreeMap<String, Told>,
    apps: BTreeMap<String, Row>,
    /// Whose each app is that this home has or had.
    whose: BTreeMap<String, Whose>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            version: before::VERSION,
            lists: BTreeMap::new(),
            apps: BTreeMap::new(),
            whose: BTreeMap::new(),
        }
    }
}

/// A row as the pages read it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "PlacedApp"))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub app: String,
    pub name: String,
    /// The computer's ID and its name.
    pub computer: String,
    pub computer_name: String,
    /// It is not one of the home's computers any more.
    pub gone: bool,
    /// It is on its line now.
    pub reached: bool,
    /// How it stands. A choice its computer did not hear yet is coming or
    /// leaving, and has no `next`.
    pub is: Is,
    /// Of one that runs, what is still to come, or why it stopped lately.
    pub next: Option<String>,
    pub why: Option<Why>,
    /// Its data is there.
    pub data: bool,
    /// The other apps there are away for a minute or more when it leaves, or comes back.
    pub others_wait: bool,
    /// What it kept goes with it.
    pub deleting: bool,
    /// The computer may have heard the last choice: it can be changed, not
    /// taken back.
    pub sent: bool,
    pub entered: BTreeSet<String>,
    pub mark: String,
    /// What was said last.
    pub answers: Answers,
    /// The disk picked for each folder people bring things to, as said last;
    /// one that is not named is on that computer's own.
    pub disks: Disks,
    /// What it runs with, where it runs.
    #[serde(skip)]
    pub had: Option<Answers>,
    /// It was sent with the word that holds back an app without the internet.
    #[serde(skip)]
    pub held: bool,
    /// The name its plan opens to a key.
    #[serde(skip)]
    pub opened: Option<Opened>,
    /// The person whose computers alone may have it.
    #[serde(skip)]
    pub only: Option<i64>,
    /// When this home, since it started, heard that a choice was done.
    #[serde(skip)]
    pub ended: Option<String>,
}

impl Placed {
    /// It was not started, and nothing of it is there.
    pub fn is_nowhere(&self) -> bool {
        self.is == Is::Stuck && !self.data
    }
}

/// By app: what is done now, or why it waits.
type Doing = BTreeMap<String, (Option<String>, Option<Why>)>;

/// Why an app stays at the first computer, if something of it is there; an
/// error where that cannot be seen.
pub type AtFirst = fn(&str) -> Result<Option<String>, String>;

pub struct Places {
    dir: PathBuf,
    /// Which computer each app lives on.
    pub homes: Arc<Homes>,
    /// The addresses that apps have on the internet.
    pub addresses: Arc<Addresses>,
    /// Asked where NixOS makes that computer.
    at_first: AtFirst,
    kept: Mutex<Result<Kept, String>>,
    /// What each app's computer does now, or why it waits, as it last said.
    doing: Mutex<Doing>,
    /// By app: when its computer last said that a choice was done.
    ended: Mutex<BTreeMap<String, String>>,
    /// The loop of this computer, where it keeps the home by itself.
    own: OnceLock<Arc<Lines>>,
}

/// An app to put on a computer.
pub struct Put {
    pub app: String,
    pub on: Computer,
    /// A plan with that app alone.
    pub plan: Plan,
    /// What a person entered, by the secret's name: `NAME=value` lines.
    pub values: BTreeMap<String, String>,
    /// The person whose computers alone may have it.
    pub only: Option<i64>,
    /// What the plan was made with.
    pub answers: Answers,
    /// The disks picked there, all of them.
    pub disks: Disks,
    /// Who chose it.
    pub by: String,
}

/// What an app runs, short.
pub fn mark(plan: &Plan, app: &str) -> String {
    let text = serde_json::to_vec(&plan.apps.get(app)).unwrap_or_default();
    hex::encode(&Sha256::digest(text)[..8])
}

fn read(dir: &Path) -> Result<Kept, String> {
    let no = |e: String| {
        format!("Which app is on which computer cannot be read, so nothing is changed: {e}.")
    };
    match std::fs::read(dir.join(FILE)) {
        Ok(text) => serde_json::from_slice(&text)
            .and_then(kept::read)
            .map_err(|e| no(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(no(e.to_string())),
    }
}

/// Whose each app is, as the home that has its record in `dir` wrote it down.
pub fn whose(dir: &Path) -> Result<BTreeMap<String, Whose>, String> {
    read(dir).map(|kept| kept.whose)
}

/// What is kept, where it could be read.
struct Held<'a>(MutexGuard<'a, Result<Kept, String>>);
impl Held<'_> {
    fn kept(&self) -> Result<&Kept, String> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

const NOT_THERE: &str = "This app is on no other computer.";

impl Places {
    pub fn open(dir: &Path, homes: Arc<Homes>, at_first: AtFirst) -> Arc<Self> {
        let kept = read(dir);
        if let Err(e) = &kept {
            tracing::error!(error = %e, "placed");
        }
        Arc::new(Self {
            dir: dir.into(),
            homes,
            addresses: Addresses::open(dir, crate::os::way_in::computer()),
            at_first,
            kept: Mutex::new(kept),
            doing: Mutex::default(),
            ended: Mutex::default(),
            own: OnceLock::new(),
        })
    }

    fn held(&self) -> Held<'_> {
        Held(self.kept.lock_ok())
    }

    /// On disk, and then so.
    fn keep(&self, held: &mut Held, kept: Kept) -> Result<(), String> {
        step();
        let text = kept::write(&kept).and_then(|all| serde_json::to_vec(&all));
        let text = text.map_err(|e| e.to_string())?;
        write_atomic(&self.dir.join(FILE), &text, Access::Private)
            .map_err(|e| format!("The choice was not kept: {e}."))?;
        step();
        *held.0 = Ok(kept);
        Ok(())
    }

    /// The next number of the list of `on`: above each that computer knows.
    fn next(&self, kept: &mut Kept, on: &Computer) -> Result<u64, String> {
        let number = number::next(&self.dir.join(NUMBER)).map_err(|e| format!("{e:#}"))?;
        let list = kept.lists.entry(on.id.clone()).or_default();
        list.on = Some(on.clone());
        list.number = number
            .max(list.number + 1)
            .max(list.heard.saturating_add(1));
        Ok(list.number)
    }

    /// Put an app on a computer, or again on the one it is on.
    pub fn put(&self, registry: &Registry, put: Put) -> Result<(), String> {
        if let Some(why) = foreign(registry, put.only, &put.on) {
            return Err(why);
        }
        self.chosen(put, None)
    }

    fn chosen(&self, put: Put, whose: Option<Whose>) -> Result<(), String> {
        let app = put.plan.apps.get(&put.app).ok_or("no such app")?;
        // What cannot be written down is not begun.
        let home = self.homes.table()?.of(&put.app).number;
        let mut held = self.held();
        let mut kept = held.kept()?.clone();
        let had = kept.apps.get(&put.app);
        if let Some(had) = had.filter(|r| r.on.id != put.on.id && r.is_there()) {
            return Err(format!(
                "{} is on {}, and so is its data. It stays there: Daedalus cannot move it yet.",
                had.name, had.on.name
            ));
        }
        let had = had.filter(|r| r.on.id == put.on.id).cloned();
        let mut row = had.unwrap_or_else(|| Row {
            name: String::new(),
            on: put.on.clone(),
            only: None,
            wanted: true,
            plan: None,
            delete: false,
            values: BTreeMap::new(),
            by: String::new(),
            home: None,
            since: 0,
            sent: false,
            held_back: false,
            done: 0,
            is: Is::Off,
            why: None,
            next: None,
            data: false,
            images: None,
            entered: BTreeSet::new(),
            mark: String::new(),
            answers: Answers::new(),
            disks: Disks::new(),
            memory: 0,
            asked: None,
            was: None,
            held: false,
            gone: false,
        });
        row.data = row.is_there();
        if row.settled() && row.runs() {
            row.was = row.plan.clone();
        }
        row.choose(self.next(&mut kept, &put.on)?);
        (kept.lists.entry(put.on.id.clone()).or_default().gone).remove(&put.app);
        (row.name, row.on, row.only) = (app.name.clone(), put.on, put.only);
        (row.wanted, row.delete, row.gone) = (true, false, false);
        (row.by, row.home) = (put.by, Some(home));
        row.memory = needs_mb(app);
        row.asked = Some(put.answers);
        row.disks = put.disks;
        (row.plan, row.values) = (Some(put.plan), put.values);
        if let Some(whose) = whose {
            kept.whose.insert(put.app.clone(), whose);
        }
        self.doing.lock_ok().remove(&put.app);
        kept.apps.insert(put.app, row);
        self.keep(&mut held, kept)
    }

    /// Take an app off its computer; with `delete`, what it kept goes too.
    /// A choice that no computer heard is only taken back.
    pub fn take_off(&self, app: &str, delete: bool) -> Result<(), String> {
        let mut held = self.held();
        let mut kept = held.kept()?.clone();
        let row = kept.apps.get(app).filter(|r| !r.on.is_first());
        let mut row = row.ok_or(NOT_THERE)?.clone();
        let heard = row.sent && !row.settled();
        row.data = row.is_there();
        if !row.data {
            kept.apps.remove(app);
        } else {
            row.choose(self.next(&mut kept, &row.on)?);
            (row.wanted, row.delete) = (false, delete);
            (row.plan, row.values) = (None, BTreeMap::new());
            // Nothing runs there, so there is nothing to wait for.
            if !row.runs() && !delete && !heard {
                (row.done, row.is, row.why, row.next) = (row.since, Is::Off, None, None);
            }
            kept.apps.insert(app.into(), row);
        }
        self.doing.lock_ok().remove(app);
        self.keep(&mut held, kept)
    }

    /// Forget an app whose computer left the home: it can be put on another
    /// one, where it starts empty.
    pub fn forget(&self, registry: &Registry, app: &str) -> Result<(), String> {
        let mut held = self.held();
        let mut kept = held.kept()?.clone();
        let row = kept.apps.get(app).filter(|r| !r.on.is_first());
        let row = row.ok_or(NOT_THERE)?;
        if called(registry, &row.on).is_some() {
            return Err(format!(
                "{} is still one of your computers. Take {} off it instead.",
                row.on.name, row.name
            ));
        }
        let on = row.on.clone();
        kept.apps.remove(app);
        // It has the app still, and hears otherwise if it ever comes back: by
        // then another one may have it.
        self.leaves(&mut kept, &on, app)?;
        self.keep(&mut held, kept)
    }

    /// The home has no more to do with `app` on that computer, which hears so.
    fn leaves(&self, kept: &mut Kept, on: &Computer, app: &str) -> Result<(), String> {
        let number = self.next(kept, on)?;
        let list = kept.lists.entry(on.id.clone()).or_default();
        list.gone.insert(app.into(), number);
        Ok(())
    }

    /// Why an app cannot be turned on at the first computer: another has it.
    pub fn elsewhere(&self, registry: &Registry, app: &str) -> Option<String> {
        not_here(app, self.all(registry))
    }

    /// `app` is turned on at the first computer: it lives there from now on,
    /// or this is why it cannot.
    pub fn comes_home(&self, registry: &Registry, app: &str, by: &str) -> Result<(), String> {
        // Also one that this record does not know: it can be an old one.
        let why = (self.elsewhere(registry, app)).or_else(|| runs_already(registry, app, None));
        match why {
            Some(why) => return Err(why),
            None => self.homes.moves(app, homes::FIRST, 0, by)?,
        };
        // It did not start on another computer. One that forgot so would start
        // it from the next list.
        self.change(|kept| {
            let row = kept.apps.get(app).filter(|r| !r.on.is_first());
            row.is_some_and(Row::is_nowhere) && kept.apps.remove(app).is_some()
        });
        Ok(())
    }

    /// Every app that is, or is to be, on another computer.
    pub fn all(&self, registry: &Registry) -> Result<Vec<Placed>, String> {
        self.on(registry, &registry.list())
    }

    fn on(&self, registry: &Registry, nodes: &[NodeSummary]) -> Result<Vec<Placed>, String> {
        let rows = self.held().kept()?.apps.clone();
        let line = registry.line();
        let away = |app: &str, r: &Row| {
            let node = nodes.iter().find(|n| is(n, &r.on.key))?;
            let there = says(&rows, node, app)?;
            Some(match there.apps.iter().any(|a| a.id == app) {
                true => there.others_wait_after(app),
                false => there.others_wait(app, r.memory),
            })
        };
        // What an app that runs says of its last end.
        let stopped = |on: &Computer, app: &str| {
            let node = nodes.iter().find(|n| is(n, &on.key))?;
            let apps = &node.status.as_ref()?.containers.as_ref()?.apps;
            apps.iter().find(|a| a.id == app)?.stopped.clone()
        };
        let row = |(app, r): (String, Row)| {
            let name = called(registry, &r.on);
            let (is, next, why) = self.stands(&app, &r);
            let stopped = (is == Is::Runs).then(|| stopped(&r.on, &app)).flatten();
            Placed {
                answers: r.said().clone(),
                disks: r.disks.clone(),
                had: r.runs().then(|| r.answers.clone()),
                others_wait: away(&app, &r).unwrap_or_default(),
                gone: name.is_none(),
                computer_name: name.unwrap_or_else(|| r.on.name.clone()),
                reached: line.as_ref().is_some_and(|l| l.held(&r.on.key.0).is_some()),
                is,
                next: stopped.or(next),
                why,
                data: r.data,
                deleting: !r.settled() && r.delete,
                sent: !r.settled() && r.sent,
                opened: self.addresses.of(&app, &r.on.id),
                only: r.only,
                computer: r.on.id,
                name: r.name,
                entered: r.entered,
                mark: r.mark,
                held: r.held,
                ended: self.ended.lock_ok().get(&app).cloned(),
                app,
            }
        };
        let others = rows.clone().into_iter();
        Ok(others.filter(|(_, r)| !r.on.is_first()).map(row).collect())
    }

    /// What a computer last said of its apps, for a question about `app`: the
    /// others that are on their way there count already.
    pub fn there(&self, node: &NodeSummary, app: &str) -> Option<ContainersReport> {
        says(&self.held().kept().ok()?.apps, node, app)
    }

    /// How an app stands: as its computer said, or on its way since.
    fn stands(&self, app: &str, row: &Row) -> (Is, Option<String>, Option<Why>) {
        if row.settled() {
            return (row.is, row.next.clone(), row.why.clone());
        }
        let is = if row.wanted { Is::Coming } else { Is::Leaving };
        let said = self.doing.lock_ok().get(app).cloned();
        let (next, why) = said.unwrap_or_default();
        (is, next, why)
    }

    /// Changes what is kept, if it can be read.
    fn change(&self, how: impl FnOnce(&mut Kept) -> bool) -> bool {
        let mut held = self.held();
        let Ok(mut kept) = held.kept().cloned() else {
            return false;
        };
        if !how(&mut kept) {
            return false;
        }
        let did = self.keep(&mut held, kept);
        did.map_err(|e| tracing::warn!(error = %e, "placed"))
            .is_ok()
    }

    /// What the computer said of the list with this number. Of a line that
    /// changed since, it says nothing here.
    fn heard(&self, on: &Computer, number: u64, seen: Vec<Seen>) {
        self.change(|kept| {
            let mut changed = false;
            for s in seen {
                let Some(app) = daedalus_plan::rows::app_of(&s.thing).map(String::from) else {
                    continue;
                };
                let row = kept.apps.get(&app).filter(|r| r.on.id == on.id);
                let Some(mut row) = row.cloned() else {
                    continue;
                };
                if let Some(Here::Off(act)) = s.here {
                    let list = kept.lists.entry(on.id.clone()).or_default();
                    changed |= act > list.heard;
                    list.heard = act.max(list.heard);
                }
                if s.of < row.since {
                    continue;
                }
                if s.is.moves() {
                    self.doing.lock_ok().insert(app, (s.next, s.why));
                    continue;
                }
                self.doing.lock_ok().remove(&app);
                if s.is == Is::Runs && s.why.is_none() && !row.settled() {
                    let now = crate::time::now_rfc3339();
                    self.ended.lock_ok().insert(app.clone(), now);
                }
                let was = (row.done, row.is, row.wanted, row.data, row.images.clone());
                settle(&mut row, s);
                changed |= was != (row.done, row.is, row.wanted, row.data, row.images.clone());
                if row.wanted || row.data {
                    kept.apps.insert(app, row);
                } else {
                    kept.apps.remove(&app);
                }
            }
            // Nothing more is heard of one that is gone.
            let mut its = (kept.apps.values()).filter(|r| r.on.id == on.id && !r.gone);
            let all = its.all(|r| r.settled() || r.held_back);
            let list = kept.lists.entry(on.id.clone()).or_default();
            if all && list.number == number && list.done != number {
                (list.done, changed) = (number, true);
                list.gone.clear();
            }
            changed
        });
    }

    /// What a person took off at the computer itself: `left`, each app with the
    /// number of the list that computer had then or a higher one, and those
    /// whose data is still there. One with a newer choice waits for the talk
    /// about that: there the computer has the last word.
    pub fn left_there(&self, on: &str, left: &BTreeMap<String, u64>, keeps: &[String]) {
        self.change(|kept| {
            let mut changed = false;
            let mut heard = 0;
            let mut acts: Vec<_> = left.iter().collect();
            acts.sort_by_key(|(_, act)| **act);
            for (app, act) in acts {
                let row = kept.apps.get_mut(app).filter(|r| r.on.id == on);
                match row {
                    Some(r) if r.wanted && !r.settled() => break,
                    Some(r) if r.wanted && *act >= r.since => {
                        tracing::info!(app, computer = on, "placed: taken off at its computer");
                        (r.wanted, r.is) = (false, Is::Off);
                        (r.why, r.next, r.plan) = (None, None, None);
                        r.data = keeps.contains(app);
                        if !r.data {
                            kept.apps.remove(app);
                        }
                        changed = true;
                    }
                    _ => {}
                }
                heard = *act;
            }
            let list = kept.lists.entry(on.into()).or_default();
            changed |= heard > list.heard;
            list.heard = heard.max(list.heard);
            changed
        });
    }

    /// What the computers say was taken off at them.
    fn hear(&self, registry: &Registry) {
        for node in registry.list() {
            let apps = node.status.as_ref().and_then(|s| s.containers.as_ref());
            if let Some(apps) = apps.filter(|c| !c.left.is_empty()) {
                self.left_there(&node.id, &apps.left, &apps.kept);
            }
        }
        if let Some(own) = self.own.get() {
            let left = own.off();
            let keeps = left.keys().filter(|app| containers::keeps(app));
            let keeps: Vec<_> = keeps.cloned().collect();
            if !left.is_empty() {
                self.left_there(homes::FIRST, &left, &keeps);
            }
        }
    }
}

/// The computer's last word on a choice.
fn settle(row: &mut Row, s: Seen) {
    // The word on a choice that has ended is another only with what was done
    // there.
    let ran = s.is == Is::Runs && s.why.is_none();
    if ran && !row.settled() {
        row.entered.extend(row.values.keys().cloned());
        let plan = row.plan.as_ref();
        let app = plan.and_then(|p| p.apps.values().next());
        if let Some((plan, id)) = plan.and_then(|p| Some((p, p.apps.keys().next()?))) {
            row.mark = mark(plan, id);
        }
        row.held = app.map_or(row.held, |a| a.runs.values().any(|r| r.without_internet));
        row.images = app.map(containers::images).or(row.images.take());
    }
    row.values.clear();
    // After a change that was refused it runs on with the answers of before.
    let as_before = s.is == Is::Runs && s.why.is_some();
    let was = row.was.take();
    if as_before && !row.settled() {
        let ran = was.iter().flat_map(|p| p.apps.values());
        row.memory = ran.map(needs_mb).sum();
        row.plan = was;
    }
    if let Some(asked) = row.asked.take().filter(|_| !as_before) {
        row.answers = asked;
    }
    if let Some(Here::Version(images)) = s.here {
        row.images = Some(images);
    }
    // It is off there, whatever an older record of this home says of it.
    if s.is == Is::Off {
        (row.wanted, row.plan) = (false, None);
    }
    (row.done, row.is, row.why, row.next) = (row.since, s.is, s.why, s.next);
    row.data = row.runs() || s.keeps;
}

/// A record that cannot be read may say anything: then no app is turned on, or
/// it could run twice, here with no data.
pub(crate) fn not_here(app: &str, record: Result<Vec<Placed>, String>) -> Option<String> {
    let there = match record {
        Err(why) => return Some(why),
        Ok(all) => all.into_iter().find(|p| p.app == app && !p.is_nowhere())?,
    };
    let (name, on) = (there.name, there.computer_name);
    Some(format!(
        "{name} is on {on}, and an app is on one computer. Delete it there first."
    ))
}

#[cfg(test)]
mod tests;
