//! Going to the new name on a Mac (node/moving/): launchd's jobs, and the app.
//!
//! The new app is inside the old one, signed with its own identifiers
//! (macos/package.sh). Its jobs have labels of their own, so both services are
//! registered at once; there is one window, which changes at the end.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};

use super::bundle;
use super::launchd::{
    cli_link, crate_version, daemon_plist_of, daemon_target, ensure_home, kickstart_tray,
    launchctl_timeout, link_cli, tray_plist_of, write_service_job, write_window_job,
};
use super::leaving::{bootout, windows_and_claude};
use crate::called::{Called, NEW, OLD};
use crate::core::moving::{Hands, Places};

pub fn places() -> Places {
    Places {
        old: super::data_of(&OLD),
        new: super::data_of(&NEW),
        records: super::home_of(&NEW),
        open_blocks: false,
    }
}

/// The new app, in the old one.
fn inside() -> PathBuf {
    let helpers = bundle::canonical_of(&OLD).join("Contents/Helpers");
    helpers.join(bundle::app_name(&NEW))
}

/// The new window's program.
pub fn window() -> PathBuf {
    bundle::tray_exe(&bundle::canonical_of(&NEW))
}

pub struct System {
    /// Every app stopped, and none starts before a service starts it.
    pub rest: fn() -> Result<(), String>,
}

fn ended(c: &Called) -> Result<()> {
    bootout(&daemon_target(c)).map_err(anyhow::Error::msg)
}

fn started(c: &Called) -> Result<()> {
    let plist = daemon_plist_of(c);
    launchctl_timeout(&["bootstrap", "system", &plist.to_string_lossy()], 30).map(drop)
}

impl Hands for System {
    fn folder(&mut self) -> Result<()> {
        ensure_home(&super::home_of(&NEW))
    }

    fn put(&mut self) -> Result<()> {
        put()
    }

    fn stop_new(&mut self) -> Result<()> {
        ended(&NEW)
    }

    fn off(&mut self) -> Result<()> {
        off()
    }

    fn new_there(&self) -> bool {
        daemon_plist_of(&NEW).exists()
    }

    fn old_there(&self) -> bool {
        daemon_plist_of(&OLD).exists()
    }

    fn rest(&mut self) -> Result<(), String> {
        (self.rest)()
    }

    fn words_back(&mut self) -> Result<()> {
        let new = bundle::service_exe(&bundle::canonical_of(&NEW));
        crate::exec::asked(&new, &["moving", "back"], Duration::from_secs(60)).map(drop)
    }

    fn lock(&mut self) -> io::Result<Option<File>> {
        crate::service::lock_now()
    }

    fn link(&mut self, to: &Path, at: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }

    fn clean(&mut self) -> Result<()> {
        clean()
    }
}

/// The app this Mac's update brought, put as an update puts one: a copy that
/// only root reaches, checked for our team and the new identifiers.
pub fn put() -> Result<()> {
    let slot = bundle::slot_of(&NEW);
    let staged = bundle::stage_copy(&inside(), &slot)?;
    bundle::seal(&staged)?;
    bundle::check(&staged, &crate_version(), true)?;
    to_disk(&staged)?;
    ended(&NEW)?;
    slot.swap_in()?;
    slot.retire();
    write_service_job(&NEW, &super::home_of(&NEW))?;
    started(&NEW)
}

/// Every file of it: a copy is in memory for some seconds more, and the old one
/// hands over only to a program that a power cut cannot take back.
fn to_disk(at: &Path) -> Result<()> {
    let m = std::fs::symlink_metadata(at)?;
    if m.is_dir() {
        for e in std::fs::read_dir(at)? {
            to_disk(&e?.path())?;
        }
    }
    if m.is_symlink() {
        return Ok(());
    }
    let synced = File::open(at).and_then(|f| f.sync_all());
    synced.with_context(|| format!("flushing {}", at.display()))
}

fn forget(c: &Called) -> Result<()> {
    ended(c)?;
    file_gone(&daemon_plist_of(c))
}

fn file_gone(file: &Path) -> Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", file.display()))
        }
        _ => Ok(()),
    }
}

/// The app of one side and what an update keeps beside it, which are in `folder`.
fn app_gone(c: &Called, folder: &Path) -> Result<()> {
    for name in [".update".to_string(), bundle::app_name(c)] {
        let at = folder.join(name);
        match std::fs::remove_dir_all(&at) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("removing {}", at.display()))
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn off() -> Result<()> {
    forget(&NEW)?;
    app_gone(&NEW, &super::home_of(&NEW))
}

/// The old service first: from there on it is this one's alone.
pub fn clean() -> Result<()> {
    if !bundle::canonical_of(&NEW).is_dir() {
        bail!("there is no {} to go to", NEW.app);
    }
    forget(&OLD)?;
    // Whoever signs in from now on has the new window; who is there now, at once.
    write_window_job(&NEW)?;
    file_gone(&tray_plist_of(&OLD))?;
    windows_and_claude(&OLD).map_err(anyhow::Error::msg)?;
    kickstart_tray();

    if std::fs::symlink_metadata(cli_link(&OLD)).is_ok_and(|m| m.is_symlink()) {
        // The old one stays until the release after this one: people have it in their
        // hands, and in their scripts.
        link_cli(&NEW);
        link_cli(&OLD);
    }
    // It was in the data folder, and went along with it.
    app_gone(&OLD, &super::default_data_dir())
}
