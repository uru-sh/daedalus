//! Who belongs to the home (`daedalus_core::who`), as both sides keep it and
//! say it: the home's side is controller/who.rs, a computer's node/who.rs.
//!
//! One file, written whole or not at all, so a power cut leaves the last one
//! or the new one. A computer says what it holds and hears the newer one; it
//! asks again once it has kept that, which is how the home knows it did.

use std::path::Path;

use anyhow::{Context, Result};
pub use daedalus_core::who::{By, Kind, Member, Who};
use daedalus_core::who::{Labels, NEW, OLD};
use serde::{Deserialize, Serialize};

use crate::util::{write_atomic, Access};

pub const FILE: &str = "who.json";
/// The home's own, once it goes by its new name. The other stays as it was: a home
/// that goes back to the program before finds it, in the words that one reads.
pub const NEW_FILE: &str = "who-uru.json";

/// The link's `who`: what a computer holds, if anything.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
}

/// The answer, and the home's `who` event: the newer one, or nothing where
/// both hold the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
}

/// None where there is no file. A damaged one is an error: what it said is
/// not known, and that is not the same as nothing.
pub fn load(dir: &Path) -> Result<Option<Who>> {
    load_file(dir, FILE)
}

/// The home's own.
pub fn load_home(dir: &Path) -> Result<Option<Who>> {
    if crate::called::mine().is_new() && dir.join(NEW_FILE).exists() {
        return load_file(dir, NEW_FILE);
    }
    load(dir)
}

fn load_file(dir: &Path, file: &str) -> Result<Option<Who>> {
    match std::fs::read_to_string(dir.join(file)) {
        Ok(text) => Who::read(&text)
            .map(Some)
            .with_context(|| format!("{file} is damaged")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {file}")),
    }
}

pub fn keep(dir: &Path, who: &Who) -> Result<()> {
    keep_file(dir, FILE, who)
}

pub fn keep_home(dir: &Path, who: &Who) -> Result<()> {
    keep_file(dir, if who.is_new() { NEW_FILE } else { FILE }, who)
}

fn keep_file(dir: &Path, file: &str, who: &Who) -> Result<()> {
    write_atomic(&dir.join(file), who.text().as_bytes(), Access::Private)
        .with_context(|| format!("keeping {file}"))
}

/// What a home that begins its list signs it with: its program's name.
pub fn labels() -> &'static Labels {
    match crate::called::mine().is_new() {
        true => &NEW,
        false => &OLD,
    }
}

/// Seconds, for a number that is at least the time.
pub fn now() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |t| t.as_secs())
}
