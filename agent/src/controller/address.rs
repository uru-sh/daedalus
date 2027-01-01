//! The addresses on the internet that apps of this home have (Daedalus 1.0 card
//! 10.8, `tunnel.md`): which app has which name, by which computer's tunnel, and
//! what is under way.
//!
//! **Three places hold an address, and all three have to agree to open it**: the
//! app's plan names it, the front of its computer holds the key and the switch
//! (node/front/public.rs), Cloudflare leads the name to that computer's tunnel.
//! This is the home's part: what it wants, written down before each of them
//! hears it, and the order in which they do (make.rs). Anything that was cut off
//! is a row here, and a look at each computer puts right what differs (watch.rs).
//!
//! **Closed unless the home says open.** A front that is open without a row is
//! closed by the next look, and so is an app that left its computer. A row is
//! written as open before the front hears so, never after.
//!
//! **What is kept**, in a private file: for each computer the random word that
//! marks what is ours at Cloudflare and the ID of its tunnel; for each app its
//! name. No key: the tunnel's and the app's are on the app's computer, and the
//! sign-in with Cloudflare is in memory for one change (sign.rs).
//!
//! **A copy of a home opens nothing.** The file says which computer it was written
//! on. Anywhere else every address is closed at the first look, and before the
//! first change at Cloudflare a person is asked whether the first home still
//! lives: both have the same words, so each would take the other's names away.
//! What cannot be told is a copy put back on the very computer it is from.
//!
//! **What cannot be read is not acted on**: nothing is opened, and nothing that a
//! computer keeps is taken away, because only a new sign-in brings it back.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use daedalus_plan::document::Who;
use daedalus_plan::rows;
use serde::{Deserialize, Serialize};

use crate::address::{Ask, Said};
use crate::controller::cloudflare::plan::{Want, Whose};
use crate::controller::cloudflare::sign_in::Client;
use crate::core::config::CloudflareClient;
use crate::util::{write_atomic, Access, LockExt, Shutdown};

mod make;
mod sign;
mod watch;

pub use make::{answers_outside, sentence, Job, Show, Step};
pub use sign::{Allowed, SignedIn};
pub use watch::Seen;

pub const FILE: &str = "addresses.json";
const VERSION: u32 = 1;

/// What this asks of the home around it.
pub trait Reach: Send + Sync {
    /// Every computer of the home, by ID.
    fn computers(&self) -> Vec<String>;
    /// What it is called. None: it is not one of the home's any more.
    fn name(&self, computer: &str) -> Option<String>;
    fn ask(&self, computer: &str, ask: &Ask) -> Result<Said, NoAnswer>;
    /// The computer an app is wanted on. An error: that cannot be read now.
    fn lives(&self, app: &str) -> Result<Option<String>, String>;
    /// The app's plan is said to its computer again, with the name that `of`
    /// says for it now.
    fn put(&self, app: &str) -> Result<(), String>;
    /// Why the app does not come to run there, if that is known.
    fn stuck(&self, app: &str) -> Option<String>;
    /// Opens `https://name/` from here as a stranger does, without a key: whether
    /// our closed door answers.
    fn outside(&self, name: &str) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub enum NoAnswer {
    /// It is not on its line now.
    Away,
    /// Its Daedalus does not know these questions.
    Old,
}

impl NoAnswer {
    pub fn says(&self, computer: &str) -> String {
        match self {
            Self::Away => format!("{computer} cannot be reached now. Turn it on, then try again."),
            Self::Old => format!("Update Daedalus on {computer} first."),
        }
    }
}

/// A Cloudflare account, as the person knows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Is {
    /// The front is closed: a run is under way, or it was cut off.
    Making,
    Open,
}

/// The address of one app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub computer: String,
    /// The whole name.
    pub name: String,
    pub domain: String,
    pub is: Is,
}

/// A name that is closed here and that Cloudflare still has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Left {
    pub app: String,
    pub domain: String,
}

/// How a computer is reached from the internet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Way {
    /// Its word at Cloudflare, from before its tunnel is made until nothing of
    /// ours is left there.
    whose: Option<Whose>,
    pub tunnel: Option<String>,
    pub account: Account,
    /// What it was called then: a person reads it in the tunnel's name.
    name: String,
    #[serde(default)]
    pub left: BTreeMap<String, Left>,
    /// This came back from a copy, and nobody said yet whether the first home
    /// still lives.
    #[serde(default)]
    pub copied: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Kept {
    version: u32,
    /// The computer this was written on (os::way_in::computer).
    at: Option<String>,
    computers: BTreeMap<String, Way>,
    apps: BTreeMap<String, Row>,
}

impl Kept {
    fn on(&self, computer: &str) -> impl Iterator<Item = (&String, &Row)> {
        let computer = computer.to_owned();
        let all = self.apps.iter();
        all.filter(move |(_, r)| r.computer == computer)
    }

    /// Takes a row away. Its name is left at Cloudflare until a sign-in.
    fn shut(&mut self, app: &str) {
        let Some(row) = self.apps.remove(app) else {
            return;
        };
        if let Some(way) = self.computers.get_mut(&row.computer) {
            let left = Left {
                app: app.into(),
                domain: row.domain,
            };
            way.left.insert(row.name, left);
        }
    }

    /// On another computer than it was written on, all of it is closed.
    fn moved_to(&mut self, here: Option<String>) -> bool {
        if here.is_some() && self.at == here {
            return false;
        }
        for app in self.apps.keys().cloned().collect::<Vec<_>>() {
            self.shut(&app);
        }
        for way in self.computers.values_mut() {
            way.copied = true;
        }
        self.at = here;
        true
    }

    fn want(&self, computer: &str, whose: Whose) -> Option<Want> {
        let way = self.computers.get(computer)?;
        let its = || self.on(computer).map(|(_, r)| r);
        let left = way.left.values().map(|l| l.domain.clone());
        Some(Want {
            account: way.account.id.clone(),
            computer: way.name.clone(),
            whose: way.whose.clone().unwrap_or(whose),
            tunnel: way.tunnel.clone(),
            names: its().map(|r| r.name.clone()).collect(),
            domains: its().map(|r| r.domain.clone()).chain(left).collect(),
        })
    }
}

/// The name an app's plan is made with.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub name: String,
    pub domain: String,
}

impl Opened {
    /// Where it leads: to the app, by its own computer.
    pub fn leads(&self, app: &str, computer: &str) -> rows::Address {
        rows::Address {
            app: app.into(),
            door: computer.into(),
        }
    }

    /// Who can open an app with this address, or with none.
    pub fn who(address: Option<&Self>) -> Who {
        match address {
            Some(_) => Who::Keyed,
            None => Who::Devices,
        }
    }
}

/// What is kept: the apps with an address, and how each computer is reached.
pub type Everything = (BTreeMap<String, Row>, BTreeMap<String, Way>);

pub struct Addresses {
    file: PathBuf,
    kept: Mutex<Result<Kept, String>>,
    pub sign: sign::Sign,
    /// Daedalus, as Cloudflare knows it. Without it nothing can be opened.
    pub client: OnceLock<CloudflareClient>,
    job: Mutex<Option<Job>>,
    /// The computers that are spoken to now: one change at a time for each.
    turns: Mutex<BTreeSet<String>>,
    seen: Mutex<BTreeMap<String, Seen>>,
    /// This home stops: nothing waits any longer.
    stop: OnceLock<Shutdown>,
}

/// One computer's turn, until it is dropped.
struct Turn<'a>(&'a Addresses, String);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.turns.lock_ok().remove(&self.1);
    }
}

fn read(file: &Path) -> Result<Option<Kept>, String> {
    let no = |e: String| {
        format!("Which apps have an address on the internet cannot be read, so nothing is changed: {e}.")
    };
    let kept: Kept = match std::fs::read(file) {
        Ok(text) => serde_json::from_slice(&text).map_err(|e| no(e.to_string()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(no(e.to_string())),
    };
    match kept.version {
        VERSION => Ok(Some(kept)),
        v => Err(no(format!("it is of version {v}"))),
    }
}

impl Addresses {
    /// `here`: this computer and no copy of its disk.
    pub fn open(dir: &Path, here: Result<String, String>) -> Arc<Self> {
        let file = dir.join(FILE);
        let here = here
            .map_err(|e| tracing::warn!(error = e, "addresses: which computer this is"))
            .ok();
        let kept = read(&file).map(|kept| {
            kept.unwrap_or_else(|| Kept {
                version: VERSION,
                at: here.clone(),
                computers: BTreeMap::new(),
                apps: BTreeMap::new(),
            })
        });
        let this = Self {
            kept: Mutex::new(kept),
            sign: sign::Sign::new(dir),
            client: OnceLock::new(),
            job: Mutex::default(),
            turns: Mutex::default(),
            seen: Mutex::default(),
            stop: OnceLock::new(),
            file,
        };
        let moved = this.change(|kept| kept.moved_to(here));
        match moved {
            Ok(true) => {
                tracing::warn!("addresses: another computer than before, so all are closed")
            }
            Ok(false) => {}
            Err(e) => tracing::error!(error = e, "addresses"),
        }
        Arc::new(this)
    }

    /// Changed, on disk, and only then so. False: there was nothing to change.
    fn change(&self, how: impl FnOnce(&mut Kept) -> bool) -> Result<bool, String> {
        let mut held = self.kept.lock_ok();
        let mut kept = held.as_ref().map_err(Clone::clone)?.clone();
        if !how(&mut kept) {
            return Ok(false);
        }
        self.write(&mut held, kept)?;
        Ok(true)
    }

    fn write(&self, held: &mut MutexGuard<Result<Kept, String>>, kept: Kept) -> Result<(), String> {
        let text = serde_json::to_vec(&kept).map_err(|e| e.to_string())?;
        write_atomic(&self.file, &text, Access::Private)
            .map_err(|e| format!("This could not be written down: {e}."))?;
        **held = Ok(kept);
        Ok(())
    }

    fn kept(&self) -> Result<Kept, String> {
        self.kept.lock_ok().clone()
    }

    /// The name that the plan of `app` opens on `computer`: also of one that was
    /// closed, until Cloudflare has the name no more, so that its key stays.
    pub fn of(&self, app: &str, computer: &str) -> Option<Opened> {
        let held = self.kept.lock_ok();
        let kept = held.as_ref().ok()?;
        let row = kept.apps.get(app).filter(|r| r.computer == computer);
        let row = row.map(|r| (&r.name, &r.domain));
        let left = || {
            let mut left = kept.computers.get(computer)?.left.iter();
            let (name, l) = left.find(|(_, l)| l.app == app)?;
            Some((name, &l.domain))
        };
        let (name, domain) = row.or_else(left)?;
        Some(Opened {
            name: name.clone(),
            domain: domain.clone(),
        })
    }

    /// Everything that is kept, for the page.
    pub fn all(&self) -> Result<Everything, String> {
        self.kept().map(|k| (k.apps, k.computers))
    }

    /// What a computer is called; of one that left the home, what it was.
    pub fn called(&self, reach: &dyn Reach, computer: &str) -> String {
        let was = || Some(self.kept().ok()?.computers.get(computer)?.name.clone());
        let name = reach.name(computer).or_else(was);
        name.unwrap_or_else(|| "Its computer".into())
    }

    /// True: this home stops meanwhile.
    fn pauses(&self, long: Duration) -> bool {
        self.stop.get_or_init(Shutdown::new).wait(long)
    }

    /// Opens a sign-in with Cloudflare.
    pub fn sign_in(&self, client: &Client) -> Result<(), String> {
        self.sign.begin(client, |long| self.pauses(long))
    }

    fn turn(&self, computer: &str) -> Option<Turn<'_>> {
        let mine = self.turns.lock_ok().insert(computer.into());
        mine.then(|| Turn(self, computer.into()))
    }
}

#[cfg(test)]
mod tests;
