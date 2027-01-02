//! `cloudflared` on Linux: a unit of its own, under an account of its own, in
//! a room with nothing in it, and with the home closed to it.
//!
//! **The wall.** Whoever holds the Cloudflare account says what it reaches, and
//! needs no new settings for it: a private route in the account is enough
//! (node/way_in/). So the system lets it out to Cloudflare alone (`CLOUDFLARE`,
//! `NAMES`), and drops every other packet: this computer, the home, and the rest
//! of the internet. An allowed address is open on every port of it, so there is
//! none of a home's among them, and names are not asked of the home's own name
//! server. **It does reach many sites behind Cloudflare**: they answer at the
//! same addresses.
//!
//! **systemd says nothing when it cannot make that wall** (a container, a
//! kernel without it): the unit starts without one. So before each start this
//! very program, in the same unit, tries to get out to this computer
//! (os/way_in/wall.rs), and unless the system stops it nothing is started. Then it looks if what the
//! program needs is open (os/way_in/needed.rs).
//!
//! **The room** has only what is bound into it: no file of the home, and no
//! socket but the front's. A socket with no file (`@name`) is the one thing it
//! could still speak to, and systemd has no word against those.
//!
//! **With the memory full** the apps go before it, and it before the agent: it
//! has the system's own score, 0, and each part of an app 500
//! (node/containers/render.rs). The agent starts it again.
//!
//! **Too many visits end it, and never an app**: `MEMORY` is all it gets.
//!
//! The unit lies in `/run`: it is made anew at each start and is gone with the
//! power. Never on NixOS, which has the tunnel from its own configuration.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::containers::accounts;
use super::systemd::{install_dir, systemctl, systemd_quote};
use crate::called::mine;
use crate::os::way_in::{arguments, ids, needed, settings, wall, Files, Wall};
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

/// Cloudflare's networks, as far as the program needs them: where tunnels are
/// taken in (port 7844) and `api.cftunnel.com` (443).
///
/// - IPv4: two of the ranges that Cloudflare publishes, as they are.
///   https://www.cloudflare.com/ips-v4 (2026-12-31)
/// - IPv6: **our own cut** of the published `2606:4700::/32`: the three /48 that
///   hold those addresses today. Cloudflare promises nothing about them. If it
///   moves out of them the program goes on by IPv4.
///
/// **Never the whole /32, nor `172.64.0.0/13`**: Cloudflare gives addresses in
/// them to people's own computers. With its VPN (WARP, Mesh) a computer and the
/// others of its owner are in `2606:4700:cf1::/48` and `2606:4700:110::/48`, and
/// names of a private network are at `172.64.128.0/20`. The wall would be open to
/// them, and no hole can be cut: `IPAddressAllow` wins over `IPAddressDeny`.
/// https://developers.cloudflare.com/cloudflare-one/networks/routes/reserved-ips/
const CLOUDFLARE: &[&str] = &[
    "198.41.128.0/17",
    "104.16.0.0/13",
    "2606:4700::/48",
    "2606:4700:a0::/48",
    "2606:4700:a8::/48",
];

/// Cloudflare's public name servers.
/// https://developers.cloudflare.com/1.1.1.1/ip-addresses/
const NAMES: &[&str] = &["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"];

/// All the memory it gets, and no swap beside it. One in use had 41 MB, and 54 MB
/// at most in a month with up to 169 visits at once (2026-12-31).
const MEMORY: &str = "512M";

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
    super::super::tunnel::socket_mark(door)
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
         MemoryMax={MEMORY}\n\
         MemorySwapMax=0\n\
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
        super::super::tunnel::for_one_account(&file, mode, (uid, gid))?;
    }
    let agent = install_dir(mine()).join(mine().service);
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

/// Whether it ended for want of memory.
pub fn too_much() -> bool {
    let why = systemctl(&["show", "--property=Result", "--value", UNIT]);
    why.is_ok_and(|w| w.trim() == "oom-kill")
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
    wall::look()?;
    needed::look()
}

#[cfg(test)]
#[path = "way_in_tests.rs"]
mod tests;
