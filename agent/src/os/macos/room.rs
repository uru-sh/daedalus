//! Follows the Mac's free room while its apps' Linux runs, so that they never take
//! the last of it: how much is node/containers/ballast.rs's.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::linux::Linux;
use crate::node::containers::{
    ballast::{follow, STEP},
    calls::Call,
    dir,
};
use crate::os::free_at;
use crate::util::{LockExt, Shutdown};

const TURN: Duration = Duration::from_secs(1);
const ASKED: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Kept {
    /// Apps run, or are about to.
    on: bool,
    /// The Mac's free bytes that were followed last.
    last: Option<u64>,
}

/// One for the Mac. Nothing follows while `off`, and after `off` nothing of it
/// is still being done.
#[derive(Default)]
pub struct Room {
    kept: Arc<Mutex<Kept>>,
    turns: bool,
}

impl Room {
    /// Held back before the first app starts, and followed from then on.
    pub fn on(&mut self, stop: &Shutdown) {
        {
            let mut kept = self.kept.lock_ok();
            *kept = Kept {
                on: true,
                last: None,
            };
            turn(&mut kept, stop);
        }
        if !std::mem::replace(&mut self.turns, true) {
            let (kept, stop) = (self.kept.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.wait(TURN) {
                    turn(&mut kept.lock_ok(), &stop);
                }
            });
        }
    }

    pub fn off(&self) {
        self.kept.lock_ok().on = false;
    }
}

fn turn(kept: &mut Kept, stop: &Shutdown) {
    let linux = Linux::new();
    if !kept.on || !linux.running() {
        return;
    }
    let Some(mac) = free_at(Path::new(&dir())) else {
        return;
    };
    if kept.last.is_some_and(|last| last.abs_diff(mac) < STEP) {
        return;
    }
    let ask = |args: &[&str]| {
        let all = std::iter::once("unshare").chain(args.iter().copied());
        let call = Call::Podman {
            args: all.map(String::from).collect(),
            env: None,
            limit: ASKED,
        };
        let said = linux.call(&call, ASKED, &|| stop.is_stopped());
        said.map_err(String::from)
    };
    match follow(mac, ask) {
        Ok(()) => kept.last = Some(mac),
        // Asked again at the next turn: its Linux may be starting.
        Err(e) => tracing::debug!(error = %e, "containers: the Mac's free room was not followed"),
    }
}
