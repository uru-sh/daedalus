//! `versions.json`: the versions that work, for this app's things (contract,
//! section 6). The list Daedalus publishes says the same about its own.

use crate::app::choices;
use crate::chars;
use crate::json::At;
use crate::says;
use crate::Reading;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Versions {
    pub format: u32,
    pub things: BTreeMap<String, Version>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub version: String,
    /// By platform.
    pub builds: BTreeMap<String, Build>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub digest: String,
}

pub const PLATFORMS: [&str; 2] = ["linux-x64", "linux-arm64"];

/// The handler of `versions.json`.
pub fn read(r: &mut Reading) {
    let at = At::file(r.folder, "versions.json");
    let Some(versions) = r.document::<Versions>("versions.json") else {
        return;
    };
    if versions.format != 1 {
        let gaps: [(&str, &dyn std::fmt::Display); 2] =
            [("at", &at.to(&["format"])), ("kind", &"1")];
        r.said.push(says::NOT_A.with(&gaps));
    }
    for (thing, v) in &versions.things {
        if r.app
            .as_ref()
            .is_some_and(|a| !a.things.contains_key(thing))
        {
            r.said.push(says::NO_SUCH.with(&[
                ("at", &at.to(&["things"])),
                ("place", &"app.json, things,"),
                ("id", thing),
            ]));
        }
        if !chars::version(&v.version) {
            r.said.push(says::NOT_A.with(&[
                ("at", &at.to(&["things", thing, "version"])),
                (
                    "kind",
                    &"a version like 1.4.0, of letters, digits and . _ -",
                ),
            ]));
        }
        for (platform, build) in &v.builds {
            let at = at.to(&["things", thing, "builds"]);
            if !PLATFORMS.contains(&platform.as_str()) {
                r.said.push(choices(&at, platform, &PLATFORMS));
            }
            let digest = build.digest.strip_prefix("sha256:");
            let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
            if !digest.is_some_and(|d| d.len() == 64 && d.bytes().all(hex)) {
                r.said.push(says::NOT_A.with(&[
                    ("at", &at.to(&[platform, "digest"])),
                    ("kind", &"sha256: and 64 letters and digits"),
                ]));
            }
        }
    }
    r.versions = Some(versions);
}
