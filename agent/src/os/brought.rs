//! What the apps of a Mac wrote to the wrong disk, and where it is now.
//!
//! The Linux of 0.5.4 and 0.5.5 (`mac-linux-v3`) kept it on its own disk, which
//! was a fresh copy at each start. helper.swift keeps the last one of those, and
//! linux/brought.rs, inside the next Linux, brings what is on it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Each disk by its name (`left-<when>`), and what else of an app is here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Brought {
    pub disks: BTreeMap<String, Step>,
    pub beside: Vec<Beside>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// No app had anything on it.
    Nothing,
    /// Copied, compared and in its place. Its disk stays until a later start of
    /// the Linux has compared it again.
    Copied,
    /// That was done: the disk may go.
    Checked,
}

/// A second folder of an app, which had one already. Neither was touched.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beside {
    pub app: String,
    /// When something in it was written last, in seconds since 1970.
    #[cfg_attr(test, ts(type = "number"))]
    pub at: u64,
    /// In bytes.
    #[cfg_attr(test, ts(type = "number"))]
    pub size: u64,
}

/// The images no agent from 0.5.6 on starts, by their fingerprints: `mac-linux-v1`
/// and `-v2`, whose apps' folder has another name, and `-v3`, which loses it.
const NOT_ANY_MORE: [&str; 3] = [
    "99de22f946f0febe698850660856fa84ab6c80a6dbab218f5fa0feae7401fa2f",
    "9e22ed51e2f1917e080f4e083050f2886aeb1af02999fe509652c8156a185cbd",
    "a39ca94155d95f0418a82495f8fcdbdd4e4b417bf78d4df3d170de8fb7cfcd6b",
];

pub fn not_any_more(image: &str) -> bool {
    NOT_ANY_MORE.contains(&image)
}

/// The disks an older Linux left, in `own/` of the Mac's agent: `system.img`
/// until helper.swift puts it aside, then `left/<when>.img`.
pub struct Left {
    own: PathBuf,
}

impl Left {
    pub fn new(own: &Path) -> Self {
        Self { own: own.into() }
    }

    fn old(&self) -> PathBuf {
        self.own.join("system.img")
    }

    fn dir(&self) -> PathBuf {
        self.own.join("left")
    }

    /// Those Linux was given, by the names it knows them by.
    pub fn disks(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.dir()).into_iter().flatten();
        let names = all
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok());
        let ids = names.filter_map(|n| Some(format!("left-{}", n.strip_suffix(".img")?)));
        let mut ids: Vec<String> = ids.collect();
        ids.sort();
        ids
    }

    /// Something of an older Linux is still to be brought.
    pub fn any(&self) -> bool {
        self.old().exists() || !self.disks().is_empty()
    }

    /// Whether `name` in `own/` stays when all but the data goes.
    pub fn is(name: &std::ffi::OsStr) -> bool {
        name == "system.img" || name == "left"
    }

    /// The most that what is on them can take, in bytes.
    pub fn most(&self) -> u64 {
        let all = self.disks().into_iter().map(|id| self.file(&id));
        let size = |f: PathBuf| std::fs::metadata(f).map_or(0, |m| m.len());
        all.chain([self.old()]).map(size).sum()
    }

    fn file(&self, disk: &str) -> PathBuf {
        let when = disk.strip_prefix("left-").unwrap_or(disk);
        self.dir().join(format!("{when}.img"))
    }

    /// What Linux said of them: the files of those that are done go. True when it
    /// has to start once more, to look at what it copied.
    pub fn said(&self, said: &Brought) -> Result<bool, String> {
        let mine = self.disks();
        for (disk, _) in said.disks.iter().filter(|(_, s)| **s != Step::Copied) {
            if mine.contains(disk) {
                let file = self.file(disk);
                std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
        Ok(said.disks.values().any(|s| *s == Step::Copied))
    }

    /// Why an app that runs is not stopped for this yet: `free` is what the Mac can
    /// give.
    pub fn no_room_yet(&self, free: u64) -> Option<String> {
        let more = self.most().checked_sub(free).filter(|more| *more > 0)?;
        Some(format!(
            "Daedalus has to copy what your apps keep before it can update what runs them, and this Mac has too little free room. It needs {} more. Nothing was stopped or deleted. It goes on by itself once there is room.",
            mb(more)
        ))
    }

    /// Why no app starts: what Linux said when it could not bring all of it.
    pub fn not_brought(&self, why: &str) -> String {
        let at = self.dir();
        let at = at.display();
        match why.strip_prefix(NO_ROOM).and_then(|n| n.trim().parse::<u64>().ok()) {
            Some(needs) => format!(
                "{STOPS} what they keep has to be copied first, and this Mac has too little free room. It needs {} free. Nothing was deleted: it is in {at}. They start by themselves once there is room.",
                mb(needs * 1_000_000)
            ),
            None => format!(
                "{STOPS} what they kept under the version before could not be brought over whole. Nothing was deleted: it is in {at}. Keep that folder. It is tried again by itself. It said: {why}"
            ),
        }
    }
}

/// How each reason begins for which no app starts and no image is at fault.
pub const STOPS: &str = "No app starts:";
/// How Linux begins when there is no room; the MB it needs follow.
pub const NO_ROOM: &str = "no room:";

fn mb(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000))
}

#[cfg(test)]
#[path = "brought_tests.rs"]
mod tests;
