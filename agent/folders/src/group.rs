//! `group.json`: a name, a picture and an order for the folders inside one
//! (contract, section 7). It runs nothing and keeps nothing.

use crate::app::Category;
use crate::json::At;
use crate::says;
use crate::Reading;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub about: String,
    pub category: Category,
    /// Of its tabs. A name that is not there is skipped; one it does not say
    /// comes after.
    #[serde(default)]
    pub order: Vec<String>,
    /// What is ticked when somebody adds the whole group.
    #[serde(default)]
    pub suggest: Vec<String>,
}

/// The handler of `group.json`.
pub fn read(r: &mut Reading) {
    let Some(mut group) = r.document::<Group>("group.json") else {
        return;
    };
    if group.id != r.folder {
        r.said.push(says::OTHER_ID.with(&[
            ("folder", &r.folder),
            ("file", &"group.json"),
            ("id", &group.id),
        ]));
    } else if !crate::chars::id(&group.id) {
        let at = At::file(r.folder, "group.json").to(&["id"]);
        r.said
            .push(says::BAD_ID.with(&[("at", &at), ("id", &group.id)]));
    }
    // The apps that are there, in its order.
    let there = r.inside;
    group.order.retain(|id| there.contains(id));
    let after = there.iter().filter(|id| !group.order.contains(id));
    let after: Vec<_> = after.cloned().collect();
    group.order.extend(after);
    group.suggest.retain(|id| there.contains(id));
    r.group = Some(group);
}
