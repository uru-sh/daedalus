//! `versions.json`: the versions that work, for this app's things (contract,
//! section 6). Each is a pin, in the one format there is (agent/pins/README.md).

use crate::app::choices;
use crate::chars;
use crate::json::At;
use crate::says;
use crate::Reading;
pub use daedalus_pins::Thing;
use daedalus_pins::{version, Next, Release, FORMAT, SYSTEMS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Display;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Versions {
    pub format: u32,
    /// By thing. Once read, each says where it is.
    pub things: BTreeMap<String, Thing>,
}

impl Versions {
    /// The image a computer of `system` starts with, by thing. One without a
    /// build for it is not among them.
    pub fn images<'a>(
        &'a self,
        system: &'a str,
    ) -> impl Iterator<Item = (&'a String, String)> + 'a {
        let first = move |t: &Thing| match t.first(system, &[]) {
            Next::To(r) => r.image(system),
            _ => None,
        };
        let things = self.things.iter();
        things.filter_map(move |(name, t)| Some((name, first(t)?)))
    }
}

/// The handler of `versions.json`.
pub fn read(r: &mut Reading) {
    let at = At::file(r.folder, "versions.json");
    let Some(mut versions) = r.document::<Versions>("versions.json") else {
        return;
    };
    let mut not = |at: &At, kind: &dyn Display| {
        r.said.push(says::NOT_A.with(&[("at", at), ("kind", kind)]));
    };
    if versions.format != FORMAT {
        not(&at.to(&["format"]), &FORMAT);
    }
    // An app.json that does not read has said so.
    let things = r.app.as_ref().map(|a| &a.things);
    for (name, thing) in &mut versions.things {
        let at_all = at.to(&["things"]);
        let Some(things) = things else { continue };
        let Some(of) = things.get(name) else {
            let place = "app.json, things,";
            r.said
                .push(says::NO_SUCH.with(&[("at", &at_all), ("place", &place), ("id", name)]));
            continue;
        };
        let at = at_all.to(&[name]);
        for release in std::iter::once(&mut thing.now).chain(&mut thing.before) {
            one(release, &at, &of.from.at, &mut r.said);
        }
    }
    r.versions = Some(versions);
}

/// One version of the image `repository`.
fn one(release: &mut Release, at: &At, repository: &str, said: &mut Vec<String>) {
    let mut not = |at: &At, kind: &dyn Display| {
        said.push(says::NOT_A.with(&[("at", at), ("kind", kind)]));
    };
    let versions = [
        ("version", Some(&release.version)),
        ("comesFrom", release.comes_from.as_ref()),
    ];
    for (word, v) in versions {
        if v.is_some_and(|v| !version::valid(v)) {
            not(
                &at.to(&[word]),
                &"a version like 1.4.0, which starts with a digit",
            );
        }
    }
    // A word nobody here knows keeps a computer from this version.
    if !release.needs.iter().all(|n| chars::id(n)) {
        not(&at.to(&["needs"]), &"words like convert or linux-2");
    }
    // Its tag is its version, unless it says another.
    let from = release.from.get_or_insert_with(|| {
        let tag = release.version.split('+').next().unwrap_or_default();
        format!("{repository}:{tag}")
    });
    let tag = from
        .strip_prefix(repository)
        .and_then(|t| t.strip_prefix(':'));
    if !tag.is_some_and(chars::version) {
        not(
            &at.to(&["from"]),
            &format!("{repository} and its tag, like {repository}:1.4.0"),
        );
    }
    let mut unknown = Vec::new();
    for (system, build) in &release.builds {
        let at = at.to(&["builds"]);
        let images: Vec<_> = SYSTEMS
            .into_iter()
            .filter(|s| s.starts_with("linux-"))
            .collect();
        if !images.contains(&system.as_str()) {
            unknown.push(choices(&at, system, &images));
        }
        if build.size == 0 {
            not(
                &at.to(&[system, "size"]),
                &"what is downloaded for it, in bytes",
            );
        } else if build.check().is_err() {
            not(
                &at.to(&[system, "digest"]),
                &"sha256: and 64 letters and digits",
            );
        }
    }
    said.extend(unknown);
}
