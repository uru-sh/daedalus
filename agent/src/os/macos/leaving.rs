//! Daedalus taken off a Mac (remove/): what launchd and macOS hold of it.

use super::bundle;
use super::launchd::{account_of_uid, daemon_target, is_root, launchctl_timeout};
use crate::called::{here, Called};
use crate::jobs::{launchd_label_of, loaded_jobs};
use crate::remove::wipe::{self, Why};
use crate::remove::{list, System};

pub struct Leaving;

impl System for Leaving {
    fn gone(&mut self, id: &str, keep: bool) -> Result<(), Why> {
        match id {
            list::JOBS => jobs(),
            "apps-running" => crate::node::containers::depart(keep),
            "way-in" => super::way_in::leave(),
            "app-names" => names(),
            list::WINDOW_OPEN => window(),
            "app-dragged" => return dragged(),
            _ => Err(format!("nothing here removes {id}")),
        }
        .map_err(Why::Failed)
    }
}

/// A job ended and unloaded. One that is not loaded is that already.
pub(super) fn bootout(target: &str) -> Result<(), String> {
    let _ = launchctl_timeout(&["bootout", target], 60);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        // `print` fails for a job that is not there.
        if launchctl_timeout(&["print", target], 20).is_err() {
            return Ok(());
        }
        if std::time::Instant::now() >= until {
            return Err(format!("{target} still runs"));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// The same, for whoever it runs as.
pub(super) fn bootout_everywhere(label: &str) -> Result<(), String> {
    bootout(&format!("system/{label}"))?;
    for uid in people() {
        bootout(&format!("gui/{uid}/{label}"))?;
        bootout(&format!("user/{uid}/{label}"))?;
    }
    Ok(())
}

/// The service, and the builds it ran. The window's job still stands.
fn jobs() -> Result<(), String> {
    if !is_root() {
        return Err(format!(
            "it needs root: sudo {} uninstall",
            crate::called::mine().service
        ));
    }
    // The window started this one, and closes before the end.
    // SAFETY: no arguments; failing (already a group leader) is harmless.
    unsafe {
        libc::setsid();
    }
    // The new one first: while the old one hands over, it would take the turn.
    for c in here().iter().rev() {
        bootout(&daemon_target(c))?;
    }
    here()
        .iter()
        .try_for_each(|c| everybodys(&launchd_label_of(c, "runner-")))
}

/// The jobs whose label begins so, of everybody who is signed in.
fn everybodys(prefix: &str) -> Result<(), String> {
    for uid in people() {
        let list = launchctl_timeout(&["asuser", &uid.to_string(), "/bin/launchctl", "list"], 20)
            .unwrap_or_default();
        for label in loaded_jobs(&list, prefix) {
            bootout(&format!("gui/{uid}/{label}"))?;
        }
    }
    Ok(())
}

/// Whoever has a home here, by its folder's owner.
fn people() -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let all = std::fs::read_dir("/Users").into_iter().flatten().flatten();
    let uids = all.filter_map(|e| Some(std::fs::symlink_metadata(e.path()).ok()?.uid()));
    let mut uids: Vec<u32> = uids
        .filter(|u| account_of_uid(*u).is_some() && *u != 0)
        .collect();
    uids.sort_unstable();
    uids.dedup();
    uids
}

/// The window and its menu, then the Claude it started: it would start it
/// again.
fn window() -> Result<(), String> {
    here().iter().try_for_each(|c| windows_and_claude(c))
}

pub(super) fn windows_and_claude(c: &Called) -> Result<(), String> {
    for uid in people() {
        bootout(&format!("gui/{uid}/{}", c.mac_app))?;
    }
    window_of(c);
    everybodys(&launchd_label_of(
        c,
        &crate::core::paths::claude_unit_name(),
    ))?;
    everybodys(&launchd_label_of(c, "claude-session-"))
}

/// One opened by hand is no job.
fn window_of(c: &Called) {
    let mut cmd = std::process::Command::new("/usr/bin/pkill");
    let app = bundle::app_name(c);
    cmd.arg("-f")
        .arg(format!("{app}/Contents/MacOS/{}", c.window));
    let _ = crate::exec::stdout_or(
        cmd,
        std::time::Duration::from_secs(20),
        crate::exec::Text::Lossy,
    );
}

/// The names of the apps in /etc/hosts.
fn names() -> Result<(), String> {
    crate::node::front::names_off()
}

/// The copies a person dragged to Applications, if they are this app.
fn dragged() -> Result<(), Why> {
    for c in here() {
        let copy = bundle::applications_copy(c);
        let ours = bundle::info(&copy).is_ok_and(|i| i.id == c.mac_app);
        if ours && !wipe::is_link(&copy) {
            wipe::all(&copy)?;
        }
    }
    Ok(())
}
