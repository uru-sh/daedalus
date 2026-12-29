//! The address note of agent 0.50: `address/1`, with room for one way. It is
//! read as a list of one, and written beside the new one, because a computer
//! of 0.50 refuses the new one whole.
//!
//! **Goes** with the other three `before.rs` when no computer runs 0.50 any more
//! (net/SPEC.md, Agents 0.50 and 0.51).

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::address::{Address, Way, DIRECT, RELAYS, WRITTEN};
use super::signed::{self, Bytes32};
use crate::identity::Identity;

const WHAT: &[u8] = b"address/1";

/// `Way`, with every field always there.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reach {
    kind: String,
    address: String,
    relays: Vec<String>,
    direct: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    v: u32,
    key: Bytes32,
    number: u64,
    reach: Reach,
}

/// A note for a computer of 0.50. `number` has to be below that of the new
/// note beside it, which then always wins.
pub fn sign(id: &Identity, number: u64, way: &Way) -> Result<String> {
    let way = way.clone();
    let note = Note {
        v: 1,
        key: Bytes32(id.public_key().to_bytes()),
        number,
        reach: Reach {
            kind: way.kind,
            address: way.address,
            // It has a pass for one alone.
            relays: way.relays.into_iter().take(1).collect(),
            direct: way.direct,
        },
    };
    let text = signed::sign(id, WHAT, b"", &note)?;
    anyhow::ensure!(text.len() <= WRITTEN, "too many addresses");
    Ok(text)
}

/// Its caller looks whose it is (`Address::open`).
pub(super) fn open(text: &str) -> Result<Address> {
    let note: Note = signed::open(text, WRITTEN, WHAT, b"", |n: &Note| n.key.0)?;
    let mut way = Way {
        kind: note.reach.kind,
        address: note.reach.address,
        relays: note.reach.relays,
        direct: note.reach.direct,
    };
    way.relays.truncate(RELAYS);
    way.direct.truncate(DIRECT);
    Ok(Address {
        v: note.v,
        key: note.key,
        number: note.number,
        ways: vec![way],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written by agent 0.50 (`Address::sign`, seed 7 × 32, number 5).
    const THEIRS: &str = "eyJ2IjoxLCJrZXkiOiI2a3BzWS1LY1VncS05VkI3RXk3Ri1aVkhkcTYtdm51U1FoN3FhUlJHMGl3IiwibnVtYmVyIjo1LCJyZWFjaCI6eyJraW5kIjoiaXJvaC8xIiwiYWRkcmVzcyI6ImFiYyIsInJlbGF5cyI6WyJodHRwczovL21lZXQuZXhhbXBsZS5vcmciXSwiZGlyZWN0IjpbIjE5Mi4wLjIuNzo0MjQyIl19fQ.TTNNVfc-3gNUbkAPXTWWPvKMP0fYUYORWAzDHpAjgG45wx9a1jjfx2jSxBqPEiPFJjKxqaGi10soa7Y5Zh63AA";

    #[test]
    fn a_note_of_0_50_is_read_and_one_for_it_is_as_it_wrote_them() {
        let id = Identity::from_seed([7; 32]);
        let key = id.public_key().to_bytes();
        let note = Address::open(THEIRS, &key).unwrap();
        let way = note.way("iroh/1").unwrap();
        assert_eq!((note.number, way.address.as_str()), (5, "abc"));
        // Byte for byte: it refuses anything else.
        assert_eq!(sign(&id, 5, way).unwrap(), THEIRS);
        let mut two = way.clone();
        two.relays.push("https://second.example.org".into());
        assert_eq!(sign(&id, 5, &two).unwrap(), THEIRS);

        // The new one beside it wins, whichever is heard first.
        let new = Address::sign(&id, 6, vec![two]).unwrap();
        let new = Address::open(&new, &key).unwrap();
        assert!(note.clone().newer(&new).is_none());
        assert!(new.newer(&note).is_some());
        assert!(Address::open(THEIRS, &[1; 32]).is_err());
    }
}
