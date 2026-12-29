//! A pin, and the list of them. What each word means, with an example per case,
//! is in README.md beside this folder's Cargo.toml: this is the code of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

pub mod version;

/// The one format there is. A new number is a file that says the old words
/// differently; a new word that may be passed over needs none.
pub const FORMAT: u32 = 1;

/// The kinds of system a build is for today. A list may name others.
pub const SYSTEMS: [&str; 6] = [
    "linux-x64",
    "linux-arm64",
    "mac-x64",
    "mac-arm64",
    "windows-x64",
    "windows-arm64",
];

/// This computer's; None for one nothing is built for.
pub fn here() -> Option<&'static str> {
    of(std::env::consts::OS, std::env::consts::ARCH)
}

/// The system of an operating system and a processor, as Rust names both.
pub fn of(os: &str, processor: &str) -> Option<&'static str> {
    let os = if os == "macos" { "mac" } else { os };
    let arch = match processor {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    let is = |s: &&str| s.split_once('-') == Some((os, arch));
    SYSTEMS.into_iter().find(is)
}

/// One system's build of a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    /// `sha256:` and 64 small hex digits: of the file, or of this system's image.
    pub digest: String,
    /// What is downloaded, in bytes.
    pub size: u64,
    /// What it takes on the disk, in bytes, where a check needs to know before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked: Option<u64>,
}

/// Whether the version before can open the data once this one has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Data {
    /// It keeps none.
    None,
    /// It can.
    Same,
    /// It cannot, or nobody has said.
    #[default]
    OneWay,
}

impl Data {
    fn unsaid(&self) -> bool {
        *self == Self::OneWay
    }
}

/// A word this reader does not know is the careful one.
impl<'de> Deserialize<'de> for Data {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(from)?.as_str() {
            "none" => Self::None,
            "same" => Self::Same,
            _ => Self::OneWay,
        })
    }
}

/// What is new in a version, made short: some of what its maker wrote, in the
/// maker's words, and where all of it is. Of an app (the list) and of Daedalus
/// itself (`about.json`), so both are shown the same way.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    /// What to read before the update: all of it, always.
    pub before: Vec<String>,
    /// The first few of what changed.
    pub new: Vec<String>,
    /// How many changes the maker wrote down.
    pub of: u32,
    /// The page with all of it.
    pub all: String,
}

/// One version of a thing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    /// Where it is: an image's `repository:tag`, or a file's address. Not said
    /// where the thing's own file says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// By system. One without a line has no build.
    pub builds: BTreeMap<String, Build>,
    #[serde(default, skip_serializing_if = "Data::unsaid")]
    pub data: Data,
    /// The oldest version that may move straight to this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comes_from: Option<String>,
    /// What a reader has to know how to do, or leave this version alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// What its maker says is new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Notes>,
}

/// A thing: its version now, and those before that are still of use, the
/// newest first (a stop on the way for `comesFrom`, or the way back).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    #[serde(flatten)]
    pub now: Release,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<Release>,
}

/// The list of tested versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub format: u32,
    /// `2026-12-28T10:00:00Z`. The later of two lists is the one that counts.
    pub made: String,
    /// `2027-03-28`. After that day nobody has said it is still so.
    pub until: String,
    pub things: BTreeMap<String, Thing>,
}

/// What a computer can do next about a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// It has the newest, or something the list cannot be compared with.
    Nothing,
    To(&'a Release),
    /// There is a newer one, and it asks for something this reader cannot do.
    NewerReader(&'a Release),
    /// There is a newer one, with no build for this system.
    NoBuild(&'a Release),
    /// There is a newer one, and what runs is older than it may come from.
    TooOld(&'a Release),
}

impl Build {
    /// The digest without its `sha256:`.
    pub fn hex(&self) -> &str {
        self.digest.strip_prefix("sha256:").unwrap_or_default()
    }

    pub fn check(&self) -> Result<(), String> {
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if self.hex().len() != 64 || !self.hex().bytes().all(hex) {
            return Err(format!("{:?} is not a fingerprint", self.digest));
        }
        if self.size == 0 {
            return Err("a build of no size".into());
        }
        Ok(())
    }
}

impl Release {
    pub fn check(&self) -> Result<(), String> {
        for v in std::iter::once(&self.version).chain(&self.comes_from) {
            if !version::valid(v) {
                return Err(format!("{v:?} is not a version"));
            }
        }
        self.builds.values().try_for_each(Build::check)
    }

    /// Its image for `system`, as a plan and a host's lock name it.
    pub fn image(&self, system: &str) -> Option<String> {
        let build = self.builds.get(system)?;
        Some(format!("{}@{}", self.from.as_ref()?, build.digest))
    }

    /// Whether a reader that can do `can` can work with it.
    pub fn known(&self, can: &[&str]) -> bool {
        self.needs.iter().all(|n| can.contains(&n.as_str()))
    }
}

impl Thing {
    pub fn check(&self) -> Result<(), String> {
        self.all().try_for_each(Release::check)
    }

    pub fn all(&self) -> impl Iterator<Item = &Release> {
        std::iter::once(&self.now).chain(&self.before)
    }

    /// The version a computer without it starts with.
    pub fn first(&self, system: &str, can: &[&str]) -> Next<'_> {
        self.pick(self.all(), system, can, |_| true)
    }

    /// What a computer on `running` moves on to: the newest it can take from there.
    pub fn next(&self, running: &str, system: &str, can: &[&str]) -> Next<'_> {
        let newer = |r: &&Release| version::newer(&r.version, running) == Some(true);
        self.pick(self.all().filter(newer), system, can, |r| {
            let from = r.comes_from.as_deref();
            from.is_none_or(|from| version::newer(from, running) == Some(false))
        })
    }

    /// The first of `these` that works, or why the newest does not.
    fn pick<'a>(
        &self,
        these: impl Iterator<Item = &'a Release>,
        system: &str,
        can: &[&str],
        reached: impl Fn(&Release) -> bool,
    ) -> Next<'a> {
        let mut why = Next::Nothing;
        for r in these {
            let not = if !r.known(can) {
                Next::NewerReader(r)
            } else if !r.builds.contains_key(system) {
                Next::NoBuild(r)
            } else if !reached(r) {
                Next::TooOld(r)
            } else {
                return Next::To(r);
            };
            if why == Next::Nothing {
                why = not;
            }
        }
        why
    }
}

/// What a thing that moves by itself, with nobody pressing, takes next: of the
/// first of `things` (one of each list, the list that counts first) that has
/// something for it. `runs` is what is there now. None: that one stays.
///
/// Never one that is older, nor one that `runs` may not come from, nor one after
/// which the way back is shut. Where nothing is known of what runs, or this
/// reader cannot work with it (it is itself older than the one that brought it),
/// it starts as a computer without the thing does.
pub fn by_itself<'a>(
    things: impl IntoIterator<Item = &'a Thing>,
    runs: Option<&Release>,
    system: &str,
    can: &[&str],
) -> Option<&'a Release> {
    let runs = runs.filter(|r| r.known(can));
    things.into_iter().find_map(|thing| {
        let next = match runs {
            Some(r) => thing.next(&r.version, system, can),
            None => thing.first(system, can),
        };
        match next {
            Next::To(r) if runs.is_none() || r.data != Data::OneWay => Some(r),
            _ => None,
        }
    })
}

impl List {
    pub fn read(text: &[u8]) -> Result<Self, String> {
        let list: Self = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        list.check()?;
        Ok(list)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("format {}", self.format));
        }
        if !like(&self.made, "0000-00-00T00:00:00Z") || !like(&self.until, "0000-00-00") {
            return Err("it does not say from when until when it is".into());
        }
        for (id, thing) in &self.things {
            thing.check().map_err(|e| format!("{id}: {e}"))?;
        }
        Ok(())
    }

    /// Whether nobody has said, on `now` (`2027-03-29T…`), that it is still so.
    pub fn old(&self, now: &str) -> bool {
        now.get(..10).is_some_and(|day| day > self.until.as_str())
    }
}

/// A time as text sorts as it passed only in one shape.
fn like(text: &str, shape: &str) -> bool {
    let same = |(a, b): (u8, u8)| {
        if b == b'0' {
            a.is_ascii_digit()
        } else {
            a == b
        }
    };
    text.len() == shape.len() && text.bytes().zip(shape.bytes()).all(same)
}

#[cfg(test)]
mod tests;
