//! `cloudflared` on a Mac: a launchd job of its own in the system's domain,
//! under an account of its own that nobody can sign in to.
//!
//! **The wall is by port alone** (os/way_in/ports.rs). Whoever holds the
//! Cloudflare account says what the program reaches (node/way_in/), and with no
//! wall that is everything in the home. Here it is what listens at home on port
//! 7844 or answers names on port 53. `WALL` says so, and a page tells the person.
//!
//! A whole one would need a content filter of Network Extension, with Apple's
//! leave and a person's, or the wall of a Linux (the Mac's small one). The packet
//! filter "is not API" (Apple's TN3165), the App Sandbox knows no addresses, and
//! local network privacy lets every launchd daemon through (TN3179).
//!
//! Its account owns nothing, and of ours it can read its key, its settings and
//! the front's socket.
//!
//! launchd starts nothing again: when, is the agent's to say (keep.rs).

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::launchd::launchctl_timeout;
use super::leaving::bootout;
use crate::exec;
use crate::jobs::{launchd_label, launchd_plist_as, parse_launchctl_print};
use crate::os::way_in::{arguments, ids, line, ports, settings, wall, Files, Wall, NO_WALL};
use crate::util::{write_atomic, Access};

pub const SUPPORTED: bool = true;
/// Whether the wall was seen to hold on a real Mac. Until then no address is
/// made for an app here: `keep` refuses (node/way_in/), and a person at the
/// keyboard may still try it.
pub const TRIED: bool = false;
pub const WALL: Wall = Wall::Ports;

/// Apple's own begin so too: a name that shows nowhere to sign in.
const USER: &str = "_uru-tunnel";
pub const LABEL: &str = concat!(daedalus_names::mac_service!(), ".way-in");
/// It has no home. Ours is known by its full name.
const NOWHERE: &str = "/var/empty";
const FULL_NAME: &str = "Daedalus tunnel";

/// `way-in-wall PROGRAM …`: this process, inside the wall already, looks at it
/// and then becomes the program.
pub fn look_at_wall(then: &[String]) -> anyhow::Result<()> {
    wall::look()?;
    let (program, words) = then
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("there is no program to start"))?;
    Err(exec::instead(program, words).into())
}

pub fn can() -> Result<(), String> {
    Ok(())
}

pub fn program(files: &Files) -> PathBuf {
    files.dir.join("program").join("way-in")
}

/// Names the socket that is at `door` now: one made again there is another.
pub fn mark(door: &Path) -> Option<String> {
    super::super::tunnel::socket_mark(door)
}

/// This Mac and no copy of its disk.
pub fn computer() -> Result<String, String> {
    let args = ["-rd1", "-c", "IOPlatformExpertDevice"];
    let said = exec::said("/usr/sbin/ioreg", &args, Duration::from_secs(20))
        .map_err(|e| format!("ioreg: {e}"))?;
    let id = ids::mac(&said).ok_or("ioreg does not say which Mac this is")?;
    Ok(ids::named(id))
}

/// Time Machine leaves the folder out. The mark is on the folder and goes with it.
pub fn not_in_backups(dir: &Path) -> Result<(), String> {
    let dir = dir.display().to_string();
    exec::said(
        "/usr/bin/tmutil",
        &["addexclusion", &dir],
        Duration::from_secs(30),
    )
    .map(drop)
    .map_err(|e| format!("tmutil: {e}"))
}

fn dscl(args: &[&str]) -> Result<String, String> {
    let args = [&["."], args].concat();
    exec::said("/usr/bin/dscl", &args, Duration::from_secs(30)).map_err(|e| format!("dscl: {e}"))
}

fn lists() -> Result<(String, String), String> {
    Ok((
        dscl(&["-list", "/Users", "UniqueID"])?,
        dscl(&["-list", "/Groups", "PrimaryGroupID"])?,
    ))
}

/// The account, made if it is not there. Each step may find that a cut one
/// did it before.
fn account() -> Result<(u32, u32), String> {
    let (users, groups) = lists()?;
    let (user, group) = (format!("/Users/{USER}"), format!("/Groups/{USER}"));
    let free = || ids::free(&[&users, &groups]).ok_or("no number is free for an account");
    let gid = match ids::of(USER, &groups) {
        Some(gid) => gid,
        None => {
            let id = free()?;
            dscl(&["-create", &group, "PrimaryGroupID", &id.to_string()])?;
            id
        }
    };
    let uid = match ids::of(USER, &users) {
        Some(uid) => uid,
        // A number that no user has; the group's own, where that is so.
        None => match users.lines().any(|l| l.ends_with(&format!(" {gid}"))) {
            true => free()?,
            false => gid,
        },
    };
    for (key, value) in [
        ("RealName", FULL_NAME),
        ("PrimaryGroupID", &gid.to_string()),
        ("UserShell", "/usr/bin/false"),
        ("NFSHomeDirectory", NOWHERE),
        ("IsHidden", "1"),
        ("Password", "*"),
        // Last: with it the account is one.
        ("UniqueID", &uid.to_string()),
    ] {
        dscl(&["-create", &user, key, value])?;
    }
    Ok((uid, gid))
}

fn account_gone() -> Result<(), String> {
    let (users, groups) = lists()?;
    for (kind, list) in [("Users", users), ("Groups", groups)] {
        if ids::of(USER, &list).is_some() {
            dscl(&["-delete", &format!("/{kind}/{USER}")])?;
        }
    }
    Ok(())
}

/// The job's; a development run has one of its own.
fn label() -> String {
    match std::env::var_os(crate::core::paths::DATA_DIR_ENV) {
        Some(d) if !d.is_empty() => launchd_label("way-in.dev"),
        _ => LABEL.into(),
    }
}

fn plist(files: &Files) -> PathBuf {
    files.dir.join("job.plist")
}

/// No Mac says so: launchd holds no job to a limit of memory.
pub fn too_much() -> bool {
    false
}

pub fn start(files: &Files) -> Result<(), String> {
    stop()?;
    if !Path::new(ports::BY).exists() {
        write_atomic(&files.log(), line(NO_WALL).as_bytes(), Access::Private)
            .map_err(|e| format!("{}: {e}", files.log().display()))?;
        return Err(format!("{} is not on this Mac", ports::BY));
    }
    let ids = account()?;
    let program = program(files);
    let text = settings(&files.door);
    let e = |what: &Path, e: std::io::Error| format!("{}: {e}", what.display());
    write_atomic(&files.settings(), text.as_bytes(), Access::Mode(0o644))
        .map_err(|x| e(&files.settings(), x))?;
    // Its account goes through these folders, and lists none of them.
    for dir in [&files.dir, program.parent().unwrap_or(&files.dir)] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o711))
            .map_err(|x| e(dir, x))?;
    }
    for (file, mode) in [
        (files.key(), 0o400),
        // launchd opens it as the job's account.
        (files.log(), 0o600),
        (files.door.clone(), 0o600),
    ] {
        super::super::tunnel::for_one_account(&file, mode, ids)?;
    }
    let wall = files.dir.join("wall.sb");
    write_atomic(
        &wall,
        ports::profile(&files.door).as_bytes(),
        Access::Mode(0o644),
    )
    .map_err(|x| e(&wall, x))?;
    let agent = std::env::current_exe().map_err(|x| x.to_string())?;
    let words = arguments(&files.settings(), &files.key());
    let command = ports::command(&wall, &agent, &program, words);
    let text = launchd_plist_as(
        Some(USER),
        &label(),
        &command,
        Path::new("/"),
        &files.log(),
        &[],
    );
    let plist = plist(files);
    write_atomic(&plist, text.as_bytes(), Access::Mode(0o644)).map_err(|x| e(&plist, x))?;
    launchctl_timeout(&["bootstrap", "system", &plist.display().to_string()], 30)
        .map(drop)
        .map_err(|e| format!("{e:#}"))
}

pub fn runs() -> bool {
    let said = launchctl_timeout(&["print", &format!("system/{}", label())], 20);
    said.ok()
        .and_then(|text| parse_launchctl_print(&text))
        .is_some_and(|job| job.running())
}

pub fn stop() -> Result<(), String> {
    bootout(&format!("system/{}", label()))
}

pub fn there() -> bool {
    lists().is_ok_and(|(users, groups)| {
        ids::of(USER, &users).is_some() || ids::of(USER, &groups).is_some()
    })
}

/// Job, account and program gone.
pub fn leave() -> Result<(), String> {
    stop()?;
    account_gone()?;
    let dir = Files::here().dir.join("program");
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("{}: {e}", dir.display())),
        _ => Ok(()),
    }
}
