//! What apps and models needed from Ubuntu or Debian, taken off again.
//!
//! install.sh makes one empty package of ours that needs all of it, so apt
//! itself knows what came with it and what the person asked for, before or
//! since. Ours goes, and with it what apt then calls no longer needed and did
//! not call so before. Settings that somebody changed stay.
//!
//! apt only says which. dpkg takes them, by their names and no others, with
//! the lock held from before apt is asked: nobody changes anything between.

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::leaving::within;
use crate::core::paths::data_dir;
use crate::exec::{both, stdout_or, Text};
use crate::remove::wipe::{self, Why};
use crate::remove::{list, Goes};
use crate::util::{write_atomic, Access};

const NEEDS: &str = concat!(daedalus_names::service!(), "-needs");
/// What compresses the memory of a computer without swap (install.sh).
const ZRAM: &str = "systemd-zram-generator";

/// What goes and what stays: the same for the words before and for the deed.
/// On the disk until the whole removal is done (`list::TAKING`).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Plan {
    #[serde(skip)]
    goes: Vec<String>,
    /// With those that went before a removal was cut: nothing else goes then.
    all: Vec<String>,
    /// Those whose settings somebody changed, and the files.
    changed: Vec<String>,
    files: Vec<String>,
    /// Who else keeps something in podman, which then stays.
    podman: Option<String>,
}

impl Plan {
    fn stays(&self) -> Vec<String> {
        let who = self.podman.iter();
        let who = who.map(|w| format!("podman, because {w} uses it, and what podman needs"));
        let files = self.files.iter();
        who.chain(files.map(|f| format!("{f}, which was changed on this computer")))
            .collect()
    }
}

fn taking() -> PathBuf {
    data_dir().join(list::TAKING)
}

/// An install or a removal of packages stopped half way.
fn cut() -> bool {
    taking().exists() || data_dir().join(list::ADDING).exists()
}

/// Nothing of the system's came for Daedalus.
fn nothing() -> bool {
    !cut() && !there(NEEDS)
}

/// For a person to read before it is done.
pub fn goes() -> Option<Goes> {
    if nothing() {
        return None;
    }
    Some(match plan() {
        Ok(p) => Goes {
            bytes: room(&p.goes),
            stays: p.stays(),
            names: p.goes.iter().map(|n| bare(n).into()).collect(),
        },
        Err(why) => Goes {
            names: vec![format!("the system cannot say what: {why}")],
            ..Default::default()
        },
    })
}

pub fn gone() -> Result<(), Why> {
    if nothing() {
        return Ok(());
    }
    let cut = cut();
    let _held = lock().map_err(Why::Failed)?;
    if cut {
        // What of it does not work is said by apt, next.
        let own = ["--force-confdef", "--force-confold", "--configure", "-a"];
        let _ = dpkg(&own, &[]);
    }
    let plan = plan().map_err(|why| {
        // The installer brings what apt misses; this cannot.
        let adding = data_dir().join(list::ADDING).exists();
        let how = if adding {
            ". An install stopped half way: install Daedalus again, then remove it"
        } else {
            ""
        };
        Why::Failed(format!("{}{how}", why.trim_end_matches('.')))
    })?;
    let text = serde_json::to_vec(&plan).map_err(|e| Why::Failed(e.to_string()))?;
    write_atomic(&taking(), &text, Access::Mode(0o644)).map_err(|e| Why::Failed(e.to_string()))?;
    if plan.podman.is_some() {
        // It is theirs from now on.
        let mut c = program("apt-mark");
        c.args(["manual", "podman"]);
        let _ = both(c, SHORT);
    }
    let compressed = plan.goes.iter().any(|p| bare(p) == ZRAM);
    if compressed {
        expand().map_err(Why::Failed)?;
    }
    dpkg(&["--remove"], &plan.goes).map_err(Why::Failed)?;
    if compressed {
        // Its units are made anew by a program that is gone.
        let _ = systemctl(&["daemon-reload"]);
    }
    // Their settings, which the system keeps for a next time.
    let mut left = plan.all.clone();
    left.retain(|p| !plan.changed.contains(p) && status(p) == "config-files");
    dpkg(&["--purge"], &left).map_err(Why::Failed)?;
    if plan.all.iter().any(|p| p == "podman") && !there("podman") {
        storage()?;
    }
    match plan.stays().as_slice() {
        [] => Ok(()),
        stays => Err(Why::Theirs(stays.join("; "))),
    }
}

/// The memory is no longer compressed: while the package is there, which
/// gives the memory back.
fn expand() -> Result<(), String> {
    let ours = || systemctl(&["is-active", "--quiet", "dev-zram0.swap"]);
    if !ours() {
        return Ok(());
    }
    let _ = systemctl(&["stop", "dev-zram0.swap"]);
    if ours() {
        return Err(
            "there is no room to take what is compressed back into memory; \
                    close something large, and remove Daedalus again"
                .into(),
        );
    }
    let _ = systemctl(&["stop", "systemd-zram-setup@zram0.service"]);
    Ok(())
}

fn systemctl(args: &[&str]) -> bool {
    let mut c = program("systemctl");
    c.args(args);
    both(c, LONG).is_some_and(|ran| ran.ok)
}

fn plan() -> Result<Plan, String> {
    let mut p: Plan = match std::fs::read(taking()) {
        Ok(text) => serde_json::from_slice(&text).map_err(|e| e.to_string())?,
        Err(_) => Plan::default(),
    };
    // Not needed by anything before us either: not ours to take.
    let mut keep = unneeded(&[], &[])?;
    keep.retain(|n| !p.all.contains(n));
    let ours: &[&str] = if there(NEEDS) { &[NEEDS] } else { &[] };
    p.goes = unneeded(ours, &keep)?;
    if p.goes.iter().any(|n| n == "podman") {
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        p.podman = uses_podman(&passwd, Path::new("/"));
        if p.podman.is_some() {
            keep.push("podman".into());
            p.goes = unneeded(ours, &keep)?;
        }
    }
    let new = p.goes.iter().filter(|n| !p.all.contains(n)).cloned();
    p.all.extend(new.collect::<Vec<_>>());
    if p.goes.is_empty() {
        return Ok(p);
    }
    let mut c = program("dpkg");
    c.arg("--verify").args(&p.goes);
    let mut files = changed(&both(c, SHORT).ok_or("dpkg does not answer")?.output);
    files.retain(|f| !p.files.contains(f));
    if !files.is_empty() {
        let mut c = program("dpkg-query");
        c.arg("-S").args(&files);
        let said = stdout_or(c, SHORT, Text::Lossy).map_err(|e| e.to_string())?;
        p.changed.extend(owners(&said));
        p.files.extend(files);
    }
    Ok(p)
}

/// In the words this file reads.
fn program(name: &str) -> Command {
    let mut c = Command::new(name);
    c.env("LC_ALL", "C");
    c
}

const SHORT: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(900);

/// What apt and dpkg hold while they change packages, waited for and then
/// held until it is dropped.
fn lock() -> Result<File, String> {
    let at = "/var/lib/dpkg/lock-frontend";
    let file = File::options().read(true).write(true).open(at);
    let file = file.map_err(|e| format!("{at}: {e}"))?;
    // SAFETY: a plain C struct, of which zeros mean the whole file.
    let mut whole: libc::flock = unsafe { std::mem::zeroed() };
    whole.l_type = libc::F_WRLCK as _;
    // SAFETY: the file is open and `whole` outlives the call.
    let ours = || unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &whole) } != -1;
    if !within(Duration::from_secs(600), ours) {
        let why = "another program has been changing this computer's packages for ten minutes";
        return Err(format!("{why}; try again when it is done"));
    }
    Ok(file)
}

/// dpkg, with the lock held by us. Why not, in its own words.
fn dpkg(args: &[&str], names: &[String]) -> Result<(), String> {
    if names.is_empty() && !args.contains(&"-a") {
        return Ok(());
    }
    let mut c = program("dpkg");
    c.envs([
        ("DEBIAN_FRONTEND", "noninteractive"),
        ("DPKG_FRONTEND_LOCKED", "1"),
        // Not everybody who is root has all of it.
        ("PATH", "/usr/sbin:/usr/bin:/sbin:/bin"),
    ]);
    c.args(args).args(names);
    let ran = both(c, LONG).ok_or("dpkg does not answer")?;
    if ran.ok {
        return Ok(());
    }
    let said = ran.output.lines();
    let said = said.skip_while(|l| !l.starts_with("dpkg: error"));
    let said: Vec<&str> = said.map(str::trim).collect();
    Err(said.join(" "))
}

/// What apt would take with `ours`, if `keep` is needed: nothing is done.
fn unneeded(ours: &[&str], keep: &[String]) -> Result<Vec<String>, String> {
    let mut c = program("apt-get");
    // What another only suggests, apt never brings, so it came with ours.
    c.args(["-s", "-o", "APT::AutoRemove::SuggestsImportant=false"]);
    for name in keep {
        c.args(["-o", &format!("APT::NeverAutoRemove::=^{}$", exactly(name))]);
    }
    c.arg("autoremove").args(ours);
    let ran = both(c, SHORT).ok_or("apt-get does not answer")?;
    if ran.ok {
        let mut c = program("dpkg-query");
        c.args(["-W", "-f=${Package} ${Architecture} ${binary:Package}\n"]);
        let all = stdout_or(c, SHORT, Text::Lossy).map_err(|e| e.to_string())?;
        return Ok(taken(&ran.output, &all));
    }
    let said = ran.output.lines().filter_map(|l| l.strip_prefix("E: "));
    let said: Vec<&str> = said.collect();
    Err(format!("apt-get says: {}", said.join(" ")))
}

/// Without the processor it is for.
fn bare(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// A name as a pattern that only it fits, whatever processor it is for.
fn exactly(name: &str) -> String {
    bare(name).replace('.', "\\.").replace('+', "\\+")
}

/// The names in what apt says it would take away, as dpkg has them in `all`:
/// apt leaves the processor out where it is this computer's own, and dpkg
/// refuses that where the package is there for another one too.
fn taken(said: &str, all: &str) -> Vec<String> {
    let rows: Vec<Vec<&str>> = all.lines().map(|l| l.split(' ').collect()).collect();
    let own = rows.iter().find(|r| r[0] == "dpkg").map_or("", |r| r[1]);
    let dpkgs = |name: &str| {
        let (name, of) = name.split_once(':').unwrap_or((name, own));
        let mut rows = rows.iter();
        rows.find(|r| r[0] == name && [of, "all"].contains(&r[1]))
            .map(|r| r[2].to_string())
    };
    let gone = said.lines().filter_map(|l| {
        let mut words = l.split(' ');
        let verb = words.next()?;
        ["Remv", "Purg"].contains(&verb).then(|| words.next())?
    });
    gone.map(|n| dpkgs(n).unwrap_or(n.into())).collect()
}

/// The settings files that are not as they came, in what `dpkg --verify` says.
fn changed(said: &str) -> Vec<String> {
    let all = said.lines().filter_map(|l| {
        let (how, file) = l.split_once(" c /")?;
        (how.as_bytes().get(2) == Some(&b'5')).then(|| format!("/{file}"))
    });
    all.collect()
}

/// The packages in what `dpkg-query -S` says of files.
fn owners(said: &str) -> Vec<String> {
    let all = said.lines().filter_map(|l| l.split_once(": /"));
    all.flat_map(|(names, _)| names.split(", ").map(String::from))
        .collect()
}

/// As dpkg has it. Empty: it never heard of it.
fn status(name: &str) -> String {
    let mut c = program("dpkg-query");
    c.args(["-W", "-f=${db:Status-Status}", name]);
    stdout_or(c, SHORT, Text::Lossy).unwrap_or_default()
}

fn there(name: &str) -> bool {
    !["", "not-installed", "config-files"].contains(&status(name).as_str())
}

fn room(names: &[String]) -> u64 {
    // Asked for none, dpkg says all.
    if names.is_empty() {
        return 0;
    }
    let mut c = program("dpkg-query");
    c.args(["-W", "-f=${Installed-Size}\n"]).args(names);
    let said = stdout_or(c, SHORT, Text::Lossy).unwrap_or_default();
    said.lines()
        .filter_map(|l| l.parse::<u64>().ok())
        .sum::<u64>()
        * 1024
}

/// Where root's containers are.
const STORAGE: &str = "/var/lib/containers/storage";

/// Podman's own services make these for root, the last time as they go.
fn storage() -> Result<(), Why> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    if uses_podman(&passwd, Path::new("/")).is_some() {
        return Ok(());
    }
    wipe::all(Path::new(STORAGE))?;
    // Beside them in /run/containers is what root signed in to, with any tool.
    for dir in [
        "/run/podman",
        "/run/libpod",
        "/run/containers/storage",
        "/run/containers/networks",
    ] {
        let _ = wipe::all(Path::new(dir));
    }
    for dir in [
        "/run/containers",
        "/var/lib/containers",
        "/var/lib/cni/networks",
        "/var/lib/cni",
        "/etc/containers/networks",
        "/etc/containers",
    ] {
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Said by Ubuntu 24.04's apt and dpkg.
    #[test]
    fn what_apt_and_dpkg_say_is_read() {
        let said = "Reading package lists...\nThe following packages will be REMOVED:\n  unzip\n\
                    Remv daedalus-agent-needs [1]\nRemv libc6:i386 [2.39-0ubuntu8.6]\n\
                    Purg libstdc++6 [14.2.0-4ubuntu2]\nConf other (1 now)\n";
        let all = "dpkg amd64 dpkg\ndaedalus-agent-needs all daedalus-agent-needs\n\
                   libc6 amd64 libc6:amd64\nlibc6 i386 libc6:i386\nlibstdc++6 amd64 libstdc++6:amd64\n";
        let names = [NEEDS, "libc6:i386", "libstdc++6:amd64"];
        assert_eq!(taken(said, all), names);
        assert_eq!(exactly("libc6:i386"), "libc6");
        assert_eq!(exactly("libstdc++6"), "libstdc\\+\\+6");
        let said = "??5?????? c /etc/containers/registries.conf\nmissing   c /etc/x\n\
                    missing     /usr/share/doc/podman/README\n??5??????   /usr/bin/podman\n";
        assert_eq!(changed(said), ["/etc/containers/registries.conf"]);
        let said = "libx:amd64, golang-github-containers-common: /etc/containers/registries.conf\n";
        assert_eq!(
            owners(said),
            ["libx:amd64", "golang-github-containers-common"]
        );
    }

    /// agent/e2e-packages.sh runs it as root in a container of its own, after
    /// install.sh's part: this takes packages off the computer it runs on.
    #[test]
    #[ignore = "run by agent/e2e-packages.sh"]
    fn for_real() {
        assert!(
            Path::new("/w/e2e-packages").exists(),
            "only in its container"
        );
        let plan = goes();
        let plan = plan.map(|g| (g.names.join(" "), g.stays.join("; "), g.bytes));
        println!("PLAN {plan:?}");
        if std::env::var_os("GONE").is_some() {
            println!("GONE {:?}", gone());
        }
    }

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
