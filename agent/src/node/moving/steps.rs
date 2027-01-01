//! The seven steps, for either side, over what a system can do.
//!
//! Two records in the new program's folder, which never moves and which only
//! root or Administrators write. `move.json` says whose turn it is: the old
//! one's word, until the new one is alone. `answer.json` is the new one's: I
//! wait, I work. Each takes the other's place whole (`write_atomic`), so a
//! power cut leaves one step or the next.
//!
//! | record    | works | a start of the old one            | a start of the new one |
//! |-----------|-------|-----------------------------------|------------------------|
//! | none      | old   | works                             | waits while the old one is registered |
//! | `wait`    | old   | works, and begins again           | says its version, waits |
//! | `handing` | old   | stops the apps, lets go, renames  | waits |
//! | `handed`  | new   | watches two minutes               | works, and says so |
//! | `back`    | old   | takes the new one away, works     | waits |
//! | `gone`    | old   | works                             | waits |
//! | `over`    | new   | waits to be taken away            | takes it away |
//!
//! Whoever works holds the lock in the data folder besides (service/mod.rs), and
//! the lock goes with the folder: were a record ever wrong, one of two works.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use daedalus_core::time::unix;
use serde::{Deserialize, Serialize};

use crate::core::moving::{the_folder, Hands, Places};
use crate::util::{power_cut, write_atomic, Access, Shutdown};

/// How often one release is tried before it is left alone.
pub const TRIES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Wait,
    Handing,
    Handed,
    Back,
    Gone,
    Over,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub step: Step,
    /// The new one's.
    pub version: String,
    /// How often this version was tried and did not work.
    pub tries: u32,
    /// When this was written, in seconds of 1970.
    pub at: u64,
    /// The hand-over began: met again, it was cut.
    #[serde(default)]
    pub begun: bool,
    /// The old one has a home, which is to answer the new one too.
    #[serde(default)]
    pub home: bool,
    /// Why the last try did not work: the old one's log says it.
    #[serde(default)]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Answer {
    version: String,
    works: bool,
}

pub struct Times {
    /// The new service has this long to say its version.
    pub says: Duration,
    /// And this long to say that it works.
    pub watch: Duration,
    /// The lock, and a folder that is still open.
    pub lock: Duration,
    pub look: Duration,
    /// What is to be free before it begins: a copy of the programs, and what the
    /// computer goes on writing meanwhile.
    pub room: u64,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            says: Duration::from_secs(60),
            watch: Duration::from_secs(120),
            lock: Duration::from_secs(60),
            look: Duration::from_millis(500),
            room: 1 << 30,
        }
    }
}

/// What a start does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Work,
    /// It was asked to stop.
    Stop,
}

pub struct Mover<H> {
    at: Places,
    times: Times,
    hands: H,
    pub stop: Shutdown,
}

/// A folder that is a disk of its own keeps its name: only its disk's could change.
#[cfg(unix)]
fn own_disk(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let of = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    let link = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_symlink());
    !link && of(dir) != dir.parent().and_then(of)
}
/// Mounted in a folder, a disk is a kind of link here, and moves as one.
#[cfg(not(unix))]
fn own_disk(_dir: &Path) -> bool {
    false
}

impl<H: Hands> Mover<H> {
    pub fn new(at: Places, times: Times, hands: H, stop: Shutdown) -> Self {
        Self {
            at,
            times,
            hands,
            stop,
        }
    }

    /// The service of the other name is this computer's, so none of this name may
    /// be put beside it. Not its folder: that stays with what a person kept.
    pub fn others(&self, new: bool) -> bool {
        match new {
            true => self.hands.old_there(),
            false => self.over() && self.hands.new_there(),
        }
    }

    fn file(&self) -> PathBuf {
        self.at.records.join("move.json")
    }

    fn answer_file(&self) -> PathBuf {
        self.at.records.join("answer.json")
    }

    pub fn record(&self) -> Option<Record> {
        serde_json::from_slice(&std::fs::read(self.file()).ok()?).ok()
    }

    fn answer(&self) -> Option<Answer> {
        serde_json::from_slice(&std::fs::read(self.answer_file()).ok()?).ok()
    }

    fn keep(&self, r: &Record, step: Step) -> Result<Record> {
        let r = Record {
            step,
            at: unix().as_secs(),
            ..r.clone()
        };
        let text = serde_json::to_vec_pretty(&r)?;
        write_atomic(&self.file(), &text, Access::Mode(0o644))
            .context("writing down where the move is")?;
        power_cut();
        Ok(r)
    }

    fn say(&self, version: &str, works: bool) {
        let a = Answer {
            version: version.into(),
            works,
        };
        if self.answer().as_ref() == Some(&a) {
            return;
        }
        let said = serde_json::to_vec(&a)
            .map_err(io::Error::other)
            .and_then(|t| write_atomic(&self.answer_file(), &t, Access::Mode(0o644)));
        if let Err(e) = said {
            eprintln!("moving: the answer was not written: {e}");
        }
    }

    fn forget_answer(&self) -> Result<()> {
        gone(&self.answer_file())
    }

    fn folder(&self) -> PathBuf {
        the_folder(self.at.old.clone(), self.at.new.clone())
    }

    /// The old place leads to the new one: for a program that knows only that
    /// one, Santree's above all. Whoever starts first after a cut makes it.
    fn link(&mut self) {
        if self.folder() != self.at.new || std::fs::symlink_metadata(&self.at.old).is_ok() {
            return;
        }
        if let Err(e) = self.hands.link(&self.at.new, &self.at.old) {
            eprintln!("moving: no link at {}: {e}", self.at.old.display());
        }
        power_cut();
    }

    /// Until `so`; None when it never was, and an error when asked to stop.
    fn until<T>(
        &mut self,
        limit: Duration,
        mut so: impl FnMut(&mut Self) -> Option<T>,
    ) -> Result<Option<T>, Turn> {
        let end = Instant::now() + limit;
        loop {
            if let Some(t) = so(self) {
                return Ok(Some(t));
            }
            if Instant::now() >= end {
                return Ok(None);
            }
            if self.stop.wait(self.times.look) {
                return Err(Turn::Stop);
            }
        }
    }

    // ── the old one ───────────────────────────────────────────────────────

    /// Step 2, while this one works: the new service beside it, which says its
    /// version. An error leaves nothing of the new one.
    pub fn begin(&mut self, version: &str, home: bool) -> Result<()> {
        let tries = self.record().filter(|r| r.version == version);
        let r = Record {
            step: Step::Wait,
            version: version.into(),
            tries: tries.map_or(0, |r| r.tries),
            at: 0,
            begun: false,
            home,
            why: None,
        };
        self.room()?;
        self.hands.folder()?;
        self.forget_answer()?;
        // Before it can start: without a word it could take the turn.
        self.keep(&r, Step::Wait)?;
        let put = self.hands.put();
        power_cut();
        let said = match put {
            Ok(()) => self.waits(version),
            Err(e) => Err(e),
        };
        if let Err(e) = said {
            let why = Some(format!("{e:#}"));
            self.take_away(&Record { why, ..r }, true);
            return Err(e);
        }
        self.keep(&r, Step::Handing)?;
        Ok(())
    }

    fn room(&self) -> Result<()> {
        for dir in [&self.at.records, &self.at.old, &self.at.new] {
            let free = crate::os::free_at(dir).unwrap_or(u64::MAX);
            if free < self.times.room {
                bail!(
                    "the disk of {} is almost full: {} MB free",
                    dir.display(),
                    free >> 20
                );
            }
        }
        Ok(())
    }

    fn waits(&mut self, version: &str) -> Result<()> {
        let limit = self.times.says;
        match self.until(limit, |m| m.answer()) {
            Ok(Some(a)) if a.version == version => Ok(()),
            Ok(Some(a)) => bail!("the new service says {}, not {version}", a.version),
            Ok(None) => bail!("the new service did not start"),
            Err(_) => bail!("stopped"),
        }
    }

    /// Whose turn it is, for a start of the old one. It comes back only to work,
    /// or when it is stopped.
    pub fn old_turn(&mut self) -> Turn {
        loop {
            let Some(r) = self.record() else {
                return Turn::Work;
            };
            let next = match r.step {
                Step::Wait | Step::Gone => return Turn::Work,
                Step::Back => {
                    self.take_away(&r, true);
                    return Turn::Work;
                }
                Step::Handing if r.begun => self.again(&r, "it was cut".into()),
                Step::Handing => self.hand(&r),
                Step::Handed => match self.watch(&r) {
                    Ok(true) => self.keep(&r, Step::Over).map(drop),
                    Ok(false) => match self.take_back(&r) {
                        Ok(true) => return Turn::Work,
                        taken => taken.map(drop),
                    },
                    Err(turn) => return turn,
                },
                // The new one stops this one, and takes it away.
                Step::Over => match self.stop.wait(Duration::from_secs(1)) {
                    true => return Turn::Stop,
                    false => Ok(()),
                },
            };
            if let Err(e) = next {
                eprintln!("moving: {e:#}");
                // A full disk, above all. The new one waits until it is told, and it
                // is not: this one works, and tries again later.
                if r.step == Step::Handing {
                    return Turn::Work;
                }
                if self.stop.wait(self.times.look) {
                    return Turn::Stop;
                }
            }
        }
    }

    /// The hand-over did not end well: this one works on, and it is tried again.
    fn again(&mut self, r: &Record, why: String) -> Result<()> {
        self.link();
        let r = Record {
            begun: false,
            tries: r.tries + 1,
            why: Some(why),
            ..r.clone()
        };
        let step = match r.tries < TRIES {
            true => Step::Wait,
            false => Step::Back,
        };
        self.keep(&r, step).map(drop)
    }

    /// Steps 3 and 4.
    fn hand(&mut self, r: &Record) -> Result<()> {
        let r = self.keep(
            &Record {
                begun: true,
                ..r.clone()
            },
            Step::Handing,
        )?;
        if let Err(e) = self.let_go(&r) {
            return self.again(&r, format!("{e:#}"));
        }
        Ok(())
    }

    pub(super) fn let_go(&mut self, r: &Record) -> Result<()> {
        let mut lock = Some(self.own_lock()?);
        let rested = self.hands.rest();
        rested.map_err(|e| anyhow::anyhow!("the apps did not stop: {e}"))?;
        power_cut();
        if self.at.open_blocks {
            lock = None;
        }
        self.rename()?;
        self.keep(r, Step::Handed)?;
        drop(lock);
        Ok(())
    }

    fn own_lock(&mut self) -> Result<std::fs::File> {
        let limit = self.times.lock;
        let lock = self.until(limit, |m| m.hands.lock().ok().flatten());
        lock.ok()
            .flatten()
            .context("another service holds the lock")
    }

    /// The folder under its new name, in one step, and the link in its place.
    fn rename(&mut self) -> Result<()> {
        let (old, new) = (self.at.old.clone(), self.at.new.clone());
        if self.folder() == old && old.exists() && !own_disk(&old) {
            let limit = self.times.lock;
            let mut why = None;
            let moved = self.until(limit, |m| {
                let e = crate::os::rename_and_link(&old, &new).err();
                // Something still has a file of it open.
                let retry = e.is_some() && m.at.open_blocks;
                why = e;
                (!retry).then_some(())
            });
            if let Some(e) = why {
                return Err(e).with_context(|| {
                    format!("{} did not become {}", old.display(), new.display())
                });
            }
            if moved.is_err() {
                bail!("stopped");
            }
            #[cfg(unix)]
            for dir in [old.parent(), new.parent()].into_iter().flatten() {
                if let Ok(d) = std::fs::File::open(dir) {
                    let _ = d.sync_all();
                }
            }
            power_cut();
        }
        self.link();
        Ok(())
    }

    /// Step 6: whether the new one said that it works.
    fn watch(&mut self, r: &Record) -> Result<bool, Turn> {
        self.link();
        let limit = self.times.watch;
        let works = Answer {
            version: r.version.clone(),
            works: true,
        };
        let said = self.until(limit, |m| (m.answer() == Some(works.clone())).then_some(()))?;
        Ok(said.is_some())
    }

    /// It did not: this one again. Only with the lock, so never beside it. True
    /// where this one works and could not write it down.
    fn take_back(&mut self, r: &Record) -> Result<bool> {
        let r = &Record {
            why: Some("the new service did not say that it works".into()),
            ..r.clone()
        };
        // Nothing is stopped where nothing can be written: with a full disk the
        // new one may work and not be able to say so. Then it has the lock.
        if let Err(e) = self.keep(r, Step::Handed) {
            return match self.hands.lock() {
                Ok(Some(_)) => self.unwritten(&e),
                _ => Err(e),
            };
        }
        let stopped = self.hands.stop_new();
        power_cut();
        let lock = stopped.and_then(|()| self.own_lock());
        match lock {
            Ok(_lock) => {
                if let Err(e) = self.hands.words_back() {
                    eprintln!("moving: {e:#}");
                }
                match self.keep(r, Step::Back) {
                    Ok(_) => Ok(false),
                    Err(e) => self.unwritten(&e),
                }
            }
            Err(e) => {
                // Then the new one is to work, and is watched again.
                self.hands.put()?;
                Err(e)
            }
        }
    }

    fn unwritten(&self, e: &anyhow::Error) -> Result<bool> {
        eprintln!("moving: this one works all the same: {e:#}");
        Ok(true)
    }

    /// While this one works: what a try left. Met at work with the turn given away,
    /// this one could not write that it took it back. A hand-over that was cut is
    /// counted already.
    pub fn tidy(&mut self) {
        let left = |r: &Record| !matches!(r.step, Step::Gone | Step::Over);
        if let Some(r) = self.record().filter(left) {
            self.take_away(&r, r.step != Step::Wait);
        }
    }

    /// Nothing of the new one is left but how often it was tried, this time with it
    /// where `counts`.
    fn take_away(&mut self, r: &Record, counts: bool) {
        // Said first: it is not to work, whatever becomes of the rest.
        let said = self.keep(r, Step::Back);
        power_cut();
        let off = said.and_then(|r| {
            self.hands.off()?;
            power_cut();
            self.forget_answer()?;
            let r = Record {
                tries: r.tries + u32::from(counts),
                begun: false,
                ..r
            };
            self.keep(&r, Step::Gone)
        });
        if let Err(e) = off {
            eprintln!("moving: the new service is not all gone yet: {e:#}");
        }
    }

    // ── the new one ───────────────────────────────────────────────────────

    /// Whose turn it is, for a start of the new one. Until then it touches no data.
    pub fn new_turn(&mut self) -> Turn {
        loop {
            let r = self.record();
            match r.as_ref().map(|r| r.step) {
                Some(Step::Handed | Step::Over) => {
                    self.link();
                    // Were the old one at work all the same, this one is not.
                    if !matches!(self.hands.lock(), Ok(None)) {
                        return Turn::Work;
                    }
                }
                None if !self.hands.old_there() => return Turn::Work,
                Some(Step::Wait | Step::Handing) => self.say(crate::VERSION, false),
                _ => {}
            }
            if self.stop.wait(self.times.look) {
                return Turn::Stop;
            }
        }
    }

    /// Step 5 is done.
    pub fn works(&self) {
        if let Some(r) = self.record().filter(|r| r.step == Step::Handed) {
            self.say(&r.version, true);
        }
    }

    pub fn over(&self) -> bool {
        self.record().is_none_or(|r| r.step == Step::Over)
    }

    /// Step 7. The record is the last to go: cut before, it is done again.
    pub fn finish(&mut self) -> Result<()> {
        if self.record().is_none() {
            return Ok(());
        }
        self.link();
        self.hands.clean()?;
        power_cut();
        self.forget_answer()?;
        gone(&self.file())
    }
}

fn gone(file: &Path) -> Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", file.display()))
        }
        _ => {
            power_cut();
            Ok(())
        }
    }
}
