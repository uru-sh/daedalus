//! The small Linux a Mac runs its apps in: brought, started, updated and
//! removed here. What runs it is a program of its own beside this one
//! (agent/macos/linux/helper.swift), spoken to by the commands its header
//! lists and by nothing else.
//!
//! **Where.** `<data>/linux/`:
//!
//! - `images/<sha256>/`: `kernel`, `initrd` and `root.img`, as downloaded and
//!   checked. Never written to: a start is from a copy. `release.json` beside
//!   them is what the list said of it.
//! - `image.json`: which of them runs, and which ran before.
//! - `machine.json`, `job.plist`: what is wanted of the machine, and its job.
//! - `size.json`: the MB it last came up with for its apps; without it, the least.
//! - `own/`: the operator's, who the machine runs as. `data.img` is the disk
//!   with all the apps have, which nothing here replaces or makes smaller
//!   (node/containers/ballast.rs). `left/`: disks of an older Linux that kept its
//!   apps on them; what is on one is brought before any app starts (os/brought.rs).
//! - `beside.json`: the apps that have a second folder since, for their pages.
//!
//! **One image, by its fingerprint**: `mac-linux` of the tested list (node/tested.rs),
//! or of the one the agent was built with where that has none for it. It moves on by
//! itself and never back; without a newer one, what is here stays.
//! Another fingerprint is another image, whole. One that does not come up is
//! refused for good and the one before it runs again; that one stays on the disk, so
//! going back to an older agent needs no download either.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use daedalus_pins::{Build, List, Release, Thing};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::called::{here, mine, Called};
use crate::core::paths::data_dir;
use crate::exec::{self, Text};
use crate::node::{
    checks,
    containers::ballast::{self, size_gb},
    containers::calls::{self, Call, Hello, LONGEST, PROTOCOL},
    containers::{AppsMemory, Ready},
    tested,
};
use crate::os::brought::{not_any_more, Beside, Brought, Left, STOPS};
use crate::util::{write_atomic, Access};

/// helper.swift has the same number: a change of the program that a running
/// one must not outlive raises both.
const REVISION: u32 = 5;
/// helper.swift's `folderPlaces`: how many folders may be shared.
const PLACES: usize = 16;
/// How long a Linux has to answer once it is started.
const UP: Duration = Duration::from_secs(90);
/// A clean stop: helper.swift's own limit and more.
const DOWN: Duration = Duration::from_secs(180);
const QUICK: Duration = Duration::from_secs(20);
/// Its apps' user up and its podman asked.
const SETUP: Duration = Duration::from_secs(60);
const SIZE: &str = "size.json";
const BESIDE: &str = "beside.json";
/// A few hundred MB copied, and read twice.
const BRINGS: Duration = Duration::from_secs(40 * 60);

/// The MB the apps of a Mac with `mac` bytes can have together.
pub fn for_apps(mac: u64) -> u64 {
    AppsMemory::of(mac).for_apps()
}

// ── the image ─────────────────────────────────────────────────────────────

/// `linux-2`: how the agent and an image talk. A version of it says the word in
/// `needs`, and one that talks another way is not for this agent.
fn talk() -> String {
    format!("linux-{PROTOCOL}")
}

/// The image this agent takes of `lists` when `runs` is here; None: that one stays.
fn listed(lists: &[&List], runs: Option<&Release>) -> Option<Release> {
    let things = lists.iter().filter_map(|l| l.things.get("mac-linux"));
    daedalus_pins::by_itself(things, runs, daedalus_pins::here()?, &[&talk()]).cloned()
}

/// The tested lists as they were when this program started, so that one that
/// comes later stops no app: the one that counts, then the built-in one.
fn lists() -> [&'static List; 2] {
    static LISTS: OnceLock<[Arc<List>; 2]> = OnceLock::new();
    let [now, own] = LISTS.get_or_init(|| [tested::list(), tested::built_in()]);
    [now, own]
}

/// The image a developer names in `<data>/linux-pin.json`.
fn named() -> Result<Option<Release>, String> {
    match std::fs::read(data_dir().join("linux-pin.json")) {
        Ok(text) => {
            let pin: Release =
                serde_json::from_slice(&text).map_err(|e| format!("linux-pin.json: {e}"))?;
            pin.check().map_err(|e| format!("linux-pin.json: {e}"))?;
            Ok(Some(pin))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("linux-pin.json: {e}")),
    }
}

const NONE: &str = "there is no Linux for apps yet that this version of Daedalus can run";

/// Where it is, and what it is.
fn parts(pin: &Release) -> Result<(&str, &Build), String> {
    let build = daedalus_pins::here().and_then(|here| pin.builds.get(here));
    pin.from
        .as_deref()
        .zip(build)
        .filter(|_| pin.needs == [talk()])
        .ok_or_else(|| NONE.into())
}

/// Which image runs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Images {
    current: Option<String>,
    /// It came up at least once.
    works: bool,
    previous: Option<String>,
    /// The last one that did not come up.
    refused: Option<String>,
}

impl Images {
    /// Take `sha`; false when it runs already, or was refused and another runs.
    fn take(&mut self, sha: &str) -> bool {
        if self.current.as_deref() == Some(sha)
            || (self.refused.as_deref() == Some(sha) && self.current.is_some())
        {
            return false;
        }
        let was = self.current.replace(sha.into());
        // One that never worked is nothing to go back to.
        if self.works {
            self.previous = was;
        }
        self.works = false;
        true
    }

    /// The current one did not come up: true when there is one to go back to.
    fn back(&mut self) -> bool {
        let old = self.previous.as_deref().is_none_or(not_any_more);
        if self.works || old {
            return false;
        }
        self.refused = std::mem::replace(&mut self.current, self.previous.take());
        self.works = true;
        true
    }
}

/// `r` into `to`, its size and SHA-256; given up when `stopping` says so.
fn hash(
    r: &mut impl Read,
    mut to: impl Write,
    stopping: &dyn Fn() -> bool,
) -> std::io::Result<(u64, String)> {
    let (mut h, mut size, mut buf) = (Sha256::new(), 0, vec![0; 1 << 20]);
    loop {
        if stopping() {
            return Err(std::io::Error::other("it was given up"));
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok((size, hex::encode(h.finalize())));
        }
        h.update(&buf[..n]);
        to.write_all(&buf[..n])?;
        size += n as u64;
    }
}

/// Download the image at `url`, check it and unpack it into `images`.
fn fetch(
    url: &str,
    build: &Build,
    images: &Path,
    stopping: &dyn Fn() -> bool,
) -> Result<(), String> {
    let e = |e: std::io::Error| format!("the Linux for apps was not kept: {e}");
    let new = images.join("new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(e)?;
    tracing::info!(url, size = build.size, "containers: downloading the Linux");
    let got = crate::http::downloads()
        .get(url)
        .call()
        .map_err(|e| format!("the Linux for apps was not downloaded: {e}"))?;
    let until = Instant::now() + Duration::from_secs(45 * 60);
    let given_up = || stopping() || Instant::now() > until;
    let file = new.join("download");
    let out = std::fs::File::create(&file).map_err(e)?;
    // One byte more than it should have, to see that it has more.
    let (size, sha) = hash(&mut got.into_reader().take(build.size + 1), &out, &given_up)
        .map_err(|e| format!("the Linux for apps was not downloaded whole: {e}"))?;
    if size != build.size || sha != build.hex() {
        let _ = std::fs::remove_dir_all(&new);
        return Err(
            "the Linux that was downloaded is not the one this agent names; it was thrown away"
                .into(),
        );
    }
    let mut tar = Command::new("/usr/bin/tar");
    tar.arg("-xf").arg(&file).arg("-C").arg(&new);
    tar.args(["kernel", "initrd", "root.img"]);
    exec::stdout_or(tar, Duration::from_secs(600), Text::Lossy)
        .map_err(|e| format!("the Linux for apps was not unpacked: {e}"))?;
    std::fs::remove_file(&file).map_err(e)?;
    for f in ["kernel", "initrd", "root.img"] {
        let f = std::fs::File::open(new.join(f)).map_err(e)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o644))
            .and_then(|()| f.sync_all())
            .map_err(e)?;
    }
    std::fs::rename(&new, images.join(build.hex())).map_err(e)
}

// ── the machine ───────────────────────────────────────────────────────────

/// `machine.json`: helper.swift's `Wanted`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Wanted {
    label: String,
    app: String,
    cpus: usize,
    memory_mb: u64,
    image: String,
    data_gb: u64,
    caching: String,
    sync: String,
    folders: BTreeMap<String, String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Seen {
    running: bool,
    revision: u32,
}

/// Why a call has no answer.
#[derive(Debug, PartialEq)]
pub enum Off {
    /// Nothing is there to ask: nothing was done.
    NotThere,
    Said(String),
}

impl From<Off> for String {
    fn from(o: Off) -> String {
        match o {
            Off::NotThere => "the small Linux that runs apps is off".into(),
            Off::Said(why) => why,
        }
    }
}

fn home() -> PathBuf {
    data_dir().join("linux")
}

/// Each folder at a place of its own. One that has a place keeps it, because
/// an app may have it open.
fn at_places(
    was: &BTreeMap<String, String>,
    folders: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut at = was.clone();
    at.retain(|_, path| folders.contains(path));
    for path in folders {
        if at.values().any(|p| p == path) {
            continue;
        }
        let free = (0..PLACES)
            .map(|n| format!("folder{n}"))
            .find(|n| !at.contains_key(n))
            .ok_or_else(|| {
                format!("apps on a Mac can use {PLACES} folders you picked, and no more")
            })?;
        at.insert(free, path.clone());
    }
    Ok(at)
}

/// The machine's launchd job; a development run has one of its own.
fn label(c: &Called) -> String {
    let own = format!("{}-linux", c.mac_service);
    match std::env::var_os(crate::core::paths::DATA_DIR_ENV) {
        Some(d) if !d.is_empty() => {
            let sha = hex::encode(Sha256::digest(d.to_string_lossy().as_bytes()));
            format!("{own}.{}", &sha[..16])
        }
        _ => own,
    }
}

pub struct Linux {
    dir: PathBuf,
}

/// What leads into it, of the person it runs as.
pub fn visits() -> PathBuf {
    home().join("own/visits.sock")
}

impl Linux {
    pub fn new() -> Self {
        Self { dir: home() }
    }

    /// Anything of it is on this Mac but the disk with the data.
    pub fn there(&self) -> bool {
        self.dir.join("images").exists()
    }

    /// An image was downloaded whole: it may have run.
    pub fn brought(&self) -> bool {
        self.dir.join("image.json").exists()
    }

    /// What its apps have together: the size it came up with last. None while
    /// this Mac does not say what it has.
    pub fn memory(&self) -> Option<AppsMemory> {
        let size = std::fs::read(self.dir.join(SIZE)).ok();
        let size = size.and_then(|b| serde_json::from_slice(&b).ok());
        AppsMemory::kept(super::memory_bytes(), size)
    }

    /// It came up with `mb`, and starts with that from now on.
    pub fn works_with(&self, mb: u64) -> Result<(), String> {
        self.write(SIZE, &mb)
    }

    /// No app is left to follow.
    pub fn least(&self) -> Result<(), String> {
        match std::fs::remove_file(self.dir.join(SIZE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{SIZE}: {e}")),
            _ => Ok(()),
        }
    }

    /// It was started, and not stopped since.
    pub fn running(&self) -> bool {
        self.dir.join("job.plist").exists()
    }

    /// When the one that runs was started: it makes its socket anew.
    pub fn start_of(&self) -> Option<SystemTime> {
        let socket = std::fs::metadata(self.dir.join("own/calls.sock"));
        socket.and_then(|m| m.modified()).ok()
    }

    fn helper(&self, what: &str, more: &[String], limit: Duration) -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe.with_file_name(format!("{}-linux", mine().service));
        let mut cmd = Command::new(exe);
        cmd.arg(what).arg(&self.dir).args(more);
        exec::stdout_or(cmd, limit, Text::Lossy).map_err(|e| match e {
            exec::Failed::Exit(_, why) if !why.is_empty() => why,
            e => format!("the program that runs the small Linux: {e}"),
        })
    }

    fn seen(&self, text: &str) -> Seen {
        serde_json::from_str(text).unwrap_or_default()
    }

    fn images(&self) -> Result<Images, String> {
        match std::fs::read(self.dir.join("image.json")) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("image.json: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Images::default()),
            Err(e) => Err(format!("image.json: {e}")),
        }
    }

    fn write(&self, name: &str, v: &impl Serialize) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
        write_atomic(&self.dir.join(name), &text, Access::Mode(0o644))
            .map_err(|e| format!("{name}: {e}"))
    }

    /// The directory, and in it the one of the person the machine runs as.
    fn make(&self) -> Result<(), String> {
        let e = |e: std::io::Error| format!("{}: {e}", self.dir.display());
        std::fs::create_dir_all(self.dir.join("images")).map_err(e)?;
        let own = self.dir.join("own");
        if !own.exists() {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&own)
                .map_err(e)?;
            if super::own_uid() == Some(0) {
                let who = super::operator_uid().ok_or(
                    "nobody is named as the one this Mac's agent serves: install it again",
                )?;
                std::os::unix::fs::lchown(&own, Some(who), None).map_err(e)?;
            }
        }
        Ok(())
    }

    /// What the list said of the image `sha`, which is here: an agent from
    /// before it was kept wrote no such file.
    fn release(&self, sha: &str, lists: &[&List]) -> Option<Release> {
        let kept = self.dir.join("images").join(sha).join("release.json");
        let kept = std::fs::read(kept).ok();
        kept.and_then(|b| serde_json::from_slice(&b).ok())
            .or_else(|| {
                let things = lists.iter().filter_map(|l| l.things.get("mac-linux"));
                let is = |r: &&Release| r.builds.values().any(|b| b.hex() == sha);
                things.flat_map(Thing::all).find(is).cloned()
            })
    }

    /// The image the list has next, or the one that is here.
    /// Only the one that is here to remove the apps, or to try another size
    /// (`stays`): another is not downloaded for that.
    fn image(&self, stays: bool, stopping: &dyn Fn() -> bool) -> Result<Images, String> {
        let mut kept = self.images()?;
        let here = |sha: &String| !not_any_more(sha) && self.dir.join("images").join(sha).exists();
        if stays && kept.current.as_ref().is_some_and(here) {
            return Ok(kept);
        }
        let lists = lists();
        let current = kept.current.as_ref().filter(|sha| here(sha));
        let runs = current.and_then(|sha| self.release(sha, &lists));
        let next = named()?.or_else(|| listed(&lists, runs.as_ref()));
        let Some(pin) = next else {
            // One this agent cannot talk to is not kept: nothing would come up.
            let good = runs.as_ref().is_none_or(|r| r.known(&[&talk()]));
            if let Some((sha, r)) = current.zip(runs.as_ref()) {
                let kept = format!("images/{sha}/release.json");
                // A list that comes later may not know this one any more.
                if !self.dir.join(&kept).exists() {
                    self.write(&kept, r)?;
                }
            }
            return (current.is_some() && good)
                .then_some(kept)
                .ok_or_else(|| NONE.into());
        };
        let (url, build) = parts(&pin)?;
        if kept.take(build.hex()) {
            if !self.dir.join("images").join(build.hex()).exists() {
                if stopping() {
                    return Err("stopping".into());
                }
                let whole = build.unpacked.unwrap_or(0) + build.size;
                let room = checks::room_for_linux(&super::here(), whole);
                if let Some(why) = room {
                    return Err(why);
                }
                fetch(url, build, &self.dir.join("images"), stopping)?;
            }
            self.write(&format!("images/{}/release.json", build.hex()), &pin)?;
            self.write("image.json", &kept)?;
        }
        Ok(kept)
    }

    /// Up and answering, with these folders shared, and at which places; as it
    /// is when it already is. `tried`: with these MB in place of those it came up
    /// with last. When it does not start then, that is not the image's fault.
    pub fn raise(
        &self,
        folders: &BTreeSet<String>,
        tried: Option<u64>,
        leaving: bool,
        stopping: &dyn Fn() -> bool,
    ) -> Result<BTreeMap<String, String>, String> {
        self.make()?;
        // Nor is it the moment for a download: every app is away.
        let mut kept = self.image(leaving || tried.is_some(), stopping)?;
        loop {
            let why = match self.start(&kept, folders, tried, leaving, stopping) {
                Ok(at) => return Ok(at),
                Err(why) => why,
            };
            // A damaged disk is no fault of the image's, nor what is not brought yet.
            let its = why == self.damaged() || why.starts_with(STOPS);
            if stopping() || tried.is_some() || its || !kept.back() {
                return Err(why);
            }
            tracing::error!(error = %why, "containers: the new Linux did not come up; the one before it is started");
            self.write("image.json", &kept)?;
        }
    }

    fn start(
        &self,
        kept: &Images,
        folders: &BTreeSet<String>,
        tried: Option<u64>,
        leaving: bool,
        stopping: &dyn Fn() -> bool,
    ) -> Result<BTreeMap<String, String>, String> {
        let sha = kept.current.as_deref().ok_or("no Linux is here")?;
        let was: Option<Wanted> = std::fs::read(self.dir.join("machine.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let empty = BTreeMap::new();
        let folders = at_places(was.as_ref().map_or(&empty, |w| &w.folders), folders)?;
        let cpus = std::thread::available_parallelism().map_or(2, usize::from);
        // A Mac that does not say what it has: as it ran before.
        let size = tried.or_else(|| self.memory().map(|m| m.now));
        let size = size.or(was.as_ref().map(|w| w.memory_mb));
        let wanted = Wanted {
            label: label(mine()),
            app: mine().mac_app.into(),
            cpus: cpus.min(4),
            memory_mb: size.ok_or("this Mac did not say how much memory it has")?,
            image: self.dir.join("images").join(sha).display().to_string(),
            data_gb: size_gb(
                was.as_ref().map(|w| w.data_gb),
                super::space_at(&self.dir).map(|(_, size)| size),
            ),
            caching: "cached".into(),
            sync: "full".into(),
            folders: folders.clone(),
        };
        let same = |w: &Wanted| {
            Wanted {
                folders: folders.clone(),
                ..w.clone()
            } == wanted
        };
        if self.running() {
            // One that hangs is not asked before it is stopped.
            let other = !was.as_ref().is_some_and(same) || {
                let seen = self.seen(&self.helper("state", &[], QUICK)?);
                seen.running && seen.revision != REVISION
            };
            if other {
                let (free, _) = super::space_at(&self.dir).unwrap_or((u64::MAX, 0));
                match self.left().no_room_yet(ballast::for_apps(free)) {
                    Some(why) => return Err(why),
                    None => self.stop()?,
                }
            }
        }
        if was.as_ref() != Some(&wanted) {
            self.write("machine.json", &wanted)?;
        }
        self.comes(leaving, stopping)?;
        if !kept.works {
            // An image proves itself by its podman, not by answering.
            self.call::<Ready>(&Call::Ready, SETUP, stopping)?;
            self.works()?;
        }
        if self.brings(stopping)? {
            // What was copied is looked at once more, read from the disk.
            self.stop()?;
            self.comes(leaving, stopping)?;
            if self.brings(stopping)? {
                return Err(self.left().not_brought("it did not start again"));
            }
        }
        Ok(folders)
    }

    /// The machine started, and its Linux ready for podman.
    fn comes(&self, leaving: bool, stopping: &dyn Fn() -> bool) -> Result<(), String> {
        self.helper("start", &[], QUICK).map_err(|e| {
            if e.contains("signed in") {
                "Apps start once you sign in to this Mac.".into()
            } else {
                e
            }
        })?;
        let until = Instant::now() + UP;
        loop {
            match self.call::<Hello>(&Call::Hello, Duration::from_secs(5), stopping) {
                // An older one knows every call that removes the apps.
                Ok(h) if h.protocol == PROTOCOL || leaving => break,
                Ok(_) => return Err("this Linux is for another version of the agent".into()),
                Err(_) if stopping() => return Err("stopping".into()),
                Err(Off::Said(why)) if why == calls::DAMAGED => return Err(self.damaged()),
                Err(e) if Instant::now() > until => {
                    return Err(format!(
                        "The small Linux that runs your apps did not start, so no app runs. Nothing was deleted, and it is tried again by itself. If it stays so, restart this Mac. It said: {}",
                        String::from(e)
                    ))
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        self.call::<()>(&Call::Setup, SETUP, stopping)
            .map_err(String::from)
    }

    fn left(&self) -> Left {
        Left::new(&self.dir.join("own"))
    }

    /// What an older Linux left comes to the apps' disk, before the first app
    /// starts. True when this Linux has to start once more to look at it.
    fn brings(&self, stopping: &dyn Fn() -> bool) -> Result<bool, String> {
        let left = self.left();
        let disks = left.disks();
        if disks.is_empty() && self.dir.join(BESIDE).exists() {
            return Ok(false);
        }
        let (free, _) = super::space_at(&self.dir).unwrap_or((u64::MAX, 0));
        let room = ballast::for_apps(free);
        let said = self.call::<Brought>(&Call::Bring { disks, room }, BRINGS, stopping);
        let said = said.map_err(|e| match stopping() {
            true => "stopping".into(),
            false => left.not_brought(&String::from(e)),
        })?;
        self.write(BESIDE, &said.beside)?;
        left.said(&said)
    }

    /// The apps that have a second folder here.
    pub fn beside(&self) -> Vec<Beside> {
        let text = std::fs::read(self.dir.join(BESIDE)).ok();
        text.and_then(|t| serde_json::from_slice(&t).ok())
            .unwrap_or_default()
    }

    /// The app, which does not run, has its other folder from now on.
    pub fn other(&self, app: &str, stopping: &dyn Fn() -> bool) -> Result<(), String> {
        // Said anew, whatever comes of it.
        let _ = std::fs::remove_file(self.dir.join(BESIDE));
        self.call::<()>(&Call::Other(app.into()), SETUP, stopping)?;
        self.brings(stopping).map(drop)
    }

    /// What no app's record knows of is here: nothing takes it for gone.
    pub fn holds(&self) -> bool {
        self.left().any() || !self.beside().is_empty()
    }

    fn damaged(&self) -> String {
        calls::damaged(&self.dir.join("own/data.img"))
    }

    /// The current image came up whole: the ones nothing goes back to go.
    fn works(&self) -> Result<(), String> {
        let mut kept = self.images()?;
        if !kept.works {
            kept.works = true;
            self.write("image.json", &kept)?;
        }
        let used = [&kept.current, &kept.previous];
        for e in std::fs::read_dir(self.dir.join("images"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if !used.contains(&&Some(name)) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        if self.running() {
            self.helper("stop", &[], DOWN)?;
            std::fs::remove_file(self.dir.join("job.plist")).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Off, with its own program or without it, and not started again.
    pub fn end(&self) -> Result<(), String> {
        if self.stop().is_ok() && !self.dir.join("machine.json").exists() {
            return Ok(());
        }
        for c in here() {
            super::leaving::bootout_everywhere(&label(c))?;
        }
        match std::fs::remove_file(self.dir.join("job.plist")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }

    /// Stopped, and all of it gone but the disk with the data.
    pub fn keep_data(&self) -> Result<(), String> {
        self.stop()?;
        let e = |e: std::io::Error| format!("the Linux was not all removed: {e}");
        for f in std::fs::read_dir(self.dir.join("own"))
            .map_err(e)?
            .flatten()
        {
            if f.file_name() != "data.img" && !Left::is(&f.file_name()) {
                std::fs::remove_file(f.path()).map_err(e)?;
            }
        }
        self.least()?;
        if self.brought() {
            std::fs::remove_file(self.dir.join("image.json")).map_err(e)?;
        }
        std::fs::remove_dir_all(self.dir.join("images")).map_err(e)
    }

    pub fn remove(&self) -> Result<(), String> {
        if self.dir.join("machine.json").exists() {
            self.helper("remove", &[], DOWN)?;
        }
        match std::fs::remove_dir_all(&self.dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", self.dir.display()))
            }
            _ => Ok(()),
        }
    }

    // ── a call ────────────────────────────────────────────────────────────

    pub fn call<T: DeserializeOwned>(
        &self,
        call: &Call,
        limit: Duration,
        stopping: &dyn Fn() -> bool,
    ) -> Result<T, Off> {
        let c = UnixStream::connect(self.dir.join("own/calls.sock")).map_err(|_| Off::NotThere)?;
        ask(c, call, limit, stopping)
    }
}

/// One call over `c`, given up at the limit or when `stopping` says so: the
/// Linux ends what it does for a caller that left.
fn ask<T: DeserializeOwned>(
    c: UnixStream,
    call: &Call,
    limit: Duration,
    stopping: &dyn Fn() -> bool,
) -> Result<T, Off> {
    let said = |e: String| Off::Said(e);
    let lost = || said("the small Linux that runs apps went away".into());
    let mut line = serde_json::to_vec(call).map_err(|e| said(e.to_string()))?;
    line.push(b'\n');
    (&c).write_all(&line).map_err(|_| lost())?;
    c.set_read_timeout(Some(Duration::from_millis(500)))
        .map_err(|e| said(e.to_string()))?;
    let until = Instant::now() + limit;
    let mut read = BufReader::new(c.take(LONGEST));
    let mut answer = Vec::new();
    loop {
        match read.read_until(b'\n', &mut answer) {
            Ok(_) if answer.last() == Some(&b'\n') => break,
            Ok(_) => return Err(lost()),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if stopping() {
                    return Err(said("stopped".into()));
                }
                if Instant::now() > until {
                    return Err(said("no answer in time".into()));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(lost()),
        }
    }
    serde_json::from_slice::<Result<T, String>>(&answer)
        .map_err(|e| said(format!("the small Linux answered: {e}")))?
        .map_err(said)
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
