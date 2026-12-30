//! The program itself: from its maker, one version by its fingerprint, looked
//! at again before each start.
//!
//! The list has one address for a version (`from`), which is its maker's
//! folder. A file there has the program's own name, which is in the address too,
//! and then the system's, which is said here. For a Mac the file is packed, and
//! the fingerprint is the packed file's.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use daedalus_pins::{Build, List, Release};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::keep::NotBrought;
use crate::util::{write_atomic, Access};

pub const THING: &str = "way-in";
const LONGEST: Duration = Duration::from_secs(30 * 60);

/// What is here, in `program.json` beside the key. Only root writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Here {
    release: Release,
    /// Of the program as it lies on the disk.
    sha256: String,
}

/// What its maker calls a system, after the program's own name, and whether the
/// file is packed.
pub fn file_for(system: &str) -> Option<(&'static str, bool)> {
    Some(match system {
        "linux-x64" => ("-linux-amd64", false),
        "linux-arm64" => ("-linux-arm64", false),
        "mac-x64" => ("-darwin-amd64.tgz", true),
        "mac-arm64" => ("-darwin-arm64.tgz", true),
        _ => return None,
    })
}

/// The program's own name: `https://<host>/<maker>/<program>/releases/…`.
pub fn own_name(from: &str) -> Option<&str> {
    from.split('/').nth(4).filter(|name| !name.is_empty())
}

/// `r` into `to`: its size and SHA-256.
fn copy(
    r: &mut impl Read,
    mut to: impl Write,
    stopping: &dyn Fn() -> bool,
) -> std::io::Result<(u64, String)> {
    let (mut h, mut size, mut buf) = (Sha256::new(), 0, vec![0; 1 << 18]);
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

fn sha_of(file: &Path) -> Option<String> {
    let mut f = std::fs::File::open(file).ok()?;
    Some(copy(&mut f, std::io::sink(), &|| false).ok()?.1)
}

pub struct Program {
    /// Where it lies, in a folder of its own.
    pub at: PathBuf,
    /// `program.json`.
    pub note: PathBuf,
    pub system: &'static str,
    pub http: ureq::Agent,
}

impl Program {
    fn here(&self) -> Option<Here> {
        serde_json::from_slice(&std::fs::read(&self.note).ok()?).ok()
    }

    /// The one of `lists` that comes next. None: what is here stays.
    pub fn next(&self, lists: &[&List]) -> Option<Release> {
        let things = lists.iter().filter_map(|l| l.things.get(THING));
        let runs = self.here().map(|h| h.release);
        daedalus_pins::by_itself(things, runs.as_ref(), self.system, &[]).cloned()
    }

    /// The program, whole and the right one. Its version.
    pub fn bring(
        &self,
        lists: &[&List],
        stopping: &dyn Fn() -> bool,
    ) -> Result<String, NotBrought> {
        let here = self.here();
        let good = here
            .as_ref()
            .filter(|h| sha_of(&self.at).as_deref() == Some(h.sha256.as_str()));
        let version = |h: &Here| Ok(h.release.version.clone());
        let next =
            match (self.next(lists), good) {
                (None, Some(h)) => return version(h),
                (Some(r), _) => r,
                // Another file lies there, or none: the same version again.
                (None, None) => match here.as_ref() {
                    Some(h) => h.release.clone(),
                    None => return Err(NotBrought::Said(
                        "There is no program for the way in from the internet for this computer."
                            .into(),
                    )),
                },
            };
        match (self.fetch(&next, stopping), good) {
            (Ok(()), _) => Ok(next.version),
            // The one that is here is still a tested one.
            (Err(why), Some(h)) => {
                tracing::warn!(?why, "the way in: the later version did not come");
                version(h)
            }
            (Err(why), None) => Err(why),
        }
    }

    fn fetch(&self, r: &Release, stopping: &dyn Fn() -> bool) -> Result<(), NotBrought> {
        let said = |what: &str, e: &dyn std::fmt::Display| {
            NotBrought::Said(format!(
                "The program for the way in from the internet {what}: {e}"
            ))
        };
        let from = r.from.as_deref().unwrap_or_default();
        let (Some((system, packed)), Some(build), Some(name)) = (
            file_for(self.system),
            r.builds.get(self.system),
            own_name(from),
        ) else {
            return Err(said("was not found", &"the list has none for this system"));
        };
        let kept = |e: std::io::Error| said("was not kept", &e);
        let folder = self.at.parent().unwrap_or(Path::new("/"));
        let new = folder.join("new");
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).map_err(kept)?;
        let done = (|| {
            let file = new.join("download");
            self.download(&format!("{from}{name}{system}"), build, &file, stopping)
                .map_err(|e| match e {
                    NotBrought::Said(e) => said("was not downloaded", &e),
                    wrong => wrong,
                })?;
            let program = match packed {
                false => file,
                true => {
                    daedalus_tools::unpack::unpack(
                        &file,
                        daedalus_tools::file::Packed::TarGz,
                        "",
                        &new,
                    )
                    .map_err(|e| said("was not unpacked", &e))?;
                    new.join(name)
                }
            };
            let sha256 = sha_of(&program).ok_or(NotBrought::Wrong)?;
            crate::os::mark_executable(&program).map_err(kept)?;
            let here = Here {
                release: r.clone(),
                sha256,
            };
            std::fs::rename(&program, &self.at).map_err(kept)?;
            // Last: cut before it, the file there is another one, and comes again.
            let text = serde_json::to_vec(&here).unwrap_or_default();
            write_atomic(&self.note, &text, Access::Private).map_err(kept)
        })();
        let _ = std::fs::remove_dir_all(&new);
        done
    }

    fn download(
        &self,
        url: &str,
        build: &Build,
        to: &Path,
        stopping: &dyn Fn() -> bool,
    ) -> Result<(), NotBrought> {
        let said = |e: &dyn std::fmt::Display| NotBrought::Said(e.to_string());
        tracing::info!(url, size = build.size, "the way in: downloading");
        let got = self.http.get(url).call().map_err(|e| said(&e))?;
        let until = Instant::now() + LONGEST;
        let given_up = || stopping() || Instant::now() > until;
        let out = std::fs::File::create(to).map_err(|e| said(&e))?;
        // One byte more than it should have, to see that it has more.
        let mut body = got.into_reader().take(build.size + 1);
        let (size, sha) = copy(&mut body, &out, &given_up).map_err(|e| said(&e))?;
        out.sync_all().map_err(|e| said(&e))?;
        // A line that was cut is no other program.
        if size < build.size {
            return Err(said(&"it did not come whole"));
        }
        if size != build.size || sha != build.hex() {
            return Err(NotBrought::Wrong);
        }
        Ok(())
    }
}
