//! Lemonade on Linux, as `lemond.service`: the machine's daemon, needing no
//! one logged on. Startup is the unit's enablement.
//!
//! On Debian and Ubuntu it is the portable build, unpacked into `PLACE` with
//! its unit beside it: the `.deb` asks for libraries that none of them has
//! yet. The unit is linked into `/etc` by systemd itself, which the agent's
//! own unit may not write; it runs as a user systemd makes for it
//! (`DynamicUser=`), so no account is left behind. On Fedora it is the `.rpm`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::exec::{stdout_any, stdout_or, Text};
use crate::node::providers::clip;
use crate::node::providers::host::{dpkg_owner, show_value};
use crate::node::providers::{
    Console, Found, ProviderInstall, ProviderInstallMethod, ProviderInstallScope, ProviderStartup,
};

/// The installers this OS takes.
pub const INSTALLERS: &[&str] = &["gz", "rpm"];

/// The portable build, its unit and its version.
const PLACE: &str = concat!("/opt/", daedalus_names::service!(), "/lemonade");
const VERSION: &str = "installed-version";

const UNIT: &str = "lemond.service";
const QUICK: Duration = Duration::from_secs(10);
const INSTALL: Duration = Duration::from_secs(15 * 60);

fn tool(name: &str) -> Option<Command> {
    crate::exec::locate(name).map(Command::new)
}

/// The unit, the package that owns it, and whether it runs and is enabled.
pub fn find() -> Found {
    let mut found = Found {
        console: Some(Console::default()),
        ..Default::default()
    };
    let Some(mut cmd) = tool("systemctl") else {
        found.errors.push("no systemctl".into());
        return found;
    };
    cmd.args([
        "show",
        UNIT,
        "-p",
        "LoadState,FragmentPath,UnitFileState,MainPID",
    ]);
    let show = match stdout_or(cmd, QUICK, Text::Lossy) {
        Ok(s) => s,
        Err(e) => {
            found.errors.push(format!("systemctl show {UNIT}: {e}"));
            return found;
        }
    };
    if show_value(&show, "LoadState") != "loaded" {
        return found;
    }
    let unit = show_value(&show, "FragmentPath").to_string();
    found.pid = show_value(&show, "MainPID")
        .parse::<u32>()
        .ok()
        .filter(|p| *p > 0);
    found.startup = match show_value(&show, "UnitFileState") {
        "enabled" | "enabled-runtime" | "static" | "alias" => Some(ProviderStartup::Enabled),
        "" => None,
        _ => Some(ProviderStartup::Disabled),
    };
    let mut install = ProviderInstall {
        scope: ProviderInstallScope::Machine,
        location: (!unit.is_empty()).then(|| unit.clone()),
        ..Default::default()
    };
    if Path::new(PLACE).join(UNIT).exists() {
        install.method = ProviderInstallMethod::Archive;
        install.location = Some(PLACE.into());
        install.installer_version = std::fs::read_to_string(Path::new(PLACE).join(VERSION))
            .ok()
            .map(|v| clip(&v, 64))
            .filter(|v| !v.is_empty());
    } else if let Some(pkg) = tool("dpkg-query").and_then(|mut c| {
        c.args(["-S", &unit]);
        stdout_or(c, QUICK, Text::Lossy)
            .ok()
            .and_then(|t| dpkg_owner(&t))
    }) {
        install.method = ProviderInstallMethod::Deb;
        install.installer_version = tool("dpkg-query").and_then(|mut c| {
            c.args(["-W", "-f=${Version}", &pkg]);
            stdout_or(c, QUICK, Text::Lossy)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        });
    } else if let Some(v) = tool("rpm").and_then(|mut c| {
        c.args(["-qf", "--qf", "%{VERSION}-%{RELEASE}", &unit]);
        stdout_or(c, QUICK, Text::Lossy)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }) {
        install.method = ProviderInstallMethod::Rpm;
        install.installer_version = Some(v);
    } else {
        found
            .errors
            .push(format!("no package owns {unit}: installed by hand"));
        return found;
    }
    found.install = Some(install);
    found
}

/// Where the package tool's output is kept.
pub fn log_path(_found: &Found) -> PathBuf {
    crate::core::paths::log_dir().join("lemonade-install.log")
}

/// Run a command to its end within `deadline`, its output into `log`.
fn logged(mut cmd: Command, log: &Path, deadline: Duration) -> Result<(), String> {
    let what = format!("{:?}", cmd.get_program());
    cmd.env("DEBIAN_FRONTEND", "noninteractive");
    let ran = crate::exec::both(cmd, deadline);
    if let Some(r) = &ran {
        let _ =
            crate::util::write_atomic(log, r.output.as_bytes(), crate::util::Access::Mode(0o640));
    }
    match ran {
        Some(r) if r.ok => Ok(()),
        Some(_) => Err(format!("{what} failed (see its log)")),
        None => Err(format!("{what}: not run, or no answer in time")),
    }
}

/// The unit of the portable build. `groups` own the graphics card here.
/// Lemonade brings the programs that run a model to its state folder, where
/// systemd 257 lets nothing run unless `ExecPaths` says so.
fn unit(groups: &[&str]) -> String {
    let groups = match groups {
        [] => String::new(),
        g => format!("SupplementaryGroups={}\n", g.join(" ")),
    };
    format!(
        "[Unit]\n\
         Description=Lemonade, the models of this computer\n\
         Wants=network-online.target\n\
         After=network-online.target\n\
         \n\
         [Service]\n\
         ExecStart={PLACE}/lemond %S/lemonade\n\
         DynamicUser=yes\n\
         {groups}\
         StateDirectory=lemonade\n\
         ExecPaths=%S/private/lemonade\n\
         WorkingDirectory=%S/lemonade\n\
         Environment=HOME=%S/lemonade\n\
         LimitMEMLOCK=infinity\n\
         ProtectHome=yes\n\
         KillSignal=SIGINT\n\
         Restart=on-failure\n\
         RestartSec=5\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    )
}

/// The version in the portable build's own name.
fn version_of(file: &Path) -> Option<&str> {
    let name = file.file_name()?.to_str()?;
    let rest = name.strip_prefix("lemonade-embeddable-")?;
    Some(rest.split_once("-ubuntu-")?.0)
}

/// The portable build unpacked beside the one that is there, then in its place.
fn unpack(file: &Path) -> Result<(), String> {
    let version = version_of(file).ok_or("that is not Lemonade's portable build")?;
    let place = Path::new(PLACE);
    let new = place.with_extension("new");
    let old = place.with_extension("old");
    let clear = |dir: &Path| match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("removing {}: {e}", dir.display()))
        }
        _ => Ok(()),
    };
    clear(&new)?;
    std::fs::create_dir_all(&new).map_err(|e| format!("creating {}: {e}", new.display()))?;
    // Not with `tar`: a newer one opens files by a call this service's unit
    // refuses (RestrictSUIDSGID).
    daedalus_tools::unpack::unpack(file, daedalus_tools::file::Packed::TarGz, "", &new)?;
    let folder = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let build = new.join(folder.trim_end_matches(".tar.gz"));
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let has = |g: &&str| groups.lines().any(|l| l.split(':').next() == Some(g));
    let groups: Vec<&str> = ["render", "video"].into_iter().filter(has).collect();
    for (name, text) in [(UNIT, unit(&groups)), (VERSION, version.to_string())] {
        crate::util::write_atomic(
            &build.join(name),
            text.as_bytes(),
            crate::util::Access::Mode(0o644),
        )
        .map_err(|e| format!("writing {name}: {e}"))?;
    }
    clear(&old)?;
    match std::fs::rename(place, &old) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("moving {} away: {e}", place.display()))
        }
        _ => {}
    }
    std::fs::rename(&build, place).map_err(|e| format!("placing {}: {e}", place.display()))?;
    systemctl(&["enable", &format!("{PLACE}/{UNIT}")])?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["restart", UNIT])?;
    clear(&new)?;
    clear(&old)
}

/// The downloaded installer over whatever is there — a `downgrade` too, for a
/// roll-back. An `.rpm` starts nothing, which the install's verification does.
pub fn install(file: &Path, found: &Found, log: &Path, downgrade: bool) -> Result<(), String> {
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
    let cmd = match ext {
        "gz" => {
            let theirs = found.install.as_ref();
            if theirs.is_some_and(|i| i.method == ProviderInstallMethod::Deb) {
                return Err(
                    "Lemonade is a package of this system already: remove it first, \
                            with `sudo apt remove lemonade-server`"
                        .into(),
                );
            }
            return unpack(file);
        }
        "rpm" if downgrade => {
            let mut c = tool("rpm").ok_or("no rpm to install an .rpm with")?;
            c.args(["-U", "--oldpackage", "--replacepkgs"]).arg(file);
            c
        }
        "rpm" => {
            let mut c = tool("dnf").ok_or("no dnf to install an .rpm with")?;
            c.args(["install", "-y"]).arg(file);
            c
        }
        e => return Err(format!("a .{e} is not an installer for Linux")),
    };
    logged(cmd, log, INSTALL)
}

/// The portable build stopped and not started again, for the removal of
/// Daedalus (remove/): its folders are the list's.
pub fn leave() -> Result<(), String> {
    let unit = PathBuf::from("/etc/systemd/system").join(UNIT);
    if !std::fs::read_link(&unit).is_ok_and(|to| to.starts_with(PLACE)) {
        return Ok(());
    }
    // Takes both of its links away too.
    systemctl(&["disable", "--now", UNIT])?;
    systemctl(&["daemon-reload"])
}

/// Nothing to undo first: `install` puts an older one over a newer one.
pub fn uninstall(_file: &Path, _found: &Found, _log: &Path) -> Result<(), String> {
    Ok(())
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    let mut c = tool("systemctl").ok_or("no systemctl")?;
    c.args(args);
    let what = args.join(" ");
    match stdout_any(c, Duration::from_secs(60), Text::Lossy) {
        Ok((0, _)) => Ok(()),
        Ok((code, _)) => Err(format!("systemctl {what} exited {code}")),
        Err(e) => Err(format!("systemctl {what}: {e}")),
    }
}

pub fn start(_found: &Found) -> Result<(), String> {
    systemctl(&["start", UNIT])
}

pub fn stop(_found: &Found, _port: u16) -> Result<(), String> {
    systemctl(&["stop", UNIT])
}

pub fn set_startup(found: &Found, on: bool) -> Result<(), String> {
    let ours = (found.install.as_ref()).is_some_and(|i| i.method == ProviderInstallMethod::Archive);
    if !ours {
        return systemctl(&[if on { "enable" } else { "disable" }, UNIT]);
    }
    let unit = format!("{PLACE}/{UNIT}");
    if on {
        return systemctl(&["enable", &unit]);
    }
    // Disabling a linked unit takes its link away too.
    systemctl(&["disable", UNIT])?;
    systemctl(&["link", &unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portable_build_says_its_version_and_runs_as_nobody_known() {
        let v = |n: &str| version_of(Path::new(n)).map(str::to_string);
        assert_eq!(
            v("/x/lemonade-embeddable-2026.52.0-ubuntu-arm64.tar.gz").as_deref(),
            Some("2026.52.0")
        );
        assert_eq!(
            v("/x/lemonade-embeddable-2026.52.0-macos-arm64.tar.gz"),
            None
        );
        let u = unit(&["render", "video"]);
        for line in [
            &format!("ExecStart={PLACE}/lemond %S/lemonade"),
            "DynamicUser=yes",
            "ExecPaths=%S/private/lemonade",
            "SupplementaryGroups=render video",
        ] {
            assert!(u.lines().any(|l| l == line), "{line}");
        }
        assert!(!unit(&[]).contains("SupplementaryGroups"));
    }
}
