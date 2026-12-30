//! The apps of a home without NixOS: which are offered, whether they fit,
//! and bringing the ones that were picked.
//!
//! **A pick is a row of the home's record** (controller/placed.rs), like an app
//! on any other computer, and this computer has its list like any other. It is on
//! the disk before anything is downloaded. So a window that closes, a line that
//! drops and a restart all end the same way: it goes on.
//!
//! **The plan** is the one NixOS makes, from the same manifests and by the same
//! resolver (agent/plan), and the runner of every computer carries it out
//! (node/containers/), with its own checks before a download.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use daedalus_folders::home::{gone, not_here};
use daedalus_folders::{Entry, From};
use daedalus_pins::{Build, List};
use daedalus_plan::document::Plan;
use daedalus_plan::resolve::{resolve, Choices, Input};
use daedalus_plan::rows;
use serde::Serialize;
use serde_json::{json, Value};

use crate::controller::folders::{folders, Folders};
use crate::controller::placed::{Folder, Own, Places};
use crate::controller::placing::{cannot_carry, Placing};
use crate::core::allow::Offer;
use crate::core::facts::hostname;
use crate::core::shared::Shared;
use crate::node::checks::{self, Added, Arch, Here, Layer, MB};
use crate::node::containers::tested::{no_build, system, Tested};
use crate::list::Is;
use crate::node::tested;
use crate::util::LockExt;

/// After something went wrong it is tried again by itself: soon, and each time
/// later, since a try may download the app anew.
const AGAIN: Duration = Duration::from_secs(60);
const SELDOM: Duration = Duration::from_secs(15 * 60);
/// What a reading of the computer is good for, while a page asks every second.
const FRESH: Duration = Duration::from_secs(10);

/// An app this home knows from its folder.
struct Starter {
    id: String,
    from: From,
    name: String,
    does: String,
    memory_mb: u64,
    /// A server without a domain offers it as well. Its own folders are among
    /// its other apps.
    on_server: bool,
    manifest: Value,
    /// The versions the folders say themselves, for one that does and for the
    /// home's own. The tested list says the others', and it can be another at
    /// each look: which image an app gets is never kept here.
    own: Option<Arc<List>>,
    /// Why it runs in no home without NixOS as it is.
    cannot: Option<String>,
    /// What this home does not do for it yet.
    says: Vec<String>,
}

/// The home as its own page draws it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnHome {
    /// This computer, by name.
    pub computer: String,
    pub mac: bool,
    /// NixOS makes it: its apps open on the computers and phones of the home.
    pub server: bool,
    /// Why no app can run here, and what to do.
    pub stops: Option<String>,
    /// What it does right now, for the apps that are coming.
    pub doing: Option<String>,
    pub apps: Vec<HomeApp>,
    /// Which models there are, by computer; none on a server, whose apps ask
    /// its own gateway.
    pub models: Option<super::models::Models>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeApp {
    pub id: String,
    pub name: String,
    pub does: String,
    /// The address of its picture.
    pub icon: String,
    /// In MB, on this computer's processor. 0: it has no build here.
    #[cfg_attr(test, ts(type = "number"))]
    pub download: u64,
    #[cfg_attr(test, ts(type = "number"))]
    pub memory: u64,
    /// Off: it is only offered.
    pub is: Is,
    /// Where it opens, once it does.
    pub address: Option<String>,
    /// Before a pick, why it does not fit; after one, what went wrong.
    pub problem: Option<String>,
    /// What this home does not do for it yet.
    pub says: Vec<String>,
}

/// Every folder: ours, then the home's own. Not one that is only code of ours:
/// it runs in the program each computer has, so there is nothing to bring.
fn starters_of(folders: &Folders) -> Vec<Starter> {
    let all = || folders.index.apps.values().filter(|e| e.brings.is_none());
    let of = |from| all().filter(move |e| e.from == from);
    of(From::Daedalus)
        .chain(of(From::Own))
        .map(|entry| Starter::of(entry, folders))
        .collect()
}

/// An image and what of it is downloaded, by the name its version is held under.
type Images = BTreeMap<String, (String, Build)>;

impl Starter {
    fn of(entry: &Entry, folders: &Folders) -> Self {
        let app = &entry.app;
        let own = entry.from == From::Own;
        let mut s = Self {
            id: app.id.clone(),
            from: entry.from,
            name: app.name.clone(),
            does: app.about.clone(),
            memory_mb: app
                .runs
                .values()
                .filter_map(|r| r.memory_mb)
                .map(|m| u64::from(m.get()))
                .sum(),
            on_server: false,
            manifest: folders.manifests[&app.id].clone(),
            own: (own || entry.versions.is_some()).then(|| Arc::clone(&folders.versions)),
            cannot: None,
            says: folders.says(entry),
        };
        s.cannot = s.stops(entry, folders);
        // A server asks its models at LiteLLM.
        let alone = folders.index.unmet(&s.id, &BTreeSet::from(["sign-in"]));
        s.on_server = !own && s.cannot.is_none() && alone.is_empty();
        s
    }

    /// Each program of it, by the name its version is held under, and the
    /// container that runs it.
    fn programs(&self) -> BTreeMap<&str, &str> {
        let m = &self.manifest;
        let pin = |thing: &Value| m["components"][thing.as_str()?]["pin"].as_str();
        let runs = m["runs"].as_object().into_iter().flatten();
        runs.filter_map(|(name, r)| Some((pin(&r["component"])?, name.as_str())))
            .collect()
    }

    /// A part that is for a need the app can go without.
    fn waits(&self, run: &str) -> bool {
        !self.manifest["runs"][run]["when"].is_null()
    }

    /// What it runs on a computer of `architecture`, from `tested` unless its
    /// folder says it. None when a program of it has no build there. A part that
    /// waits for a need is left out instead: the app runs without it.
    fn images(&self, tested: &List, architecture: &str) -> Option<Images> {
        let (list, system) = (self.own.as_deref().unwrap_or(tested), system(architecture));
        let programs = self.programs().into_iter().filter_map(|(pin, run)| {
            let found = Tested(list).first(pin, system);
            let image = found.and_then(|(release, build)| {
                Some((pin.to_owned(), (release.image(system)?, build.clone())))
            });
            (image.is_some() || !self.waits(run)).then_some(image)
        });
        programs.collect()
    }

    /// Before anything is downloaded, in the reader's own sentences.
    fn stops(&self, entry: &Entry, folders: &Folders) -> Option<String> {
        // The home asks each visit itself, and passes on what is asked of models.
        let does = BTreeSet::from(["sign-in", "models"]);
        let mut why = folders.index.unmet(&self.id, &does);
        let here = std::env::consts::ARCH;
        if self.own.is_none() {
            // The list says our versions, and it can be another tomorrow.
        } else if entry.versions.is_none() {
            why.push(entry.no_version());
        } else if self.images(&folders.versions, here).is_none() {
            why.push(not_here(&self.name, system(here)));
        }
        if why.is_empty() {
            let digest = "0".repeat(64);
            let image = |pin: &str| (pin.to_owned(), format!("{pin}:1@sha256:{digest}"));
            let images = self.programs().into_keys().map(image).collect();
            match plan("Etc/UTC".into(), &[(self, images)]) {
                Ok(plan) => why = cannot_carry(&plan, "a server with NixOS"),
                Err(no) => why.push(no.to_string()),
            }
        }
        (!why.is_empty()).then(|| why.join(" "))
    }
}

fn starters() -> &'static [Starter] {
    static ALL: OnceLock<Vec<Starter>> = OnceLock::new();
    ALL.get_or_init(|| starters_of(folders()))
}

fn known(id: &str) -> Option<&'static Starter> {
    starters().iter().find(|s| s.id == id)
}

/// Why an app that is on is left as it stands: its folder is there and is
/// wrong, or asks for what nobody does here any more.
fn wrong(id: &str) -> Option<String> {
    if let Some(s) = known(id) {
        return s.cannot.clone();
    }
    let all = folders().index.problems.iter();
    // Ours that waits is no reason: the folder of theirs may be gone.
    let its = all.filter(|p| p.from == From::Own && last(&p.folder) == id);
    let says: Vec<_> = its.map(|p| p.says.as_str()).collect();
    (!says.is_empty()).then(|| says.join(" "))
}

fn last(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}

// ── the plan ──────────────────────────────────────────────────────────────

/// The zone this computer keeps its clock in.
fn timezone() -> String {
    let link = std::fs::read_link("/etc/localtime").unwrap_or_default();
    let link = link.to_string_lossy();
    let zone = link.split_once("zoneinfo/").map(|(_, z)| z.to_owned());
    zone.filter(|z| !z.is_empty())
        .unwrap_or_else(|| "Etc/UTC".into())
}

/// Apps, each with its images by the name their version is held under.
type Chosen<'a> = Vec<(&'a Starter, BTreeMap<String, String>)>;

/// `all` with the tested images. An app that has none for here is not among
/// them.
fn chosen<'a>(all: impl Iterator<Item = &'a Starter>, list: &List) -> Chosen<'a> {
    let architecture = architecture(&this_computer());
    all.filter_map(|s| {
        let tested = s.images(list, architecture)?.into_iter();
        Some((s, tested.map(|(pin, (image, _))| (pin, image)).collect()))
    })
    .collect()
}

/// What the plan calls this computer: not its own name, which a person changes.
const MACHINE: &str = "home";

fn plan(
    timezone: String,
    chosen: &[(&Starter, BTreeMap<String, String>)],
) -> Result<Plan> {
    let row = |thing: String, number| {
        let home = MACHINE.into();
        (thing, rows::Row { home, number })
    };
    let app = |s: &Starter| rows::app(&s.id, rows::main_part(&s.manifest));
    let home = rows::Home {
        computers: BTreeMap::from([(
            MACHINE.into(),
            rows::Computer {
                timezone,
                images: chosen.iter().flat_map(|(_, i)| i.clone()).collect(),
                front: true,
                models: true,
            },
        )]),
        domains: BTreeMap::new(),
        addresses: BTreeMap::new(),
        homes: std::iter::once(row("settings".into(), 1))
            .chain(chosen.iter().map(|(s, _)| row(app(s), 1)))
            .collect(),
        mail: None,
    };
    resolve(&Input {
        machine: MACHINE.into(),
        home,
        modules: chosen
            .iter()
            .map(|(s, _)| (s.id.clone(), s.manifest.clone()))
            .collect(),
        offers: BTreeMap::new(),
        apps: chosen
            .iter()
            .map(|(s, _)| (s.id.clone(), Choices::default()))
            .collect(),
    })
    .map_err(|why| anyhow!(why.join(" ")))
}

// ── a server's tries ─────────────────────────────────────────────────────────

/// When the next try is due.
pub struct Tries {
    next: Instant,
    wait: Duration,
}
impl Tries {
    /// Now.
    pub fn due() -> Self {
        Self {
            next: Instant::now(),
            wait: AGAIN,
        }
    }
    pub fn is_due(&self) -> bool {
        Instant::now() >= self.next
    }
    /// One was made.
    pub fn made(&mut self) {
        self.next = Instant::now() + self.wait;
        self.wait = (self.wait * 2).min(SELDOM);
    }
}

// ── what one is to run ────────────────────────────────────────────────────

/// What the folder of `id` says. The number of its home is the table's to say
/// (`list::Line::home`).
pub fn folder(id: &str) -> Folder {
    if let Some(why) = wrong(id) {
        return Folder::Wrong(why);
    }
    let Some(s) = known(id) else {
        return Folder::Gone;
    };
    let chosen = chosen(std::iter::once(s), &tested::list());
    if chosen.is_empty() {
        let architecture = architecture(&this_computer());
        return Folder::Wrong(format!("{}.", no_build(&s.name, architecture)));
    }
    match plan(timezone(), &chosen) {
        Ok(plan) => Folder::Right(Box::new(plan)),
        Err(why) => Folder::Wrong(why.to_string()),
    }
}

/// `by` picked `id`, or presses again after something went wrong. Why it cannot
/// be, if it cannot.
pub fn add(places: &Places, id: &str, by: &str) -> Result<(), String> {
    let plan = match folder(id) {
        Folder::Right(plan) => *plan,
        Folder::Wrong(why) => return Err(why),
        Folder::Gone => return Err("There is no such app to start with.".into()),
    };
    let from = known(id).map_or(From::Own, |s| s.from);
    places.put_here(id, plan, from, by)
}

/// The apps that the home's own folders say.
pub fn theirs() -> BTreeSet<String> {
    let own = folders().index.apps.iter();
    let own = own.filter(|(_, e)| e.from == From::Own);
    own.map(|(id, _)| id.clone()).collect()
}

// ── the page ──────────────────────────────────────────────────────────────

fn this_computer() -> Here {
    static READ: Mutex<Option<(Instant, Here)>> = Mutex::new(None);
    let mut read = READ.lock_ok();
    if let Some((_, here)) = read.as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
        return here.clone();
    }
    let here = crate::os::here();
    *read = Some((Instant::now(), here.clone()));
    here
}

fn architecture(here: &Here) -> &'static str {
    match here.arch {
        Some(Arch::Arm64) => "arm64",
        _ => "amd64",
    }
}

/// Why `s` does not fit here now, in the words of the checks. `kept`: what the
/// apps that are here were given. `server`: NixOS brings what apps run on, so
/// that is no question there.
fn unfit(
    s: &Starter,
    here: &Here,
    (images, kept): (Option<&Images>, u64),
    server: bool,
) -> Option<String> {
    if s.cannot.is_some() {
        return s.cannot.clone();
    }
    let Some(images) = images else {
        return Some(format!("{}.", no_build(&s.name, architecture(here))));
    };
    let added = Added {
        names: vec![s.name.clone()],
        memory: s.memory_mb * MB,
    };
    let mut all = checks::adding(here, &added, kept);
    all.retain(|c| !server || c.id != "system");
    let layer = |(_, build): &(String, Build)| Layer {
        digest: build.digest.clone(),
        size: build.size,
    };
    let layers: Vec<_> = images.values().map(layer).collect();
    all.push(checks::fits(here, &added, &layers, here.disk));
    checks::wrong(&all)
}

/// The home, for its page.
pub fn own(shared: &Shared, places: &Places) -> Result<OwnHome, String> {
    let mut wanted = places.owns()?;
    wanted.retain(|_, a| a.wanted);
    let on: BTreeSet<_> = wanted.keys().cloned().collect();
    let report = shared.containers.get().unwrap_or_default();
    let opens = shared.front.report().apps;
    let runs = report
        .apps
        .iter()
        .filter(|a| a.runs.iter().all(|r| r.running) && a.addresses.iter().all(|x| x.answers));
    let runs: BTreeSet<_> = runs.map(|a| a.id.clone()).collect();
    let address = |id: &str| {
        let found = opens.iter().find(|o| o.id == id && o.computer.is_none());
        found.and_then(|o| o.address.clone())
    };
    // It runs, and does not answer yet.
    let how = |a: Own| match a.is {
        Is::Runs => Is::Coming,
        Is::Off => Is::Stuck,
        is => is,
    };
    let says = |a: &Own| a.why.as_ref().map(|w| w.says.clone());
    let wanted = wanted.into_iter();
    let mut home = page(Stand {
        wanted: wanted
            .filter(|(id, _)| known(id).is_some())
            .map(|(id, a)| {
                let why = says(&a).or_else(|| wrong(&id));
                (id, (how(a), why))
            })
            .collect(),
        runs: runs.clone(),
        doing: report.doing,
        problem: report.problem,
        stops: checks::stops(Offer::Apps),
        server: false,
        address: &address,
    });
    home.apps.extend(unread(&on, &runs, &address));
    Ok(home)
}

/// The folders that are not right, and the apps that are on and have none any
/// more, each with its sentence. One that was right before runs on as it was.
fn unread(
    on: &BTreeSet<String>,
    runs: &BTreeSet<String>,
    address: &dyn Fn(&str) -> Option<String>,
) -> Vec<HomeApp> {
    let problems = &folders().index.problems;
    let all = problems.iter().map(|p| last(&p.folder).to_owned());
    let all: BTreeSet<_> = all.chain(on.iter().cloned()).collect();
    let all = all.into_iter().filter(|id| known(id).is_none());
    all.map(|id| {
        let runs = runs.contains(&id) && wrong(&id).is_some();
        let waits = || {
            Some(
                problems
                    .iter()
                    .find(|p| last(&p.folder) == id)?
                    .says
                    .clone(),
            )
        };
        let gone = || on.contains(&id).then(|| gone(&id));
        HomeApp {
            problem: wrong(&id).or_else(gone).or_else(waits),
            icon: icon_of(&id),
            name: id.clone(),
            does: String::new(),
            says: Vec::new(),
            download: 0,
            memory: 0,
            is: if runs { Is::Runs } else { Is::Off },
            address: address(&id).filter(|_| runs),
            id,
        }
    })
    .collect()
}

/// How the apps of a server without a domain stand (service/web/own_home/).
pub struct Server {
    pub wanted: BTreeSet<String>,
    pub runs: BTreeSet<String>,
    pub doing: Option<String>,
    pub problem: Option<String>,
}
/// The same page, for a server that NixOS makes.
pub fn on_server(of: Server) -> OwnHome {
    let coming = |id| (id, (Is::Coming, None));
    page(Stand {
        wanted: of.wanted.into_iter().map(coming).collect(),
        runs: of.runs,
        doing: of.doing,
        problem: of.problem,
        stops: None,
        server: true,
        address: &|id| Some(format!("http://{id}.localhost")),
    })
}

/// The first apps as "run it on this computer" reads a catalog: a home without
/// NixOS has no other, and offers its other computers the same ones.
pub fn placing(places: &Places) -> Result<Placing> {
    let here = places.owns().map_err(|e| anyhow!(e))?;
    let here = |id: &str| here.get(id).is_some_and(|a| a.wanted);
    let can = || starters().iter().filter(|s| s.cannot.is_none());
    let all = chosen(can(), &tested::list());
    let images: BTreeMap<_, _> = all.into_iter().flat_map(|(_, i)| i).collect();
    let app = |s: &Starter| {
        let entry = json!({
            "manifest": s.manifest, "enabled": here(&s.id), "folders": [], "settings": {},
        });
        (s.id.clone(), entry)
    };
    let apps: serde_json::Map<_, _> = can().map(app).collect();
    serde_json::from_value(json!({
        "computer": hostname(), "timezone": timezone(), "images": images, "apps": apps,
        "models": true,
    }))
    .context("the apps this home offers")
}

/// Every app a home without NixOS knows, by ID.
pub fn ids() -> Vec<&'static str> {
    starters().iter().map(|s| s.id.as_str()).collect()
}
/// Every app a server without a domain offers first, by ID.
pub fn server_ids() -> Vec<&'static str> {
    let its = starters().iter().filter(|s| s.on_server);
    its.map(|s| s.id.as_str()).collect()
}

/// Its folder's own.
fn icon_of(id: &str) -> String {
    format!("/icons/{id}")
}

struct Stand<'a> {
    /// How each stands that does not run, and why.
    wanted: BTreeMap<String, (Is, Option<String>)>,
    runs: BTreeSet<String>,
    doing: Option<String>,
    problem: Option<String>,
    stops: Option<String>,
    server: bool,
    address: &'a dyn Fn(&str) -> Option<String>,
}
fn page(of: Stand<'_>) -> OwnHome {
    let here = this_computer();
    let kept = of.wanted.keys().filter_map(|id| known(id));
    let kept: u64 = kept.map(|s| s.memory_mb * MB).sum();
    let (list, architecture) = (tested::list(), architecture(&here));
    let is_shown = |s: &&Starter| match of.server {
        true => s.on_server,
        // One of ours that cannot run here is no offer.
        false => {
            let ours = s.from == From::Daedalus;
            !ours || s.cannot.is_none() || of.wanted.contains_key(&s.id) || of.runs.contains(&s.id)
        }
    };
    let all = starters().iter().filter(is_shown);
    let apps = all.map(|s| {
        let images = s.images(&list, architecture);
        let sizes = images.iter().flat_map(|i| i.values()).map(|(_, b)| b.size);
        let wanted = of.wanted.get(&s.id);
        let is = match of.runs.contains(&s.id) {
            true => Is::Runs,
            false => wanted.map_or(Is::Off, |(is, _)| *is),
        };
        let why = wanted.and_then(|(_, why)| why.clone());
        HomeApp {
            address: (of.address)(&s.id).filter(|_| is == Is::Runs),
            problem: match is {
                Is::Off => unfit(s, &here, (images.as_ref(), kept), of.server),
                // It runs as it was before its folder asked for that.
                Is::Runs => s.cannot.clone(),
                _ => why.or_else(|| of.problem.clone()),
            },
            id: s.id.clone(),
            name: s.name.clone(),
            does: s.does.clone(),
            says: s.says.clone(),
            icon: icon_of(&s.id),
            download: sizes.sum::<u64>().div_ceil(1_000_000),
            memory: s.memory_mb,
            is,
        }
    });
    OwnHome {
        apps: apps.collect(),
        doing: of.doing,
        models: super::models::page().filter(|_| !of.server),
        computer: hostname(),
        mac: cfg!(target_os = "macos"),
        server: of.server,
        stops: of.stops,
    }
}

#[cfg(test)]
mod tests;
