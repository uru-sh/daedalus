//! Brings what the apps of a Mac wrote to the disk of an older Linux
//! (../brought.rs) to the disk that lasts. No app runs while this does.
//!
//! - **The disk is a copy of the Mac's file**, made for this start: what repairs
//!   it here cannot harm the one that is kept.
//! - **Copied beside its place, compared whole, then renamed**: kind, mode,
//!   owners, times, links and every byte. Cut anywhere, it begins again, or goes
//!   on with the renames that were written down.
//! - **Compared once more after the Linux started again**, from the disk. Only
//!   then is the Mac told that its file may go.
//! - **What is on the lasting disk already stays and stays in use.** The other
//!   one is put in `beside/<app>/<disk>`, and nothing here deletes it.
//! - **Its owners had other numbers there**: the disk is mounted with them
//!   translated, which takes their access lists and capabilities with it.

use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use daedalus_plan::document::Kind;
use daedalus_plan::places::home;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::containers::{tool_within, USER};
use crate::os::brought::{Beside, Brought, Step, NO_ROOM};
use crate::os::exchange::exchange;
use crate::util::{write_atomic, Access};

const LONG: Duration = Duration::from_secs(30 * 60);
/// Where the older Linux kept the apps, on its own disk.
const THERE: &str = "var/lib/uru-apps";
/// Who a file belongs to when its owner has no number here.
const NOBODY: u32 = 65534;

/// The apps' account: its number, its group's, and the first of its range.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ids {
    uid: u32,
    gid: u32,
    range: u32,
    group_range: u32,
}

struct Places {
    /// The lasting disk.
    base: PathBuf,
    ids: Ids,
    /// What the Mac can still give, in bytes.
    room: u64,
}

/// What one thing is, all of it that has to be the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Is {
    kind: String,
    mode: u32,
    owner: (u32, u32),
    size: u64,
    time: (i64, i64),
    /// The bytes' SHA-256, where a link leads, or a device's number.
    what: String,
    /// The first name of the same file.
    same: Option<PathBuf>,
    more: BTreeMap<String, String>,
}

type All = BTreeMap<PathBuf, Is>;

/// What was compared, and where each app goes: written before the first rename.
#[derive(Serialize, Deserialize)]
struct Record {
    /// The start of the Linux that copied it.
    start: String,
    to: BTreeMap<String, PathBuf>,
    all: BTreeMap<String, All>,
    checked: bool,
}

fn at(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

fn tool(name: &str, args: &[&str]) -> Result<String, String> {
    tool_within(name, args, LONG)
}

/// What apps keep, each in a folder of its own.
fn shelf(base: &Path) -> PathBuf {
    home(&base.display().to_string(), "", Kind::State).into()
}

fn there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn names(dir: &Path) -> Result<Vec<String>, String> {
    let all = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        all => all.map_err(at(dir))?,
    };
    let mut names = Vec::new();
    for e in all {
        let name = e.map_err(at(dir))?.file_name().into_string();
        names.push(name.map_err(|n| format!("{}: {n:?} is no app", dir.display()))?);
    }
    names.sort();
    Ok(names)
}

/// Podman refuses a store made under another path, and the apps' folder had another
/// name before 0.5.4. There is nothing in one that is not made again: it goes.
pub fn store_of_another_name(home: &Path) -> Result<(), String> {
    let store = home.join(".local/share/containers");
    let file = store.join("storage/db.sql");
    let own = format!("{}/", home.display());
    let has = |text: &[u8], word: &str| text.windows(word.len()).any(|w| w == word.as_bytes());
    match std::fs::read(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(at(&file)(e)),
        Ok(text) if has(&text, &own) => Ok(()),
        Ok(_) => std::fs::remove_dir_all(&store).map_err(at(&store)),
    }
}

/// Every disk of `disks` brought to `base` as far as this start can, oldest first.
/// `room`: what the Mac can still give, in bytes.
pub fn bring(disks: &[String], room: u64, base: &str) -> Result<Brought, String> {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let [passwd, users, groups] = ["/etc/passwd", "/etc/subuid", "/etc/subgid"].map(read);
    let p = Places {
        base: base.into(),
        ids: ids(&passwd, &users, &groups, USER).ok_or("the apps' user is not there")?,
        room,
    };
    each(disks, &p)
}

fn each(disks: &[String], p: &Places) -> Result<Brought, String> {
    let mut said = Brought::default();
    let mut disks = disks.to_vec();
    disks.sort();
    for disk in disks {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        if disk.is_empty() || !disk.bytes().all(plain) {
            return Err(format!("{disk:?} is no disk"));
        }
        let step = one(&disk, p)?;
        said.disks.insert(disk, step);
    }
    said.beside = beside(&p.base)?;
    Ok(said)
}

fn one(disk: &str, p: &Places) -> Result<Step, String> {
    let file = p.base.join("brought").join(format!("{disk}.json"));
    if let Some(record) = read(&file)? {
        return again(disk, &file, record, p, &start()?);
    }
    let on = Mounted::new(disk, p)?;
    let Some(from) = &on.apps else {
        return Ok(Step::Nothing);
    };
    copy(disk, from, &file, p, &start()?)
}

/// This start of the Linux.
fn start() -> Result<String, String> {
    let file = Path::new("/proc/sys/kernel/random/boot_id");
    std::fs::read_to_string(file).map_err(at(file))
}

fn read(file: &Path) -> Result<Option<Record>, String> {
    match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(file)(e)),
        Ok(text) => (serde_json::from_slice(&text).map(Some))
            .map_err(|e| format!("{}: {e}", file.display())),
    }
}

fn write(file: &Path, record: &Record) -> Result<(), String> {
    let text = serde_json::to_vec(record).map_err(|e| e.to_string())?;
    write_atomic(file, &text, Access::Private).map_err(|e| format!("{}: {e}", file.display()))
}

fn synced() {
    // SAFETY: takes nothing and cannot fail.
    unsafe { libc::sync() };
}

fn copy(disk: &str, from: &Path, file: &Path, p: &Places, start: &str) -> Result<Step, String> {
    let apps = names(from)?;
    if apps.is_empty() {
        return Ok(Step::Nothing);
    }
    let new = p.base.join("brought").join(format!("{disk}.new"));
    if there(&new) {
        std::fs::remove_dir_all(&new).map_err(at(&new))?;
    }
    let mut all = BTreeMap::new();
    let mut needs = 0;
    for app in &apps {
        let its = look(&from.join(app))?;
        needs += weigh(&from.join(app))?.2;
        if its
            .values()
            .any(|i| [i.owner.0, i.owner.1].contains(&NOBODY))
        {
            return Err(format!(
                "something of {app} belongs to nobody this Linux knows"
            ));
        }
        all.insert(app.clone(), its);
    }
    let free = free(&p.base)?.min(p.room);
    if needs > free {
        return Err(format!("{NO_ROOM} {}", needs.div_ceil(1_000_000)));
    }
    std::fs::create_dir_all(&new).map_err(at(&new))?;
    for app in &apps {
        let (from, to) = (from.join(app), new.join(app));
        let (from, to) = (from.display().to_string(), to.display().to_string());
        let keep = "--preserve=mode,ownership,timestamps,links,xattr";
        let how = ["-R", "-P", keep, "--sparse=always", "-T", "--"];
        tool("cp", &[&how[..], &[&from, &to]].concat())?;
    }
    synced();
    let mut to = BTreeMap::new();
    for app in &apps {
        same(app, &all[app], &look(&new.join(app))?)?;
        let own = shelf(&p.base).join(app);
        let place = match there(&own) {
            false => own,
            true => p.base.join("beside").join(app).join(disk),
        };
        to.insert(app.clone(), place);
    }
    let record = Record {
        start: start.into(),
        to,
        all,
        checked: false,
    };
    write(file, &record)?;
    placed(&new, &record)?;
    Ok(Step::Copied)
}

/// Each app from `new` to where the record says, as far as that was not done.
fn placed(new: &Path, record: &Record) -> Result<(), String> {
    for (app, to) in &record.to {
        let from = new.join(app);
        if !there(&from) {
            continue;
        }
        if there(to) {
            return Err(format!("{} is there already", to.display()));
        }
        if let Some(over) = to.parent() {
            std::fs::create_dir_all(over).map_err(at(over))?;
        }
        std::fs::rename(&from, to).map_err(at(to))?;
    }
    match std::fs::remove_dir(new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(at(new)(e)),
        _ => {
            synced();
            Ok(())
        }
    }
}

/// A disk whose copy was compared before.
fn again(
    disk: &str,
    file: &Path,
    mut record: Record,
    p: &Places,
    start: &str,
) -> Result<Step, String> {
    if record.checked {
        return Ok(Step::Checked);
    }
    placed(&p.base.join("brought").join(format!("{disk}.new")), &record)?;
    if record.start == start {
        return Ok(Step::Copied);
    }
    for (app, to) in &record.to {
        same(app, &record.all[app], &look(to)?)?;
    }
    // From now on its app changes it: it is not compared any more.
    record.checked = true;
    record.all.clear();
    write(file, &record)?;
    Ok(Step::Checked)
}

fn free(dir: &Path) -> Result<u64, String> {
    let c = c_path(dir)?;
    // SAFETY: `c` ends in a zero, and `s` is plain bytes the call fills.
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then_some(s)
    };
    let s = s.ok_or_else(|| at(dir)(std::io::Error::last_os_error()))?;
    #[allow(clippy::unnecessary_cast)] // Not the same on every Linux.
    Ok(s.f_bavail as u64 * s.f_frsize as u64)
}

fn c_path(path: &Path) -> Result<std::ffi::CString, String> {
    std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())
}

/// The first thing that is not the same.
fn same(app: &str, was: &All, is: &All) -> Result<(), String> {
    let all = was.keys().chain(is.keys());
    match all.into_iter().find(|path| was.get(*path) != is.get(*path)) {
        None => Ok(()),
        Some(path) => Err(format!(
            "the copy of {app} is not the same at {:?}",
            path.display().to_string()
        )),
    }
}

/// All there is at `top`, each by its path in it. No link is followed.
fn look(top: &Path) -> Result<All, String> {
    let mut all = All::new();
    let mut first = BTreeMap::new();
    let mut next = vec![PathBuf::new()];
    while let Some(path) = next.pop() {
        let full = match path.as_os_str().is_empty() {
            true => top.to_path_buf(),
            false => top.join(&path),
        };
        let m = std::fs::symlink_metadata(&full).map_err(at(&full))?;
        let kind = m.file_type();
        let mut same = None;
        if !kind.is_dir() && m.nlink() > 1 {
            let of = first.entry((m.dev(), m.ino()));
            let of: &mut PathBuf = of.or_insert_with(|| path.clone());
            same = (*of != path).then(|| of.clone());
        }
        let (name, what) = if kind.is_dir() {
            let mut in_it: Vec<_> = Vec::new();
            for e in std::fs::read_dir(&full).map_err(at(&full))? {
                in_it.push(path.join(e.map_err(at(&full))?.file_name()));
            }
            // The last is taken first: in order, so that `same` is the same twice.
            in_it.sort_by(|a, b| b.cmp(a));
            next.extend(in_it);
            ("folder", String::new())
        } else if kind.is_symlink() {
            let to = std::fs::read_link(&full).map_err(at(&full))?;
            ("link", hex::encode(to.as_os_str().as_bytes()))
        } else if kind.is_file() {
            ("file", sum(&full)?)
        } else {
            let name = match (kind.is_socket(), kind.is_fifo()) {
                (true, _) => "socket",
                (_, true) => "pipe",
                _ => "device",
            };
            (name, m.rdev().to_string())
        };
        let is = Is {
            kind: name.into(),
            mode: m.mode(),
            owner: (m.uid(), m.gid()),
            // A folder's is its disk's own affair.
            size: if kind.is_dir() { 0 } else { m.len() },
            time: (m.mtime(), m.mtime_nsec()),
            what,
            same,
            more: more(&full)?,
        };
        all.insert(path, is);
    }
    Ok(all)
}

fn sum(file: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(file).map_err(at(file))?;
    let (mut h, mut buf) = (Sha256::new(), vec![0; 1 << 20]);
    loop {
        match f.read(&mut buf).map_err(at(file))? {
            0 => return Ok(hex::encode(h.finalize())),
            n => h.update(&buf[..n]),
        }
    }
}

/// Its extended attributes: access lists, capabilities, what an app put there.
fn more(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let c = c_path(path)?;
    let mut buf = vec![0_u8; 64 << 10];
    let size = |n: libc::ssize_t| {
        usize::try_from(n).map_err(|_| at(path)(std::io::Error::last_os_error()))
    };
    // SAFETY: both strings end in a zero, and each call writes no more than the
    // size it is given.
    let n = size(unsafe { libc::llistxattr(c.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) })?;
    let names: Vec<Vec<u8>> = (buf[..n].split(|b| *b == 0))
        .filter(|n| !n.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    let mut all = BTreeMap::new();
    for name in names {
        let key = std::ffi::CString::new(name.clone()).map_err(|e| e.to_string())?;
        // SAFETY: as above.
        let n = unsafe {
            libc::lgetxattr(c.as_ptr(), key.as_ptr(), buf.as_mut_ptr().cast(), buf.len())
        };
        let value = hex::encode(&buf[..size(n)?]);
        all.insert(String::from_utf8_lossy(&name).into_owned(), value);
    }
    Ok(all)
}

// ── the disk of the older Linux ───────────────────────────────────────────

/// Mounted for reading, its owners translated; not any more once dropped.
struct Mounted {
    at: Vec<String>,
    /// The apps on it; None when it has no folder of them.
    apps: Option<PathBuf>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        for at in self.at.iter().rev() {
            let _ = tool("umount", &[at]);
        }
    }
}

impl Mounted {
    fn new(disk: &str, p: &Places) -> Result<Self, String> {
        let device = format!("/dev/disk/by-id/virtio-{disk}");
        let (whole, apps) = (
            format!("/run/left/{disk}"),
            format!("/run/left/{disk}-apps"),
        );
        for dir in [&whole, &apps] {
            std::fs::create_dir_all(dir).map_err(at(Path::new(dir)))?;
        }
        // The Linux it is of may have been cut off. What was mended passes the second
        // time. A disk that does not is not read: with its folders gone it would look
        // like one without apps, and go.
        if let Err(why) = tool("e2fsck", &["-fp", &device]) {
            eprintln!("inside: {disk} was looked at: {why}");
            tool("e2fsck", &["-fp", &device])
                .map_err(|why| format!("the disk they are on is damaged: {why}"))?;
        }
        let mut on = Self {
            at: Vec::new(),
            apps: None,
        };
        tool(
            "mount",
            &[
                "-t",
                "ext4",
                "-o",
                "ro,nosuid,nodev,noexec",
                &device,
                &whole,
            ],
        )?;
        on.at.push(whole.clone());
        let from = shelf(&Path::new(&whole).join(THERE));
        if names(&from)?.is_empty() {
            return Ok(on);
        }
        let text = |name: &str| {
            let file = Path::new(&whole).join("etc").join(name);
            std::fs::read_to_string(&file).map_err(at(&file))
        };
        let was = ids(&text("passwd")?, &text("subuid")?, &text("subgid")?, USER)
            .ok_or("the apps had no account on it")?;
        let how = format!(
            "bind,ro,nosuid,nodev,noexec,X-mount.idmap={}",
            translated(was, p.ids)
        );
        tool("mount", &["-o", &how, &from.display().to_string(), &apps])?;
        on.at.push(apps.clone());
        // Its top is the account's own: what came of it says whether this was understood.
        let top = std::fs::metadata(&apps).map_err(at(Path::new(&apps)))?;
        if (top.uid(), top.gid()) != (p.ids.uid, p.ids.gid) {
            return Err("the owners of the files could not be translated".into());
        }
        on.apps = Some(apps.into());
        Ok(on)
    }
}

/// `user`'s, from the text of /etc/passwd, /etc/subuid and /etc/subgid.
fn ids(passwd: &str, subuid: &str, subgid: &str, user: &str) -> Option<Ids> {
    let of = |text: &str, n: usize| {
        let line = text.lines().find(|l| l.split(':').next() == Some(user))?;
        line.split(':').nth(n)?.trim().parse().ok()
    };
    Some(Ids {
        uid: of(passwd, 2)?,
        gid: of(passwd, 3)?,
        range: of(subuid, 1)?,
        group_range: of(subgid, 1)?,
    })
}

/// mount's words for it: root, the account, and the range its containers have.
fn translated(was: Ids, is: Ids) -> String {
    let of = |t: char, was: (u32, u32), is: (u32, u32)| {
        format!(
            "{t}:0:0:1 {t}:{}:{}:1 {t}:{}:{}:65536",
            was.0, is.0, was.1, is.1
        )
    };
    let users = of('u', (was.uid, was.range), (is.uid, is.range));
    let groups = of('g', (was.gid, was.group_range), (is.gid, is.group_range));
    format!("{users} {groups}")
}

// ── two of one app ────────────────────────────────────────────────────────

fn beside(base: &Path) -> Result<Vec<Beside>, String> {
    let top = base.join("beside");
    let mut all = Vec::new();
    for app in names(&top)? {
        for one in names(&top.join(&app))? {
            let (at, size, _) = weigh(&top.join(&app).join(one))?;
            let app = app.clone();
            all.push(Beside { app, at, size });
        }
    }
    all.sort_by_key(|b| (b.app.clone(), std::cmp::Reverse(b.at)));
    Ok(all)
}

/// When something in it was written last, its bytes, and what they take.
fn weigh(top: &Path) -> Result<(u64, u64, u64), String> {
    let (mut last, mut size, mut takes) = (0, 0, 0);
    let mut next = vec![top.to_path_buf()];
    while let Some(path) = next.pop() {
        let m = std::fs::symlink_metadata(&path).map_err(at(&path))?;
        last = last.max(u64::try_from(m.mtime()).unwrap_or(0));
        takes += m.blocks() * 512 + 1024;
        if m.is_dir() {
            for e in std::fs::read_dir(&path).map_err(at(&path))? {
                next.push(e.map_err(at(&path))?.path());
            }
        } else {
            size += m.len();
        }
    }
    Ok((last, size, takes))
}

/// The app has the other one from now on, and the one it had is beside it: the
/// one written last, where there are several. `app` does not run.
pub fn other(base: &Path, app: &str) -> Result<(), String> {
    let dir = base.join("beside").join(app);
    if app.is_empty() || app.contains('/') || app.starts_with('.') {
        return Err(format!("{app:?} is no app"));
    }
    let mut all = Vec::new();
    for name in names(&dir)? {
        let path = dir.join(name);
        all.push((weigh(&path)?.0, path));
    }
    let (_, other) = all
        .into_iter()
        .max()
        .ok_or("There is no other folder of it here.")?;
    let own = shelf(base).join(app);
    match there(&own) {
        true => exchange(&own, &other).map_err(at(&own))?,
        false => std::fs::rename(&other, &own).map_err(at(&own))?,
    }
    synced();
    Ok(())
}

#[cfg(test)]
#[path = "brought_tests.rs"]
mod tests;
