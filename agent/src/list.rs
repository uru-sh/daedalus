//! What the home wants of one of its computers, and how each thing of it
//! stands there (Daedalus 1.0 card 18.7). The home's side is
//! controller/placed.rs, a computer's node/list.rs. Only apps are in it.
//!
//! **One list for each computer**, the home's own among them, signed for that
//! computer by the key that holds the settings. What it does not name stays as it
//! is: a home that lost its record, or has an old one back, stops nothing with
//! its silence. What is to stop has a line that says so, and what it kept stays
//! until a line says `forget`.
//!
//! **One line each way.** The home opens a talk (`talk::LIST`) and says the
//! list. The computer says how every line stands, each time that changes, until
//! it has nothing left to do.
//!
//! **Three numbers.** The list's own rises with each change of it, so an older
//! one is turned away. A line has the number of the list it last changed in
//! (`since`): only a changed line is acted on, so one that failed does not start
//! again by itself. `home` rises when the app moves and at nothing else.
//!
//! **What a person did at the computer** (`Here`) has a number too, and the list
//! says the last one the home knows (`heard`). Until it does, that person has
//! the last word.
//!
//! **Values.** A list brings what a person entered for an app, once. That is why
//! it has no `Debug`, and is never kept or logged as it came.

pub mod before;

use std::collections::BTreeMap;

use anyhow::Result;
use daedalus_core::meeting::signed::{self, Bytes32};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::identity::Identity;

const WHAT: &[u8] = b"list/1";
/// The longest signed list, and the longest answer.
pub const LIST: usize = 16 << 20;
pub const ANSWER: usize = 1 << 20;

/// By app, then by the secret's name: its lines, `NAME=value`.
pub type Values = BTreeMap<String, BTreeMap<String, String>>;
/// By a folder of an app: the disk a person picked for it.
pub type Disks = BTreeMap<String, String>;
/// The image of each part of an app.
pub type Images = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
pub struct List {
    /// The key of the home, which signs it.
    pub home: Bytes32,
    pub computer: Bytes32,
    pub number: u64,
    /// The number of the last thing done at the computer that the home knows.
    pub heard: u64,
    pub lines: Vec<Line>,
    #[serde(default)]
    pub values: Values,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Line {
    /// `app/photos#web`: its name in the table of what lives where.
    pub thing: String,
    /// How often it moved, as that table says.
    pub home: u32,
    pub since: u64,
    pub wants: Wants,
    /// What it kept goes too.
    #[serde(default)]
    pub forget: bool,
    /// The images it has there as far as the home knows. Others are a person's
    /// choice at that computer, and stay.
    #[serde(default)]
    pub had: Option<Images>,
    /// The disk picked for a folder of it, by the folder's name (what people
    /// bring to it, alone). One that is not named stays where it is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub disks: Disks,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wants {
    Off,
    /// The home has no more to do with it: it stops, and is told of no more.
    Gone,
    /// As it is there: the home does not know its plan (list/before.rs), or may
    /// not say it any more.
    Stays,
    /// A plan (daedalus_plan) with that app alone.
    Plan(Value),
}

impl List {
    /// For the computer it names alone.
    pub fn sign(&self, home: &Identity) -> Result<String> {
        signed::sign(home, WHAT, &self.computer.0, self)
    }
    pub fn open(text: &str, computer: &[u8; 32]) -> Result<Self> {
        signed::open(text, LIST, WHAT, computer, |l: &Self| l.home.0)
    }
}

/// How a thing stands. That its computer is asleep is no sixth word: it is
/// about the computer.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    Off,
    Coming,
    Runs,
    /// It does not get there by itself: `why` says what helps.
    Stuck,
    Leaving,
}

impl Is {
    /// There is something left to do.
    pub fn moves(self) -> bool {
        matches!(self, Self::Coming | Self::Leaving)
    }
}

/// A word a program can act on, and a sentence for a person.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Why {
    pub word: Word,
    pub says: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    /// The owner of that computer did not let it run apps.
    NotAllowed,
    NoInternet,
    /// It cannot run there, or did not start.
    Failed,
    /// It was cut off each time it started.
    CutOff,
    /// It moved to another computer since it was chosen.
    Moved,
    /// The computer has a newer list than this one.
    Old,
    /// The list is not from the home that computer listens to.
    Stranger,
    /// A record cannot be read, so nothing is changed.
    NotRead,
    /// It does something else first.
    Busy,
    /// A word of a newer version.
    #[serde(other)]
    Other,
}

impl Word {
    pub fn says(self, says: impl Into<String>) -> Why {
        Why {
            word: self,
            says: says.into(),
        }
    }
}

/// What a person did at the computer, which the home does not know yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Here {
    /// They took it off, with this number.
    Off(u64),
    /// They chose its version.
    Version(Images),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub thing: String,
    /// The number of the line it is about.
    pub of: u64,
    pub is: Is,
    /// What it does now, or beside a yes what is still to come.
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default)]
    pub why: Option<Why>,
    #[serde(default)]
    pub here: Option<Here>,
    /// Something it kept is there.
    pub keeps: bool,
}

impl Seen {
    /// It is at it. One that says why it waits is asked again later.
    pub fn is_at_it(&self) -> bool {
        self.is.moves() && self.why.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub number: u64,
    /// Why the list was not taken.
    #[serde(default)]
    pub why: Option<Why>,
    pub seen: Vec<Seen>,
}

impl Answer {
    /// There is another one to come.
    pub fn goes_on(&self) -> bool {
        match &self.why {
            Some(why) => why.word == Word::Busy,
            None => self.seen.iter().any(Seen::is_at_it),
        }
    }
}

/// Where a test takes the power away: each call is one more step.
#[cfg(test)]
pub fn step() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::LazyLock;
    static AT: LazyLock<Option<usize>> =
        LazyLock::new(|| std::env::var("DAEDALUS_LINE_TEST_STEP").ok()?.parse().ok());
    static STEP: AtomicUsize = AtomicUsize::new(0);
    if *AT == Some(STEP.fetch_add(1, Ordering::SeqCst)) {
        std::process::abort();
    }
}
#[cfg(not(test))]
pub fn step() {}
