//! The memory of a Mac's small Linux, which follows its apps: what they say
//! they need and 0.5 GB for the Linux itself. Never less than a quarter of the
//! Mac (2 to 4 GB), never more than half of it. macOS gives memory to a Linux
//! only as it starts, so another size is another start, and every app is away
//! for it, a minute or more.
//!
//! So it changes only for what a person was told of before: it grows for a
//! change that asks for more than the apps that run, and gets smaller once an
//! app has left. A look never changes it: apps that have less than they ask
//! for run in that, and the page says so (`short`).
//!
//! All of it is arithmetic: os/macos/ does what it says.

use std::collections::BTreeSet;

use daedalus_plan::document::{App, Plan};
use serde::{Deserialize, Serialize};

use super::runner::{in_order, words, Containers, Machine, STOP};
use super::{render, ContainersReport};
use crate::node::checks::{tenths, Added, MB};

/// What the Linux, podman and the agent inside take beside the apps.
const OWN: u64 = 512;

/// All in MB.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppsMemory {
    #[cfg_attr(test, ts(type = "number"))]
    pub least: u64,
    #[cfg_attr(test, ts(type = "number"))]
    pub most: u64,
    /// What the Linux has, or starts with.
    #[cfg_attr(test, ts(type = "number"))]
    pub now: u64,
    /// What the apps that are here say they need.
    #[cfg_attr(test, ts(type = "number"))]
    pub apps: u64,
}

impl AppsMemory {
    /// Of a Mac with `mac` bytes, and nothing on it.
    #[cfg(any(target_os = "macos", test))]
    pub fn of(mac: u64) -> Self {
        let gb = mac / crate::node::checks::GB;
        let least = (gb / 4).clamp(2, 4) * 1024;
        Self {
            least,
            most: (mac / MB / 2).max(least),
            now: least,
            apps: 0,
        }
    }

    /// The same, with the size its Linux came up with last. None when the Mac
    /// did not say what it has: its size is left alone then.
    #[cfg(any(target_os = "macos", test))]
    pub fn kept(mac: Option<u64>, size: Option<u64>) -> Option<Self> {
        let all = Self::of(mac.filter(|bytes| *bytes > 0)?);
        Some(Self {
            // The folder may have come from another Mac.
            now: size.unwrap_or(all.least).clamp(all.least, all.most),
            ..all
        })
    }

    /// The most its apps can have together.
    #[cfg(any(target_os = "macos", test))]
    pub fn for_apps(&self) -> u64 {
        self.most - OWN
    }

    /// The same, as a page says it.
    #[cfg(any(target_os = "macos", test))]
    pub fn for_apps_said(&self) -> String {
        tenths(self.for_apps() * MB, false)
    }

    /// The size for apps that need `apps`.
    pub fn wanted(&self, apps: u64) -> u64 {
        (apps + OWN).min(self.most).max(self.least)
    }

    /// Whether the Linux starts again when its apps ask for `mb` more.
    pub fn grows(&self, mb: u64) -> bool {
        mb > 0 && self.wanted(self.apps + mb) > self.now
    }

    /// Whether it does once an app that had `mb` left.
    pub fn shrinks(&self, mb: u64) -> bool {
        self.wanted(self.apps.saturating_sub(mb)) < self.now
    }

    /// Its apps ask for more than they have, as the page says it.
    pub fn short(&self) -> Option<String> {
        let have = self.now.saturating_sub(OWN);
        (self.apps > have).then(|| {
            format!(
                "The apps here ask for {} of memory together and have {}.",
                tenths(self.apps * MB, true),
                tenths(have * MB, false)
            )
        })
    }
}

/// The MB an app says it needs.
pub fn needs_mb(app: &App) -> u64 {
    let limits = app.runs.values().filter_map(|r| r.limits.as_ref());
    limits.filter_map(|l| l.memory_mb).sum()
}

fn all_need(plan: &Plan) -> u64 {
    plan.apps.values().map(needs_mb).sum()
}

impl ContainersReport {
    /// Whether the other apps there are away when `app` comes, or is there and
    /// asks for `mb` from now on.
    pub fn others_wait(&self, app: &str, mb: u64) -> bool {
        let had = self.apps.iter().find(|a| a.id == app);
        let more = mb.saturating_sub(had.map_or(0, |a| a.memory));
        self.beside(app) && self.memory.as_ref().is_some_and(|m| m.grows(more))
    }

    /// Whether they are when it leaves.
    pub fn others_wait_after(&self, app: &str) -> bool {
        let had = self.apps.iter().find(|a| a.id == app);
        let memory = self.memory.as_ref().zip(had);
        self.beside(app) && memory.is_some_and(|(m, had)| m.shrinks(had.memory))
    }

    fn beside(&self, app: &str) -> bool {
        self.apps.iter().any(|a| a.id != app)
    }

    /// `app` is on its way there with a need of `mb`, and counts already.
    pub fn expect(&mut self, app: &str, mb: u64) {
        let here = self.apps.iter().any(|a| a.id == app);
        if let Some(memory) = self.memory.as_mut().filter(|_| !here) {
            memory.apps += mb;
        }
    }
}

/// What became of another size.
pub enum Resized {
    Yes,
    /// It did not start with that, and why. With the size before, it did.
    No(String),
}

impl<M: Machine> Containers<M> {
    /// The apps of `plan` that are new here, or have another image or more
    /// memory than they had, with the memory they say they need more; and what
    /// was given before and stays.
    pub(super) fn added(&self, plan: &Plan) -> (Added, u64) {
        let memory = |a: &App| needs_mb(a) * MB;
        let images =
            |a: &App| -> BTreeSet<String> { a.runs.values().map(|r| r.image.clone()).collect() };
        let (mut added, mut kept) = (Added::default(), 0);
        for (id, app) in &plan.apps {
            let had = self.state.current.as_ref().and_then(|p| p.apps.get(id));
            let (now, before) = (memory(app), had.map_or(0, memory));
            kept += now.min(before);
            if had.is_none_or(|h| images(h) != images(app)) || now > before {
                added.names.push(app.name.clone());
                added.memory += now.saturating_sub(before);
            }
        }
        (added, kept)
    }

    /// What a Mac's apps have together, and what those here need of it.
    pub fn memory(&self) -> Option<AppsMemory> {
        Some(AppsMemory {
            apps: self.state.current.as_ref().map_or(0, all_need),
            ..self.m.memory()?
        })
    }

    /// The size a Mac's small Linux needs before `plan` runs, where that is
    /// more than it has. An error when it did not start with that size before.
    pub(super) fn more(&self, plan: &Plan) -> Result<Option<u64>, String> {
        let need = all_need(plan);
        let Some(memory) = self.memory().filter(|m| need > m.apps) else {
            return Ok(None);
        };
        let want = memory.wanted(need);
        match &self.refused {
            _ if want <= memory.now => Ok(None),
            Some((mb, why)) if *mb == want => Err(why.clone()),
            _ => Ok(Some(want)),
        }
    }

    /// The small Linux grows for `plan` before its apps come up, when it asks
    /// for more than what runs: a look, and a way back, never do. Where it
    /// cannot, the change is refused.
    pub(super) fn follow(&mut self, plan: &Plan) -> Result<(), String> {
        let Some(want) = self.more(plan)? else {
            return Ok(());
        };
        let Resized::No(why) = self.resize(want)? else {
            self.refused = None;
            return Ok(());
        };
        let why = format!(
            "The apps here need {} of memory together, and this Mac could not start them with that: {}. Restart this Mac, and try again",
            tenths(want * MB, true),
            why.trim_end_matches('.')
        );
        self.refused = Some((want, why.clone()));
        Err(why)
    }

    /// An app has left: the small Linux gets what the others need, and they are
    /// waited for. What fails here undoes nothing, and the next look goes on.
    pub(super) fn smaller(&mut self) {
        let Some(plan) = self.state.current.clone() else {
            return;
        };
        // With no app left it is off soon, and starts with the least.
        let Some(memory) = self.memory().filter(|_| !plan.apps.is_empty()) else {
            return;
        };
        if !memory.shrinks(0) {
            return;
        }
        let did = self.resize(memory.wanted(memory.apps));
        if let Err(why) | Ok(Resized::No(why)) = &did {
            tracing::warn!(error = %why, "containers: an app left, and the small Linux keeps the memory it had");
        }
        let back = self.up(&plan, true);
        if let Err(e) = back.and_then(|touched| self.settle(&plan, &touched)) {
            tracing::warn!(error = %e, "containers: an app left, and the others are not all back yet");
        }
    }

    /// Another size is another start. The apps end first, each part before
    /// those it starts after: a database after the app that writes in it.
    fn resize(&mut self, mb: u64) -> Result<Resized, String> {
        let mut turns: Vec<Vec<String>> = Vec::new();
        for (id, app) in self.state.current.iter().flat_map(|p| &p.apps) {
            for (turn, (run, _)) in in_order(app).into_iter().rev().enumerate() {
                if turns.len() == turn {
                    turns.push(words(&["stop", "--ignore"]));
                }
                turns[turn].push(render::container(id, run));
            }
        }
        for stop in turns {
            if let Err(e) = self.m.podman(&stop, None, STOP) {
                tracing::warn!(error = %e, "containers: not every app ended by itself");
            }
        }
        tracing::info!(
            mb,
            "containers: the small Linux starts again with other memory"
        );
        self.m.resize(mb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::checks::GB;

    #[test]
    fn it_follows_the_apps_between_a_quarter_and_a_half() {
        // The Mac, then in MB: the least, the most, and what apps can have.
        for (mac, least, most, apps) in [
            (8, 2048, 4096, 3584),
            (16, 4096, 8192, 7680),
            (48, 4096, 24_576, 24_064),
        ] {
            let m = AppsMemory::of(mac * GB);
            assert_eq!((m.least, m.most, m.for_apps()), (least, most, apps));
            assert_eq!(m.now, least, "{mac} GB, before any app");
            assert_eq!(m.wanted(0), least);
            assert_eq!(m.wanted(least - 512), least);
            assert_eq!(m.wanted(least - 511), least + 1);
            assert_eq!(m.wanted(apps), most);
            assert_eq!(m.wanted(apps + 1), most, "never more than half");
        }
        assert_eq!(AppsMemory::of(8 * GB).for_apps_said(), "3.5 GB");
        // The least is the least where half would be less, or nothing was read.
        assert_eq!(AppsMemory::of(0).most, 2048);
        // Photos, and Photos that knows faces.
        let m = AppsMemory::of(16 * GB);
        assert_eq!((m.wanted(3200), m.wanted(5760)), (4096, 6272));
        assert_eq!(AppsMemory::of(8 * GB).wanted(3200), 3712);
    }

    #[test]
    fn a_mac_that_does_not_say_what_it_has_is_left_alone() {
        let of = |mac, size| AppsMemory::kept(mac, size).map(|m| m.now);
        assert_eq!(of(Some(8 * GB), None), Some(2048));
        assert_eq!(of(Some(8 * GB), Some(3012)), Some(3012));
        // A size from a Mac with more, or of a time with less.
        assert_eq!(of(Some(8 * GB), Some(9000)), Some(4096));
        assert_eq!(of(Some(16 * GB), Some(3012)), Some(4096));
        assert_eq!(
            (of(None, Some(3012)), of(Some(0), Some(3012))),
            (None, None)
        );
    }

    #[test]
    fn it_starts_again_only_for_another_size() {
        let mut m = AppsMemory::of(8 * GB);
        m.apps = 1000;
        assert!(!m.grows(0) && !m.grows(536) && m.grows(537));
        assert!(!m.shrinks(1000));
        assert_eq!(m.short(), None);
        (m.apps, m.now) = (3200, 3712);
        assert!(m.shrinks(3000) && !m.shrinks(0));
        // Larger than it need be, after an app that did not start.
        (m.apps, m.now) = (1000, 3712);
        assert!(!m.grows(2200) && m.shrinks(0));
        // Less than its apps ask for, as before sizes followed them: only what
        // asks for more makes it grow, and it does not for one that leaves.
        (m.apps, m.now) = (2048, 2048);
        assert!(!m.grows(0) && m.grows(1) && !m.shrinks(0));
        let said = "The apps here ask for 2 GB of memory together and have 1.5 GB.";
        assert_eq!(m.short().as_deref(), Some(said));
    }

    #[test]
    fn who_is_alone_takes_nobody_away() {
        let app = |id: &str, memory| crate::node::containers::ContainerApp {
            memory,
            ..serde_json::from_value(serde_json::json!({
                "id": id, "name": id, "waiting": null, "runs": [], "addresses": [],
            }))
            .unwrap()
        };
        // An older agent, and any computer that is no Mac.
        let mut r = ContainersReport {
            apps: vec![app("a", 500), app("b", 2000)],
            ..ContainersReport::default()
        };
        assert!(!r.others_wait("b", 9000) && !r.others_wait("c", 9000));
        assert!(!r.others_wait_after("b"));
        let (now, apps) = (3012, 2500);
        r.memory = Some(AppsMemory {
            now,
            apps,
            ..AppsMemory::of(8 * GB)
        });
        assert!(r.others_wait_after("b") && r.others_wait_after("a"));
        assert!(!r.others_wait_after("c"), "it is not there");
        assert!(r.others_wait("c", 100) && !r.others_wait("c", 0));
        // One that is there: only what it asks for more.
        assert!(!r.others_wait("b", 2000) && r.others_wait("b", 2001));
        // One that is on its way counts once.
        let mut soon = r.clone();
        soon.memory.as_mut().unwrap().now = 3512;
        assert!(!soon.others_wait("c", 500));
        soon.expect("b", 2000);
        assert!(!soon.others_wait("c", 500));
        soon.expect("d", 1);
        assert!(soon.others_wait("c", 500));
        r.apps.truncate(1);
        assert!(!r.others_wait_after("a") && !r.others_wait("a", 9000));
        r.apps.clear();
        assert!(!r.others_wait("c", 1000));
    }
}
