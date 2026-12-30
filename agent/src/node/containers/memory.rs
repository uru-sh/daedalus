//! The memory of a Mac's small Linux, which follows its apps: what they say
//! they need and 0.5 GB for the Linux itself. Never less than a quarter of the
//! Mac (2 to 4 GB), never more than half of it. macOS gives memory to a Linux
//! only as it starts, so another size is another start, and every app is away
//! for that moment. All of it is arithmetic: os/macos/ does what it says.

use std::collections::BTreeSet;

use daedalus_plan::document::{App, Plan};
use serde::{Deserialize, Serialize};

use super::runner::{Containers, Machine};
use super::ContainersReport;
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

    /// Whether the Linux starts again for one more app that needs `mb`.
    pub fn grows(&self, mb: u64) -> bool {
        self.wanted(self.apps + mb) > self.now
    }

    /// Whether it does once an app that had `mb` leaves.
    pub fn shrinks(&self, mb: u64) -> bool {
        self.wanted(self.apps.saturating_sub(mb)) != self.now
    }
}

/// The MB an app says it needs.
pub fn needs_mb(app: &App) -> u64 {
    let limits = app.runs.values().filter_map(|r| r.limits.as_ref());
    limits.filter_map(|l| l.memory_mb).sum()
}

impl ContainersReport {
    /// Whether the other apps there are away for a moment when `app` leaves, or
    /// comes where it does not run, with a need of `mb`.
    pub fn others_wait(&self, app: &str, mb: u64) -> bool {
        let Some(memory) = &self.memory else {
            return false;
        };
        let here = self.apps.iter().find(|a| a.id == app);
        self.apps.iter().any(|a| a.id != app)
            && here.map_or_else(|| memory.grows(mb), |a| memory.shrinks(a.memory))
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
        let apps = self.state.current.iter().flat_map(|p| p.apps.values());
        Some(AppsMemory {
            apps: apps.map(needs_mb).sum(),
            ..self.m.memory()?
        })
    }

    /// Give a Mac's small Linux what the apps of `plan` need. True: it was
    /// started again, so no app is up. It gets smaller only as an app leaves:
    /// one that did not start is tried again, and that takes no other away twice.
    fn fit(&mut self, plan: &Plan, leaves: bool) -> Result<bool, String> {
        self.short = None;
        let Some(memory) = self.m.memory().filter(|_| !plan.apps.is_empty()) else {
            return Ok(false);
        };
        let want = memory.wanted(plan.apps.values().map(needs_mb).sum());
        let enough = want <= memory.now;
        if want == memory.now || (enough && !leaves) {
            return Ok(false);
        }
        if let Some((_, why)) = self.refused.as_ref().filter(|(mb, _)| *mb == want) {
            return if enough { Ok(false) } else { Err(why.clone()) };
        }
        tracing::info!(
            from = memory.now,
            to = want,
            "containers: the small Linux starts again with other memory"
        );
        let Resized::No(why) = self.m.resize(want)? else {
            self.refused = None;
            return Ok(true);
        };
        tracing::warn!(want, error = %why, "containers: it did not start with that, and has what it had");
        let why = format!(
            "The apps here need {} of memory together, and this Mac could not start them with that: {}",
            tenths(want * MB, true),
            why.trim_end_matches('.')
        );
        self.refused = Some((want, why.clone()));
        if enough {
            Ok(true)
        } else {
            Err(why)
        }
    }

    /// An app left: the small Linux gets what the others need, and they are
    /// waited for. What fails here is put right at the next look.
    pub(super) fn smaller(&mut self) {
        let Some(plan) = self.state.current.clone() else {
            return;
        };
        let did = self.fit(&plan, true).and_then(|again| {
            if !again {
                return Ok(());
            }
            let touched = self.up(&plan, true)?;
            self.settle(&plan, &touched)
        });
        if let Err(e) = did {
            tracing::warn!(error = %e, "containers: an app left, and the others are not all back yet");
        }
    }

    /// The small Linux follows `plan` before its apps come up. Where it
    /// cannot, a change (`wait`) is refused; what ran already runs in what there
    /// is, and the page says why.
    pub(super) fn follow(&mut self, plan: &Plan, wait: bool) -> Result<(), String> {
        let gone = |id: &String| !plan.apps.contains_key(id);
        let mut had = self.state.current.iter().flat_map(|p| p.apps.keys());
        let leaves = wait && had.any(gone);
        if let Err(why) = self.fit(plan, leaves) {
            if wait || self.m.stopping() {
                return Err(why);
            }
            self.short = Some(format!("{why}."));
        }
        Ok(())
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
    fn it_starts_again_only_for_another_size() {
        let mut m = AppsMemory::of(8 * GB);
        m.apps = 1000;
        assert!(!m.grows(0) && !m.grows(536) && m.grows(537));
        assert!(!m.shrinks(1000));
        (m.apps, m.now) = (3200, 3712);
        assert!(m.shrinks(3000) && !m.shrinks(0));
        // Larger than it need be, after an app that did not start.
        (m.apps, m.now) = (1000, 3712);
        assert!(!m.grows(2200) && m.shrinks(0));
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
        assert!(!r.others_wait("b", 0) && !r.others_wait("c", 9000));
        let (now, apps) = (3012, 2500);
        r.memory = Some(AppsMemory {
            now,
            apps,
            ..AppsMemory::of(8 * GB)
        });
        assert!(r.others_wait("b", 0) && r.others_wait("a", 0));
        assert!(r.others_wait("c", 100) && !r.others_wait("c", 0));
        r.apps.truncate(1);
        assert!(!r.others_wait("a", 0));
        r.apps.clear();
        assert!(!r.others_wait("c", 1000));
    }
}
