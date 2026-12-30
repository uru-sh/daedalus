//! Whose each app of the home is: `from` beside `enabled` in `site/modules.json`.

use anyhow::Result;
use daedalus_folders::From;
use serde_json::{json, Value};

use super::{modules, save, site};
use crate::controller::folders::{folders, Folders};

/// The ones a home without NixOS had before it wrote down whose an app is
/// (0.50.0 and 0.51.0). They were ours; any other was its own.
pub(super) const WERE_OURS: [&str; 4] = ["chat", "metube", "myspeed", "stirling-pdf"];

/// Writes down whose each app is that this home has or had, before `folders`
/// reads the first of them: ours never takes the place of one of theirs, nor
/// the data it left. A record stays when its folder goes.
pub fn write_down() -> Result<()> {
    let site = site();
    let Ok(mut all) = modules(&site) else {
        // `step` says why, and touches no app.
        return Ok(());
    };
    for new in [older, |all: &Value| theirs(all, folders())] {
        let new = new(&all);
        if new.is_empty() {
            continue;
        }
        for (id, m) in new {
            all["modules"][id] = m;
        }
        save(&site, &all)?;
    }
    Ok(())
}

/// The one step for a home of 0.50.0 or 0.51.0: whose its apps were.
pub(super) fn older(all: &Value) -> Vec<(String, Value)> {
    let of = all["modules"].as_object().into_iter().flatten();
    let of = of.filter(|(_, m)| m.is_object() && m["from"].is_null());
    of.map(|(id, m)| {
        let ours = WERE_OURS.contains(&id.as_str());
        let from = if ours { From::Daedalus } else { From::Own };
        let mut m = m.clone();
        m["from"] = json!(from);
        (id.clone(), m)
    })
    .collect()
}

/// The home's own folders that are not written down yet.
pub(super) fn theirs(all: &Value, folders: &Folders) -> Vec<(String, Value)> {
    let own = folders
        .index
        .apps
        .iter()
        .filter(|(_, e)| e.from == From::Own);
    own.filter(|(id, _)| all["modules"][id.as_str()].is_null())
        .map(|(id, _)| (id.clone(), json!({"enabled": false, "from": From::Own})))
        .collect()
}
