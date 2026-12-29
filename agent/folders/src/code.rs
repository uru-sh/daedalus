//! `code/code.json`: what a build has to know of the code an app brings, and
//! app.json has no word for. Only what comes with Daedalus has it, so its words
//! are no promise to anybody (contract, "code/").

use crate::says;
use crate::Reading;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Its one file that is read here; the rest is compiled in or imported.
pub const FILE: &str = "code/code.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Code {
    /// What each computer of the home runs for it.
    pub reader: Reader,
    /// What stands before the names of its tools, where assistants have some.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector: Option<String>,
    /// Where its page stands among those of its category.
    pub order: u16,
    /// The tables it keeps.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keeps: BTreeMap<String, Table>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reader {
    /// The version of its messages.
    pub protocol: u32,
    pub systems: Vec<String>,
}

/// One table. Of detail: whose rows it belongs to, by which field, for how many
/// days, and the owner's field that counts it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Table {
    pub key: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
}

/// The handler of `code/`.
pub fn read(r: &mut Reading) {
    if r.from != crate::From::Daedalus {
        r.said.push(says::CODE.with(&[("folder", &r.folder)]));
    } else if r.tree.contains_key(FILE) {
        r.code = r.document(FILE);
    }
}
