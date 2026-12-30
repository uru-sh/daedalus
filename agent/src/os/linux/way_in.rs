//! `cloudflared` on Linux: a unit of its own, under an account of its own, in
//! a room with nothing in it, and with the home closed to it.
//!
//! **The wall.** It obeys newer settings sent from the Cloudflare account
//! (node/way_in/), so what it may reach is not its own to say. systemd
//! drops every packet to an address of a home, of this computer or of its
//! networks, IPv4 and IPv6, and nothing is let through again: an allowed
//! address would be open on every port of it, and the name server of a Debian
//! or an Ubuntu is this computer's own 127.0.0.53, where everything else that
//! listens everywhere answers too. So names are asked of Cloudflare's own
//! public name servers, in a `resolv.conf` that only this unit sees.
//!
//! **systemd says nothing when it cannot make that wall** (a container, a
//! kernel without it): the unit starts without one. So before each start this
//! very program, in the same unit, tries to get out to this computer
//! (`look_at_wall`), and unless the system stops it nothing is started.
//!
//! **The room** has only what is bound into it: no file of the home, and no
//! socket but the front's. A socket with no file (`@name`) is the one thing it
//! could still speak to, and systemd has no word against those.
//!
//! The unit lies in `/run`: it is made anew at each start and is gone with the
//! power. Never on NixOS, which has the tunnel from its own configuration.

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::path::{Path, PathBuf};

use super::containers::accounts;
use super::systemd::{systemctl, systemd_quote, INSTALL_DIR};
use crate::os::way_in::{arguments, settings, Files, NO_WALL};
use crate::remove::list;
use crate::util::{write_atomic, Access};

pub const SUPPORTED: bool = true;
pub const WALLED: bool = true;

pub const UNIT: &str = list::TUNNEL_UNIT;
const UNITS: &str = "/run/systemd/system";
/// Where a program may lie that a unit starts, on a system with SELinux too.
pub const PLACE: &str = list::TUNNEL_PROGRAM;
pub const USER: &str = "uru-tunnel";

/// What a home, this computer and a network's own machinery have for
/// addresses. The last of each kind lead to IPv4 addresses by another way.
const CLOSED: &[&str] = &[
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "127.0.0.0/8",
    "169.254.0.0/16",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.168.0.0/16",
    "192.88.99.0/24",
    "198.18.0.0/15",
    "224.0.0.0/4",
    "240.0.0.0/4",
    "::/127",
    "fc00::/7",
    "fe80::/10",
    "fec0::/10",
    "ff00::/8",
    "::ffff:0:0/96",
    "64:ff9b::/96",
    "64:ff9b:1::/48",
    "2001::/32",
    "2002::/16",
];

const NAMES: &str = "nameserver 1.1.1.1\n\
                     nameserver 1.0.0.1\n\
                     nameserver 2606:4700:4700::1111\n";

pub fn can() -> Result<(), String> {
    match Path::new("/etc/NIXOS").exists() {
        true => Err("this computer has its tunnel from its own NixOS configuration".into()),
        false => Ok(()),
    }
}

pub fn program(_: &Files) -> PathBuf {
    Path::new(PLACE).join("way-in")
}

/// Names the socket that is at `door` now: one made again there is another.
pub fn mark(door: &Path) -> Option<String> {
    super::super::unix::socket_mark(door)
}

/// The networks this computer is on that are open on the internet too: a
/// home's IPv6 addresses are, and so is a rented server's own.
pub fn networks() -> Vec<String> {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    networks_in(
        &read("/proc/net/if_inet6"),
        &read("/proc/net/route"),
        &read("/proc/net/fib_trie"),
    )
}

fn networks_in(inet6: &str, route: &str, trie: &str) -> Vec<String> {
    let mut all = Vec::new();
    // A home is given a /48 at most, and may use all of it.
    all.extend(inet6.lines().filter_map(|l| {
        let bits = u128::from_str_radix(l.split_whitespace().next()?, 16).ok()?;
        let net = Ipv6Addr::from(bits & (u128::MAX << 80));
        (net.segments()[0] & 0xe000 == 0x2000).then(|| format!("{net}/48"))
    }));
    let hex = |s: &str| {
        Some(Ipv4Addr::from(
            u32::from_str_radix(s, 16).ok()?.to_le_bytes(),
        ))
    };
    all.extend(route.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        let (to, by) = (hex(f.get(1)?)?, hex(f.get(2)?)?);
        let bits = u32::from(hex(f.get(7)?)?).leading_ones();
        // A wider one is no network of somebody's, but the way out.
        (by.is_unspecified() && bits >= 16 && !at_home(to)).then(|| format!("{to}/{bits}"))
    }));
    // This computer's own: the line after an address says it is.
    let lines: Vec<&str> = trie.lines().map(str::trim).collect();
    all.extend(lines.windows(2).filter_map(|w| {
        let ip: Ipv4Addr = w[0].strip_prefix("|-- ")?.parse().ok()?;
        (w[1] == "/32 host LOCAL" && !at_home(ip)).then(|| format!("{ip}/32"))
    }));
    all.sort();
    all.dedup();
    all
}

/// Closed already.
fn at_home(ip: Ipv4Addr) -> bool {
    CLOSED.iter().any(|net| {
        let (of, bits) = net.split_once('/').unwrap_or((net, "32"));
        let (Ok(of), Ok(bits)) = (of.parse::<Ipv4Addr>(), bits.parse::<u32>()) else {
            return false;
        };
        let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
        u32::from(ip) & mask == u32::from(of)
    })
}

/// The unit. What it is given is bound to a short name of its own, so that no
/// path of this computer is on its command line.
fn unit(files: &Files, agent: &Path, networks: &[String]) -> String {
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
    let closed: String = CLOSED
        .iter()
        .copied()
        .chain(networks.iter().map(String::as_str))
        .map(|net| format!("IPAddressDeny={net}\n"))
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
         {closed}\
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

pub fn start(files: &Files, networks: &[String]) -> Result<(), String> {
    can()?;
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
        (files.dir.join("resolv.conf"), NAMES.into()),
    ] {
        write_atomic(&path, text.as_bytes(), Access::Mode(0o644))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    super::super::unix::for_one_account(&files.key(), 0o400, (uid, gid))?;
    super::super::unix::for_one_account(&files.door, 0o600, (uid, gid))?;
    let agent = Path::new(INSTALL_DIR).join(crate::SERVICE_NAME);
    let text = unit(files, &agent, networks);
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

/// `way-in-wall`, in the unit, before it starts: can this computer be
/// reached from in here? An error, and nothing is started.
pub fn look_at_wall() -> anyhow::Result<()> {
    let mut to = vec![
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ];
    // The address it goes out by, which is the home's. Nothing is sent to learn it.
    for (from, out) in [
        ("0.0.0.0:0", "1.1.1.1:53"),
        ("[::]:0", "[2606:4700:4700::1111]:53"),
    ] {
        let own = UdpSocket::bind(from).and_then(|s| {
            s.connect(out)?;
            s.local_addr()
        });
        to.extend(own.map(|a| a.ip()));
    }
    let tried: Vec<_> = to.iter().map(|ip| (*ip, knock(*ip))).collect();
    match closed(&tried) {
        true => Ok(()),
        false => {
            eprintln!(
                "{}",
                serde_json::json!({ "level": "error", "message": NO_WALL })
            );
            anyhow::bail!("{NO_WALL}")
        }
    }
}

/// One byte to a port where nobody listens.
fn knock(ip: IpAddr) -> std::io::Result<()> {
    let any: IpAddr = match ip {
        IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    UdpSocket::bind((any, 0))?.send_to(b"0", (ip, 9)).map(drop)
}

/// The system itself said no, to this computer by IPv4, which every one has,
/// and let nothing out to the others either.
fn closed(tried: &[(IpAddr, std::io::Result<()>)]) -> bool {
    let no = |r: &std::io::Result<()>| {
        r.as_ref()
            .is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
    };
    let home = IpAddr::V4(Ipv4Addr::LOCALHOST);
    tried.iter().any(|(ip, r)| *ip == home && no(r)) && tried.iter().all(|(_, r)| r.is_err())
}

#[cfg(test)]
#[path = "way_in_tests.rs"]
mod tests;
