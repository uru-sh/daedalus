//! The way in from the internet: Cloudflare's own program `cloudflared`, on a
//! Mac and on a Linux with only the agent. It carries visits from an address
//! on the internet to the front (node/front/), and to nothing else.
//!
//! **What it is given**: a tunnel's ID and its key (`keep`), by whoever made
//! the tunnel. With that it is brought (bring.rs), started, watched and started
//! again (keep.rs); with `gone` all of it leaves. Both write files, and the
//! service's own thread does the rest, so they may be called from anywhere, and
//! from another process: one lock is around them and the taking away.
//!
//! **Where**, in `<data>/way-in/`:
//! - `key`: what opens the tunnel, readable by the account it runs under, and
//!   named to it as a file, never as a word on its command line;
//! - `wanted.json`: that it is wanted, which tunnel, and on which computer;
//! - `settings.json`: one rule, to the front's socket;
//! - `log`: what it says, which is how its state is known (heard.rs);
//! - `program.json`, `state.json`: which version is here, and how it does.
//! - `opened`: when an address was last opened from outside.
//!
//! **The trap**: whoever holds the Cloudflare account says where it leads, over
//! our settings, and without any: a private route in the account takes a visit to
//! any address and port this program can reach. No flag of it closes that, so with
//! no wall that person **can reach everything in the home**. The system makes the
//! wall, and nothing is started where it does not hold:
//! - Linux: Cloudflare, with many of the sites behind it, and nothing else
//!   (os/linux/way_in.rs);
//! - a Mac: by port alone. A device at home that listens on 7844, and the home's
//!   name server, stay open (os/way_in/ports.rs). Not tried on a real Mac yet, so
//!   `keep` refuses there (`os::TRIED`).
//!
//! **A copy opens nothing**: `wanted.json` names the computer it was written on. On
//! another one, or on this one's disk in another machine, key and all are taken
//! away as if the last address had gone.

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
use crate::os::way_in::{self as os, Files, Wall};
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
    /// It has a line to Cloudflare. If an address answers is not known by that.
    Connected,
    /// Connected, and an address was opened from outside since (`opened`).
    Answering,
    /// Connected, by other rules than ours: the account sent them.
    OtherRules,
    /// Connected, and the front did not take a visit.
    FrontSilent,
    /// This network lets nothing out on a port it needs.
    Blocked,
    /// Cloudflare wants something that this computer does not let out.
    NeedsUpdate,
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
    /// How much of the home this system closes to it. It is not started where
    /// that does not hold.
    pub wall: Wall,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Wanted {
    tunnel: String,
    /// The key's own name, so that a new one whose keeping was cut half way is seen
    /// as new when it is given again.
    turn: String,
    /// `os::computer` of the one it was given to.
    computer: String,
}

/// What a home's own word about its addresses came to on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreed {
    /// It was so already.
    Same,
    /// No address leads here any more, and one did: the key is gone.
    Closed,
    /// One leads here by a tunnel whose key is not here: to be given (`keep`).
    NeedsKey,
}

impl Files {
    fn wanted_path(&self) -> PathBuf {
        self.dir.join("wanted.json")
    }
    fn state(&self) -> PathBuf {
        self.dir.join("state.json")
    }
    fn opened_path(&self) -> PathBuf {
        self.dir.join("opened")
    }

    /// `f` with nobody else at these files: not this service, and not a person at
    /// a terminal. The lock is beside the folder, which goes and comes.
    fn locked<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let at = self.dir.with_extension("lock");
        // Who can read a file can hold its lock, so it is nobody else's to read.
        let open = || std::fs::OpenOptions::new().write(true).open(&at);
        let file = open()
            .or_else(|_| crate::os::create_private(&at))
            // Another made it in between.
            .or_else(|_| open())
            .and_then(|f| f.lock().map(|()| f))
            .map_err(|e| format!("{}: {e}", at.display()))?;
        let done = f();
        drop(file);
        done
    }

    fn wanted(&self) -> Option<Wanted> {
        serde_json::from_slice(&std::fs::read(self.wanted_path()).ok()?).ok()
    }

    fn keep(&self, computer: &str, tunnel: &str, key: &str) -> Result<(), String> {
        fits(tunnel, key)?;
        std::fs::create_dir_all(self.dir.parent().unwrap_or(&self.dir))
            .map_err(|e| format!("the tunnel's key was not kept: {e}"))?;
        self.locked(|| self.put(computer, tunnel, key))
    }

    fn put(&self, computer: &str, tunnel: &str, key: &str) -> Result<(), String> {
        let had = Zeroizing::new(std::fs::read_to_string(self.key()).unwrap_or_default());
        let wanted = Wanted {
            tunnel: tunnel.into(),
            turn: os::ids::named(key),
            computer: computer.into(),
        };
        if *had == key && self.wanted().as_ref() == Some(&wanted) {
            return Ok(());
        }
        let e = |e: std::io::Error| format!("the tunnel's key was not kept: {e}");
        std::fs::create_dir_all(&self.dir).map_err(e)?;
        // Before the key is in it.
        if let Err(why) = os::not_in_backups(&self.dir) {
            tracing::warn!(
                why,
                "the way in: its folder may be in this computer's backups"
            );
        }
        write_atomic(&self.key(), key.as_bytes(), Access::Private).map_err(e)?;
        let text = serde_json::to_vec(&wanted).unwrap_or_default();
        write_atomic(&self.wanted_path(), &text, Access::Private).map_err(e)
    }

    fn gone(&self, stop: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        match self.dir.exists() {
            true => self.locked(|| self.close(stop)),
            false => Ok(()),
        }
    }

    /// The key first, so that nothing starts again with it.
    fn close(&self, stop: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        self.forget()?;
        stop().map_err(|why| {
            format!(
                "The key is gone from this computer, but its line to Cloudflare may still \
                 stand: {why}. Daedalus goes on trying to stop it."
            )
        })
    }

    /// `start`, if `turn` is still what is wanted: under the same lock, so that
    /// nothing starts behind the back of `gone`.
    fn begin(
        &self,
        computer: Option<&str>,
        turn: &str,
        start: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        self.locked(|| match self.wanted_on(computer) {
            Some(w) if w.turn == turn => start(),
            _ => Err("no address leads here by that key any more".into()),
        })
    }

    fn forget(&self) -> Result<(), String> {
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

    fn opened(&self, well: bool, now: u64) -> Result<(), String> {
        if self.wanted().is_none() {
            return Ok(());
        }
        self.locked(|| {
            // Gone meanwhile, its folder is not made again.
            if self.wanted().is_none() {
                return Ok(());
            }
            let text = if well { now.to_string() } else { String::new() };
            write_atomic(&self.opened_path(), text.as_bytes(), Access::Private)
                .map_err(|e| format!("{}: {e}", self.opened_path().display()))
        })
    }

    fn agree(
        &self,
        computer: Option<&str>,
        leads: Option<&str>,
        stop: impl FnOnce() -> Result<(), String>,
    ) -> Result<Agreed, String> {
        // Most computers have no address, and then nothing is written.
        if !self.dir.exists() {
            return Ok(leads.map_or(Agreed::Same, |_| Agreed::NeedsKey));
        }
        self.locked(|| {
            // On a copy of the disk the key is of no use, whatever it is for.
            let had = self.wanted_on(computer).map(|w| w.tunnel);
            if leads.is_some() && had.as_deref() == leads {
                return Ok(Agreed::Same);
            }
            // With nothing wanted too: the last stop may have failed, and then the
            // program still runs.
            self.close(stop)?;
            Ok(match (leads, had) {
                (Some(_), _) => Agreed::NeedsKey,
                (None, Some(_)) => Agreed::Closed,
                (None, None) => Agreed::Same,
            })
        })
    }

    /// All of it taken away, unless an address was made meanwhile: that one is
    /// asked for under the same lock it is written under.
    fn clear(
        &self,
        computer: Option<&str>,
        leave: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        self.locked(|| {
            if self.wanted_on(computer).is_some() {
                return Ok(());
            }
            leave()?;
            match std::fs::remove_dir_all(&self.dir) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("{}: {e}", self.dir.display()))
                }
                _ => Ok(()),
            }
        })
    }

    /// What is wanted on this very computer. One that cannot say which it is
    /// takes nothing away, and `start` refuses.
    fn wanted_on(&self, computer: Option<&str>) -> Option<Wanted> {
        self.wanted()
            .filter(|w| computer.is_none_or(|c| w.computer == c))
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

/// Said where a person would make an address for an app on such a computer.
const UNTRIED: &str = "An app on a Mac cannot have an address on the internet yet: what keeps the \
                       tunnel away from your home was not tried on a real Mac. An app on a Linux \
                       computer can.";

fn may(tried: bool) -> Result<(), String> {
    match tried {
        true => Ok(()),
        false => Err(UNTRIED.into()),
    }
}

/// Whether an app on this computer can have an address on the internet, and why
/// not. For whoever offers one; `keep` asks it again.
pub fn can() -> Result<(), String> {
    os::can()?;
    may(os::TRIED)
}

/// This computer is to be reached by `tunnel` from now on. `key` is what
/// Cloudflare calls the tunnel's token; it is kept for the program alone.
pub fn keep(tunnel: &str, key: &str) -> Result<(), String> {
    can()?;
    keep_untried(tunnel, key)
}

/// `keep` where the wall was never seen to hold: for a person at the keyboard
/// who is there to see it. Nothing else calls this.
pub fn keep_untried(tunnel: &str, key: &str) -> Result<(), String> {
    os::can()?;
    Files::here().keep(&os::computer()?, tunnel, key)
}

/// The last address is gone: so is the key, at once, and all the rest with the
/// service's next look. It comes back once the program has ended, because
/// Cloudflare deletes no tunnel that is connected; an error says it has not. The
/// system waits for it some seconds and then kills it.
pub fn gone() -> Result<(), String> {
    Files::here().gone(os::stop)
}

/// The home's word, at each connection to it: the ID of the tunnel by which its
/// addresses lead to this computer, or that none does. So one that was off when
/// its last address was closed lets go of the key when it is back.
///
/// Only with a word that came. A home that did not say, or a row that could not
/// be read, is not "none": in the message that is a word of its own. This and
/// `gone` may take minutes, so never on the thread that reads the home's line
/// (AGENTS.md, "For who wires the way in").
pub fn agree(leads: Option<&str>) -> Result<Agreed, String> {
    Files::here().agree(os::computer().ok().as_deref(), leads, os::stop)
}

/// An address that leads here was opened from outside, and answered or not. It
/// counts for as long as this line to Cloudflare stands.
pub fn opened(well: bool) -> Result<(), String> {
    Files::here().opened(well, daedalus_core::time::unix().as_secs())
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
    /// Which computer this is, if it could say.
    computer: Option<String>,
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
        let computer = os::computer()
            .inspect_err(|why| tracing::warn!(why, "the way in: which computer is this?"))
            .ok();
        Self {
            program: bring::Program {
                at: os::program(&files),
                note: files.dir.join("program.json"),
                system,
                http: crate::http::https_downloads(),
            },
            files,
            computer,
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
        self.files
            .wanted_on(self.computer.as_deref())
            .map(|w| w.turn)
    }

    fn door(&self) -> Option<String> {
        os::mark(&self.files.door)
    }

    fn opened(&self) -> Option<u64> {
        let text = std::fs::read_to_string(self.files.opened_path());
        text.ok()?.parse().ok()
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
        if self.computer.is_none() {
            return Err("this computer does not say which one it is".into());
        }
        self.read = 0;
        let files = &self.files;
        files.begin(self.computer.as_deref(), &turn.wanted, || {
            write_atomic(&files.log(), b"", Access::Private).map_err(|e| e.to_string())?;
            os::start(files)
        })
    }

    fn lines(&mut self) -> Vec<String> {
        let (lines, read) = new_lines(&self.files.log(), self.read, LOG);
        self.read = read;
        lines
    }

    fn runs(&mut self) -> bool {
        os::runs()
    }

    fn too_much(&self) -> bool {
        os::too_much()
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
        self.files.clear(self.computer.as_deref(), os::leave)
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
    let mut keeper = Keeper::new(os::WALL);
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
        let calm = was
            .as_ref()
            .is_none_or(|r| [State::Connected, State::Answering].contains(&r.state));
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
