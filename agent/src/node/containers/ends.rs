//! How the parts of an app end: how often, and whether for want of memory.

use super::render;
use super::runner::{Containers, Machine};
use daedalus_plan::document::App;
use std::time::{Duration, Instant};

/// A part that ended this often in `WITHIN` is left alone for `PAUSE`:
/// podman starts it again the moment it ends, several times a second.
const CRASHES: usize = 5;
const WITHIN: Duration = Duration::from_secs(300);
const PAUSE: Duration = Duration::from_secs(60);
/// An end for want of memory is said this long.
const SAID: Duration = Duration::from_secs(24 * 60 * 60);
/// What such a part did, for a person: true at its own limit, and on a full computer.
pub(super) const TOO_MUCH: &str = "ran out of memory";

#[derive(Default)]
pub(super) struct Crashes {
    /// Podman's own count at the last look.
    pub(super) seen: Option<u32>,
    pub(super) at: Vec<Instant>,
    held: Option<Instant>,
    /// The start podman was last asked about, and whether that one runs.
    pub(super) asked: Option<(u64, bool)>,
    /// When it last ended for want of memory.
    too_much: Option<Instant>,
}

impl Crashes {
    pub(super) fn count(&mut self, restarts: u32, now: Instant) {
        let new = restarts.saturating_sub(self.seen.unwrap_or(restarts));
        self.seen = Some(restarts);
        let new = (new as usize).min(CRASHES);
        self.at.extend(std::iter::repeat_n(now, new));
    }

    /// Whether it is left alone now.
    pub(super) fn held(&mut self, now: Instant) -> bool {
        self.at.retain(|at| now.duration_since(*at) < WITHIN);
        if self.at.len() >= CRASHES {
            // Ending once after the rest is enough for the next.
            self.at = vec![now; CRASHES - 1];
            self.held = Some(now + PAUSE);
        }
        self.held.is_some_and(|until| now < until)
    }

    pub(super) fn too_much(&self, now: Instant) -> bool {
        self.too_much
            .is_some_and(|at| now.duration_since(at) < SAID)
    }
}

impl<M: Machine> Containers<M> {
    /// Which of those that started or ended since the last look had ended for
    /// want of memory.
    pub(super) fn ask_why(&mut self, new: &[(String, (u64, bool))], now: Instant) {
        for (name, (started, running)) in new {
            if !self.wanted_more(name, *started) {
                continue;
            }
            let since = Duration::from_secs(crate::who::now().saturating_sub(*started));
            let at = match running {
                true => now.checked_sub(since),
                false => Some(now),
            };
            if let (Some(at), Some(all)) = (at, self.crashes.get_mut(name)) {
                all.too_much = Some(at);
            }
        }
    }

    /// Whether the end around `at`, a time in seconds since 1970, was for want
    /// of memory. Podman's flag stays for every later end, so that end has to
    /// have been a kill too. Nothing is known of one before the computer started.
    pub(super) fn wanted_more(&mut self, name: &str, at: u64) -> bool {
        let flag = "--format={{.State.OOMKilled}}";
        let flag = self.podman(&["container", "inspect", flag, name]);
        if !flag.is_ok_and(|said| said.trim() == "true") {
            return false;
        }
        let ends = self.podman(&[
            "events",
            "--stream=false",
            &format!("--since={}", at.saturating_sub(WITHIN.as_secs())),
            &format!("--filter=container={name}"),
            "--filter=event=died",
            "--format={{.ContainerExitCode}}",
        ]);
        ends.is_ok_and(|said| said.split_whitespace().last() == Some("137"))
    }

    /// An app of which a part ended lately because it needed more memory.
    pub(super) fn too_much(&self, id: &str, app: &App) -> bool {
        let now = self.m.now();
        let mut parts = app.runs.keys().map(|run| render::container(id, run));
        parts.any(|name| self.crashes.get(&name).is_some_and(|c| c.too_much(now)))
    }
}
