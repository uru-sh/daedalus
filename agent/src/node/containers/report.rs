//! What a computer says of its apps.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AppsMemory, ContainersLast};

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
