//! The room a Mac's apps have. What they keep is on a disk of their own, which is
//! one file of the Mac's, and that file takes only what was written to it.
//!
//! **It is as big as the Mac's whole disk** (`size_gb`), so it never has to grow
//! while apps run: that would be another start of their Linux, with every app
//! away for it. One made smaller by an older version grows once, at its next
//! start, and no file in it is touched: the file gets longer, and then the file
//! system in it (`x-systemd.growfs`, agent/macos/linux/image.sh). Cut anywhere, the
//! next start goes on. It never gets smaller; what apps delete, the Mac has back.
//!
//! **So something has to hold the apps back**, or they would see room the Mac has
//! not got. A disk that runs out under a running Linux fails its writes, and what
//! a database was writing is broken; a full disk is an error every program knows.
//! A file in the apps' disk takes what they may not have: it is given its room
//! (`fallocate`) and nothing is written, so it costs the Mac nothing. It follows
//! the Mac's free room, every second (os/macos/room.rs).

use super::BASE;
use crate::node::checks::{GB, LEAVE, MB};

/// The least an apps' disk has: as before this was so.
const LEAST_GB: u64 = 16;
/// Less than this is not followed: it must not be another at every look.
pub const STEP: u64 = 256 * MB;
/// Never held back: the file system writes down in it which room the file has,
/// and takes no file of every last byte (`vmtest-library`: "No space left").
const SPARE: u64 = 64 * MB;
/// In the folder of the apps' user, which goes when nothing is to run.
const HELD: &str = "held-back";

/// How big the apps' disk is, in GB: the Mac's own, and never less than it `was`.
pub fn size_gb(was: Option<u64>, mac: Option<u64>) -> u64 {
    let mac = mac.map_or(0, |bytes| bytes / GB);
    mac.max(was.unwrap_or(0)).max(LEAST_GB)
}

/// What apps may still write on a Mac with `free` bytes.
pub fn for_apps(free: u64) -> u64 {
    free.saturating_sub(LEAVE)
}

/// How much is held back from now on; None: as much as it is. `now` is held, and
/// `inside` is what the apps see as free.
fn hold(now: u64, inside: u64, mac: u64) -> Option<u64> {
    let want = (now + inside).saturating_sub(for_apps(mac).max(SPARE));
    (want.abs_diff(now) >= STEP).then_some(want)
}

/// Hold back what the Mac, with `mac` bytes free, has not got. `ask` runs a
/// program inside as the apps' user.
pub fn follow(
    mac: u64,
    mut ask: impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<(), String> {
    let home = format!("{BASE}/home");
    let file = format!("{home}/{HELD}");
    let said = ask(&[
        "find",
        &home,
        "-maxdepth",
        "1",
        "-name",
        HELD,
        "-printf",
        "%b",
    ])?;
    let said = said.trim();
    // Blocks of 512 bytes; nothing while there is no such file.
    let now = match said.is_empty() {
        true => 0,
        false => number(said)? * 512,
    };
    let inside = free(&ask(&["stat", "-f", "--format=%a %S", BASE])?)?;
    let Some(want) = hold(now, inside, mac) else {
        return Ok(());
    };
    let bytes = want.to_string();
    match want < now {
        true => ask(&["truncate", "-s", &bytes, &file])?,
        false => ask(&["fallocate", "-l", &bytes, &file])?,
    };
    Ok(())
}

/// What `stat -f --format='%a %S'` says is free.
pub fn free(said: &str) -> Result<u64, String> {
    let (blocks, size) = said.trim().split_once(' ').ok_or("no free room was said")?;
    Ok(number(blocks)? * number(size)?)
}

fn number(said: &str) -> Result<u64, String> {
    said.parse().map_err(|_| format!("{said} is no number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The apps' disk as `follow` meets it.
    struct Disk {
        size: u64,
        apps: u64,
        held: Option<u64>,
        did: Vec<String>,
    }

    impl Disk {
        fn inside(&self) -> u64 {
            self.size - self.apps - self.held.unwrap_or(0)
        }

        fn ask(&mut self, args: &[&str]) -> Result<String, String> {
            match args {
                ["find", "/var/lib/uru-apps/home", .., "%b"] => {
                    Ok(self.held.map_or(String::new(), |h| (h / 512).to_string()))
                }
                ["stat", "-f", _, BASE] => Ok(format!("{} 4096\n", self.inside() / 4096)),
                [how, _, bytes, "/var/lib/uru-apps/home/held-back"] => {
                    let to: u64 = bytes.parse().unwrap();
                    let now = self.held.unwrap_or(0);
                    assert_eq!(*how == "truncate", to < now, "{args:?}");
                    let most = now + self.inside() - 16 * MB;
                    assert!(to <= most, "the file system needs some itself");
                    self.held = Some(to);
                    self.did.push(how.to_string());
                    Ok(String::new())
                }
                _ => panic!("{args:?}"),
            }
        }
    }

    /// Macs of 8, 16 and 48 GB of memory, as they are sold, with their disk and
    /// what is free on it. (The disk, free, what the older version gave.)
    const MACS: [(&str, u64, u64, u64); 7] = [
        ("8 GB, 256 GB, nearly full", 228, 21, 16),
        ("8 GB, 256 GB", 228, 90, 45),
        ("16 GB, 256 GB, nearly full", 228, 24, 16),
        ("16 GB, 512 GB", 460, 200, 100),
        ("48 GB, 512 GB, half full", 460, 230, 115),
        ("48 GB, 1 TB", 926, 700, 350),
        ("48 GB, 8 TB", 7448, 7000, 512),
    ];

    #[test]
    fn the_apps_disk_is_as_big_as_the_macs_and_never_gets_smaller() {
        for (mac, disk, free, was) in MACS {
            let bytes = Some(disk * GB + GB / 2);
            assert_eq!(size_gb(None, bytes), disk, "{mac}");
            assert_eq!(size_gb(Some(was), bytes), disk, "{mac}: grows once");
            assert_eq!(size_gb(Some(disk), bytes), disk, "{mac}: and then stays");
            assert!(
                disk > free,
                "{mac}: no upload finds its end before the Mac's"
            );
        }
        // The disk was larger once, or is not read: what apps have stays whole.
        assert_eq!(size_gb(Some(926), Some(228 * GB)), 926);
        assert_eq!(size_gb(Some(45), None), 45);
        assert_eq!(size_gb(None, None), 16);
        assert_eq!(size_gb(None, Some(10 * GB)), 16);
    }

    #[test]
    fn apps_can_write_what_the_mac_has_and_leave_its_last_room() {
        for (mac, size, free, _) in MACS {
            let mut d = Disk {
                size: size * GB,
                apps: GB,
                held: None,
                did: vec![],
            };
            let mut left = free * GB;
            let turn = |d: &mut Disk, left: u64| follow(left, |a| d.ask(a)).unwrap();
            turn(&mut d, left);
            assert_eq!(d.inside(), (free - 5) * GB, "{mac}");
            // Apps write 10 GB: the Mac has as much less, and nothing is to do.
            (d.apps, left) = (d.apps + 10 * GB, left - 10 * GB);
            turn(&mut d, left);
            assert_eq!(d.did, ["fallocate"], "{mac}");
            assert_eq!(d.inside(), (free - 15) * GB, "{mac}");
            // The person fills the Mac: apps find a full disk before the Mac does.
            turn(&mut d, 4 * GB);
            assert_eq!(d.inside(), SPARE, "{mac}");
            // They make room, and apps have it.
            turn(&mut d, 20 * GB);
            assert_eq!(d.inside(), 15 * GB, "{mac}");
            assert_eq!(d.did, ["fallocate", "fallocate", "truncate"], "{mac}");
        }
    }

    #[test]
    fn a_small_change_is_not_followed_and_an_older_disk_holds_nothing_back() {
        assert_eq!(hold(100 * GB, 50 * GB, 55 * GB), None);
        assert_eq!(hold(100 * GB, 50 * GB, 55 * GB - STEP + 1), None);
        let more = Some(100 * GB + STEP);
        assert_eq!(hold(100 * GB, 50 * GB, 55 * GB - STEP), more);
        // All of a disk of 16 GB is less than the Mac has.
        assert_eq!(hold(0, 16 * GB, 200 * GB), None);
    }

    #[test]
    fn what_cannot_be_read_changes_nothing() {
        for said in ["", "12", "a b", "12 x"] {
            assert!(free(said).is_err(), "{said}");
        }
        let all = |a: &[&str]| match a[0] {
            "find" => Ok("what".into()),
            _ => panic!("{a:?}"),
        };
        assert!(follow(9 * GB, all).is_err());
    }
}
