//! Going to the new name on Linux (node/moving/): systemd, and the folders.
//!
//! The service may write no unit (`ProtectSystem=full`), so what it asks for
//! there is a short unit of its own: this program, by `systemd-run`.

use std::fs::File;
use std::io;
use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use super::systemd::{
    app_entries, ensure_install_dir, files, install_dir, manager_socket, place, register,
    service_path, service_unit_of, session_file, session_unit_of, session_user, systemctl, uid_of,
    user_systemctl,
};
use crate::called::{Called, NEW, OLD};
use crate::core::moving::{Hands, Places};
use crate::util::power_cut;

pub fn places() -> Places {
    Places {
        old: super::data_of(&OLD),
        new: super::data_of(&NEW),
        records: Path::new("/opt").join(NEW.service),
        open_blocks: false,
    }
}
/// The new window's program.
pub fn window() -> std::path::PathBuf {
    install_dir(&NEW).join(NEW.window)
}

pub struct System {
    /// Every app stopped, and none starts before a service starts it.
    pub rest: fn() -> Result<(), String>,
}

/// `exe moving <word>`, outside the service.
fn outside(c: &Called, word: &str) -> Result<()> {
    let run = crate::exec::locate("systemd-run").context("no systemd-run on this machine")?;
    let program = install_dir(c).join(c.service);
    let program = program.to_string_lossy();
    let args = [
        "--quiet",
        "--wait",
        "--collect",
        "--pipe",
        &program,
        "moving",
        word,
    ];
    crate::exec::asked(&run, &args, Duration::from_secs(120)).map(drop)
}

impl Hands for System {
    fn folder(&mut self) -> Result<()> {
        ensure_install_dir(&NEW)
    }

    fn put(&mut self) -> Result<()> {
        outside(&OLD, "put")
    }

    fn stop_new(&mut self) -> Result<()> {
        systemctl(&["stop", &service_unit_of(&NEW)]).map(drop)
    }

    fn off(&mut self) -> Result<()> {
        outside(&OLD, "off")
    }

    fn new_there(&self) -> bool {
        service_path(&NEW).exists()
    }

    fn old_there(&self) -> bool {
        service_path(&OLD).exists()
    }

    fn rest(&mut self) -> Result<(), String> {
        (self.rest)()
    }

    fn words_back(&mut self) -> Result<()> {
        let new = install_dir(&NEW).join(NEW.service);
        crate::exec::asked(&new, &["moving", "back"], Duration::from_secs(60)).map(drop)
    }

    fn lock(&mut self) -> io::Result<Option<File>> {
        crate::service::lock_now()
    }

    fn link(&mut self, to: &Path, at: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }

    fn clean(&mut self) -> Result<()> {
        outside(&NEW, "clean")
    }
}

/// This version's own programs, under their new names.
pub fn put() -> Result<()> {
    let from = install_dir(&OLD);
    place(&from.join(OLD.service), &from.join(OLD.window), &NEW)?;
    power_cut();
    register(&NEW)?;
    // The old one hands over only to a program that a power cut cannot take back:
    // a copy is in memory for some seconds more.
    // SAFETY: no arguments.
    unsafe { libc::sync() };
    power_cut();
    systemctl(&["restart", &service_unit_of(&NEW)]).map(drop)
}

/// A service stopped and forgotten, its file too.
fn forget(c: &Called) -> Result<()> {
    let unit = service_unit_of(c);
    if service_path(c).exists() {
        systemctl(&["disable", "--now", &unit])?;
        std::fs::remove_file(service_path(c)).with_context(|| format!("removing {unit}"))?;
    }
    systemctl(&["daemon-reload"]).map(drop)
}

/// The programs of one side. Its folder may hold more: Lemonade is in the old one.
fn programs_gone(c: &Called) -> Result<()> {
    let bin = install_dir(c);
    match std::fs::remove_dir_all(&bin) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            return Err(e).with_context(|| format!("removing {}", bin.display()))
        }
        _ => {}
    }
    if let Some(dir) = bin.parent() {
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

pub fn off() -> Result<()> {
    forget(&NEW)?;
    power_cut();
    programs_gone(&NEW)
}

/// The old service first: from there on it is this one's alone.
pub fn clean() -> Result<()> {
    if !install_dir(&NEW).join(NEW.service).exists() {
        bail!("there is no {} to go to", NEW.service);
    }
    forget(&OLD)?;
    power_cut();
    session_file(&NEW)?;
    // One whose account is gone has none.
    if let Some(u) = session_user().filter(|u| uid_of(&u.user).is_ok()) {
        // A session that does not start is theirs to start: it does not keep the old
        // service here, which the rest of this takes away.
        let tried = |r: Result<String>| {
            if let Err(e) = r {
                eprintln!("moving: the session of {}: {e:#}", u.user);
            }
        };
        let ask = |args: &[&str]| user_systemctl(&u.user, u.uid, args);
        // Theirs may be off: it is what begins the session, at each start.
        if !manager_socket(u.uid).exists() {
            tried(systemctl(&["start", &format!("user@{}.service", u.uid)]));
        }
        let _ = ask(&["disable", "--now", &session_unit_of(&OLD)]);
        tried(ask(&["daemon-reload"]));
        tried(ask(&["enable", &session_unit_of(&NEW)]));
        tried(ask(&["restart", &session_unit_of(&NEW)]));
    }
    power_cut();
    app_entries(&NEW)?;
    for file in files(&OLD) {
        if let Err(e) = std::fs::remove_file(&file) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e).with_context(|| format!("removing {}", file.display()));
            }
        }
    }
    power_cut();
    let command = Path::new("/usr/local/bin");
    let program = install_dir(&NEW).join(NEW.service);
    if std::fs::read_link(command.join(OLD.service)).is_ok_and(|to| to.starts_with("/opt")) {
        // The old one last, so a cut before it does this again. It stays until the
        // release after this one: people and their scripts have it.
        for c in [&NEW, &OLD] {
            let at = command.join(c.service);
            let new = command.join(format!(".{}.new", c.service));
            let _ = std::fs::remove_file(&new);
            std::os::unix::fs::symlink(&program, &new)
                .and_then(|()| std::fs::rename(&new, &at))
                .with_context(|| format!("the command {}", at.display()))?;
        }
    }
    power_cut();
    programs_gone(&OLD)
}
