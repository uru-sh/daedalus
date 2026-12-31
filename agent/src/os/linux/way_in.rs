//! `cloudflared` on Linux: a unit of its own, under an account of its own, in
//! a room with nothing in it, and with the home closed to it.
//!
//! **The wall.** Whoever holds the Cloudflare account says what it reaches, and
//! needs no new settings for it: a private route in the account is enough
//! (node/way_in/). So the system lets it out to Cloudflare's tunnel addresses
//! and to the name servers below, and drops every other packet: this computer,
//! the home, and the rest of the internet. An allowed address is open on every
//! port of it, so there is none of a home's among them, and names are not asked
//! of the home's own name server. **Cloudflare's answer on port 443 for every
//! site behind Cloudflare**, so those sites it does reach (seen on 2026-12-30).
//!
//! **systemd says nothing when it cannot make that wall** (a container, a
//! kernel without it): the unit starts without one. So before each start this
//! very program, in the same unit, tries to get out to this computer
//! (os/way_in/wall.rs), and unless the system stops it nothing is started.
//!
//! **The room** has only what is bound into it: no file of the home, and no
//! socket but the front's. A socket with no file (`@name`) is the one thing it
//! could still speak to, and systemd has no word against those.
//!
//! The unit lies in `/run`: it is made anew at each start and is gone with the
//! power. Never on NixOS, which has the tunnel from its own configuration.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::containers::accounts;
use super::systemd::{systemctl, systemd_quote, INSTALL_DIR};
use crate::os::way_in::{arguments, ids, settings, wall, Files, Wall};
use crate::remove::list;
use crate::util::{write_atomic, Access};

pub const SUPPORTED: bool = true;
pub const TRIED: bool = true;
pub const WALL: Wall = Wall::Whole;

pub const UNIT: &str = list::TUNNEL_UNIT;
const UNITS: &str = "/run/systemd/system";
/// Where a program may lie that a unit starts, on a system with SELinux too.
pub const PLACE: &str = list::TUNNEL_PROGRAM;
pub const USER: &str = "uru-tunnel";

/// Where Cloudflare takes tunnels in: `region1` and `region2.v2.argotunnel.com`,
/// each address that Cloudflare says a firewall must let out to. It names single
/// ones and no ranges. With one that is missing here the tunnel may read as
/// "nothing gets out on port 7844", so compare when the program gets a later version.
/// https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/configure-tunnels/tunnel-with-firewall/
/// (its page of 2026-12-17, and the same from the names on 2026-12-30)
const CLOUDFLARE: &[&str] = &[
    "198.41.192.7",
    "198.41.192.27",
    "198.41.192.37",
    "198.41.192.47",
    "198.41.192.57",
    "198.41.192.67",
    "198.41.192.77",
    "198.41.192.107",
    "198.41.192.167",
    "198.41.192.227",
    "198.41.200.13",
    "198.41.200.23",
    "198.41.200.33",
    "198.41.200.43",
    "198.41.200.53",
    "198.41.200.63",
    "198.41.200.73",
    "198.41.200.113",
    "198.41.200.193",
    "198.41.200.233",
    "2606:4700:a0::1",
    "2606:4700:a0::2",
    "2606:4700:a0::3",
    "2606:4700:a0::4",
    "2606:4700:a0::5",
    "2606:4700:a0::6",
    "2606:4700:a0::7",
    "2606:4700:a0::8",
    "2606:4700:a0::9",
    "2606:4700:a0::10",
    "2606:4700:a8::1",
    "2606:4700:a8::2",
    "2606:4700:a8::3",
    "2606:4700:a8::4",
    "2606:4700:a8::5",
    "2606:4700:a8::6",
    "2606:4700:a8::7",
    "2606:4700:a8::8",
    "2606:4700:a8::9",
    "2606:4700:a8::10",
];

/// Cloudflare's public name servers.
/// https://developers.cloudflare.com/1.1.1.1/ip-addresses/
const NAMES: &[&str] = &["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"];

fn resolv_conf() -> String {
    NAMES
        .iter()
        .map(|ip| format!("nameserver {ip}\n"))
        .collect()
}

pub fn can() -> Result<(), String> {
    can_on(Path::new("/etc/NIXOS"))
}

fn can_on(nixos: &Path) -> Result<(), String> {
    match nixos.exists() {
        true => Err("this computer has its tunnel from its own NixOS configuration".into()),
        false => Ok(()),
    }
}

/// This computer and no copy of its disk: the system's number, and the
/// machine's own where it says one.
pub fn computer() -> Result<String, String> {
    let read = |p: &str| std::fs::read_to_string(p);
    let system = read("/etc/machine-id").map_err(|e| format!("/etc/machine-id: {e}"))?;
    let machine = read("/sys/class/dmi/id/product_uuid").unwrap_or_default();
    match system.trim() {
        "" => Err("/etc/machine-id is empty".into()),
        id => Ok(ids::named(&format!("{id} {}", machine.trim()))),
    }
}

/// Which copies a person makes of a Linux is theirs to say. A key in one opens
/// nothing elsewhere (`computer`).
pub fn not_in_backups(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn program(_: &Files) -> PathBuf {
    Path::new(PLACE).join("way-in")
}

/// Names the socket that is at `door` now: one made again there is another.
pub fn mark(door: &Path) -> Option<String> {
    super::super::unix::socket_mark(door)
}

/// The unit. What it is given is bound to a short name of its own, so that no
/// path of this computer is on its command line.
fn unit(files: &Files, agent: &Path) -> String {
    let dir = &files.dir;
    // The quotes end before the colon: inside them it is a part of the name.
    let bind = |from: &Path, to: &str| {
        let from = systemd_quote(&from.display().to_string());
        format!("BindReadOnlyPaths={from}:{to}\n")
    };
    let room: String = [
        bind(&program(files), "/way-in"),
        // It starts in there because it is linked to nothing, as released.
        bind(agent, "/agent"),
        bind(&files.key(), "/key"),
        bind(&files.settings(), "/settings.json"),
        bind(&files.door, "/tunnel.sock"),
        bind(&dir.join("resolv.conf"), "/etc/resolv.conf"),
    ]
    .concat();
    let open: String = CLOUDFLARE
        .iter()
        .chain(NAMES)
        .map(|ip| format!("IPAddressAllow={ip}\n"))
        .collect();
    let command = arguments(Path::new("/settings.json"), Path::new("/key")).join(" ");
    format!(
        "[Unit]\n\
         Description=The way in from the internet to this computer's apps\n\
         StartLimitIntervalSec=0\n\
         \n\
         [Service]\n\
         Type=exec\n\
         User={USER}\n\
         ExecStartPre=/agent way-in-wall\n\
         ExecStart=/way-in {command}\n\
         Restart=no\n\
         TimeoutStopSec=15\n\
         StandardOutput=null\n\
         StandardError=append:{log}\n\
         \n\
         # The wall.\n\
         IPAddressDeny=any\n\
         {open}\
         \n\
         # The room.\n\
         TemporaryFileSystem=/:ro\n\
         {room}\
         BindReadOnlyPaths=-/etc/ssl/certs/ca-certificates.crt\n\
         BindReadOnlyPaths=-/etc/pki/tls/certs/ca-bundle.crt\n\
         PrivateDevices=yes\n\
         PrivateTmp=yes\n\
         \n\
         NoNewPrivileges=yes\n\
         CapabilityBoundingSet=\n\
         RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK\n\
         RestrictNamespaces=yes\n\
         RestrictRealtime=yes\n\
         RestrictSUIDSGID=yes\n\
         SystemCallFilter=@system-service\n\
         SystemCallArchitectures=native\n\
         MemoryDenyWriteExecute=yes\n\
         LockPersonality=yes\n\
         ProtectKernelTunables=yes\n\
         ProtectKernelModules=yes\n\
         ProtectControlGroups=yes\n\
         # Its key is in its memory.\n\
         LimitCORE=0\n\
         UMask=0077\n",
        // No quotes: this one takes the rest of the line as it is.
        log = files.log().display().to_string().replace('%', "%%"),
    )
}

/// `USER`, if it is the one made here: it lives in our folder. An account of
/// that name that somebody else made is not used.
fn account_in(passwd: &str) -> Result<Option<(u32, u32)>, String> {
    let Some(line) = passwd.lines().find(|l| l.split(':').next() == Some(USER)) else {
        return Ok(None);
    };
    let f: Vec<&str> = line.split(':').collect();
    let id = |n: usize| f.get(n).and_then(|v| v.parse().ok());
    match (id(2), id(3), f.get(5)) {
        (Some(uid), Some(gid), Some(&PLACE)) if uid != 0 => Ok(Some((uid, gid))),
        _ => Err(format!("the account {USER} was not made by Daedalus")),
    }
}

fn account() -> Result<Option<(u32, u32)>, String> {
    account_in(&std::fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?)
}

/// What only its account reads, and what only its account goes through.
fn its_own(files: &Files) -> [(PathBuf, u32); 2] {
    [(files.key(), 0o400), (files.door.clone(), 0o600)]
}

pub fn start(files: &Files) -> Result<(), String> {
    can()?;
    // One with an older key may still run: a start would leave it as it is.
    stop()?;
    let (uid, gid) = match account()? {
        Some(ids) => ids,
        None => {
            #[rustfmt::skip]
            accounts("useradd", &[
                "--system", "--user-group", "--no-create-home", "--home-dir", PLACE,
                "--shell", "/usr/sbin/nologin", USER,
            ])?;
            account()?.ok_or("the tunnel's account was not made")?
        }
    };
    for (path, text) in [
        (files.settings(), settings(Path::new("/tunnel.sock"))),
        (files.dir.join("resolv.conf"), resolv_conf()),
    ] {
        write_atomic(&path, text.as_bytes(), Access::Mode(0o644))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    for (file, mode) in its_own(files) {
        super::super::unix::for_one_account(&file, mode, (uid, gid))?;
    }
    let agent = Path::new(INSTALL_DIR).join(crate::SERVICE_NAME);
    let text = unit(files, &agent);
    write_atomic(
        &Path::new(UNITS).join(UNIT),
        text.as_bytes(),
        Access::Mode(0o644),
    )
    .map_err(|e| format!("{UNIT}: {e}"))?;
    ask(&["daemon-reload"])?;
    ask(&["start", UNIT])
}

fn ask(args: &[&str]) -> Result<(), String> {
    systemctl(args).map(drop).map_err(|e| format!("{e:#}"))
}

pub fn runs() -> bool {
    let state = systemctl(&["show", "--property=ActiveState", "--value", UNIT]);
    // No answer is no reason to start a second one.
    state.map_or(true, |s| !["inactive", "failed"].contains(&s.trim()))
}

pub fn stop() -> Result<(), String> {
    if !Path::new(UNITS).join(UNIT).exists() {
        return Ok(());
    }
    ask(&["stop", UNIT])?;
    let _ = systemctl(&["reset-failed", UNIT]);
    match runs() {
        true => Err(format!("{UNIT} still runs")),
        false => Ok(()),
    }
}

pub fn there() -> bool {
    Path::new(PLACE).exists()
        || Path::new(UNITS).join(UNIT).exists()
        || matches!(account(), Ok(Some(_)))
}

/// Unit, account and program gone. An account that somebody else made stays.
pub fn leave() -> Result<(), String> {
    stop()?;
    let gone = |r: std::io::Result<()>, what: &str| match r {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("{what}: {e}")),
        _ => Ok(()),
    };
    let file = Path::new(UNITS).join(UNIT);
    if file.exists() {
        gone(std::fs::remove_file(file), UNIT)?;
        ask(&["daemon-reload"])?;
    }
    if matches!(account(), Ok(Some(_))) {
        accounts("userdel", &[USER])?;
    }
    gone(std::fs::remove_dir_all(PLACE), PLACE)
}

/// `way-in-wall`, in the unit, before it starts.
pub fn look_at_wall(_: &[String]) -> anyhow::Result<()> {
    wall::look()
}

#[cfg(test)]
#[path = "way_in_tests.rs"]
mod tests;
