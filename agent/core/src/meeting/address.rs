//! Where a computer is reached today, in its own signed word (net/SPEC.md).
//! The computer is its key, and that never changes. The note lists the ways
//! to it, and a reader takes those it knows and skips the rest: another
//! transport is one more way beside the old one, not a new computer and not a
//! day on which all have to change.
//!
//! The note says where to call, not who answers: whoever answers proves the
//! computer's key on the line itself (net/line.rs).

use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Deserializer, Serialize};

use super::before;
use super::signed::{self, Bytes32};
use crate::identity::Identity;

const WHAT: &[u8] = b"address/2";
/// The longest note this version writes, and the longest it reads, in bytes: a
/// later one may need room for a way with a longer key.
pub(super) const WRITTEN: usize = 4096;
const READ: usize = 16 * 1024;
/// A home on its own network (`Way::kind`): its web address, and its link's
/// in `direct`.
pub const HOME: &str = "home/1";
/// The most a note says of each; a reader uses no more than these first ones.
const WAYS: usize = 8;
pub const RELAYS: usize = 4;
pub const DIRECT: usize = 16;

/// One way to a computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    /// What carries the line and how its address is written.
    pub kind: String,
    /// The address, as that transport writes it.
    pub address: String,
    /// The relays it listens at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relays: Vec<String>,
    /// `host:port`s that may work without one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub direct: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub(super) v: u32,
    /// The computer: its key.
    pub key: Bytes32,
    /// Rises with every note this computer makes; the highest counts.
    pub number: u64,
    /// The best first.
    #[serde(deserialize_with = "readable")]
    pub(super) ways: Vec<Way>,
}

/// The ways that can be read, each kind once. One with a field nobody here
/// knows is skipped whole: the field may say when not to use it.
fn readable<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Way>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(from)?;
    let mut ways: Vec<Way> = vec![];
    for one in all.into_iter().take(WAYS) {
        let Ok(mut way) = serde_json::from_value::<Way>(one) else {
            continue;
        };
        if ways.iter().all(|known| known.kind != way.kind) {
            way.relays.truncate(RELAYS);
            way.direct.truncate(DIRECT);
            ways.push(way);
        }
    }
    Ok(ways)
}

impl Address {
    /// `number` is the host's to keep: above the last one it signed.
    pub fn sign(id: &Identity, number: u64, ways: Vec<Way>) -> Result<String> {
        let note = Self {
            v: 2,
            key: Bytes32(id.public_key().to_bytes()),
            number,
            ways,
        };
        let text = signed::sign(id, WHAT, b"", &note)?;
        ensure!(text.len() <= WRITTEN, "too many addresses");
        Ok(text)
    }

    /// The note of the computer whose key is `of`.
    pub fn open(text: &str, of: &[u8; 32]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Version {
            v: u32,
        }
        let note = match signed::peek::<Version>(text, READ)?.v {
            1 => before::open(text)?,
            2 => signed::open(text, READ, WHAT, b"", |n: &Self| n.key.0)?,
            _ => bail!("an address of a newer kind: one of the two computers needs an update"),
        };
        ensure!(note.key.0 == *of, "another computer's address");
        Ok(note)
    }

    /// The way of this kind, if the computer has one.
    pub fn way(&self, kind: &str) -> Option<&Way> {
        self.ways.iter().find(|way| way.kind == kind)
    }

    /// The same, for somebody who knows an earlier one: an old note played
    /// again changes nothing.
    pub fn newer(self, known: &Self) -> Option<Self> {
        (self.key == known.key && self.number > known.number).then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn way(kind: &str, address: &str) -> Way {
        Way {
            kind: kind.into(),
            address: address.into(),
            relays: vec!["https://meet.example.org".into()],
            direct: vec!["192.0.2.7:4242".into()],
        }
    }

    #[test]
    fn a_note_is_its_computers_and_only_a_newer_one_counts() {
        let (a, b) = (Identity::generate(), Identity::generate());
        let (ka, kb) = (a.public_key().to_bytes(), b.public_key().to_bytes());
        let note = |id, number, address: &str| {
            Address::sign(id, number, vec![way("iroh/1", address)]).unwrap()
        };
        let (first, second) = (note(&a, 1, "one"), note(&a, 2, "two"));
        let old = Address::open(&first, &ka).unwrap();
        let new = Address::open(&second, &ka).unwrap();
        assert!(Address::open(&first, &kb).is_err());
        assert_eq!(new.clone().newer(&old), Some(new.clone()));
        assert_eq!(old.newer(&new), None);
        assert_eq!(new.clone().newer(&new), None);
        // Another's note in this one's name, and one changed on the way.
        let body = second.split_once('.').unwrap().0;
        let theirs = note(&b, 9, "evil");
        let mixed = format!("{body}.{}", theirs.split_once('.').unwrap().1);
        assert!(Address::open(&mixed, &ka).is_err());
        assert!(Address::open(&theirs, &ka).is_err());
    }

    /// Signed as SPEC.md writes it, whatever this program knows.
    fn signed_as(id: &Identity, what: &[u8], mut note: Value) -> String {
        note["key"] = json!(Bytes32(id.public_key().to_bytes()));
        signed::sign(id, what, b"", &note).unwrap()
    }

    #[test]
    fn a_way_nobody_knows_is_skipped_and_the_others_stay() {
        let id = Identity::generate();
        let key = id.public_key().to_bytes();
        let open = |ways: Value| {
            let note = json!({"v": 2, "number": 1, "ways": ways});
            Address::open(&signed_as(&id, b"address/2", note), &key)
        };
        let known =
            json!({"kind": "iroh/1", "address": "a", "relays": ["https://r"], "direct": []});
        let mut strict = known.clone();
        strict["address"] = json!("strict");
        strict["only_if"] = json!("somebody is at home");
        let mut other = known.clone();
        other["address"] = json!("b");
        let ways = json!([
            {"kind": "pigeon/1", "loft": {"street": "Main", "number": [1, 2]}},
            "not even an object", {"no": "kind"}, 7,
            strict, known, other,
        ]);
        let note = open(ways).unwrap();
        assert_eq!(note.ways.len(), 1);
        // Not the one that says when not to use it, and not the second.
        assert_eq!(note.way("iroh/1").unwrap().address, "a");
        assert!(note.way("pigeon/1").is_none());
        // None at all is a note too, and nobody can be called by it.
        assert!(open(json!([])).unwrap().ways.is_empty());
        assert!(open(json!({})).is_err());

        // The first ones count.
        let mut long = known.clone();
        long["relays"] = json!(["1", "2", "3", "4", "5"]);
        long["direct"] = json!((0..20).map(|n| n.to_string()).collect::<Vec<_>>());
        let long = open(json!([long])).unwrap();
        let long = long.way("iroh/1").unwrap();
        assert_eq!((long.relays.len(), long.direct.len()), (RELAYS, DIRECT));
        assert_eq!(long.relays[0], "1");
        let mut many = vec![json!({"kind": "x"}); WAYS];
        many.push(known);
        assert!(open(json!(many)).unwrap().ways.is_empty());
    }

    /// Beside the way of now, one with a key that resists a quantum computer
    /// (ML-DSA-65), written in hexadecimal digits.
    #[test]
    fn a_note_may_grow_and_has_its_end() {
        let id = Identity::generate();
        let key = id.public_key().to_bytes();
        let known = way("iroh/1", "a");
        let mut long = way("iroh/2", &"a5".repeat(1952));
        long.direct = vec!["[2001:db8:1234:5678:9abc:def0:1234:1]:7788".into(); DIRECT];
        let note = |ways: &[&Way]| {
            let note = json!({"v": 2, "number": 1, "ways": ways});
            signed_as(&id, b"address/2", note)
        };
        let text = note(&[&long, &known]);
        assert!((WRITTEN..READ).contains(&text.len()), "{}", text.len());
        assert_eq!(
            Address::open(&text, &key).unwrap().way("iroh/1"),
            Some(&known)
        );
        assert!(Address::sign(&id, 1, vec![long.clone(), known.clone()]).is_err());
        // Longer than that it is not even decoded, whoever signed it.
        for text in [note(&[&long, &long, &long, &known]), "x".repeat(READ + 1)] {
            let e = Address::open(&text, &key).unwrap_err();
            assert_eq!(e.to_string(), "too long");
        }
    }

    #[test]
    fn what_is_not_in_the_list_is_not_guessed_at() {
        let id = Identity::generate();
        let key = id.public_key().to_bytes();
        let open = |what: &[u8], note| Address::open(&signed_as(&id, what, note), &key);
        assert!(open(b"address/2", json!({"v": 2, "number": 1, "ways": []})).is_ok());
        for note in [
            json!({"v": 3, "number": 1, "ways": []}),
            json!({"v": 2, "number": 1, "ways": [], "until": 7}),
            json!({"v": 2, "number": 1}),
            json!({"v": 2, "ways": []}),
        ] {
            assert!(open(b"address/2", note.clone()).is_err(), "{note}");
        }
        // Signed for something else, and too long to be looked at.
        assert!(open(b"address/1", json!({"v": 2, "number": 1, "ways": []})).is_err());
        let long = json!({"v": 2, "number": 1, "ways": [{"kind": "x".repeat(READ)}]});
        assert!(open(b"address/2", long).is_err());
    }
}
