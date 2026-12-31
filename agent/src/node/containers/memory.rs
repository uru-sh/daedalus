//! The memory of a Mac's small Linux, which follows its apps: what they say
//! they need and 0.5 GB for the Linux itself. Never less than a quarter of the
//! Mac (2 to 4 GB), never more than half of it. macOS gives memory to a Linux
//! only as it starts, so another size is another start, and every app is away
//! for it, a minute or more.
//!
//! So it changes only for what a person was told of before: it grows for a
//! change that asks for more than the apps that run, and gets smaller after one
//! that asks for less. A look never changes it: apps that have less than they
//! ask for run in that, and the page says so (`short`).
//!
//! All of it is arithmetic: os/macos/ does what it says.

use std::collections::BTreeSet;
use std::time::Duration;

use daedalus_plan::document::{App, Plan};
use serde::{Deserialize, Serialize};

use super::runner::{in_order, words, Containers, Machine, LOOK, SETTLE, STOP};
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

    /// Whether the Linux starts again once an app that had `mb` left.
    pub fn shrinks(&self, mb: u64) -> bool {
        self.wanted(self.apps.saturating_sub(mb)) < self.now
    }

    /// What an app that has `had` may ask for, before the Linux starts again.
    fn stays(&self, had: u64) -> OthersStay {
        // What it may have beside the others. Too little is left as it is.
        let fits = (had + self.now).saturating_sub(OWN + self.apps);
        OthersStay {
            from: match self.now > self.least {
                true => had.min(fits),
                false => 0,
            },
            to: (self.now < self.most).then(|| had.max(fits)),
        }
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

/// The MB an app may ask for on a Mac while its other apps run on: with less or
/// more than this they are away for a minute or more. The page asks it, for it
/// knows the answers a person gives.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OthersStay {
    #[cfg_attr(test, ts(type = "number"))]
    from: u64,
    /// None: as much as it likes, for there is no more to give.
    #[cfg_attr(test, ts(type = "number | null"))]
    to: Option<u64>,
}

impl OthersStay {
    pub fn with(&self, mb: u64) -> bool {
        self.from <= mb && self.to.is_none_or(|to| mb <= to)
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
    /// What `app` may ask for there while the others run on.
    pub fn others_stay(&self, app: &str) -> Option<OthersStay> {
        let m = self.memory.as_ref().filter(|_| self.beside(app))?;
        Some(m.stays(self.had(app).unwrap_or(0)))
    }

    /// Whether the other apps there are away when `app` comes, or is there and
    /// asks for `mb` from now on.
    pub fn others_wait(&self, app: &str, mb: u64) -> bool {
        self.others_stay(app).is_some_and(|s| !s.with(mb))
    }

    /// Whether they are when it leaves.
    pub fn others_wait_after(&self, app: &str) -> bool {
        let memory = self.memory.as_ref().zip(self.had(app));
        self.beside(app) && memory.is_some_and(|(m, had)| m.shrinks(had))
    }

    fn had(&self, app: &str) -> Option<u64> {
        self.apps.iter().find(|a| a.id == app).map(|a| a.memory)
    }

    fn beside(&self, app: &str) -> bool {
        self.apps.iter().any(|a| a.id != app)
    }

    /// `app` is on its way there with a need of `mb`, and what it asks for more
    /// than it has counts already.
    pub fn expect(&mut self, app: &str, mb: u64) {
        let had = self.had(app).unwrap_or(0);
        if let Some(memory) = &mut self.memory {
            memory.apps += mb.saturating_sub(had);
        }
    }
}

/// Why apps that need `want` cannot run where `mb` did not start.
fn cannot(want: u64, mb: u64, why: &str) -> String {
    let with = match want == mb {
        true => "that".into(),
        false => tenths(mb * MB, true),
    };
    format!(
        "The apps here need {} of memory together, and this Mac could not start them with {with}: {}. Restart this Mac, and try again",
        tenths(want * MB, true),
        why.trim_end_matches('.')
    )
}

/// What became of another size.
pub enum Resized {
    Yes,
    /// It did not start with that, and why. With the size before, it did.
    No(String),
}

impl<M: Machine> Containers<M> {
    /// The apps of `plan` that are new here, or have an image they had not or
    /// more memory, with the memory they say they need more; and what was given
    /// before and stays.
    pub(super) fn added(&self, plan: &Plan) -> (Added, u64) {
        let memory = |a: &App| needs_mb(a) * MB;
        let images =
            |a: &App| -> BTreeSet<String> { a.runs.values().map(|r| r.image.clone()).collect() };
        let (mut added, mut kept) = (Added::default(), 0);
        for (id, app) in &plan.apps {
            let had = self.state.current.as_ref().and_then(|p| p.apps.get(id));
            let (now, before) = (memory(app), had.map_or(0, memory));
            kept += now.min(before);
            if had.is_none_or(|h| !images(app).is_subset(&images(h))) || now > before {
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
    /// more than it has. An error when it did not start with that, or with less.
    pub(super) fn more(&self, plan: &Plan) -> Result<Option<u64>, String> {
        let need = all_need(plan);
        let Some(memory) = self.memory().filter(|m| need > m.apps) else {
            return Ok(None);
        };
        let want = memory.wanted(need);
        match &self.refused {
            _ if want <= memory.now => Ok(None),
            Some((mb, why)) if want >= *mb => Err(cannot(want, *mb, why)),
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
            return Ok(());
        };
        let said = cannot(want, want, &why);
        self.refused = Some((want, why));
        Err(said)
    }

    /// The change that was kept last asks for less than what ran before it.
    pub(super) fn fell(&self) -> bool {
        let need = |p: &Option<Plan>| p.as_ref().map_or(0, all_need);
        need(&self.state.current) < need(&self.state.previous)
    }

    /// The apps ask for less: the small Linux gets what they need, and those
    /// that answered are waited for. What fails here undoes nothing, and the
    /// next look goes on.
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
        self.answered = None;
        let did = self.resize(memory.wanted(memory.apps));
        if let Err(why) | Ok(Resized::No(why)) = &did {
            tracing::warn!(error = %why, "containers: the small Linux keeps the memory it had");
        }
        if let Err(e) = self.up(&plan, true) {
            tracing::warn!(error = %e, "containers: it has less memory, and the apps are not all back yet");
        }
        self.others_back();
    }

    /// Before another size: the apps that answer now, and so have to after it.
    pub(super) fn who_answers(&mut self) {
        let mut all = BTreeSet::new();
        if let Some(plan) = self.state.current.clone() {
            all.extend(plan.apps.keys().cloned());
            all.retain(|id| self.whole(&plan, id));
        }
        self.answered = Some(all);
    }

    /// After another size: those are waited for, and one that does not answer
    /// is named (`not_back`). It takes nothing back.
    pub(super) fn others_back(&mut self) {
        let left = self.answered.take().unwrap_or_default();
        let Some(plan) = self.state.current.clone() else {
            return;
        };
        let mut left: Vec<_> = left
            .iter()
            .filter_map(|id| plan.apps.get_key_value(id))
            .collect();
        let mut waited = Duration::ZERO;
        loop {
            left.retain(|(id, _)| !self.whole(&plan, id));
            if left.is_empty() || waited >= SETTLE || self.m.stopping() {
                break;
            }
            self.m.sleep(LOOK);
            waited += LOOK;
        }
        self.missing = left.into_iter().map(|(_, a)| a.name.clone()).collect();
    }

    /// The apps that answered before their Linux had other memory, and do not
    /// now. Said once.
    pub(super) fn not_back(&mut self) -> Option<String> {
        let all = std::mem::take(&mut self.missing);
        let does = if all.len() == 1 { "does" } else { "do" };
        (!all.is_empty()).then(|| {
            format!(
                "{} answered before and {does} not yet. This Mac looks again every minute.",
                all.join(" and ")
            )
        })
    }

    /// Another size is another start. The apps end first, each part before
    /// those it starts after: a database after the app that writes in it.
    fn resize(&mut self, mb: u64) -> Result<Resized, String> {
        if self.answered.is_none() {
            self.who_answers();
        }
        self.resized = true;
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
        let grows = |m: &AppsMemory, mb| !m.stays(0).with(mb);
        m.apps = 1000;
        assert!(!grows(&m, 0) && !grows(&m, 536) && grows(&m, 537));
        assert!(!m.shrinks(1000));
        assert_eq!(m.short(), None);
        (m.apps, m.now) = (3200, 3712);
        assert!(m.shrinks(3000) && !m.shrinks(0));
        // Larger than it need be, after an app that did not start.
        (m.apps, m.now) = (1000, 3712);
        assert!(!grows(&m, 2200) && m.shrinks(0));
        // Less than its apps ask for, as before sizes followed them: only what
        // asks for more makes it grow, and it does not for one that leaves.
        (m.apps, m.now) = (2048, 2048);
        assert!(!grows(&m, 0) && grows(&m, 1) && !m.shrinks(0));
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
        // Or for less, where that is another size.
        assert!(r.others_wait("b", 100));
        r.memory.as_mut().unwrap().now = 2048;
        assert!(!r.others_wait("b", 100), "it has the least");
        r.memory.as_mut().unwrap().now = 3012;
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
