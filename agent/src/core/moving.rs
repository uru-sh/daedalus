//! Going to the new name (node/moving/): which folder is this computer's, and
//! what the steps ask of a system.

use std::io;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::called::{mine, Called, NEW, OLD};

/// The folder with everything on this computer in it: under the new name if it
/// is there, else under the old one. A new one without a key never hides an old
/// one that has it. With neither, it is the asker's own.
pub fn one_folder(old: PathBuf, new: PathBuf) -> PathBuf {
    let keyed = |dir: &Path| dir.join("identity.key").exists();
    let new_one = match (old.is_dir(), new.is_dir()) {
        (true, true) => keyed(&new) || !keyed(&old),
        (false, false) => mine().is_new(),
        (_, is) => is,
    };
    if new_one {
        new
    } else {
        old
    }
}

/// The same of a person's own folder in `parent`: it has no key, and moves when
/// their window or session first starts under the new name (`persons_move`).
pub fn persons(parent: &Path, name: fn(&Called) -> &'static str) -> PathBuf {
    let (old, new) = (parent.join(name(&OLD)), parent.join(name(&NEW)));
    if new.is_dir() || (mine().is_new() && !old.is_dir()) {
        new
    } else {
        old
    }
}

/// Where everything is.
#[derive(Clone, Debug)]
pub struct Places {
    /// The data under the old name, and under the new one.
    pub old: PathBuf,
    pub new: PathBuf,
    /// The new program's folder, where the records are.
    pub records: PathBuf,
    /// An open file keeps its folder from being renamed (Windows).
    pub open_blocks: bool,
}

/// What a system does for it. Each may be asked again after a cut.
pub trait Hands {
    /// The new program's folder, where the records go too: root's alone.
    fn folder(&mut self) -> Result<()>;
    /// The new program in its place, its service registered and started anew.
    fn put(&mut self) -> Result<()>;
    /// The new service stopped. It stays registered.
    fn stop_new(&mut self) -> Result<()>;
    /// The new service and its program gone.
    fn off(&mut self) -> Result<()>;
    /// The old service is registered.
    fn old_there(&self) -> bool;
    /// Every app stopped, and none starts before a service starts it.
    fn rest(&mut self) -> Result<(), String>;
    /// The settings in the words the old one reads, by the new one.
    fn words_back(&mut self) -> Result<()>;
    /// The lock of whoever works, if it is free.
    fn lock(&mut self) -> io::Result<Option<std::fs::File>>;
    /// `at` a link to the folder `to`.
    fn link(&mut self, to: &Path, at: &Path) -> io::Result<()>;
    /// The old service, program and window gone, the new window there.
    fn clean(&mut self) -> Result<()>;
}
