//! The disk with all that apps keep, looked at before this Linux mounts it
//! (agent/macos/linux/image.sh, `apps-disk.service`). Nothing here mends it.
//!
//! It gets a file system once: when the Mac says it made the file just now, and
//! what can be seen of it is empty. A disk that merely looks empty may be one whose
//! first block is lost, with everything else still on it. That one is not written to:
//! it is not mounted, and the Mac says so.

use std::io::{ErrorKind, Read, Seek, SeekFrom};

use super::containers::tool;

const DISK: &str = "/dev/disk/by-id/virtio-data";
/// helper.swift gives it to the kernel with a disk it has just made.
const NEW: &str = "apps-disk=new";
/// An ext4 file system says so here.
const MARK: (usize, [u8; 2]) = (0x438, [0x53, 0xef]);
const MB: usize = 1 << 20;
/// How much of the start of a new one is looked at.
const START: usize = 64;

#[derive(Debug, PartialEq)]
enum Is {
    Ours,
    New,
}

pub fn ready() -> Result<(), String> {
    let line = std::fs::read_to_string("/proc/cmdline").map_err(|e| e.to_string())?;
    let new = line.split_ascii_whitespace().any(|w| w == NEW);
    let mut disk = std::fs::File::open(DISK).map_err(|e| format!("{DISK}: {e}"))?;
    match look(&mut disk, new)? {
        Is::Ours => Ok(()),
        Is::New => {
            // Zeros already: writing them again would take gigabytes of the Mac's.
            let how = "-q -t ext4 -m 0 -I 256 -b 4096 -E nodiscard,lazy_itable_init=1";
            let args: Vec<&str> = how.split(' ').chain([DISK]).collect();
            tool("mke2fs", &args).map(drop)
        }
    }
}

fn look(disk: &mut (impl Read + Seek), new: bool) -> Result<Is, String> {
    let e = |e: std::io::Error| format!("it cannot be read: {e}");
    let mut buf = vec![0; MB];
    for at in 0..START {
        match disk.read_exact(&mut buf) {
            // A file system says so in the first of these.
            Ok(()) if at == 0 && buf[MARK.0..][..2] == MARK.1 => return Ok(Is::Ours),
            Ok(()) if !new => return Err("it has no file system, and is not a new one".into()),
            Ok(()) => empty(&buf)?,
            Err(why) if why.kind() == ErrorKind::UnexpectedEof => {
                return Err("it is too small".into())
            }
            Err(why) => return Err(e(why)),
        }
    }
    disk.seek(SeekFrom::End(-(MB as i64))).map_err(e)?;
    disk.read_exact(&mut buf).map_err(e)?;
    empty(&buf)?;
    Ok(Is::New)
}

fn empty(buf: &[u8]) -> Result<(), String> {
    match buf.iter().all(|b| *b == 0) {
        true => Ok(()),
        false => Err("it is said to be new, and something is on it".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn disk() -> Vec<u8> {
        vec![0; (START + 2) * MB]
    }

    fn is(disk: &[u8], new: bool) -> Result<Is, String> {
        look(&mut Cursor::new(disk), new)
    }

    /// Whoever calls it new: one with a file system is never made again.
    #[test]
    fn a_disk_with_a_file_system_is_left_as_it_is() {
        let mut disk = disk();
        disk[MARK.0..][..2].copy_from_slice(&MARK.1);
        for new in [true, false] {
            assert_eq!(is(&disk, new), Ok(Is::Ours));
        }
    }

    #[test]
    fn only_a_new_and_empty_disk_gets_a_file_system() {
        assert_eq!(is(&disk(), true), Ok(Is::New));
        // Its first block lost: all zeros there, and the rest is what apps keep.
        assert!(is(&disk(), false).unwrap_err().contains("not a new one"));
        for at in [0, MARK.0, 5 * MB, START * MB - 1, (START + 2) * MB - 1] {
            let mut disk = disk();
            disk[at] = 1;
            for new in [true, false] {
                assert!(is(&disk, new).is_err(), "{at}");
            }
        }
        assert!(is(&[0; 4096], true).is_err());
    }

    /// What cannot be read is not taken for empty.
    #[test]
    fn a_disk_that_cannot_be_read_is_not_made_anew() {
        struct Bad(Cursor<Vec<u8>>, u64);
        impl Read for Bad {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                match self.0.position() >= self.1 {
                    true => Err(std::io::Error::from_raw_os_error(libc::EIO)),
                    false => self.0.read(buf),
                }
            }
        }
        impl Seek for Bad {
            fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
                self.0.seek(to)
            }
        }
        for from in [0, 7 * MB, (START + 1) * MB] {
            for new in [true, false] {
                let mut bad = Bad(Cursor::new(disk()), from as u64);
                assert!(look(&mut bad, new).is_err(), "{from}");
            }
        }
    }
}
