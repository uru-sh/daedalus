//! What apps and models needed from Ubuntu or Debian, taken off again.
//!
//! install.sh makes one empty package of ours that needs all of it, so apt
//! itself knows what came with it and what the person asked for, before or
//! since. Ours goes, and with it what apt then calls no longer needed and did
//! not call so before. Settings that somebody changed stay.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::core::paths::data_dir;
use crate::exec::{both, stdout_or, Text};
use crate::remove::wipe::{self, Why};
use crate::remove::{list, Goes};
use crate::util::{write_atomic, Access};

const NEEDS: &str = concat!(daedalus_names::service!(), "-needs");

/// What goes and what stays: the same for the words before and for the deed.
/// On the disk while it is done, so one that was cut ends as it began.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Plan {
    goes: Vec<String>,
    /// Not needed by anything before us either: not ours to take.
    before: Vec<String>,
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

    /// What apt is not to call unneeded.
    fn keep(&self) -> Vec<&str> {
        let podman = self.podman.iter().map(|_| "podman");
        self.before
            .iter()
            .map(String::as_str)
            .chain(podman)
            .collect()
    }
}

/// For a person to read before it is done.
pub fn goes() -> Option<Goes> {
    match plan() {
        Ok(None) => None,
        Ok(Some(p)) => Some(Goes {
            bytes: room(&p.goes),
            stays: p.stays(),
            names: p.goes,
        }),
        Err(why) => Some(Goes {
            names: vec![format!("the system cannot say what: {why}")],
            ..Default::default()
        }),
    }
}

pub fn gone() -> Result<(), Why> {
    let file = data_dir().join(list::TAKING);
    let again = file.exists();
    let cut = again || data_dir().join(list::ADDING).exists();
    let Some(plan) = plan().map_err(Why::Failed)? else {
        return Ok(());
    };
    let text = serde_json::to_vec(&plan).map_err(|e| Why::Failed(e.to_string()))?;
    write_atomic(&file, &text, Access::Mode(0o644)).map_err(|e| Why::Failed(e.to_string()))?;
    if cut {
        // What of it does not work is said by apt, next.
        let mut c = Command::new("dpkg");
        c.env("DEBIAN_FRONTEND", "noninteractive");
        c.args(["--force-confdef", "--force-confold", "--configure", "-a"]);
        let _ = both(c, LONG);
    }
    let there = |p: &&String| status(p) == "installed";
    if again {
        // As apt begins to take them it forgets that nobody asked for them.
        mark("auto", plan.goes.iter().filter(there));
    }
    mark("manual", plan.podman.iter().map(|_| "podman"));
    let ours: &[&str] = if status(NEEDS).is_empty() {
        &[]
    } else {
        &[NEEDS]
    };
    if let Err(why) = apt(&[&["autoremove"], ours].concat(), &plan.keep()) {
        if status(NEEDS) == "installed" {
            // Nothing went: it is asked anew next time.
            wipe::file(&file)?;
        }
        return Err(Why::Failed(why));
    }
    // Their settings, which the system keeps for a next time.
    let left = plan.goes.iter().map(String::as_str);
    let left: Vec<&str> = left
        .filter(|p| !plan.changed.iter().any(|c| c == p) && status(p) == "config-files")
        .collect();
    if !left.is_empty() {
        apt(&[&["purge"], &left[..]].concat(), &plan.keep()).map_err(Why::Failed)?;
    }
    if plan.goes.iter().any(|p| p == "podman") && status("podman") != "installed" {
        storage()?;
    }
    wipe::file(&file)?;
    match plan.stays().as_slice() {
        [] => Ok(()),
        stays => Err(Why::Theirs(stays.join("; "))),
    }
}

/// What apt is to think of them: that somebody asked for them, or nobody.
fn mark(how: &str, names: impl Iterator<Item = impl AsRef<std::ffi::OsStr>>) {
    let mut c = Command::new("apt-mark");
    c.arg(how).args(names);
    if c.get_args().len() > 1 {
        let _ = both(c, SHORT);
    }
}

/// None: nothing of the system's came for Daedalus.
fn plan() -> Result<Option<Plan>, String> {
    if let Ok(text) = std::fs::read(data_dir().join(list::TAKING)) {
        return serde_json::from_slice(&text)
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if ["", "not-installed"].contains(&status(NEEDS).as_str()) {
        return Ok(None);
    }
    let mut p = Plan {
        before: taken(&apt(&["-s", "autoremove"], &[])?),
        ..Default::default()
    };
    let ask = |p: &Plan| apt(&["-s", "autoremove", NEEDS], &p.keep()).map(|s| taken(&s));
    p.goes = ask(&p)?;
    if p.goes.iter().any(|n| n == "podman") {
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        p.podman = uses_podman(&passwd, Path::new("/"));
        if p.podman.is_some() {
            p.goes = ask(&p)?;
        }
    }
    let mut c = Command::new("dpkg");
    c.arg("--verify").args(&p.goes);
    p.files = changed(&both(c, SHORT).ok_or("dpkg does not answer")?.output);
    if !p.files.is_empty() {
        let mut c = Command::new("dpkg-query");
        c.arg("-S").args(&p.files);
        let said = stdout_or(c, SHORT, Text::Lossy).map_err(|e| e.to_string())?;
        p.changed = owners(&said);
    }
    Ok(Some(p))
}

const SHORT: Duration = Duration::from_secs(60);
/// Longer than apt waits for another that changes packages.
const LONG: Duration = Duration::from_secs(1500);

/// What apt did or, with `-s`, would do. Why not, in its own words.
fn apt(args: &[&str], keep: &[&str]) -> Result<String, String> {
    let mut c = Command::new("apt-get");
    c.envs([
        ("LC_ALL", "C"),
        ("DEBIAN_FRONTEND", "noninteractive"),
        ("NEEDRESTART_MODE", "l"),
    ]);
    c.args(["-y", "-o", "DPkg::Lock::Timeout=600"]);
    // What another only suggests, apt never brings, so it came with ours.
    c.args(["-o", "APT::AutoRemove::SuggestsImportant=false"]);
    for name in keep {
        c.args(["-o", &format!("APT::NeverAutoRemove::=^{}$", exactly(name))]);
    }
    c.args(args);
    let ran = both(c, LONG).ok_or("apt-get does not answer")?;
    if ran.ok {
        return Ok(ran.output);
    }
    let said = ran.output.lines().filter(|l| l.starts_with("E: "));
    let said: Vec<&str> = said.map(|l| &l[3..]).collect();
    Err(format!("apt-get says: {}", said.join(" ")))
}

/// A name as a pattern that only it fits, whatever processor it is for.
fn exactly(name: &str) -> String {
    let name = name.split(':').next().unwrap_or(name);
    name.replace('.', "\\.").replace('+', "\\+")
}

/// The names in what apt says it would take away.
fn taken(said: &str) -> Vec<String> {
    let all = said.lines().filter_map(|l| {
        let mut words = l.split(' ');
        let verb = words.next()?;
        ["Remv", "Purg"].contains(&verb).then(|| words.next())?
    });
    all.map(String::from).collect()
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
    let mut c = Command::new("dpkg-query");
    c.args(["-W", "-f=${db:Status-Status}", name]);
    stdout_or(c, SHORT, Text::Lossy).unwrap_or_default()
}

fn room(names: &[String]) -> u64 {
    let mut c = Command::new("dpkg-query");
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
        assert_eq!(taken(said), [NEEDS, "libc6:i386", "libstdc++6"]);
        assert_eq!(exactly("libc6:i386"), "libc6");
        assert_eq!(exactly("libstdc++6"), "libstdc\\+\\+6");
        let said = "??5?????? c /etc/containers/registries.conf\nmissing   c /etc/x\n\
                    missing     /usr/share/doc/podman/README\n??5??????   /usr/bin/podman\n";
        assert_eq!(changed(said), ["/etc/containers/registries.conf"]);
        let said = "golang-github-containers-common: /etc/containers/registries.conf\n";
        assert_eq!(owners(said), ["golang-github-containers-common"]);
    }

    /// agent/e2e-packages.sh runs it as root in a container of its own, after
    /// install.sh's part: this takes packages off the computer it runs on.
    #[test]
    #[ignore = "it removes packages: agent/e2e-packages.sh runs it"]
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
