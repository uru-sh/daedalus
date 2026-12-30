//! The way in from the internet: Cloudflare's own program `cloudflared`, on a
//! Mac and on a Linux with only the agent. It carries visits from an address
//! on the internet to the front (node/front/), and to nothing else.
//!
//! **What it is given**: a tunnel's ID and its key (`keep`), by whoever made
//! the tunnel. With that it is brought (bring.rs), started, watched and started
//! again (keep.rs); with `gone` all of it leaves. Both write files, and the
//! service's own thread does the rest, so they may be called from anywhere.
//!
//! **Where**, in `<data>/way-in/`:
//! - `key`: what opens the tunnel, readable by the account it runs under, and
//!   named to it as a file, never as a word on its command line;
//! - `wanted.json`: that it is wanted, and which tunnel;
//! - `settings.json`: one rule, to the front's socket;
//! - `log`: what it says, which is how its state is known (heard.rs);
//! - `program.json`, `state.json`: which version is here, and how it does.
//!
//! **The trap**: whoever holds the Cloudflare account can send it newer
//! settings, and it obeys them before ours. So on Linux the system closes the
//! home to it (os/linux/way_in.rs), and it does not start where the
//! system cannot. A Mac has no such wall that Apple supports: `walled` says so.

mod bring;
mod heard;
mod keep;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use keep::{Keeper, Machine, NotBrought, Turn};

use crate::core::shared::Shared;
use crate::node::tested;
use crate::os::way_in::{self as os, Files};
use crate::util::{write_atomic, Access, Shutdown};

/// Between two looks: while something is under way, and while all is well.
const LOOK: Duration = Duration::from_secs(2);
const LOOK_CALM: Duration = Duration::from_secs(10);
/// The log starts again from nothing past this.
const LOG: u64 = 1 << 20;

/// How it does, for a person and for a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Starting,
    Answering,
    /// Nothing gets out on port 7844.
    Blocked,
    Stopped,
    /// What was downloaded has another fingerprint.
    WrongFile,
    NoWall,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub state: State,
    pub said: String,
    /// Of what runs.
    pub version: Option<String>,
    /// This system can keep it away from the home network, and does not start
    /// it otherwise.
    pub walled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Wanted {
    tunnel: String,
    /// Another with each key.
    turn: String,
}

impl Files {
    fn wanted_path(&self) -> PathBuf {
        self.dir.join("wanted.json")
    }
    fn state(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    fn wanted(&self) -> Option<Wanted> {
        serde_json::from_slice(&std::fs::read(self.wanted_path()).ok()?).ok()
    }

    fn keep(&self, tunnel: &str, key: &str) -> Result<(), String> {
        fits(tunnel, key)?;
        let had = Zeroizing::new(std::fs::read_to_string(self.key()).unwrap_or_default());
        if self.wanted().is_some_and(|w| w.tunnel == tunnel) && *had == key {
            return Ok(());
        }
        let e = |e: std::io::Error| format!("the tunnel's key was not kept: {e}");
        std::fs::create_dir_all(&self.dir).map_err(e)?;
        write_atomic(&self.key(), key.as_bytes(), Access::Private).map_err(e)?;
        let wanted = Wanted {
            tunnel: tunnel.into(),
            turn: crate::util::mint_id(),
        };
        let text = serde_json::to_vec(&wanted).unwrap_or_default();
        write_atomic(&self.wanted_path(), &text, Access::Private).map_err(e)
    }

    fn gone(&self) -> Result<(), String> {
        for file in [self.wanted_path(), self.key()] {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("{}: {e}", file.display()))
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Whether `key` is what Cloudflare gives for `tunnel`. What is wrong with it
/// is said without it.
fn fits(tunnel: &str, key: &str) -> Result<(), String> {
    // Borrowed from the text, which is wiped.
    #[derive(Deserialize)]
    struct Inside<'a> {
        a: &'a str,
        t: &'a str,
        s: &'a str,
    }
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    if !plain(tunnel) {
        return Err("that is not the ID of a tunnel".into());
    }
    let text = base64::engine::general_purpose::STANDARD.decode(key);
    let text = Zeroizing::new(text.unwrap_or_default());
    match serde_json::from_slice::<Inside>(&text) {
        Ok(i) if i.t == tunnel && !i.a.is_empty() && !i.s.is_empty() => Ok(()),
        Ok(_) => Err("that key is for another tunnel".into()),
        Err(_) => Err("that is not the key of a tunnel".into()),
    }
}

/// This computer is to be reached by `tunnel` from now on. `key` is what
/// Cloudflare calls the tunnel's token; it is kept for the program alone.
pub fn keep(tunnel: &str, key: &str) -> Result<(), String> {
    os::can()?;
    Files::here().keep(tunnel, key)
}

/// The last address is gone: so is the key, at once, and all the rest with the
/// service's next look.
pub fn gone() -> Result<(), String> {
    Files::here().gone()
}

/// How it does. None: no address on the internet leads to this computer.
pub fn report() -> std::io::Result<Option<Report>> {
    match std::fs::read(Files::here().state()) {
        Ok(text) => Ok(serde_json::from_slice(&text).ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

struct Here {
    files: Files,
    program: bring::Program,
    /// How much of the log was read.
    read: u64,
    /// The system may hold something of it. Asked once: on a Mac it is slow.
    perhaps: Cell<bool>,
    stop: Shutdown,
}

impl Here {
    fn new(system: &'static str, stop: Shutdown) -> Self {
        let files = Files::here();
        Self {
            program: bring::Program {
                at: os::program(&files),
                note: files.dir.join("program.json"),
                system,
                http: crate::http::https_downloads(),
            },
            files,
            read: 0,
            perhaps: Cell::new(true),
            stop,
        }
    }
}

impl Machine for Here {
    fn now(&self) -> u64 {
        daedalus_core::time::unix().as_secs()
    }

    fn wanted(&self) -> Option<String> {
        self.files.wanted().map(|w| w.turn)
    }

    fn door(&self) -> Option<String> {
        os::mark(&self.files.door)
    }

    fn networks(&self) -> Vec<String> {
        os::networks()
    }

    fn newer(&self) -> bool {
        let lists = [tested::list(), tested::built_in()];
        self.program.next(&[&lists[0], &lists[1]]).is_some()
    }

    fn bring(&mut self) -> Result<String, NotBrought> {
        os::can().map_err(NotBrought::Said)?;
        let lists = [tested::list(), tested::built_in()];
        let turn = self.wanted();
        self.program.bring(&[&lists[0], &lists[1]], &|| {
            self.stop.is_stopped() || self.wanted() != turn
        })
    }

    fn start(&mut self, turn: &Turn) -> Result<(), String> {
        self.read = 0;
        write_atomic(&self.files.log(), b"", Access::Private).map_err(|e| e.to_string())?;
        os::start(&self.files, &turn.networks)
    }

    fn lines(&mut self) -> Vec<String> {
        let (lines, read) = new_lines(&self.files.log(), self.read, LOG);
        self.read = read;
        lines
    }

    fn runs(&mut self) -> bool {
        os::runs()
    }

    fn stop(&mut self) -> Result<(), String> {
        os::stop()
    }

    fn there(&self) -> bool {
        let is = self.files.dir.exists() || (self.perhaps.get() && os::there());
        self.perhaps.set(is);
        is
    }

    fn clear(&mut self) -> Result<(), String> {
        os::leave()?;
        match std::fs::remove_dir_all(&self.files.dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", self.files.dir.display()))
            }
            _ => Ok(()),
        }
    }
}

/// The whole lines after `from`, and where to go on. A log past `most` is
/// emptied once it is read; whoever writes it writes at its end.
fn new_lines(log: &Path, from: u64, most: u64) -> (Vec<String>, u64) {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<(Vec<String>, u64)> {
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(log)?;
        let long = f.metadata()?.len();
        let from = if long < from { 0 } else { from };
        f.seek(SeekFrom::Start(from))?;
        let mut new = Vec::new();
        f.by_ref().take(4 * LOG).read_to_end(&mut new)?;
        let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1);
        let text = String::from_utf8_lossy(&new[..whole]);
        let lines = text.lines().map(String::from).collect();
        let at = from + whole as u64;
        if at > most && at == long {
            f.set_len(0)?;
            return Ok((lines, 0));
        }
        Ok((lines, at))
    };
    read().unwrap_or((vec![], from))
}

/// The service's own thread: it looks, does what that asks for, and writes
/// down how it is.
pub fn run_loop(_: Arc<Shared>, stop: Shutdown) {
    let Some(system) = daedalus_pins::here() else {
        return;
    };
    let mut m = Here::new(system, stop.clone());
    let mut keeper = Keeper::new(os::WALLED);
    let mut was = None;
    loop {
        let now = keeper.look(&mut m);
        if now != was {
            if let Some(r) = &now {
                tracing::info!(state = ?r.state, said = r.said, "way-in");
                let text = serde_json::to_vec(r).unwrap_or_default();
                if let Err(e) = write_atomic(&m.files.state(), &text, Access::Private) {
                    tracing::warn!(error = %e, "the way in: its state was not written");
                }
            }
            was = now;
        }
        let calm = was.as_ref().is_none_or(|r| r.state == State::Answering);
        if stop.wait(if calm { LOOK_CALM } else { LOOK }) {
            break;
        }
    }
    // The front goes with the service: nothing is left that leads nowhere.
    if was.is_some() {
        let _ = m.stop();
        let _ = std::fs::remove_file(m.files.state());
    }
}

#[cfg(test)]
mod tests;
