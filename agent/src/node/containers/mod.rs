//! Apps in containers on a machine that has only the agent (Daedalus 1.0
//! wave 9.1): the plan NixOS builds from (plan/src/document.rs), carried out with
//! rootless podman. On Linux in the machine itself, on a Mac in a small Linux
//! the agent brings (`os::containers`, os/macos/containers.rs).
//!
//! **Off until someone at this machine turns it on**, on its own page or with
//! `daedalus-agent containers on`: `apps` in the machine's `allow`
//! (node/permit.rs), which the file `<data>/containers/on` follows, and no word of the Controller's reaches it. It
//! is said to one Controller: pairing with another, a log-out and a
//! revocation all remove it. Off stops and removes everything that was made;
//! the folders, what they hold and the secrets stay.
//!
//! **Where.** The apps run as `uru-apps`, a system user of their own
//! made when the switch goes on, so an app that got out of its container
//! would find nothing of a person's. All of it is in `/var/lib/uru-apps`:
//! `apps/<app>/<folder>/` for what an app keeps, `cache/<app>/<folder>/` for
//! what it makes again, `files/` for the plan's files, `home/` for podman's
//! own store. A plan never says where a folder is. One that is elsewhere, on
//! another disk or a person's own, root records here with `daedalus-agent
//! containers place APP FOLDER PATH` (`<data>/containers/places.json`), and
//! the disk's ID with it: without that disk the app waits and says so
//! (`ContainerApp::waiting`). What is there is never made, handed over or
//! removed. Containers
//! are named `daedalus-<app>.<run>` on a network of the app's own, and nothing
//! of theirs listens anywhere else: who may open an app, and the way to it, is
//! the front's (node/front/).
//!
//! **Secrets.** The plan has their names. A value is the lines `NAME=value`
//! in `<data>/containers/secrets/<app>/<secret>.env`, root's alone: whoever
//! brings an entered one here writes that file before the plan is checked
//! (`put_secret`); one the machine makes is made there once, and
//! `<secret>.made` beside it says when. The value goes first, on the disk
//! before its note, and before the app starts: a cut in between leaves a
//! value nobody noted, which is used and noted at the next look. The other
//! way round it would leave a note for a value no app ever had. A note whose
//! value is gone stops the app (`Containers::waits`): another value would not
//! open what the app has kept. The two are in one folder of the app's, so
//! they are copied, brought back and removed together.
//!
//! **What was meant is on disk first** (state.rs, runner.rs): an agent killed
//! at any point goes back to the last plan that ran, at its next start. The
//! same look brings everything up after a boot, and every `KEEP` after that.
//!
//! A plan comes from the home, an order of one app at a time
//! (node/orders.rs, `Ask::Carry`), or is given whole at the machine by root:
//! `daedalus-agent containers check|apply FILE` and `undo APP`, each one `ask`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use daedalus_plan::document::{Plan, Runner, Who};
use serde::{Deserialize, Serialize};

use crate::core::allow::Offer;
use crate::core::shared::Shared;
use crate::node::checks;
use crate::node::{asks, front};
use crate::os::containers as os;
use crate::util::{write_atomic, Access, LockExt, Shutdown};

#[cfg(unix)]
pub mod calls;
mod change;
mod copies;
mod files;
mod goes;
mod render;
mod runner;
mod state;
pub mod tested;

pub use files::*;
pub use render::PORTS;
pub use runner::{carries, Containers, Look, Machine, Ready};
pub use state::{ContainersLast, State};

/// The Daedalus folder, on the Linux that has the apps.
pub const BASE: &str = "/var/lib/uru-apps";
/// The plan's files.
pub const FILES: &str = "/var/lib/uru-apps/files";
/// Those that have a secret in them: memory, not a disk.
pub const PRIVATE: &str = "/run/daedalus-agent-containers/files";

const POLL: Duration = Duration::from_secs(1);
/// How often what should run is looked at, and what does not is started.
const KEEP: Duration = Duration::from_secs(60);
/// The same while something is not well.
const AGAIN: Duration = Duration::from_secs(5);
/// Between two tries of an update that waits for the internet.
const ONLINE: Duration = Duration::from_secs(5 * 60);

pub fn dir() -> PathBuf {
    crate::core::paths::data_dir().join("containers")
}

// ── the switch ────────────────────────────────────────────────────────────

fn is_on(dir: &Path) -> bool {
    dir.join("on").is_file()
}

/// Whether this machine was told, at this machine, to run apps.
pub fn switched_on() -> bool {
    is_on(&dir())
}

/// Whether an app has folders that were made for it here. One that cannot be
/// told has.
pub fn keeps(app: &str) -> bool {
    load(&dir()).is_ok_and(|s| s.folders.values().any(|made| made.app == app))
}

/// Turn it on or off; the loop does the rest.
pub fn switch(on: bool) -> std::io::Result<()> {
    set(&dir(), on)
}

fn set(dir: &Path, on: bool) -> std::io::Result<()> {
    let file = dir.join("on");
    if on {
        std::fs::create_dir_all(dir)?;
        return write_atomic(&file, b"", Access::Private);
    }
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// When it was last said, so that saying it again looks again.
pub fn said_on() -> Option<SystemTime> {
    let said = std::fs::metadata(dir().join("on")).and_then(|m| m.modified());
    said.ok()
}

/// It was said that what the apps kept goes too, once they are off.
fn remove_file() -> PathBuf {
    dir().join("remove")
}

/// Off, and nothing kept: written down first, so that it is finished whatever
/// happens to the agent.
pub fn remove() -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    write_atomic(&remove_file(), b"", Access::Private)?;
    switch(false)
}

/// The Controller it was said to is gone (pair.rs, enroll.rs).
pub fn forget() {
    crate::node::orders::forget(&dir());
    if let Err(e) = switch(false) {
        tracing::error!(error = %e, "containers: the switch was not turned off");
    }
}

/// A GET of `path` came back under 500, from where `os::connect` leads.
pub fn answers(at: &str, path: &str) -> bool {
    os::connect(at).is_ok_and(|app| crate::node::front::answers(app, path))
}

// ── the hub ───────────────────────────────────────────────────────────────

/// What may be asked of the runner. One at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Everything short of starting it.
    Check(Plan),
    Apply(Plan),
    /// What the home orders of this computer.
    Carry(Carry),
    /// One app as it ran before its last change, or with `copy` as it was when
    /// its copy was made: what was saved in it since then is lost.
    Undo {
        app: String,
        copy: bool,
    },
    /// One app on the newer version a server has proven.
    Update(String),
    /// A folder of an app is at this path, or in the Daedalus folder again.
    Place(PlaceAsk),
    /// An app leaves this computer.
    Remove(RemoveAsk),
}

/// A change of what runs here. What it does not name stays as it is, so an
/// app this computer has and the home knows nothing of is never stopped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carry {
    /// The apps that run from now on.
    pub put: Plan,
    /// Those that do not.
    pub going: BTreeSet<String>,
    /// Those whose folders and secrets go too.
    pub delete: BTreeSet<String>,
    /// Those that never were here: what a start that failed left of one of
    /// them is nothing anybody made, and goes.
    #[serde(default)]
    pub fresh: BTreeSet<String>,
    /// Those whose folder the home has no more: what they can make again and
    /// their images go, and what they kept stays. Not said when there is none:
    /// agent 0.51.0 could not read the order.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub gone: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceAsk {
    pub app: String,
    pub folder: String,
    pub at: Option<String>,
}

/// `data` is a person's second word: None only says what would go, false keeps
/// what the app kept, true takes that too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveAsk {
    pub app: String,
    pub data: Option<bool>,
}

/// Apps on this machine, as its page and `containers status` show them.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContainersReport {
    pub on: bool,
    /// The home may order apps here (node/orders.rs); an older agent says
    /// nothing of it.
    #[serde(default)]
    pub takes_orders: bool,
    /// Why it cannot run them now, and what fixes it.
    pub problem: Option<String>,
    /// What it does right now.
    pub doing: Option<String>,
    /// What to know of apps on this computer, a sentence each.
    #[serde(default)]
    pub notes: Vec<String>,
    pub apps: Vec<ContainerApp>,
    /// Apps that are gone, and whose data is still here.
    #[serde(default)]
    pub kept: Vec<String>,
    /// Apps that do not run and left what is not their data: a cache, or an
    /// image to go back to.
    #[serde(default)]
    pub leaves: Vec<String>,
    /// Apps the home put here that a person took off here, each with the last
    /// order this computer had then (node/orders.rs).
    #[serde(default)]
    pub left: BTreeMap<String, u64>,
    pub can_undo: bool,
    pub last: Option<ContainersLast>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerApp {
    pub id: String,
    pub name: String,
    /// The version it runs, as its maker calls it; null when its image does not say.
    #[serde(default)]
    pub version: Option<String>,
    /// A newer one that is tested.
    #[serde(default)]
    pub newer: Option<ContainerNewer>,
    /// What it kept before an update, while that is here.
    #[serde(default)]
    pub copy: Option<ContainerCopy>,
    /// What it waits for before it starts, in a person's words.
    pub waiting: Option<String>,
    /// What it runs without here, one sentence for each.
    #[serde(default)]
    pub without: Vec<String>,
    pub runs: Vec<ContainerRun>,
    pub addresses: Vec<ContainerAddress>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerNewer {
    pub version: String,
    /// It may change what the app keeps, so that the version before cannot
    /// read it any more: a copy is made first.
    pub changes_data: bool,
    /// The bytes of that copy, once it is known.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[serde(default)]
    pub copy: Option<u64>,
    /// Why it cannot come now, a sentence; none where one press brings it.
    #[serde(default)]
    pub waits: Option<String>,
    /// What its publisher says is new, made short; none where nobody read it,
    /// and for the same version built again.
    #[serde(default)]
    pub notes: Option<daedalus_pins::Notes>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerCopy {
    /// The version it is of, which comes back with it.
    pub version: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub bytes: u64,
    /// When it goes by itself (RFC 3339).
    pub until: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerRun {
    pub name: String,
    pub image: String,
    pub running: bool,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContainerAddress {
    pub name: String,
    pub answers: bool,
}

#[derive(Default)]
struct Hub {
    report: Option<ContainersReport>,
    ask: Option<(u32, Ask)>,
    asked: u32,
    /// The record of what runs here cannot be read: nothing is done.
    lost: bool,
}

#[derive(Default)]
pub struct ContainersHub(Mutex<Hub>);

impl ContainersHub {
    /// None where the agent runs no apps, and before the loop's first look.
    pub fn get(&self) -> Option<ContainersReport> {
        self.0.lock_ok().report.clone()
    }

    /// Take one thing to do; its answer is the report's `last` of that ID.
    pub fn ask(&self, ask: Ask) -> Result<u32, String> {
        let mut h = self.0.lock_ok();
        let Some(r) = h.report.as_ref().filter(|r| r.on) else {
            return Err(
                "running apps here is off: turn it on with sudo daedalus-agent containers on"
                    .into(),
            );
        };
        if let Some(why) = r.problem.clone().filter(|_| h.lost) {
            return Err(why);
        }
        if h.ask.is_some() || r.doing.is_some() {
            return Err("this computer is busy with what was asked before".into());
        }
        h.asked = h.asked.wrapping_add(1);
        let id = h.asked;
        h.ask = Some((id, ask));
        Ok(id)
    }

    /// Apps are on, and nothing is being done or waits to be.
    pub fn free(&self) -> bool {
        let h = self.0.lock_ok();
        h.ask.is_none() && h.report.as_ref().is_some_and(|r| r.on && r.doing.is_none())
    }

    fn take(&self) -> Option<(u32, Ask)> {
        self.0.lock_ok().ask.take()
    }

    /// It was switched on, now or again: whoever asked waits for the look.
    pub fn switched(&self) {
        self.doing(Some("Getting ready"));
    }

    fn doing(&self, what: Option<&str>) {
        if let Some(r) = self.0.lock_ok().report.as_mut() {
            r.doing = what.map(String::from);
        }
    }

    /// What it turns to, before anything is known of how it went.
    fn begin(&self, on: bool, doing: &str) {
        self.publish(ContainersReport {
            on,
            doing: Some(doing.into()),
            ..Default::default()
        });
    }

    fn publish(&self, report: ContainersReport) {
        self.0.lock_ok().report = Some(ContainersReport {
            takes_orders: true,
            left: crate::node::orders::left_here(),
            ..report
        });
    }
}

impl ContainersReport {
    fn well(&self) -> bool {
        let up = |a: &ContainerApp| {
            a.waiting.is_none()
                && a.runs.iter().all(|r| r.running)
                && a.addresses.iter().all(|x| x.answers)
        };
        self.problem.is_none() && self.apps.iter().all(up)
    }
}

/// Which disk is full, if one is: said in place of what podman makes of it.
/// With no app here there is nothing to go on.
fn full<M: Machine>(r: &mut Containers<M>) -> Option<String> {
    if r.idle() {
        return None;
    }
    let (here, apps, base) = (r.m.here(), r.m.room(), r.m.root());
    let picked = r.m.places().unwrap_or_default();
    let picked = picked.values().flat_map(|f| f.values());
    let others: Vec<_> = picked.map(|p| (p.at.clone(), r.m.free_at(&p.at))).collect();
    let system = r.m.free_at(&dir().display().to_string());
    checks::full(&here, system, (&base, apps), &others)
}

fn notes() -> Vec<String> {
    let mut all = os::notes();
    all.push(crate::node::tested::said());
    all
}

/// What the runner holds, and how it is.
fn report<M: Machine>(r: &mut Containers<M>, problem: Option<String>) -> ContainersReport {
    let list = r.tested.clone();
    let tested = tested::Tested(&list);
    let mut out = ContainersReport {
        on: true,
        problem,
        notes: notes(),
        can_undo: r.state.previous.is_some(),
        kept: r.kept(),
        leaves: r.leaves(),
        last: r.state.last.clone(),
        ..Default::default()
    };
    out.notes.extend(r.state.unread.clone());
    if let Some(why) = full(r) {
        out.problem = Some(why);
    }
    let probes = r.current_probes();
    let seen = match r.observe(&[], &probes, false) {
        Ok(seen) => seen,
        Err(e) => {
            out.problem.get_or_insert(e);
            return out;
        }
    };
    let apps = r.state.current.as_ref().map(|p| p.apps.clone());
    for (id, a) in &apps.unwrap_or_default() {
        out.apps.push(ContainerApp {
            id: id.clone(),
            name: a.name.clone(),
            version: tested.version(id, a),
            newer: r.newer(id, a),
            copy: r.copy_of(id).map(|c| ContainerCopy {
                version: r.version_of(c),
                bytes: c.bytes,
                until: copies::until(c),
            }),
            waiting: r.waiting.get(id).cloned(),
            without: a.goes_without(),
            runs: a
                .runs
                .iter()
                .map(|(run, x)| ContainerRun {
                    name: run.clone(),
                    image: x.image.clone(),
                    running: !seen.down.contains(&format!("{id}/{run}")),
                })
                .collect(),
            addresses: a
                .addresses
                .iter()
                .map(|(name, x)| {
                    let probe = format!("apps.{id}.addresses.{name}");
                    ContainerAddress {
                        name: name.clone(),
                        answers: !seen.silent.contains(&probe)
                            && !seen.down.contains(&format!("{id}/{}", x.run)),
                    }
                })
                .collect(),
        });
    }
    out
}

/// The apps with a way in, for the front. One that is not to be opened now has
/// the reason with it.
fn opens<M: Machine>(r: &Containers<M>, now: Option<&ContainersReport>) -> Vec<front::App> {
    let apps = r.state.current.iter().flat_map(|p| &p.apps);
    let app = |(id, a): (&String, &daedalus_plan::document::App)| {
        let route = a.route.as_ref()?;
        let x = a.addresses.get(&route.address)?;
        let not = match now {
            None => Some("It is being started.".into()),
            Some(now) => match now.apps.iter().find(|a| a.id == *id) {
                None => now.problem.clone(),
                Some(a) if a.waiting.is_some() => a.waiting.clone(),
                Some(a) => {
                    let up = a.runs.iter().any(|r| r.name == x.run && r.running);
                    (!up).then(|| "It stopped, and is being started again.".into())
                }
            },
        };
        Some(front::App {
            id: id.clone(),
            name: a.name.clone(),
            who: route.who,
            network: route.home_network,
            public: (route.who == Who::Keyed).then(|| route.name.clone()),
            at: r.at(id, &x.run, x.port)?,
            not,
        })
    };
    apps.filter_map(app).collect()
}

/// What runs here, to the front. An app that left the plan, or that the plan no
/// longer opens to a key under its name, has no address any more. Not said
/// while a plan is on its way: it may be taken back.
fn lead_to<M: Machine>(front: &front::Front, r: &Containers<M>, now: Option<&ContainersReport>) {
    named(front, r);
    front.here(opens(r, now));
}

fn named<M: Machine>(front: &front::Front, r: &Containers<M>) {
    if r.state.next.is_none() {
        let apps = r.state.current.iter().flat_map(|p| &p.apps);
        let keyed = apps.filter_map(|(id, a)| {
            let route = a.route.as_ref().filter(|r| r.who == Who::Keyed)?;
            Some((id.clone(), route.name.clone()))
        });
        front.named(&keyed.collect());
    }
}

/// The apps are switched off here. One that could not be stopped is not open
/// either, and its address stays for as long as it is in the plan.
fn shut<M: Machine>(
    front: &front::Front,
    r: &mut Containers<M>,
    leave: impl FnOnce(&mut Containers<M>) -> Result<(), String>,
) -> Result<(), String> {
    front.here(vec![]);
    let left = leave(r);
    named(front, r);
    left
}

/// What runs here, to the two that lead to it and from it.
fn show<M: Machine>(shared: &Shared, r: &Containers<M>, now: Option<&ContainersReport>) {
    lead_to(&shared.front, r, now);
    let apps = r.state.current.iter().flat_map(|p| &p.apps);
    let each = apps.filter_map(|(id, a)| Some((id, a, a.asks_models()?)));
    let asks = each.flat_map(|(id, a, (secret, runs))| {
        runs.into_iter().map(|run| asks::App {
            id: id.clone(),
            name: a.name.clone(),
            container: render::container(id, run),
            secret: secret.into(),
        })
    });
    asks::here(asks.collect());
}

// ── the loop ──────────────────────────────────────────────────────────────

pub fn run_loop(shared: Arc<Shared>, stop: Shutdown) {
    let hub = &shared.containers;
    let state = match load(&dir()) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!(error = %e, "containers");
            hub.publish(ContainersReport {
                on: switched_on(),
                problem: Some(e),
                ..Default::default()
            });
            hub.0.lock_ok().lost = true;
            return;
        }
    };
    hub.0.lock_ok().asked = state.last.as_ref().map_or(0, |l| l.id);
    let mut r = Containers::new(os::Podman::new(stop.clone()), state);
    let front = shared.clone();
    r.close = Some(Box::new(move |apps| {
        front
            .front
            .close(apps, "It is being updated. It opens again by itself.");
    }));
    // None: nothing is known yet, so either way something is to be done.
    let mut was_on = None;
    let mut due = Instant::now();
    let mut looked = due;
    let mut said = None;
    let mut tried = due;
    loop {
        r.tested = crate::node::tested::list();
        let since = said_on();
        let on = since.is_some();
        let mut problem = None;
        if on && r.m.restarted() {
            due = Instant::now();
        }
        // Not at every turn of one that keeps crashing.
        if on && looked.elapsed() >= AGAIN && r.ended() {
            due = Instant::now();
        }
        if was_on != Some(since) || Instant::now() >= due || remove_file().exists() {
            due = Instant::now() + KEEP;
            if on {
                if was_on != Some(since) {
                    hub.begin(on, "Getting ready");
                    show(&shared, &r, None);
                }
                problem = up(&mut r).err();
                was_on = Some(since);
                let now = report(&mut r, problem.clone());
                show(&shared, &r, Some(&now));
                if !now.well() {
                    due = Instant::now() + AGAIN;
                }
                hub.publish(now);
                looked = Instant::now();
            } else if was_on != Some(None) || remove_file().exists() {
                hub.begin(on, "Removing the apps");
                asks::here(vec![]);
                problem = shut(&shared.front, &mut r, leave).err();
                // Not all gone: tried again.
                if problem.is_none() {
                    was_on = Some(None);
                }
                hub.publish(ContainersReport {
                    on,
                    problem: problem.clone(),
                    ..Default::default()
                });
            }
            if problem != said {
                if let Some(e) = &problem {
                    tracing::warn!(error = %e, "containers");
                }
                said = problem;
            }
        }
        if on {
            let waited = || (tried.elapsed() >= ONLINE).then(|| waited(&r.state))?;
            if let Some((id, ask)) = hub.take().or_else(waited) {
                let settled = answer(&shared, &mut r, id, ask);
                tried = Instant::now();
                due = Instant::now() + if settled { KEEP } else { Duration::ZERO };
            }
        }
        if stop.wait(POLL) {
            return;
        }
    }
}

/// The update that found no internet, asked once more under its own number. The
/// home says its own orders again.
fn waited(state: &State) -> Option<(u32, Ask)> {
    let last = state.last.as_ref().filter(|l| l.waits)?;
    Some((last.id, Ask::Update(last.app.clone()?)))
}

/// The machine able, an interrupted plan taken back, the current one up.
fn up(r: &mut Containers<os::Podman>) -> Result<(), String> {
    if r.state.unread.is_some() {
        r.state = files::beside(&dir(), std::mem::take(&mut r.state), &Default::default());
    }
    let here = r.m.here();
    if r.idle() {
        let rests = r.m.resting()?;
        // Said while nothing runs yet, so before the first app is brought.
        if let Some(why) = checks::wrong(&checks::look(Offer::Apps, &here)) {
            return Err(why);
        }
        if rests {
            return Ok(());
        }
    } else if let Some(why) = checks::stops_what_runs(&here) {
        return Err(why);
    }
    able(r)?;
    r.keep()
}

fn able(r: &mut Containers<os::Podman>) -> Result<(), String> {
    r.m.setup()?;
    r.m.ready()?;
    if r.recover()? {
        tracing::warn!("containers: a plan was interrupted; what ran before runs again");
        let was = r.state.last.take();
        let said = match r.waiting.is_empty() {
            true => "It was interrupted. What ran before runs again.".into(),
            false => "It was interrupted. What ran before is not all back yet.".into(),
        };
        remember(
            r,
            ContainersLast {
                id: was.as_ref().map_or(0, |l| l.id),
                ok: false,
                said,
                app: was.and_then(|l| l.app),
                waits: false,
            },
        );
    }
    Ok(())
}

/// Everything that was made here gone, but folders and secrets, unless those
/// were said to go too.
fn leave(r: &mut Containers<os::Podman>) -> Result<(), String> {
    r.m.leave();
    if remove_file().exists() {
        r.m.remove()?;
        r.forget();
        forget_all(&dir()).map_err(|e| format!("not all was removed: {e}"))?;
        tracing::info!("containers: everything of the apps was removed");
        return Ok(());
    }
    r.off()?;
    r.m.rest()
}

/// The secrets, the places and the record; the word that they go, last.
fn forget_all(dir: &Path) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        match e.file_name().to_str() {
            Some("remove") => {}
            _ if e.file_type()?.is_dir() => std::fs::remove_dir_all(e.path())?,
            _ => std::fs::remove_file(e.path())?,
        }
    }
    std::fs::remove_dir_all(dir)
}

fn remember<M: Machine>(r: &mut Containers<M>, last: ContainersLast) {
    r.state.last = Some(last);
    if let Err(e) = r.m.save(&r.state) {
        tracing::warn!(error = %e, "containers: the answer was not kept");
    }
}

/// Do what was asked. False when the loop should look at once: something is
/// not up (a check may have brought another Linux), or nothing is to run now.
fn answer(shared: &Shared, r: &mut Containers<os::Podman>, id: u32, ask: Ask) -> bool {
    let hub = &shared.containers;
    let updating = match &ask {
        Ask::Update(id) => format!("Updating {}", r.called(id)),
        _ => String::new(),
    };
    let (doing, done) = match &ask {
        Ask::Check(_) => ("Checking", "This computer can run it."),
        Ask::Apply(_) => ("Starting", "It runs."),
        Ask::Carry(c) if c.put.apps.is_empty() => ("Taking it off", "It is off this computer."),
        Ask::Carry(_) => ("Starting", "It runs."),
        Ask::Undo { .. } => ("Going back", "It runs as it did before."),
        Ask::Update(_) => (updating.as_str(), "It runs the newer version."),
        Ask::Place(_) => ("Looking at the folder", "Recorded. Nothing was moved."),
        Ask::Remove(a) if a.data.is_none() => ("Looking at the app", ""),
        Ask::Remove(_) => ("Removing the app", ""),
    };
    hub.doing(Some(doing));
    r.offline = false;
    let app = match &ask {
        Ask::Update(app) => Some(app.clone()),
        _ => None,
    };
    // What is found of it when it does not get to the end.
    let cut = "It was interrupted before it was done.".into();
    remember(
        r,
        ContainersLast {
            id,
            ok: false,
            said: cut,
            app: app.clone(),
            waits: false,
        },
    );
    // Before a Mac brings its Linux for it.
    let may = match &ask {
        Ask::Check(p) | Ask::Apply(p) => r.may_add(p),
        Ask::Carry(c) => {
            let plan = r.merged(c);
            r.may_add(&plan)
        }
        Ask::Undo { .. } | Ask::Place(_) | Ask::Remove(_) => Ok(()),
        Ask::Update(app) => r.updated(app).and_then(|p| r.may_add(&p)),
    };
    let starts = !matches!(ask, Ask::Check(_) | Ask::Place(_));
    // What to say in place of `done`.
    let mut own = None;
    let did = may.and_then(|()| able(r)).and_then(|()| match ask {
        Ask::Check(p) => r.check(&p).and_then(|_| r.waits(&p)),
        Ask::Apply(p) => r
            .check(&p)
            .and_then(|_| r.apply())
            .map(|()| r.waiting.clone()),
        Ask::Carry(c) => r.carry(&c).map(|()| {
            let of = |(app, _): &(&String, &String)| c.put.apps.contains_key(*app);
            let waiting = r.waiting.iter().filter(of);
            waiting.map(|(a, w)| (a.clone(), w.clone())).collect()
        }),
        Ask::Undo { app, copy } => r.go_back(&app, copy).map(|()| {
            let waiting = r.waiting.get_key_value(&app);
            waiting
                .map(|(a, w)| (a.clone(), w.clone()))
                .into_iter()
                .collect()
        }),
        Ask::Update(app) => r.update(&app).map(|()| {
            own = r
                .copy_of(&app)
                .map(|c| format!("{done}{}", copies::said(c)));
            r.waiting.clone()
        }),
        Ask::Place(p) => r
            .place(&p.app, &p.folder, p.at.as_deref())
            .map(|()| r.waiting.clone()),
        Ask::Remove(a) => match a.data {
            None => r.goes(&a.app),
            Some(data) => r.remove_app(&a.app, data),
        }
        .map(|said| {
            own = Some(said);
            BTreeMap::new()
        }),
    });
    tracing::info!(doing, error = did.as_ref().err(), "containers");
    let last = ContainersLast {
        id,
        ok: did.is_ok(),
        said: match did {
            Err(why) => why,
            Ok(waiting) => change::done_or_waits(own.unwrap_or(done.into()), starts, &waiting),
        },
        app,
        waits: r.offline,
    };
    remember(r, last);
    if !switched_on() {
        return false;
    }
    let now = report(r, None);
    let settled = now.well() && !r.idle();
    show(shared, r, Some(&now));
    hub.publish(now);
    settled
}

/// Daedalus leaves this machine (remove/), its service stopped. The apps are
/// asked to end first, and ended if podman or the record is broken. The
/// folders they had are not touched here.
pub fn depart(keep: bool) -> Result<(), String> {
    switch(false).map_err(|e| e.to_string())?;
    let mut m = os::Podman::new(Shutdown::new());
    m.leave();
    if m.answers() {
        match load(&dir()) {
            Ok(state) => {
                let mut r = Containers::new(m, state);
                if let Err(e) = r.off() {
                    tracing::warn!(error = %e, "containers: the apps are ended without podman");
                }
                m = r.m;
            }
            Err(e) => tracing::warn!(error = %e, "containers: the apps are ended without it"),
        }
    }
    m.depart(keep)?;
    if keep {
        // What ran is gone, with podman or without it.
        if let Ok(mut state) = load(&dir()) {
            (state.current, state.previous, state.next) = (None, None, None);
            state.images.clear();
            state.ports.clear();
            save(&state)?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
