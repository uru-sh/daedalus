//! The direct line (core/src/net/line.rs) between a computer and its home:
//! what the two say about it over the link, and what each keeps of it. The
//! home's side is controller/line.rs, a computer's node/line.rs.
//!
//! The link and santree's pipe go over the line when there is one, and the
//! way they always went when there is not. Updates never do: they come from
//! the release feed, and a line has no talk by which one could.

mod before;

use std::path::Path;

use anyhow::{Context, Result};
use daedalus_core::link::Away;
use daedalus_core::meeting::address::{Address, Way};
use daedalus_core::meeting::signed::Bytes32;
use daedalus_core::net::line::{relays, Held, Relay, Why};
use serde::{Deserialize, Deserializer, Serialize};

pub use self::before::{Before, Talks};
use crate::identity::Identity;
use crate::meeting::number;
use crate::util::{write_atomic, Access};

/// What a talk over the line is for (`About::talk`). To any other the answer
/// is that it is not known here.
pub mod talk {
    /// The link (link/): each of its messages; to agent 0.50 all of it, as over
    /// TCP.
    pub use daedalus_core::link::talks::LINK;
    /// To the session host on the home, which checks the key itself.
    pub const SESSIONS: &str = "sessions";
    /// To the home: which apps of its other computers open here
    /// (node/front/away.rs).
    pub const APPS: &str = "apps";
    /// A visit to one of them: from a computer to the home, and from the home to
    /// the computer with the app.
    pub const VISIT: &str = "visit";
    /// A request to the models of the computer that is asked (node/models.rs),
    /// from the home.
    pub const MODEL: &str = "model";
    /// To the home: a request to its models, from an app the home put on this
    /// computer (node/asks.rs).
    pub const ASK: &str = "ask";
    /// From the home: run this app, or take it off (crate::orders).
    pub const RUN: &str = "run";
}

/// Why this line is down, for the pages; None while it is up, and where one of
/// the two ended it on purpose.
pub fn away(held: &Held) -> Option<Away> {
    match held.why()? {
        Why::Slept => Some(Away::Slept),
        Why::NoWay | Why::Silent | Why::Lost => Some(Away::Quiet),
        Why::Theirs => Some(Away::Left),
        Why::Ours | Why::Refused => None,
    }
}

/// The link's `line`: a computer asks how to call its home.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// Its own signed note, once it has a line; its passes are for the address
    /// there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(flatten)]
    pub before: Before,
}

/// The home's answer: nothing while it has no line.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// The home's signed note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Its relays, each with the caller's pass there.
    #[serde(deserialize_with = "relays", skip_serializing_if = "Vec::is_empty")]
    pub relays: Vec<Relay>,
    #[serde(flatten)]
    pub before: Before,
}

/// This computer's own note, for as long as what it says is true.
pub struct Mine {
    way: Way,
    pub address: String,
    /// The same for agent 0.50 (`Before::note`).
    pub before: String,
}
impl Mine {
    /// Signs again when the way changed; `dir` is where the number is kept.
    pub fn newest(mine: &mut Option<Self>, id: &Identity, dir: &Path, way: Way) -> Result<()> {
        if mine.as_ref().is_some_and(|mine| mine.way == way) {
            return Ok(());
        }
        let file = dir.join(number::FILE);
        // The old shape first: the new one has the higher number, and wins.
        let before = daedalus_core::meeting::before::sign(id, number::next(&file)?, &way)?;
        let address = Address::sign(id, number::next(&file)?, vec![way.clone()])?;
        *mine = Some(Self {
            way,
            address,
            before,
        });
        Ok(())
    }
}

/// What a computer keeps to call its home before any link is up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// The home's key: the note is believed for this one alone.
    pub key: Bytes32,
    /// The key that signed the note, where the home has a new one since: its
    /// address is the same, and the note under the new key comes over the link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_by: Option<Bytes32>,
    #[serde(default)]
    pub address: String,
    #[serde(default, deserialize_with = "relays")]
    pub relays: Vec<Relay>,
    #[serde(flatten)]
    pub before: Before,
}

/// Both sides' file, private: the line's address key above all, so that the
/// address, and the passes for it, outlive a restart.
#[derive(Clone, Serialize, Deserialize)]
pub struct Kept {
    pub address_key: Bytes32,
    /// The home's: its line has been on, and starts with it from now on.
    #[serde(default)]
    pub on: bool,
    /// A computer's. What cannot be read of it costs only it: the home says it
    /// again over the link.
    #[serde(default, deserialize_with = "or_none")]
    pub home: Option<Known>,
}

fn or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Known>, D::Error> {
    let home = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(home).unwrap_or_default())
}

impl Kept {
    /// The file, or a new address where there is none or it is damaged: the
    /// other side only needs the next note.
    pub fn load(file: &Path) -> Self {
        let kept = std::fs::read(file).ok();
        let mut kept = kept.and_then(|text| serde_json::from_slice::<Self>(&text).ok());
        // Written by 0.50.
        let home = kept.as_mut().and_then(|kept| kept.home.as_mut());
        if let Some(home) = home.filter(|home| home.address.is_empty()) {
            home.address = home.before.note.clone().unwrap_or_default();
            home.relays = home.before.relays();
        }
        kept.unwrap_or_else(|| Self {
            address_key: Bytes32(*crate::identity::Identity::generate().seed()),
            on: false,
            home: None,
        })
    }
    pub fn keep(&self, file: &Path) -> Result<()> {
        let text = serde_json::to_vec(self)?;
        write_atomic(file, &text, Access::Private).context("keeping the line's file")
    }
}
