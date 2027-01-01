//! Going to the new name (node/moving/): which folder is this computer's, and
//! what the steps ask of a system.

use std::io;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::called::{mine, Called, NEW, OLD, ON};

/// The folder with everything on this computer in it: under the new name if it
/// is there, else under the old one. A new one without a key never hides an old
/// one, and where no release moves yet there is no new one.
pub fn one_folder(old: PathBuf, new: PathBuf) -> PathBuf {
    match ON {
        true => the_folder(old, new),
        false => old,
    }
}

/// The same once a release moves. A key counts by its owner, and through a link in
/// the new place not at all: on Windows anybody may make either beside ours.
pub fn the_folder(old: PathBuf, new: PathBuf) -> PathBuf {
    let keyed = |dir: &Path| crate::private::check_owner(&dir.join("identity.key")).is_ok();
    let link = |dir: &Path| std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_symlink());
    let new_one = match (old.is_dir(), new.is_dir()) {
        (true, true) if keyed(&old) => keyed(&new) && (link(&old) || !link(&new)),
        (true, true) => keyed(&new) || mine().is_new(),
        (false, false) => mine().is_new(),
        (_, is) => is,
    };
    if new_one {
        new
    } else {
        old
    }
}

/// What is at `new` before the folder gets that name: an empty folder goes, anything
/// else is somebody's, and gets a name beside it. Ours never comes here (`the_folder`).
pub fn aside(new: &Path) -> io::Result<()> {
    let _ = std::fs::remove_dir(new);
    if std::fs::symlink_metadata(new).is_err() {
        return Ok(());
    }
    let mut to = new.as_os_str().to_owned();
    let now = daedalus_core::time::unix().as_millis();
    to.push(format!(".aside-{now}"));
    std::fs::rename(new, &to)?;
    eprintln!(
        "moving: {} was there and is {} now",
        new.display(),
        Path::new(&to).display()
    );
    crate::util::power_cut();
    Ok(())
}

/// Whether `at` is the link a move leaves in the place of the old folder: made by
/// `owner`, to `to` and nowhere else, and that a folder of theirs which nobody else
/// may write. Anybody else's, or one to another place, is not.
#[cfg(any(target_os = "macos", all(test, unix)))]
pub fn our_link(at: &Path, to: &Path, owner: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let of = |p: &Path| {
        std::fs::symlink_metadata(p)
            .ok()
            .filter(|m| m.uid() == owner)
    };
    of(at).is_some_and(|m| m.is_symlink())
        && std::fs::read_link(at).is_ok_and(|is| is == to)
        && of(to).is_some_and(|m| m.is_dir() && m.mode() & 0o022 == 0)
}

/// The same of a person's own folder in `parent`: it has no key, and moves when
/// their window or session first starts under the new name (`persons_move`).
pub fn persons(parent: &Path, name: fn(&Called) -> &'static str) -> PathBuf {
    let (old, new) = (parent.join(name(&OLD)), parent.join(name(&NEW)));
    if ON && (new.is_dir() || mine().is_new() && !old.is_dir()) {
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
    /// The new service is registered.
    fn new_there(&self) -> bool;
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
