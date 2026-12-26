//! Daedalus taken off a Linux computer (remove/): what systemd and the
//! accounts hold of it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::systemd::{
    manager_socket, require_root_and_systemd, session_user, systemctl, user_systemctl, INSTALL_DIR,
    SERVICE_UNIT, SESSION_UNIT,
};
use crate::remove::wipe::{self, Why};
use crate::remove::{list, System};

pub struct Leaving;

impl System for Leaving {
    fn gone(&mut self, id: &str, keep: bool) -> Result<(), Why> {
        match id {
            list::JOBS => jobs(),
            "apps-running" => crate::node::containers::depart(keep),
            "lingering" => lingering(),
            "units" => units(),
            "lemonade" => super::lemonade::leave(),
            "packages" => return packages(),
            "apps-account" => return super::containers::account_gone(),
            list::WINDOW_OPEN => end(crate::TRAY_EXE),
            _ => Err(format!("nothing here removes {id}")),
        }
        .map_err(Why::Failed)
    }
}

/// The service, each person's session and the Claude it started, stopped and
/// not started again.
fn jobs() -> Result<(), String> {
    require_root_and_systemd("uninstall").map_err(|e| format!("{e:#}"))?;
    let _ = systemctl(&["disable", "--now", SERVICE_UNIT]);
    let state = systemctl(&["show", "--property=ActiveState", "--value", SERVICE_UNIT])
        .map_err(|e| format!("{e:#}"))?;
    if !["inactive", "failed"].contains(&state.trim()) {
        return Err(format!("{SERVICE_UNIT} is {}", state.trim()));
    }
    let claude = format!("{}.service", crate::core::paths::claude_unit_name());
    for (user, uid) in managers() {
        let _ = user_systemctl(&user, uid, &["disable", "--now", SESSION_UNIT]);
        for verb in ["stop", "reset-failed"] {
            let _ = user_systemctl(&user, uid, &[verb, &claude, "claude-session-*.service"]);
        }
    }
    end(crate::SERVICE_NAME)
}

/// The files are gone: whoever read them reads again.
fn units() -> Result<(), String> {
    for (user, uid) in managers() {
        let _ = user_systemctl(&user, uid, &["daemon-reload"]);
        let _ = user_systemctl(&user, uid, &["reset-failed", SESSION_UNIT]);
    }
    systemctl(&["daemon-reload"]).map_err(|e| format!("{e:#}"))?;
    let _ = systemctl(&["reset-failed", SERVICE_UNIT]);
    Ok(())
}

/// The packages install.sh added go, but those that something else on this
/// computer has come to need. `dpkg` and not `apt`, which would take that away.
fn packages() -> Result<(), Why> {
    let record = crate::core::paths::data_dir().join(list::PACKED);
    let added = std::fs::read_to_string(record).unwrap_or_default();
    // Still there, or its settings are.
    let left = |only: &str| -> Vec<&str> {
        let is = |p: &&str| {
            let mut c = std::process::Command::new("dpkg-query");
            c.args(["-W", "-f=${db:Status-Status}", p]);
            let said = crate::exec::stdout_or(c, Duration::from_secs(20), crate::exec::Text::Lossy);
            said.is_ok_and(|s| s != "not-installed" && s.starts_with(only))
        };
        added.lines().filter(|p| !p.is_empty()).filter(is).collect()
    };
    let user = || {
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        uses_podman(&passwd, Path::new("/"))
    };
    let all = left("");
    if all.contains(&"podman") {
        if let Some(who) = user() {
            return Err(Why::Theirs(format!(
                "{who} uses podman on this computer, so it stays with what came with it"
            )));
        }
    }
    if !all.is_empty() {
        let mut c = std::process::Command::new("dpkg");
        c.env("DEBIAN_FRONTEND", "noninteractive");
        c.arg("--purge").args(&all);
        // It takes away what nothing needs, and fails for the rest: seen below.
        let _ = crate::exec::both(c, Duration::from_secs(600));
    }
    let podman = added.lines().any(|p| p == "podman");
    if podman && left("installed").is_empty() && user().is_none() {
        // Its own services make these for root, the last time as they go.
        wipe::all(Path::new(STORAGE))?;
        for dir in ["/run/podman", "/run/libpod", "/run/containers"] {
            let _ = wipe::all(Path::new(dir));
        }
        for dir in [
            "/var/lib/containers",
            "/var/lib/cni/networks",
            "/var/lib/cni",
            "/etc/containers/networks",
            "/etc/containers",
        ] {
            let _ = std::fs::remove_dir(dir);
        }
    }
    match left("installed").as_slice() {
        [] => Ok(()),
        used => Err(Why::Theirs(format!(
            "something else on this computer uses {}",
            used.join(", ")
        ))),
    }
}

/// Where root's containers are.
const STORAGE: &str = "/var/lib/containers/storage";

/// Who ever kept something in podman here, beside Daedalus.
fn uses_podman(passwd: &str, root: &Path) -> Option<String> {
    let at = |p: &str| root.join(p.trim_start_matches('/'));
    if used(&at(STORAGE)) {
        return Some("root".into());
    }
    passwd.lines().find_map(|l| {
        let mut f = l.split(':');
        let (user, home) = (f.next()?, f.nth(4)?);
        let theirs = user != super::containers::USER;
        (theirs && used(&at(home).join(".local/share/containers/storage"))).then(|| user.into())
    })
}

/// Podman writes a list (`images.json` and the like) the first time it keeps
/// something, and leaves it there when that is gone again.
fn used(storage: &Path) -> bool {
    let inside = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    inside(storage).any(|e| {
        let mut all = inside(&e.path());
        match e.file_name() == "volumes" {
            true => all.next().is_some(),
            false => all.any(|f| f.path().extension().is_some_and(|x| x == "json")),
        }
    })
}

/// Everybody whose systemd runs now.
fn managers() -> Vec<(String, u32)> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let all = passwd.lines().filter_map(|l| {
        let mut f = l.split(':');
        let user = f.next()?;
        Some((user.to_string(), f.nth(1)?.parse().ok()?))
    });
    all.filter(|(_, uid)| manager_socket(*uid).exists())
        .collect()
}

/// Off again only where install turned it on.
fn lingering() -> Result<(), String> {
    let Some(u) = session_user().filter(|u| u.enabled_linger) else {
        return Ok(());
    };
    if !Path::new("/var/lib/systemd/linger").join(&u.user).exists() {
        return Ok(());
    }
    super::containers::tool("loginctl", &["disable-linger", &u.user]).map(drop)
}

/// Every running copy of this program of ours ended, but the one that does it.
fn end(name: &str) -> Result<(), String> {
    let exe = Path::new(INSTALL_DIR).join(name);
    let mut deleted = exe.clone().into_os_string();
    deleted.push(" (deleted)");
    let deleted = PathBuf::from(deleted);
    let ours = |pid: u32| {
        let at = std::fs::read_link(format!("/proc/{pid}/exe"));
        pid != std::process::id() && at.is_ok_and(|at| at == exe || at == deleted)
    };
    for signal in [libc::SIGTERM, libc::SIGKILL] {
        for pid in super::processes().filter(|p| ours(*p)) {
            // SAFETY: a signal to a process that was just seen to be ours.
            unsafe { libc::kill(pid as libc::pid_t, signal) };
        }
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if !super::runs(ours) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Err(format!("{} still runs", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn podman_goes_only_where_nobody_kept_something_in_it() {
        let root = std::env::temp_dir().join(format!("leaving-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let make = |dir: &str| std::fs::create_dir_all(root.join(dir)).unwrap();
        let ours = super::super::containers::USER;
        let passwd = format!(
            "root:x:0:0:root:/root:/bin/bash\n\
             {ours}:x:990:990::/var/lib/ours:/usr/sbin/nologin\n\
             ana:x:1000:1000:Ana:/home/ana:/bin/bash\n"
        );
        let who = || uses_podman(&passwd, &root);
        assert_eq!(who(), None);
        // What Debian 13's podman makes by itself when the computer starts.
        for dir in ["overlay", "overlay-containers", "overlay-images", "volumes"] {
            make(&format!("var/lib/containers/storage/{dir}"));
        }
        let own = "var/lib/ours/.local/share/containers/storage/overlay-images";
        let hers = "home/ana/.local/share/containers/storage/overlay-images";
        let list = |dir: &str| std::fs::write(root.join(dir).join("images.json"), "[]");
        make(own);
        list(own).unwrap();
        assert_eq!(who(), None);
        make(hers);
        list(hers).unwrap();
        assert_eq!(who().as_deref(), Some("ana"));
        make("var/lib/containers/storage/volumes/hers");
        assert_eq!(who().as_deref(), Some("root"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
