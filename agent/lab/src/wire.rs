//! What the line of now and that of agent 0.50 say differently, for the
//! program that is built with either (`lab.sh older`): the note, the relays,
//! and how a talk begins.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use daedalus_core::identity::Identity;
use daedalus_core::net::line::{Held, Line, Relay, Setup, Stream};
use serde_json::Value;

/// The note as agent 0.50 reads it, written last.
const NOTE_1: &str = "note.1";
/// A talk 0.50 has. On its line the lab's own are said in there: one byte of
/// length, and the name.
pub const INSIDE: &str = "sessions";
/// Which of the home's own addresses its note says.
pub type Keep = fn(&str) -> bool;

fn put(dir: &Path, file: &str, text: String) -> Result<()> {
    let new = dir.join(format!("{file}.new"));
    std::fs::write(&new, text)?;
    Ok(std::fs::rename(new, dir.join(file))?)
}

/// `(what the talk is for, its stream)`, one after the other until the line
/// ends.
pub fn each(held: &Held, serve: impl Fn(String, Stream)) {
    let Ok(talks) = held.talks() else { return };
    while let Ok(asked) = talks.recv() {
        if let Some((what, talk)) = now::begun(asked) {
            serve(what, talk);
        }
    }
}

fn inside(mut talk: Stream, what: &str) -> Result<Stream> {
    talk.write_all(&[&[what.len() as u8], what.as_bytes()].concat())?;
    Ok(talk)
}
pub fn said_inside(talk: &mut Stream) -> Result<String> {
    let mut length = [0];
    talk.read_exact(&mut length)?;
    let mut name = vec![0; length[0].into()];
    talk.read_exact(&mut name)?;
    Ok(String::from_utf8(name)?)
}

pub use now::*;

#[cfg(not(feature = "older"))]
mod now {
    use daedalus_core::meeting::{
        address::{Address, Way},
        before,
    };
    use daedalus_core::net::line::{story as told, Asked, Who};
    use serde_json::json;

    use super::*;

    pub type To = Address;
    const NOTE: &str = "note";

    pub fn setup(address_key: [u8; 32], roots: Vec<Vec<u8>>) -> Setup {
        Setup {
            who: Who::Computer,
            address_key,
            port: Some(0),
            relays: vec![],
            roots,
        }
    }
    pub fn speaks(known: bool) -> Option<Who> {
        known.then_some(Who::Computer)
    }
    pub fn set_relays(line: &Line, relays: Vec<Relay>) -> Result<()> {
        line.set_relays(&relays)
    }
    /// With `invented`, a way that no computer knows stands before the real one.
    pub fn write_note(
        dir: &Path,
        id: &Identity,
        line: &Line,
        keep: Keep,
        invented: bool,
    ) -> Result<()> {
        let mut way = line.way();
        way.direct.retain(|at| keep(at));
        let old = before::sign(id, 1, &way)?;
        let pigeon = Way {
            kind: "pigeon/1".into(),
            address: "the loft behind the house".into(),
            relays: vec!["https://loft.test".into()],
            direct: vec!["second window".into()],
        };
        let mut ways = vec![way];
        if invented {
            ways.insert(0, pigeon);
        }
        put(dir, NOTE, Address::sign(id, 2, ways)?)?;
        put(dir, NOTE_1, old)
    }
    /// None until the home wrote it.
    pub fn read_note(dir: &Path, home: &[u8; 32]) -> Result<Option<To>> {
        let Ok(old) = std::fs::read_to_string(dir.join(NOTE_1)) else {
            return Ok(None);
        };
        let new = std::fs::read_to_string(dir.join(NOTE));
        Address::open(&new.unwrap_or(old), home).map(Some)
    }
    pub fn open(held: &Held, what: &str, within: Duration) -> Result<Stream> {
        if protocol(held) == "line/1" {
            return inside(held.open(INSIDE, within)?, what);
        }
        Ok(held.open(what, within)?)
    }
    pub fn begun(asked: Asked) -> Option<(String, Stream)> {
        let what = asked.about.talk.clone();
        Some((what, asked.yes().ok()?))
    }
    pub fn protocol(held: &Held) -> String {
        held.protocol().into()
    }
    pub fn news(line: &Line) -> u64 {
        line.news()
    }
    pub fn why(held: &Held) -> String {
        held.why().map(|why| why.to_string()).unwrap_or_default()
    }
    pub fn story() -> Vec<Value> {
        told()
            .into_iter()
            .map(|e| json!({ "at": e.at, "story": e.what, "of": e.line }))
            .collect()
    }
}

#[cfg(feature = "older")]
mod now {
    use daedalus_core::meeting::address::Address;

    use super::*;

    pub type To = Address;

    pub fn setup(address_key: [u8; 32], roots: Vec<Vec<u8>>) -> Setup {
        Setup {
            address_key,
            port: Some(0),
            relays: vec![],
            roots,
        }
    }
    pub fn speaks(known: bool) -> bool {
        known
    }
    pub fn set_relays(line: &Line, relays: Vec<Relay>) -> Result<()> {
        // It knows one.
        line.set_relay(&relays[0])
    }
    pub fn write_note(dir: &Path, id: &Identity, line: &Line, keep: Keep, _: bool) -> Result<()> {
        let mut reach = line.reach();
        reach.direct.retain(|at| keep(at));
        put(dir, NOTE_1, Address::sign(id, 1, reach)?)
    }
    pub fn read_note(dir: &Path, home: &[u8; 32]) -> Result<Option<To>> {
        let Ok(old) = std::fs::read_to_string(dir.join(NOTE_1)) else {
            return Ok(None);
        };
        Address::open(&old, home).map(Some)
    }
    pub fn open(held: &Held, what: &str, within: Duration) -> Result<Stream> {
        inside(held.open(INSIDE, within)?, what)
    }
    pub fn begun(talk: (String, Stream)) -> Option<(String, Stream)> {
        Some(talk)
    }
    pub fn protocol(_: &Held) -> String {
        "line/1".into()
    }
    pub fn news(_: &Line) -> u64 {
        0
    }
    pub fn why(_: &Held) -> String {
        "it did not say why".into()
    }
    pub fn story() -> Vec<Value> {
        vec![]
    }
}
