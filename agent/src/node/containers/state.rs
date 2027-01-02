//! What this machine was asked to run and what the runner made for it, on
//! disk before any of it is done: a power cut finds here what was meant.

use daedalus_plan::document::{App, Plan, VERSION};
use daedalus_plan::kept;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    /// The plan that runs. None: nothing was ever asked, or it is switched off.
    pub current: Option<Plan>,
    /// The one before it, which `undo` brings back.
    pub previous: Option<Plan>,
    /// The one being applied. Still here at a start: it was interrupted.
    pub next: Option<Plan>,
    /// Every folder made here, by path. Kept when the app goes.
    pub folders: BTreeMap<String, Made>,
    /// The port each `app/run/port` has on a small Linux's own 127.0.0.1, on a
    /// Mac.
    pub ports: BTreeMap<String, u16>,
    /// Images pulled here.
    pub images: BTreeSet<String>,
    /// The images an app that left had, by run, for as long as what it kept is
    /// here: no order brings it back on an older one, which may not read that.
    /// In the second file (`apart`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub moved: Moved,
    /// What apps kept before they moved to a newer version (copies.rs): here
    /// while a copy is made or put back, and else in a file of its own (`apart`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Copied>,
    /// An app being taken away: a cut leaves it here, and it is finished.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removing: Option<Removing>,
    /// What became of the last thing asked.
    pub last: Option<ContainersLast>,
    /// In a file of its own (files.rs): an older agent reads neither of the
    /// other two with a word it does not know.
    #[serde(skip)]
    pub libraries: super::Libraries,
    /// The second file cannot be read, and what a person does then: a sentence.
    /// What needs a copy waits, and that file is left as it is.
    #[serde(skip)]
    pub unread: Option<String>,
}

type Moved = BTreeMap<String, BTreeMap<String, String>>;

/// The second file of the record: what an agent from before copies cannot read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Beside {
    pub copies: Vec<Copied>,
    pub moved: Moved,
}

impl State {
    /// The record as its two files have it. A copy a person may go back to, and
    /// what an app had that left, are in the second alone: agent 0.50.0 cannot
    /// read a record that speaks of either, and looks after the apps with one
    /// that does not. While a copy is made or put back it is in the first, so
    /// that agent starts nothing: it would start an old version on new data.
    ///
    /// The second is written first. What it says counts only when the first
    /// says nothing (`with`), so a cut between the two is one before both.
    pub fn apart(&self) -> (State, Beside) {
        let mut record = self.clone();
        if self.unread.is_some() {
            return (record, Beside::default());
        }
        let moved = std::mem::take(&mut record.moved);
        let mut copies = self.copies.clone();
        record.copies.retain(|c| c.stage != Stage::Kept);
        copies.retain(|c| !matches!(c.stage, Stage::Making | Stage::Trial));
        for c in &mut copies {
            c.stage = Stage::Kept;
        }
        (record, Beside { copies, moved })
    }

    pub fn with(mut self, beside: Beside) -> State {
        for c in beside.copies {
            if !self.copies.iter().any(|one| one.id == c.id) {
                self.copies.push(c);
            }
        }
        for (app, images) in beside.moved {
            self.moved.entry(app).or_insert(images);
        }
        self
    }

    /// The texts of its two files. The word `keyed` of both (`daedalus_plan::kept`)
    /// is in `last` of the first: agent 0.51.0 passes over what it does not know
    /// there alone, and the second has no such place. That agent writes a `last` of
    /// its own with the first order it takes, and the word is gone.
    pub fn texts(&self) -> serde_json::Result<(Vec<u8>, Option<Vec<u8>>)> {
        let (record, beside) = self.apart();
        let second = (beside != Beside::default()).then(|| serde_json::to_value(beside));
        let (mut all, mut second) = (serde_json::to_value(record)?, second.transpose()?);
        let mut keyed = kept::aside(&mut all);
        keyed.extend(second.iter_mut().flat_map(kept::aside));
        if !keyed.is_empty() {
            if all["last"].is_null() {
                all["last"] = json!({"id": 0, "ok": true, "said": ""});
            }
            all["last"]["keyed"] = json!(keyed);
        }
        let second = second.as_ref().map(serde_json::to_vec_pretty).transpose()?;
        Ok((serde_json::to_vec_pretty(&all)?, second))
    }

    /// The first file, and which apps are `keyed`, for the second.
    pub fn read(text: &[u8]) -> serde_json::Result<(State, BTreeSet<String>)> {
        let mut all: Value = serde_json::from_slice(text)?;
        let last = all.get_mut("last").and_then(Value::as_object_mut);
        let keyed = last.and_then(|l| l.remove("keyed"));
        let keyed = keyed.map(serde_json::from_value).transpose()?;
        let keyed = keyed.unwrap_or_default();
        kept::back(&mut all, &keyed);
        let mut state: State = serde_json::from_value(all)?;
        // What was asked is counted from 1: this one only held the word.
        state.last = state.last.filter(|l| l.id > 0 || !l.said.is_empty());
        Ok((state, keyed))
    }
}

/// An app that leaves, and whether what it kept goes too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removing {
    pub app: String,
    pub data: bool,
}

/// How far a copy is. A cut finds it here, and `put_back` goes on from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Not whole. The app's own data is as it was.
    Making,
    /// Whole, and the new version may have changed the app's data.
    Trial,
    /// It is to take its place back, or is on its way.
    Back,
    /// The new version runs. A person may still go back to it.
    Kept,
    /// Nobody needs it: it is removed.
    Gone,
}

/// What an app kept before it moved to a newer version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copied {
    pub app: String,
    /// The name of its folder.
    pub id: String,
    pub stage: Stage,
    /// The app as it was, which opens it. None: no longer known.
    pub was: Option<App>,
    /// The folders it is of, whole paths.
    pub folders: Vec<String>,
    /// The folders the new version is the first to have.
    pub new: Vec<String>,
    pub bytes: u64,
    /// When it was made (RFC 3339).
    pub at: String,
}

/// A folder the runner made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    pub app: String,
    /// The IDs inside the container it belongs to; None until they are set.
    pub owner: Option<(u32, u32)>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainersLast {
    /// Counts what was asked, so a caller finds its own answer.
    pub id: u32,
    pub ok: bool,
    pub said: String,
    /// The app it was about, when it was one's update.
    #[serde(default)]
    pub app: Option<String>,
    /// It did not fail: it waits for the internet, and is tried again.
    #[serde(default)]
    pub waits: bool,
}

/// The plan of a machine that runs nothing.
pub fn nothing(machine: &str) -> Plan {
    Plan {
        timezone: None,
        version: VERSION,
        machine: machine.into(),
        homes: BTreeMap::new(),
        apps: BTreeMap::new(),
    }
}
