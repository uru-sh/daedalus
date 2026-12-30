//! The files an agent of 0.51 or before left on this computer, put into the
//! words of today: once, at the first start after the update and before
//! anything reads them. No other code knows the old words.
//!
//! | file          | was                                               | is                   |
//! |---------------|---------------------------------------------------|----------------------|
//! | `config.toml` | `holds`, five jobs; before 0.48 `mode`            | `duties`, two of them |
//! | `config.toml` | `allow` with `runners`, `providers`, `claude_sessions`, `remote_control` | the offers' names |
//! | `config.toml` | `controller_address`, `controller_pin` (up to 0.48) | `settings_address`, `settings_key` |
//! | `placed.json`, `containers/orders.json`, `home/site/modules.json` | orders, and a list of names | what is wanted where (list/before.rs) |
//! | `jobs.json`   | where each job was, which nothing read             | gone                 |
//!
//! The plans on the disk need no step: they are read in any words
//! (daedalus_plan::older), and are of today when they are next written.
//!
//! `config.toml` is written whole beside itself and takes its place in one step,
//! so a cut leaves all of the old or all of the new. The next start does what is
//! left, and one more changes nothing.
//!
//! **An update that goes back** (update/probation.rs) says the old words again
//! first (`back`): the agent it puts in place reads no others, and a computer
//! that keeps a home would otherwise wake up without it.
//!
//! **Goes** when no computer comes from 0.51 or older, with
//! core/src/link/before.rs.

use std::path::Path;

use anyhow::{Context, Result};
use daedalus_core::duties::Duty;
use daedalus_core::link::before;
use daedalus_plan::older;
use toml_edit::{value, Array, DocumentMut, Item};

use crate::core::config::{Config, ALLOW_VERSION};
use crate::list::before as lists;
use crate::util::{write_atomic, Access};

/// `allow_version` of 0.47 to 0.51.
const BEFORE: i64 = 2;

/// What 0.48 to 0.51 write into `holds` for a home.
const FIVE: [&str; 5] = ["settings", "sign-in", "database", "door", "builds"];

/// All of it, for the config.toml at `path`. An error stops the start: read
/// half in old words, a computer could lose its home, or allow what its owner
/// had switched off.
pub fn files(path: &Path) -> Result<()> {
    config(path)?;
    let jobs = path.with_file_name("jobs.json");
    // Asked first: on NixOS the folder is read-only, and there even removing
    // what is not there is an error (tests/older-computer-vm.py).
    if !jobs.try_exists()? {
        return Ok(());
    }
    std::fs::remove_file(jobs).context("removing jobs.json")
}

/// What the home and this computer keep of what runs where, in `data`. Once the
/// config is read: it can say where that folder is.
pub fn records(data: &Path) -> Result<()> {
    lists::files(data).context("what runs where")
}

/// The config.toml at `path` alone: what `install` and `pair` ask for too,
/// which may come before the service's first start.
pub fn config(path: &Path) -> Result<()> {
    rewrite(path, forward)
}

/// The old words again, for the agent an update goes back to: the config.toml
/// at `path`, and the plans in the files beside it.
pub fn back(path: &Path, data: &Path) -> Result<()> {
    rewrite(path, backward)?;
    lists::files_back(data).context("what runs where")?;
    older::FILES.iter().try_for_each(|name| {
        let file = data.join(name);
        plans(&file).with_context(|| format!("{}", file.display()))
    })
}

fn plans(file: &Path) -> Result<()> {
    let text = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        text => text?,
    };
    // One that is no JSON is for its reader to refuse.
    let Ok(mut all) = serde_json::from_slice(&text) else {
        return Ok(());
    };
    older::back(&mut all, 1);
    write_atomic(file, &serde_json::to_vec(&all)?, Access::Private)?;
    Ok(())
}

fn rewrite(path: &Path, change: impl Fn(&mut DocumentMut) -> bool) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    // One that is no TOML is for its reader to refuse, with the place.
    let Ok(mut doc) = text.parse::<DocumentMut>() else {
        return Ok(());
    };
    if !change(&mut doc) {
        return Ok(());
    }
    let edited = doc.to_string();
    toml::from_str::<Config>(&edited)
        .with_context(|| format!("{} would not parse in new words", path.display()))?;
    crate::private::check_owner(path)?;
    crate::core::config::put(path, &edited)
}

fn words(item: Option<&Item>) -> Vec<String> {
    let list = item.and_then(Item::as_array).into_iter().flatten();
    list.filter_map(|v| Some(v.as_str()?.trim().to_string()))
        .collect()
}

fn list<'a>(names: impl IntoIterator<Item = &'a str>) -> Item {
    value(names.into_iter().collect::<Array>())
}

/// Each name of `allow` through `name`, and the version it then has.
fn renamed(doc: &mut DocumentMut, name: fn(&str) -> &str, version: Option<i64>) {
    let names = words(doc.get("allow"));
    if names.iter().any(|n| name(n) != n) {
        doc["allow"] = list(names.iter().map(|n| name(n)));
    }
    if let Some(version) = version {
        doc["allow_version"] = value(version);
    }
}

fn forward(doc: &mut DocumentMut) -> bool {
    let mut moved = false;
    // Where both are there the old one is the newer: only an agent of before
    // 0.48, put back by a failed update, leaves them apart.
    for (was, is) in [
        ("controller_address", "settings_address"),
        ("controller_pin", "settings_key"),
    ] {
        if let Some(item) = doc.remove(was) {
            doc[is] = item;
            moved = true;
        }
    }
    let mode = doc.remove("mode");
    let holds = doc.remove("holds");
    moved |= mode.is_some() || holds.is_some();
    let mut held = words(holds.as_ref());
    if mode.as_ref().and_then(Item::as_str) == Some("controller") {
        held = FIVE.map(String::from).into();
        doc["updates"] = value("nix");
    }
    let duties = Duty::ALL.map(Duty::name);
    let duties = duties.into_iter().filter(|d| held.iter().any(|h| h == d));
    let duties: Vec<_> = duties.collect();
    if !duties.is_empty() {
        doc["duties"] = list(duties);
    }
    let version = doc.get("allow_version").and_then(Item::as_integer);
    // A list from before `allow_version` keeps none: what it did not say is
    // written down beside this (permit.rs `settle`).
    let version = version.unwrap_or(0);
    if version < i64::from(ALLOW_VERSION) {
        let names = words(doc.get("allow"));
        let old = names.iter().any(|n| before::offer(n) != n);
        let next = (version == BEFORE).then_some(ALLOW_VERSION.into());
        moved |= old || next.is_some();
        renamed(doc, before::offer, next);
    }
    moved
}

fn backward(doc: &mut DocumentMut) -> bool {
    let duties = doc.remove("duties");
    let had = words(duties.as_ref());
    if had.iter().any(|d| d == Duty::Settings.name()) {
        doc["holds"] = list(FIVE);
    } else if !had.is_empty() {
        doc["holds"] = list(had.iter().map(String::as_str));
    }
    let version = doc.get("allow_version").and_then(Item::as_integer);
    let ours = version == Some(ALLOW_VERSION.into());
    if ours {
        renamed(doc, before::name, Some(BEFORE));
    }
    ours || duties.is_some()
}

#[cfg(test)]
mod tests;
