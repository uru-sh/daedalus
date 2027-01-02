//! What a computer says of its apps.

use std::collections::BTreeMap;

use daedalus_plan::document::Runner;
use serde::{Deserialize, Serialize};

use super::runner::{Containers, Machine};
use super::{copies, disks, ends, full, needs_mb, notes, tested};
use super::{AppLibrary, AppsDisk, AppsMemory, ContainersLast};
use crate::node::checks;
use crate::os::brought::Beside;

/// Apps on this machine, as its page and `containers status` show them.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContainersReport {
    pub on: bool,
    /// The home may put apps here (node/list.rs); an older agent says
    /// nothing of it.
    #[serde(default)]
    pub takes_orders: bool,
    /// Why it cannot run them now, and what fixes it.
    pub problem: Option<String>,
    /// What it does right now.
    pub doing: Option<String>,
    /// What to know of apps on this computer, a sentence each.
    #[serde(default)]
    pub notes: Vec<String>,
    /// A Mac alone: what its apps have together.
    #[serde(default)]
    pub memory: Option<AppsMemory>,
    pub apps: Vec<ContainerApp>,
    /// Apps that are gone, and whose data is still here.
    #[serde(default)]
    pub kept: Vec<String>,
    /// Apps that do not run and left what is not their data: a cache, or an
    /// image to go back to.
    #[serde(default)]
    pub leaves: Vec<String>,
    /// Apps the home put here that a person took off here, each with the number
    /// of the list then, or a higher one (node/list.rs).
    #[serde(default)]
    pub left: BTreeMap<String, u64>,
    pub can_undo: bool,
    pub last: Option<ContainersLast>,
    /// Bytes that apps may still take, roughly; an older agent says nothing of
    /// it.
    #[serde(default)]
    #[cfg_attr(test, ts(type = "number | null"))]
    pub memory_free: Option<u64>,
    /// The disks apps can have, their own first; null from an older agent, and
    /// when they cannot be read.
    #[serde(default)]
    pub disks: Option<Vec<AppsDisk>>,
    /// What people brought to apps here, also to those that are gone.
    #[serde(default)]
    pub libraries: Vec<AppLibrary>,
    /// A Mac alone: a second folder of an app, which Daedalus keeps and does not use.
    #[serde(default)]
    pub beside: Vec<Beside>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerApp {
    pub id: String,
    pub name: String,
    /// The number of its home here, of which this is the copy; 0 from an agent
    /// that does not say it.
    #[serde(default)]
    pub number: u32,
    /// The version it runs, as its maker calls it; null when its image does not say.
    #[serde(default)]
    pub version: Option<String>,
    /// A newer one that is tested.
    #[serde(default)]
    pub newer: Option<ContainerNewer>,
    /// What it kept before an update, while that is here.
    #[serde(default)]
    pub copy: Option<ContainerCopy>,
    /// The MB it says it needs.
    #[cfg_attr(test, ts(type = "number"))]
    #[serde(default)]
    pub memory: u64,
    /// What it waits for before it starts, in a person's words.
    pub waiting: Option<String>,
    /// Why it stopped lately, a sentence.
    #[serde(default)]
    pub stopped: Option<String>,
    /// What it runs without here, one sentence for each.
    #[serde(default)]
    pub without: Vec<String>,
    pub runs: Vec<ContainerRun>,
    pub addresses: Vec<ContainerAddress>,
}

impl ContainerApp {
    /// What each part of it runs.
    pub fn images(&self) -> BTreeMap<String, String> {
        let runs = self.runs.iter();
        runs.map(|r| (r.name.clone(), r.image.clone())).collect()
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerNewer {
    pub version: String,
    /// It may change what the app keeps, so that the version before cannot
    /// read it any more: a copy is made first.
    pub changes_data: bool,
    /// The bytes of that copy, once it is known.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[serde(default)]
    pub copy: Option<u64>,
    /// Why it cannot come now, a sentence; none where one press brings it.
    #[serde(default)]
    pub waits: Option<String>,
    /// What its publisher says is new, made short; none where nobody read it,
    /// and for the same version built again.
    #[serde(default)]
    pub notes: Option<daedalus_pins::Notes>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerCopy {
    /// The version it is of, which comes back with it.
    pub version: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub bytes: u64,
    /// When it goes by itself (RFC 3339).
    pub until: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerRun {
    pub name: String,
    pub image: String,
    /// The MB it may use, where its app says.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[serde(default)]
    pub memory: Option<u64>,
    pub running: bool,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerAddress {
    pub name: String,
    pub answers: bool,
}

impl ContainersReport {
    /// All of it runs and answers.
    pub(super) fn well(&self) -> bool {
        let up = |a: &ContainerApp| {
            a.waiting.is_none()
                && a.runs.iter().all(|r| r.running)
                && a.addresses.iter().all(|x| x.answers)
        };
        self.problem.is_none() && self.apps.iter().all(up)
    }
}

/// What an app may still take, as it is said to the home.
fn memory_free<M: Machine>(r: &mut Containers<M>) -> Option<u64> {
    let kept = r.state.current.as_ref().map(|p| r.added(p).1);
    let free = checks::free(&r.m.here(), kept.unwrap_or(0))?;
    Some(free - free % checks::FREE_STEP)
}

/// What the runner holds, and how it is.
pub(super) fn report<M: Machine>(
    r: &mut Containers<M>,
    problem: Option<String>,
) -> ContainersReport {
    let list = r.tested.clone();
    let tested = tested::Tested(&list);
    let mut out = ContainersReport {
        on: true,
        problem,
        notes: notes(),
        memory: r.memory(),
        can_undo: r.state.previous.is_some(),
        kept: r.kept(),
        leaves: r.leaves(),
        last: r.state.last.clone(),
        memory_free: memory_free(r),
        ..Default::default()
    };
    out.beside = r.m.beside();
    out.disks = disks::disks(r);
    let own = out.disks.as_ref().and_then(|all| all.first());
    out.libraries = disks::libraries(r, own);
    out.notes.extend(r.state.unread.clone());
    out.notes
        .extend(out.memory.as_ref().and_then(AppsMemory::short));
    if let Some(why) = full(r) {
        out.problem = Some(why);
    }
    let probes = r.current_probes();
    let seen = match r.observe(&[], &probes, false) {
        Ok(seen) => seen,
        Err(e) => {
            out.problem.get_or_insert(e);
            return out;
        }
    };
    let plan = r.state.current.clone();
    for (id, a) in plan.iter().flat_map(|p| &p.apps) {
        out.apps.push(ContainerApp {
            id: id.clone(),
            name: a.name.clone(),
            number: plan.as_ref().and_then(|p| p.home_of(id)).unwrap_or(0),
            version: tested.version(id, a),
            newer: r.newer(id, a),
            copy: r.copy_of(id).map(|c| ContainerCopy {
                version: r.version_of(c),
                bytes: c.bytes,
                until: copies::until(c),
            }),
            memory: needs_mb(a),
            waiting: r.waiting.get(id).cloned(),
            stopped: r
                .too_much(id, a)
                .then(|| format!("It {} and was started again.", ends::TOO_MUCH)),
            without: a.goes_without(),
            runs: a
                .runs
                .iter()
                .map(|(run, x)| ContainerRun {
                    name: run.clone(),
                    image: x.image.clone(),
                    memory: x.limits.as_ref().and_then(|l| l.memory_mb),
                    running: !seen.down.contains(&format!("{id}/{run}")),
                })
                .collect(),
            addresses: a
                .addresses
                .iter()
                .map(|(name, x)| {
                    let probe = format!("apps.{id}.addresses.{name}");
                    ContainerAddress {
                        name: name.clone(),
                        answers: !seen.silent.contains(&probe)
                            && !seen.down.contains(&format!("{id}/{}", x.run)),
                    }
                })
                .collect(),
        });
    }
    out
}
