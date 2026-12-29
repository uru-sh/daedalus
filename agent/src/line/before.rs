//! What agent 0.50 says and keeps of the line, beside the newer fields: one
//! relay, and a note with room for one way. Read where the newer are missing,
//! and written so that an agent of 0.50 at the other end, or one that takes
//! this computer's place after an update went back, still finds its home.
//!
//! **Goes** with the other two `before.rs` when no computer runs 0.50 any more
//! (core/src/net/SPEC.md, Agent 0.50).

use daedalus_core::net::line::Relay;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    /// `address/1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
}

impl Before {
    pub fn new(note: String, relays: &[Relay]) -> Self {
        let first = relays.first();
        Self {
            note: Some(note),
            relay: first.map(|r| r.url.clone()),
            pass: first.and_then(|r| r.pass.clone()),
        }
    }

    pub fn relays(&self) -> Vec<Relay> {
        let url = self.relay.clone().into_iter();
        let pass = &self.pass;
        url.map(|url| Relay {
            url,
            pass: pass.clone(),
        })
        .collect()
    }
}
