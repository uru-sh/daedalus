//! An installed computer goes to the new name (phase 16, card 16.8): from the
//! program, the service and the folder of `called::OLD` to those of
//! `called::NEW`, by itself, cut at any point, and back by itself until the
//! last step. The steps are in steps.rs, over what a system can do (`Hands`);
//! each system's own are in `os::moving`.
//!
//! **When.** `called::ON`, in one release: the bridge. The new program is the old one
//! under its new name (on a Mac, the app inside the app), so nothing is fetched.
//! The updater's loop begins it, once this version has proved itself.
//!
//! **Goes** in the release after that one, with called.rs.

mod steps;
#[cfg(all(test, target_os = "linux"))]
mod tests;

use steps::{Mover, Times, Turn};

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};

use crate::called::{both, mine, NEW, OLD};
use crate::core::config::Config;
use crate::core::paths;
use crate::core::shared::Shared;
use crate::link::LinkKeys;

use crate::os::moving::System;
use crate::util::{LockExt, Shutdown};
use steps::{Record, Step, TRIES};

pub use crate::called::ON;

/// Between two tries.
const REST: Duration = Duration::from_secs(3600);
/// Between two looks at whether it may begin.
const LOOK: Duration = Duration::from_secs(600);
/// How long the new one answers here before it says that it works.
const STEADY: Duration = Duration::from_secs(10);

// ── where things are ──────────────────────────────────────────────────────

/// The person's folders under the new name, a link in their place. One that is
/// in use stays, and is tried at the next start.
pub fn persons_move() {
    if !ON || !mine().is_new() {
        return;
    }
    for (old, new) in crate::os::person_folders() {
        let real = std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
        if real && !new.exists() {
            if let Err(e) = crate::os::rename_and_link(&old, &new) {
                eprintln!("moving: {} stays: {e}", old.display());
            }
        }
    }
}

/// The program at `exe` to start again: the new one's, once `exe` is gone.
pub fn again(exe: PathBuf) -> PathBuf {
    let new = crate::os::moving::window();
    if !mine().is_new() && !exe.exists() && new.exists() {
        return new;
    }
    exe
}

fn mover(stop: Shutdown) -> Mover<System> {
    let hands = System {
        rest: crate::node::containers::pause,
    };
    Mover::new(places(), Times::default(), hands, stop)
}

fn places() -> crate::core::moving::Places {
    #[cfg(test)]
    if let Some(p) = AT.with_borrow(Clone::clone) {
        return p;
    }
    crate::os::moving::places()
}

#[cfg(test)]
thread_local! {
    /// Where a test has its records: a question asked of them is seen by its answer.
    static AT: std::cell::RefCell<Option<crate::core::moving::Places>> = const { std::cell::RefCell::new(None) };
}

/// Not the installed service: a development run, or a server nix built.
fn elsewhere() -> bool {
    paths::env_data_dir().ok().flatten().is_some() || crate::remove::of_the_system()
}

// ── the service ───────────────────────────────────────────────────────────

/// The first thing a start of the service does: whose turn it is. It asks for no
/// path before, because the folder may get its name here. False when it was
/// stopped before its turn came.
pub fn my_turn(stop: &Shutdown) -> bool {
    if !both() || elsewhere() {
        return true;
    }
    let mut m = mover(stop.clone());
    let turn = if mine().is_new() {
        m.new_turn()
    } else {
        m.old_turn()
    };
    turn == Turn::Work
}

/// How long until this version may be tried: it was, and did not work. None once
/// it was tried as often as it is.
fn rest_of(r: Option<&Record>, now: u64) -> Option<Duration> {
    match r.filter(|r| r.version == crate::VERSION) {
        Some(r) if r.tries >= TRIES => None,
        Some(r) if r.tries > 0 => {
            Some(REST.saturating_sub(Duration::from_secs(now.saturating_sub(r.at))))
        }
        _ => Some(Duration::ZERO),
    }
}

/// How long until this is asked again, where it is not to begin now, and why not.
fn not_yet(
    r: Option<&Record>,
    home: bool,
    shared: &Shared,
    now: u64,
) -> Option<(Duration, &'static str)> {
    let Some(rest) = rest_of(r, now) else {
        return Some((Duration::MAX, ""));
    };
    // What it goes back to is this version, once that has proved itself; and what
    // the new one is to reach is a home that this one does.
    let proved = shared.state.get().probation.is_none();
    let linked = !home || shared.link.linked();
    // A GitHub build outlives a service, but not the change of its job's name; and a
    // Mac's Claude sessions end with its window.
    let works = shared.runners.works() || shared.claude.works();
    let why = match () {
        _ if !rest.is_zero() => "it is tried again in an hour",
        _ if !proved => "this version is still being tried here",
        _ if !linked => "your home does not answer it",
        _ if works => "a build or a Claude session is at work",
        _ => return None,
    };
    Some((rest.max(LOOK), why))
}

/// The old one's side while it works, in the updater's loop, so that never both
/// put a program in place. Done: the new service is there and waits, and this
/// one is to exit, because its next start hands over. Else how long until this is
/// asked again.
pub fn go(cfg: &Config, shared: &Shared) -> Result<(), Duration> {
    if !ON || mine().is_new() || elsewhere() {
        return Err(Duration::MAX);
    }
    let mut m = mover(shared.stop.clone());
    // What a try could not take away yet.
    m.tidy();
    let r = m.record();
    if let Some((tries, why)) = r.as_ref().and_then(|r| Some((r.tries, r.why.as_ref()?))) {
        tracing::warn!(tries, why, "going to the new name did not work");
    }
    let home = LinkKeys::of(cfg).paired() || shared.link.keys().0.paired();
    let now = daedalus_core::time::unix().as_secs();
    if let Some((again, why)) = not_yet(m.record().as_ref(), home, shared, now) {
        *WAITS.lock_ok() = Some(why.into());
        return Err(again);
    }
    match m.begin(crate::VERSION, home) {
        Ok(()) => Ok(()),
        Err(e) => {
            tracing::warn!(error = %format!("{e:#}"), "this computer stays under its old name");
            *WAITS.lock_ok() = Some(format!("{e:#}"));
            Err(REST)
        }
    }
}

/// A move is going on, and nobody takes the new service for an update (session.rs).
pub fn going_on() -> bool {
    both()
        && mover(Shutdown::new())
            .record()
            .is_some_and(|r| r.step != Step::Gone)
}

/// The version stays what it is (update/): the two programs know each other's steps.
pub fn holds_updates() -> bool {
    let now = daedalus_core::time::unix().as_secs();
    both()
        && mover(Shutdown::new())
            .record()
            .is_some_and(|r| holds(&r, now))
}

/// Only while the one hands over to the other. What a try left behind, and an old
/// one that is not all gone after an hour, keep no update away.
fn holds(r: &Record, now: u64) -> bool {
    match r.step {
        Step::Handing | Step::Handed => true,
        Step::Over => now.saturating_sub(r.at) < REST.as_secs(),
        Step::Wait | Step::Back | Step::Gone => false,
    }
}

/// Why the last look did not begin a move.
static WAITS: Mutex<Option<String>> = Mutex::new(None);

/// For a person: that this computer still goes by its old name, and why. None where
/// there is nothing to go to.
pub fn stays() -> Option<String> {
    if !ON || mine().is_new() || elsewhere() {
        return None;
    }
    let waits = WAITS.lock_ok().clone();
    stays_for(mover(Shutdown::new()).record().as_ref(), waits)
}

fn stays_for(r: Option<&Record>, waits: Option<String>) -> Option<String> {
    let r = r.filter(|r| r.version == crate::VERSION && r.tries > 0);
    let why = r.and_then(|r| r.why.clone());
    let (old, new) = (OLD.app, NEW.app);
    if r.is_some_and(|r| r.tries >= TRIES) {
        let why = why.unwrap_or_else(|| "nothing says why".into());
        return Some(format!(
            "This computer stays under its old name, {old}. Going to {new} did not work \
             {TRIES} times: {why}. All else works as before, and updates still come."
        ));
    }
    let why: Vec<_> = why.into_iter().chain(waits).collect();
    (!why.is_empty()).then(|| {
        format!(
            "This computer still goes by its old name, {old}. It goes to {new} by itself once \
             it can: {}.",
            why.join("; ")
        )
    })
}

/// Whether the new one may say that it works: it answers here for a while, and its
/// home answers it.
fn answers(local_up_for: Option<Duration>, home: bool, shared: &Shared) -> bool {
    let up = local_up_for.is_some_and(|u| u >= STEADY);
    up && (!home || shared.link.linked())
}

/// The new one's side once it works: it says so, and takes the old one away
/// when that has let it.
pub struct Settling {
    on: bool,
    looked: Instant,
}

impl Settling {
    pub fn new() -> Self {
        Self {
            on: mine().is_new() && !elsewhere() && going_on(),
            looked: Instant::now(),
        }
    }

    /// Whether the old one is still there.
    pub fn tick(&mut self, local_up_for: Option<Duration>, shared: &Shared) -> bool {
        if !self.on || self.looked.elapsed() < Duration::from_secs(1) {
            return self.on;
        }
        self.looked = Instant::now();
        let mut m = mover(shared.stop.clone());
        let home = m.record().is_some_and(|r| r.home);
        if answers(local_up_for, home, shared) {
            m.works();
        }
        if !m.over() {
            return true;
        }
        self.on = false;
        // Not in the loop that keeps this computer awake.
        let _ = std::thread::Builder::new()
            .name("moving".into())
            .spawn(move || {
                while let Err(e) = m.finish() {
                    tracing::warn!(error = %format!("{e:#}"), "the old name is not all gone yet");
                    if m.stop.wait(Duration::from_secs(60)) {
                        return;
                    }
                }
                tracing::info!("this computer goes by its new name");
            });
        true
    }
}

impl Default for Settling {
    fn default() -> Self {
        Self::new()
    }
}

/// `install` is for a computer without us, or for one that has us under this name:
/// two services would take turns.
pub fn may_install() -> Result<()> {
    may_install_beside(both(), || mover(Shutdown::new()).others(mine().is_new()))
}

fn may_install_beside(on: bool, others: impl FnOnce() -> bool) -> Result<()> {
    let (me, other) = (mine(), mine().other());
    if on && others() {
        bail!(
            "this computer has {} already, which is {} under its other name: uninstall it first",
            other.app,
            me.app
        );
    }
    Ok(())
}

/// `moving put|off|clean|back`: what the service may not do itself, or only the
/// other program can. Never a person's.
pub fn verb(args: &[String]) -> Result<()> {
    use crate::os::moving as here;
    anyhow::ensure!(both(), "this release moves no computer");
    match args {
        [w] if w == "put" => here::put(),
        [w] if w == "off" => here::off(),
        [w] if w == "clean" => here::clean(),
        [w] if w == "back" => crate::node::moved::back(&paths::config_path(), &paths::data_dir()),
        _ => bail!("usage: {} moving put|off|clean|back", mine().service),
    }
}
