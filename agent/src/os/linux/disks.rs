//! The disks of this Linux that an app's library can be on, and the folder
//! Daedalus makes there for one: `<disk>/daedalus/<app>/<folder>`. Two folders
//! deep: with the disk away its mount point is empty, so no program finds a
//! folder there to write into.

use std::collections::BTreeSet;
use std::ffi::CString;
use std::io::{Error, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::telemetry::statvfs;
use crate::os::Disk;
use crate::telemetry::parse::linux_sys::{mountinfo, volumes, Mount};

/// What can keep an owner and rights for each file, and is written down whole
/// when the power goes.
const KEEPS: [&str; 7] = ["ext2", "ext3", "ext4", "xfs", "btrfs", "zfs", "f2fs"];
/// Where the system itself is.
const SYSTEM: [&str; 10] = [
    "/boot", "/efi", "/nix", "/usr", "/var", "/etc", "/tmp", "/run", "/snap", "/root",
];

/// What is read of the disk mounted at a place.
#[derive(Clone, Debug)]
struct Seen {
    id: String,
    label: Option<String>,
    size: u64,
    free: u64,
    read_only: bool,
    /// Every account of this computer can go into it.
    open: bool,
}

fn within(path: &str, of: &str) -> bool {
    Path::new(path).starts_with(of)
}

/// What tells one disk from another: all of a ZFS pool is one.
fn whole(m: &Mount, id: &str) -> String {
    let pool = m.source.split('/').next().filter(|_| m.fs == "zfs");
    pool.unwrap_or(id).into()
}

/// The disks beside `own`, where apps are.
fn among(mounts: &[Mount], own: &str, see: impl Fn(&Mount) -> Option<Seen>) -> Vec<Disk> {
    let mut known = BTreeSet::from([own.to_string()]);
    let mut all = Vec::new();
    for m in volumes(mounts) {
        let at = m.mount_point.as_str();
        let system = SYSTEM.iter().any(|s| within(at, s)) && !within(at, "/run/media");
        if system || at == "/" {
            continue;
        }
        let Some(seen) = see(&m) else { continue };
        if !known.insert(whole(&m, &seen.id)) {
            continue;
        }
        let why = if !KEEPS.contains(&m.fs.as_str()) {
            Some(format!("It is formatted as {}, which cannot keep whose each file is. Format it as ext4, which deletes what is on it, and it can be used.", m.fs))
        } else if seen.read_only {
            Some("Nothing can be written on it: it is connected to be read only.".into())
        } else if at == "/home" {
            Some("People's own folders are on it, and Daedalus puts nothing between them.".into())
        } else if within(at, "/home") {
            Some("It is connected inside a person's own folder. Connect it under /mnt, and it can be used.".into())
        } else if !seen.open {
            Some("Only the person who is signed in can open it. Have it connected at each start, under /mnt, and it can be used.".into())
        } else {
            None
        };
        let last = at.rsplit('/').next().unwrap_or(at);
        all.push(Disk {
            id: seen.id,
            name: seen.label.unwrap_or_else(|| last.into()),
            at: at.into(),
            free: seen.free,
            size: seen.size,
            why,
        });
    }
    all.sort_by(|a, b| a.at.cmp(&b.at));
    all
}

/// As udev writes a label into a file's name: `\x20` is a space.
fn label(name: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), name);
    while let Some((before, after)) = rest.split_once("\\x") {
        out.extend(before.bytes());
        rest = after;
        match after.get(..2).map(|h| u8::from_str_radix(h, 16)) {
            Some(Ok(byte)) => {
                out.push(byte);
                rest = &after[2..];
            }
            _ => out.extend(b"\\x"),
        }
    }
    out.extend(rest.bytes());
    String::from_utf8_lossy(&out).into_owned()
}

fn label_of(source: &str) -> Option<String> {
    let device = std::fs::canonicalize(source).ok()?;
    let all = std::fs::read_dir("/dev/disk/by-label").ok()?.flatten();
    let mut its = all.filter(|e| std::fs::canonicalize(e.path()).is_ok_and(|to| to == device));
    its.next().map(|e| label(&e.file_name().to_string_lossy()))
}

fn read_only(at: &str) -> bool {
    let Ok(c) = CString::new(at) else { return true };
    // SAFETY: a zeroed struct the call fills, and a path that ends in a zero.
    unsafe {
        let mut v: libc::statvfs = std::mem::zeroed();
        libc::statvfs(c.as_ptr(), &mut v) != 0 || v.f_flag & libc::ST_RDONLY != 0
    }
}

/// Every folder on the way to `at`, and that one, lets anybody through.
fn open(at: &str) -> bool {
    let passes = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.mode() & 0o001 != 0);
    Path::new(at).ancestors().all(passes)
}

/// The mount `path` is in, whether or not the path is there. Of two on one
/// mount point the later covers the other.
pub fn mount_of<'a>(mounts: &'a [Mount], path: &str) -> Option<&'a Mount> {
    mounts
        .iter()
        .filter(|m| Path::new(path).starts_with(&m.mount_point))
        .max_by_key(|m| m.mount_point.len())
}

/// The ID of the file system on a device; what is mounted where it has none
/// (a ZFS dataset, a share), as nix/platform/assets/disk-is-here.sh reads it.
pub fn disk_id(source: &str) -> String {
    let named = std::fs::canonicalize(source).ok().and_then(|device| {
        std::fs::read_dir("/dev/disk/by-uuid")
            .ok()?
            .flatten()
            .find(|e| std::fs::canonicalize(e.path()).is_ok_and(|to| to == device))
            .map(|e| e.file_name().to_string_lossy().into_owned())
    });
    named.unwrap_or_else(|| source.into())
}

/// The disks beside the one `own` is on, where apps are.
pub fn beside(own: &str) -> Vec<Disk> {
    let Ok(mounts) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return Vec::new();
    };
    let mounts = mountinfo(&mounts);
    let own = mount_of(&mounts, own);
    let own = own.map_or(String::new(), |m| whole(m, &disk_id(&m.source)));
    among(&mounts, &own, |m| {
        let (size, _, free) = statvfs(&m.mount_point)?;
        Some(Seen {
            id: disk_id(&m.source),
            label: label_of(&m.source),
            size,
            free,
            read_only: read_only(&m.mount_point),
            open: open(&m.mount_point),
        })
    })
}

// ── the folder ────────────────────────────────────────────────────────────

fn name(part: &str) -> std::io::Result<CString> {
    CString::new(part).map_err(|_| ErrorKind::InvalidInput.into())
}

fn done(said: i32) -> std::io::Result<i32> {
    match said {
        -1 => Err(Error::last_os_error()),
        n => Ok(n),
    }
}

/// The folder `part` in the one that is open, and no link.
fn enter(over: &OwnedFd, part: &str) -> std::io::Result<OwnedFd> {
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let part = name(part)?;
    // SAFETY: a path that ends in a zero; the new descriptor is owned at once.
    unsafe {
        let fd = done(libc::openat(over.as_raw_fd(), part.as_ptr(), flags))?;
        Ok(OwnedFd::from_raw_fd(fd))
    }
}

/// Made if it was not there; true then.
fn make(over: &OwnedFd, part: &str, mode: libc::mode_t) -> std::io::Result<bool> {
    let part = name(part)?;
    // SAFETY: a path that ends in a zero, in a folder that is open.
    match done(unsafe { libc::mkdirat(over.as_raw_fd(), part.as_ptr(), mode) }) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// `folder` of `app` on the disk at `at`, empty and of this user and group. One
/// that holds anything is somebody's, and is refused. Stopped anywhere, it is
/// the same work again. No link is followed: who can write on that disk cannot
/// lead this to another place.
pub fn make_folder(at: &str, parts: [&str; 3], ids: (u32, u32)) -> Result<(), String> {
    let whole = |n: usize| format!("{at}/{}", parts[..n].join("/"));
    let no = |n: usize, e: Error| match e.raw_os_error() {
        Some(libc::ENOTDIR | libc::ELOOP) => format!("{} is there, and is no folder", whole(n)),
        _ => format!("{} was not made: {e}", whole(n)),
    };
    let top = std::fs::File::open(at).map_err(|e| no(0, e))?;
    let mut over = OwnedFd::from(top);
    // SAFETY: it only answers.
    let me = unsafe { libc::geteuid() };
    for n in [1, 2] {
        make(&over, parts[n - 1], 0o755).map_err(|e| no(n, e))?;
        over = enter(&over, parts[n - 1]).map_err(|e| no(n, e))?;
        let of = std::fs::File::from(over.try_clone().map_err(|e| no(n, e))?);
        let of = of.metadata().map_err(|e| no(n, e))?;
        if of.uid() != me {
            return Err(format!(
                "{} is there already, and Daedalus did not make it",
                whole(n)
            ));
        }
    }
    let made = || -> std::io::Result<bool> {
        make(&over, parts[2], 0o700)?;
        let leaf = enter(&over, parts[2])?;
        let inside = format!("/proc/self/fd/{}", leaf.as_raw_fd());
        if std::fs::read_dir(inside)?.next().is_some() {
            return Ok(false);
        }
        // SAFETY: calls on a descriptor that is open.
        unsafe {
            done(libc::fchown(leaf.as_raw_fd(), ids.0, ids.1))?;
            done(libc::fchmod(leaf.as_raw_fd(), 0o750))?;
            // The power may go: the app is told of it next.
            done(libc::fsync(leaf.as_raw_fd()))?;
            done(libc::fsync(over.as_raw_fd()))?;
        }
        Ok(true)
    };
    match made().map_err(|e| no(3, e))? {
        true => Ok(()),
        false => Err(format!("there are files in {} already", whole(3))),
    }
}

/// What `make_folder` made and nobody put anything in, gone.
pub fn unmake_folder(at: &str, parts: [&str; 3]) {
    for n in [3, 2, 1] {
        let path = Path::new(at).join(parts[..n].join("/"));
        let Ok(c) = CString::new(path.as_os_str().as_bytes()) else {
            return;
        };
        // SAFETY: a path that ends in a zero. It removes an empty folder alone.
        if unsafe { libc::rmdir(c.as_ptr()) } != 0 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disks_an_app_can_have_are_listed_and_the_others_say_why_not() {
        let text = "\
            21 1 8:2 / / rw - ext4 /dev/sda2 rw\n\
            22 21 8:1 / /boot rw - vfat /dev/sda1 rw\n\
            23 21 8:3 / /home rw - ext4 /dev/sda3 rw\n\
            24 21 8:4 / /var/lib/uru-apps rw - ext4 /dev/sda4 rw\n\
            30 21 8:17 / /mnt/films rw - ext4 /dev/sdb1 rw\n\
            31 21 8:17 /some /mnt/films-again rw - ext4 /dev/sdb1 rw\n\
            32 21 8:33 / /media/ana/CAMERA rw - exfat /dev/sdc1 rw\n\
            33 21 8:49 / /run/media/ana/Box rw - ext4 /dev/sdd1 rw\n\
            34 21 8:65 / /home/ana/disk rw - xfs /dev/sde1 rw\n\
            35 21 8:81 / /mnt/old ro - ext4 /dev/sdf1 ro\n\
            36 21 0:50 / /tank/books rw - zfs tank/books rw\n\
            38 21 0:51 / /tank/films rw - zfs tank/films rw\n\
            37 21 0:60 / /mnt/share rw - nfs4 other:/x rw\n";
        let all = among(&mountinfo(text), "sda4", |m| {
            Some(Seen {
                id: m.source.trim_start_matches("/dev/").into(),
                label: (m.source == "/dev/sdb1").then(|| "My films".into()),
                size: 100,
                free: 10,
                read_only: m.mount_point == "/mnt/old",
                open: !m.mount_point.contains("/media/"),
            })
        });
        let said: Vec<_> = all
            .iter()
            .map(|d| {
                let why = d
                    .why
                    .as_deref()
                    .map(|w| w.split(['.', ',']).next().unwrap());
                (d.name.as_str(), d.at.as_str(), why)
            })
            .collect();
        assert_eq!(
            said,
            [
                ("home", "/home", Some("People's own folders are on it")),
                (
                    "disk",
                    "/home/ana/disk",
                    Some("It is connected inside a person's own folder")
                ),
                (
                    "CAMERA",
                    "/media/ana/CAMERA",
                    Some("It is formatted as exfat")
                ),
                ("My films", "/mnt/films", None),
                (
                    "old",
                    "/mnt/old",
                    Some("Nothing can be written on it: it is connected to be read only")
                ),
                (
                    "Box",
                    "/run/media/ana/Box",
                    Some("Only the person who is signed in can open it")
                ),
                ("books", "/tank/books", None),
            ]
        );
        assert_eq!(label("My\\x20films\\x2f1"), "My films/1");
        assert_eq!(label("a\\xzz"), "a\\xzz");
    }

    #[test]
    fn a_path_is_on_the_mount_nearest_to_it() {
        let text = "\
            21 1 8:2 / / rw - ext4 /dev/sda2 rw\n\
            30 21 8:17 / /mnt/films rw - ext4 /dev/sdb1 rw\n\
            31 21 0:50 / /mnt/tank rw - zfs tank/books rw\n";
        let mounts = mountinfo(text);
        let of = |p: &str| mount_of(&mounts, p).unwrap().source.as_str();
        assert_eq!(of("/mnt/films/not/there"), "/dev/sdb1");
        assert_eq!(of("/mnt/films"), "/dev/sdb1");
        // Beside it, not in it; and gone, its folder is the system's disk.
        assert_eq!(of("/mnt/films2"), "/dev/sda2");
        assert_eq!(mount_of(&mounts[..1], "/mnt/films").unwrap().dev, "8:2");
        assert_eq!(disk_id(of("/mnt/tank/a")), "tank/books");
    }

    #[test]
    fn a_folder_is_made_once_and_never_over_what_is_there() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = std::env::temp_dir().join(crate::util::mint_id());
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.to_str().unwrap();
        let parts = ["daedalus", "photos", "library"];
        let leaf = dir.join("daedalus/photos/library");
        // SAFETY: they only answer.
        let ids = unsafe { (libc::geteuid(), libc::getegid()) };
        make_folder(at, parts, ids).unwrap();
        let mode = std::fs::metadata(&leaf).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
        // Done again, as after a cut, it is the same one.
        make_folder(at, parts, ids).unwrap();
        std::fs::write(leaf.join("one.jpg"), "x").unwrap();
        let why = make_folder(at, parts, ids).unwrap_err();
        assert!(why.contains("there are files in"), "{why}");
        // Nor is it taken back then.
        unmake_folder(at, parts);
        assert!(leaf.join("one.jpg").exists());
        std::fs::remove_file(leaf.join("one.jpg")).unwrap();
        unmake_folder(at, parts);
        assert!(!dir.join("daedalus").exists());
        // A link leads nowhere.
        for n in [1, 3] {
            let link = dir.join(parts[..n].join("/"));
            std::fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink("/tmp", &link).unwrap();
            let why = make_folder(at, parts, ids).unwrap_err();
            assert!(why.contains("is no folder"), "{why}");
            std::fs::remove_file(link).unwrap();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
