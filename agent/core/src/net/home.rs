//! A computer's or a phone's line (line.rs) to its home: what the two say
//! about it over the link, and what each keeps of it. The home's side is the
//! agent's controller/line.rs, the other one is node.rs.

mod before;
mod memory;
mod node;

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize};

use super::line::{relays, Held, Relay, Why};
use crate::identity::Identity;
use crate::link::Away;
use crate::meeting::address::{Address, Way};
use crate::meeting::signed::Bytes32;

pub use self::before::Before;
pub use self::memory::Memory;
pub use self::node::{way, Answers, NodeLine};

/// Where a side keeps what outlives a restart.
pub trait Store: Send + Sync {
    /// `Kept`, as `keep` was given it; None where there is nothing to read.
    fn load(&self) -> Option<Vec<u8>>;
    fn keep(&self, text: &[u8]) -> Result<()>;
    /// The number for the next note (`Address::sign`), written down before
    /// anybody hears it: higher than every one before, and at least the time
    /// in seconds, so that a store that was lost does no harm.
    fn number(&self) -> Result<u64>;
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
    /// Signs again when the way changed; `store` has the numbers.
    pub fn newest(
        mine: &mut Option<Self>,
        id: &Identity,
        store: &dyn Store,
        way: Way,
    ) -> Result<()> {
        if mine.as_ref().is_some_and(|mine| mine.way == way) {
            return Ok(());
        }
        // The old shape first: the new one has the higher number, and wins.
        let before = crate::meeting::before::sign(id, store.number()?, &way)?;
        let address = Address::sign(id, store.number()?, vec![way.clone()])?;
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

/// What both sides keep, private: the line's address key above all, so that the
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
    /// What was kept, or a new address where there is none or it is damaged: the
    /// other side only needs the next note.
    pub fn load(store: &dyn Store) -> Self {
        let mut kept = store
            .load()
            .and_then(|text| serde_json::from_slice::<Self>(&text).ok());
        // Written by 0.50.
        let home = kept.as_mut().and_then(|kept| kept.home.as_mut());
        if let Some(home) = home.filter(|home| home.address.is_empty()) {
            home.address = home.before.note.clone().unwrap_or_default();
            home.relays = home.before.relays();
        }
        kept.unwrap_or_else(|| Self {
            address_key: Bytes32(*Identity::generate().seed()),
            on: false,
            home: None,
        })
    }
    pub fn keep(&self, store: &dyn Store) -> Result<()> {
        store.keep(&serde_json::to_vec(self)?)
    }
}
