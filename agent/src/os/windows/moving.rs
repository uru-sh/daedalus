//! Going to the new name on Windows (node/moving/): the Service Control Manager,
//! the registry's Run key, the Start menu.
//!
//! A folder with an open file in it cannot be renamed here. So the service that
//! hands over has opened nothing yet, closes the lock last, and tries for a while.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use windows_service::service::ServiceAccess;
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use super::leaving::{listed, service_gone, stopped, unlisted};
use super::service::{
    install_dir, kill_trays, launch_tray_or_session, register, start_menu_ensure, start_menu_entry,
    tray_register, window_file,
};
use crate::called::{Called, NEW, OLD};
use crate::node::moving::{Hands, Places};

pub fn places() -> Places {
    Places {
        old: super::data_of(&OLD),
        new: super::data_of(&NEW),
        records: install_dir(&NEW),
        open_blocks: true,
    }
}
/// The new window's program.
pub fn window() -> PathBuf {
    install_dir(&NEW).join(window_file(&NEW))
}

pub struct System;

impl Hands for System {
    fn folder(&mut self) -> Result<()> {
        let dir = install_dir(&NEW);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        super::acl::check_admins_alone_write(&dir)
    }

    fn put(&mut self) -> Result<()> {
        put()
    }

    fn stop_new(&mut self) -> Result<()> {
        stopped(&NEW).map(drop)
    }

    fn off(&mut self) -> Result<()> {
        off()
    }

    fn old_there(&self) -> bool {
        ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).is_ok_and(|m| {
            m.open_service(OLD.service, ServiceAccess::QUERY_STATUS)
                .is_ok()
        })
    }
    fn rest(&mut self) -> Result<(), String> {
        crate::node::containers::pause()
    }

    fn words_back(&mut self) -> Result<()> {
        let mut cmd = Command::new(install_dir(&NEW).join(Called::file(NEW.service)));
        cmd.args(["moving", "back"]);
        crate::exec::stdout_or(cmd, Duration::from_secs(60), crate::exec::Text::Lossy)
            .map(drop)
            .map_err(|e| anyhow::anyhow!("the settings in the words of before: {e}"))
    }

    fn lock(&mut self) -> io::Result<Option<File>> {
        crate::service::lock_now()
    }

    fn link(&mut self, to: &Path, at: &Path) -> io::Result<()> {
        std::os::windows::fs::symlink_dir(to, at)
    }

    fn clean(&mut self) -> Result<()> {
        clean()
    }
}

/// This version's own programs, under their new names.
pub fn put() -> Result<()> {
    let (from, dir) = (install_dir(&OLD), install_dir(&NEW));

    // One that runs cannot be written.
    stopped(&NEW)?;
    for (was, is) in [(OLD.service, NEW.service), (OLD.window, NEW.window)] {
        let (was, is) = (from.join(Called::file(was)), dir.join(Called::file(is)));
        if was.exists() {
            let new = is.with_extension("exe.new");
            std::fs::copy(&was, &new).with_context(|| format!("copying {}", was.display()))?;
            // A copy is in memory for some seconds more, and the old one hands
            // over only to a program that a power cut cannot take back.
            let f = std::fs::OpenOptions::new().write(true).open(&new);
            f.and_then(|f| f.sync_all()).context("flushing the copy")?;
            std::fs::rename(&new, &is).with_context(|| format!("placing {}", is.display()))?;
        }
    }
    let service = register(&NEW)?;
    service
        .start::<&str>(&[])
        .context("starting the new service")
}
/// The programs of one side. Of the new one's folder the record stays.
fn programs_gone(c: &Called) -> Result<()> {
    let dir = install_dir(c);
    if !c.is_new() {
        return match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("removing {}", dir.display()))
            }
            _ => Ok(()),
        };
    }
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(c.service) {
            std::fs::remove_file(e.path()).with_context(|| format!("removing {name}"))?;
        }
    }
    Ok(())
}

pub fn off() -> Result<()> {
    service_gone(&NEW)?;
    programs_gone(&NEW)
}

/// The old service first: from there on it is this one's alone.
pub fn clean() -> Result<()> {
    if !install_dir(&NEW).join(Called::file(NEW.service)).exists() {
        bail!("there is no {} to go to", NEW.service);
    }
    service_gone(&OLD)?;
    start_menu_ensure(&NEW, &window());
    let _ = std::fs::remove_file(start_menu_entry(&OLD));
    // Whoever signs in from now on has the new window; who is there now, at once.
    if listed(&OLD) {
        tray_register(&NEW, &window())?;
        kill_trays(&OLD);
        std::thread::sleep(Duration::from_secs(1));
        if let Err(e) = launch_tray_or_session() {
            tracing::info!(error = %format!("{e:#}"), "the new window starts at the next logon");
        }
        unlisted(&OLD).map_err(anyhow::Error::msg)?;
    }
    programs_gone(&OLD)
}
