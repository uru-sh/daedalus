//! An installed computer goes to the new name (phase 16, card 16.8): from the
//! program, the service and the folder of `called::OLD` to those of
//! `called::NEW`, by itself, cut at any point, and back by itself until the
//! last step. The steps are in steps.rs, over what a system can do (`Hands`);
//! each system's own are in `os::moving`.
//!
//! **When.** `ON`, in one release: the bridge. The new program is the old one
//! under its new name (on a Mac, the app inside the app), so nothing is fetched.
//! The updater's loop begins it, once this version has proved itself.
//!
//! **Goes** in the release after that one, with called.rs.

mod steps;
#[cfg(all(test, target_os = "linux"))]
mod tests;

pub use steps::{Hands, Mover, Places, Times, Turn};

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};

use crate::called::{mine, Called, NEW, OLD};
use crate::core::config::Config;
use crate::core::paths;
use crate::core::shared::Shared;
use crate::link::LinkKeys;

use crate::os::moving::System;
use crate::util::Shutdown;
use steps::{Step, TRIES};

/// This release is the bridge: a computer that has it under the old name moves.
pub const ON: bool = false;

/// Between two tries.
const REST: Duration = Duration::from_secs(3600);
/// Between two looks at whether it may begin.
const LOOK: Duration = Duration::from_secs(600);
/// How long the new one answers here before it says that it works.
const STEADY: Duration = Duration::from_secs(10);

// ── where things are ──────────────────────────────────────────────────────

/// The folder with everything on this computer in it: under the new name if it
/// is there, else under the old one. A new one without a key never hides an old
/// one that has it. With neither, it is the asker's own.
pub fn one_folder(old: PathBuf, new: PathBuf) -> PathBuf {
    let keyed = |dir: &Path| dir.join("identity.key").exists();
    let new_one = match (old.is_dir(), new.is_dir()) {
        (true, true) => keyed(&new) || !keyed(&old),
        (false, false) => mine().is_new(),
        (_, is) => is,
    };
    if new_one {
        new
    } else {
        old
    }
}

/// The same of a person's own folder in `parent`: it has no key, and moves when
/// their window or session first starts under the new name (`persons_move`).
pub fn persons(parent: &Path, name: fn(&Called) -> &'static str) -> PathBuf {
    let (old, new) = (parent.join(name(&OLD)), parent.join(name(&NEW)));
    if new.is_dir() || (mine().is_new() && !old.is_dir()) {
        new
    } else {
        old
    }
}

/// The person's folders under the new name, a link in their place. One that is
/// in use stays, and is tried at the next start.
pub fn persons_move() {
    if !mine().is_new() {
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
    Mover::new(crate::os::moving::places(), Times::default(), System, stop)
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
    if elsewhere() {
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
fn rest_of(r: Option<&steps::Record>, now: u64) -> Option<Duration> {
    match r.filter(|r| r.version == crate::VERSION) {
        Some(r) if r.tries >= TRIES => None,
        Some(r) if r.tries > 0 => {
            Some(REST.saturating_sub(Duration::from_secs(now.saturating_sub(r.at))))
        }
        _ => Some(Duration::ZERO),
    }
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
    let rest = rest_of(r.as_ref(), steps::now()).ok_or(Duration::MAX)?;
    // What it goes back to is this version, once that has proved itself; and what
    // the new one is to reach is a home that this one does.
    let home = LinkKeys::of(cfg).paired() || shared.link.keys().0.paired();
    if !rest.is_zero() || shared.state.get().probation.is_some() || home && !shared.link.linked() {
        return Err(rest.max(LOOK));
    }
    match m.begin(crate::VERSION, home) {
        Ok(()) => Ok(()),
        Err(e) => {
            tracing::warn!(error = %format!("{e:#}"), "this computer stays under its old name");
            Err(REST)
        }
    }
}

/// A move is going on: nobody takes a new version of the service for an update.
pub fn going_on() -> bool {
    let step = mover(Shutdown::new()).record().map(|r| r.step);
    step.is_some_and(|s| s != Step::Gone)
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
        let up = local_up_for.is_some_and(|u| u >= STEADY);
        if up && (!home || shared.link.linked()) {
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
    let m = mover(Shutdown::new());
    let (me, other) = (mine(), mine().other());
    let there = match me.is_new() {
        true => m.old_there(),
        false => m.passed(),
    };
    if there {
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
    match args {
        [w] if w == "put" => here::put(),
        [w] if w == "off" => here::off(),
        [w] if w == "clean" => here::clean(),
        [w] if w == "back" => crate::node::moved::back(&paths::config_path(), &paths::data_dir()),
        _ => bail!("usage: {} moving put|off|clean|back", mine().service),
    }
}
