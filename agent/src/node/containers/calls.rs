//! What the agent on a Mac asks of the agent inside its small Linux: this
//! runner's `Machine` (runner.rs), one call to a connection, a line of JSON
//! each way. The answer is `Result<_, String>`, the reason in words.
//!
//! The image is pinned and is older than the agent that starts it, so a
//! change here needs a new image: raise `PROTOCOL`, make the image
//! (agent/macos/linux/README.md) and pin it. An agent never talks to a Linux of
//! another number.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 3;
/// The vsock ports the Linux answers on, to the Mac alone: helper.swift has
/// the same two.
pub const CALLS: u32 = 1024;
/// Takes an app's port as two bytes, the high one first, then is a connection
/// to it. `document::MODELS` is no app's: a container's name follows, after
/// its length, and the connection is the next one that this container makes
/// to that port of its own network. Until then it says `WAITS` each second,
/// then `COMES`; `NOT` is that the container does not run. An image from
/// before card 11.11 hangs up, so this alone raises no `PROTOCOL`.
pub const DOOR: u32 = 1026;
pub const WAITS: u8 = b'.';
pub const COMES: u8 = b'V';
pub const NOT: u8 = b'!';
/// In place of `Hello`: the disk with everything the apps have is not mounted,
/// because what is on it could not be repaired. Nothing is started on the empty
/// folder that is there instead.
pub const DAMAGED: &str = "the disk with all the apps have cannot be read";

/// The same for a person, and what they do. `file` is that disk, on the Mac, which
/// helper.swift keeps out of its backups.
pub fn damaged(file: &std::path::Path) -> String {
    format!(
        "The disk file with everything your apps keep is damaged, and could not be repaired. No app starts, and nothing was deleted. Restart this Mac first. If it still says this, keep the file: some of what is in it may still be read, and a copy you made yourself can be put back in its place. Time Machine has none. It is {}",
        file.display()
    )
}

/// The longest line either side reads.
pub const LONGEST: u64 = 32 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    /// `Hello`.
    Hello,
    /// The Mac's time. `{"off_ms": …}`, how far off it was.
    Time {
        ms: i64,
    },
    /// Stop every app, then the Linux.
    Stop,
    Setup,
    Ready,
    Podman {
        args: Vec<String>,
        env: Option<String>,
        limit: Duration,
    },
    HostId(u32),
    Look(String),
    Wrote(String),
    WriteFile {
        path: String,
        text: String,
    },
    KeepFiles(BTreeSet<String>),
    /// What the apps wrote, on the disk.
    Written,
    /// The folders of the Mac that are there and no others, by the place
    /// each is shared at: found at the path they have on the Mac.
    Folders(BTreeMap<String, String>),
    /// Podman's own store gone, as when apps are switched off.
    Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub version: String,
}

/// The image mounts the apps' disk where the agent in it keeps the apps. Anywhere else,
/// all they have is on the other disk, which is a fresh copy at each start.
#[cfg(test)]
#[test]
fn the_apps_disk_is_where_the_apps_are() {
    let image = include_str!("../../../macos/linux/image.sh");
    let user = super::BASE.strip_prefix("/var/lib/").unwrap();
    assert!(image.contains(&format!("\nuser={user}\n")));
    let line = image
        .lines()
        .find(|l| l.starts_with("/dev/disk/by-id/virtio-data /var/lib/$user ext4 "));
    let line = line.expect("the apps' disk");
    // Nothing formats it but the agent, and only when the Mac says it is new.
    assert!(line.contains("x-systemd.requires=apps-disk.service") && !line.contains("makefs"));
    let helper = include_str!("../../../macos/linux/helper.swift");
    assert!(helper.contains("\" apps-disk=new\""));
}

#[cfg(test)]
#[test]
fn a_damaged_disk_is_said_with_what_to_do() {
    let said = damaged(std::path::Path::new("/Users/ana/linux/own/data.img"));
    for part in [
        "No app starts",
        "nothing was deleted",
        "Restart this Mac first",
        "Time Machine has none",
    ] {
        assert!(said.contains(part), "{part}");
    }
    assert!(said.ends_with(" /Users/ana/linux/own/data.img"));
}
