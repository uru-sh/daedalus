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
use daedalus_plan::places::own_name;
use daedalus_plan::resolve::{never_keyed, resolve, Choices, Input};
use daedalus_plan::rows;
use serde::Serialize;
use serde_json::{json, Value};

use crate::controller::address::Opened;
use crate::controller::folders::{folders, Folders};
use crate::controller::homes;
use crate::controller::placed::disks::{self, Picked};
use crate::controller::placed::{Folder, Places};
use crate::controller::placing::{cannot_carry, Placing};
use crate::controller::questions::{said, Answers, Asked, Question};
use crate::core::allow::Offer;
use crate::core::facts::hostname;
use crate::core::shared::Shared;
use crate::list::{Disks, Is};
use crate::node::checks::{self, Added, Arch, Here, Layer, MB};
use crate::node::containers::tested::{no_build, system, Tested};
use crate::node::containers::{AppLibrary, AppsDisk, ContainerApp, ContainersReport, OthersStay};
use crate::node::tested;
use crate::os::brought::Beside;
use crate::util::LockExt;

mod asking;
pub use asking::{asks, questions_of};
use asking::{questions, unfit};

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
    /// The disks apps can have here, this computer's own first. Null while
    /// nobody looked. A server has one: its settings say where else a folder is.
    pub disks: Option<Vec<AppsDisk>>,
    /// What people brought to apps here that are gone.
    pub left: Vec<AppLibrary>,
    /// A Mac alone: a second folder of an app, which is kept and not used.
    pub beside: Vec<Beside>,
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
    /// What is asked before a pick, and can be answered anew after it.
    pub questions: Vec<Question>,
    /// What this home does not do for it yet.
    pub says: Vec<String>,
    /// What it may ask for while the other apps run on. None: they always do.
    pub others_stay: Option<OthersStay>,
    /// Its folders with what people bring to it, by name: a disk can be picked
    /// for each. None on a server.
    pub brings: Vec<String>,
    /// The disks picked for them, as said last; one that is not named is on this
    /// computer's own.
    pub disks: Disks,
    /// What people brought to it here, also before it was deleted.
    pub libraries: Vec<AppLibrary>,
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

    /// Its folders with what people bring to it, by name.
    fn brings(&self) -> Vec<String> {
        let all = self.manifest["resources"].as_object().into_iter().flatten();
        let its = all.filter(|(_, r)| r["kind"] == "library" && r.get("owner").is_none());
        let names = its.map(|(key, r)| own_name(r["folder"].as_str().unwrap_or(key)));
        let names: BTreeSet<&str> = names.collect();
        names.into_iter().map(String::from).collect()
    }

    /// Before anything is downloaded, in the reader's own sentences: with a no
    /// to each question, since a yes has a reason of its own.
    fn stops(&self, entry: &Entry, folders: &Folders) -> Option<String> {
        // The home asks each visit itself, and passes on what is asked of models.
        let does = BTreeSet::from(["sign-in", "models"]);
        let mut why = folders.index.unmet(&self.id, &does);
        let here = std::env::consts::ARCH;
        let none = self.asked().none();
        if self.own.is_none() {
            // The list says our versions, and it can be another tomorrow.
        } else if entry.versions.is_none() {
            why.push(entry.no_version());
        } else if self.images(&folders.versions, here, &none).is_none() {
            why.push(not_here(&self.name, system(here)));
        }
        if why.is_empty() {
            let digest = "0".repeat(64);
            let image = |pin: &str| (pin.to_owned(), format!("{pin}:1@sha256:{digest}"));
            let images = self.programs(&none).into_keys().map(image).collect();
            match plan("Etc/UTC".into(), &vec![(self, images, none)], None) {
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

/// Apps, each with its images by the name their version is held under, and
/// what was answered.
type Chosen<'a> = Vec<(&'a Starter, BTreeMap<String, String>, Answers)>;

/// `all` with the tested images. An app that has none for here is not among
/// them.
fn chosen<'a>(all: impl Iterator<Item = (&'a Starter, Answers)>, list: &List) -> Chosen<'a> {
    let architecture = architecture(&this_computer());
    all.filter_map(|(s, answers)| {
        let tested = s.images(list, architecture, &answers)?.into_iter();
        let images = tested.map(|(pin, (image, _))| (pin, image)).collect();
        Some((s, images, answers))
    })
    .collect()
}

/// What the plan calls this computer: not its own name, which a person changes.
const MACHINE: &str = "home";

/// `address`: what the one that is chosen has on the internet.
fn plan(timezone: String, chosen: &Chosen, address: Option<&Opened>) -> Result<Plan> {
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
                images: chosen.iter().flat_map(|(_, i, _)| i.clone()).collect(),
                front: true,
                models: true,
            },
        )]),
        domains: (address.iter()).map(|a| (a.domain.clone(), None)).collect(),
        addresses: (address.iter().zip(chosen))
            .map(|(a, (s, ..))| (a.name.clone(), a.leads(&s.id, MACHINE)))
            .collect(),
        homes: std::iter::once(row("settings".into(), 1))
            .chain(chosen.iter().map(|(s, ..)| row(app(s), 1)))
            .chain(address.map(|_| row(rows::door(MACHINE), 1)))
            .collect(),
        mail: None,
    };
    resolve(&Input {
        machine: MACHINE.into(),
        home,
        modules: chosen
            .iter()
            .map(|(s, ..)| (s.id.clone(), s.manifest.clone()))
            .collect(),
        offers: BTreeMap::new(),
        apps: chosen
            .iter()
            .map(|(s, _, answers)| {
                let settings = said(&serde_json::Map::new(), answers);
                let choices = Choices {
                    settings,
                    who: Some(Opened::who(address)),
                    ..Choices::default()
                };
                (s.id.clone(), choices)
            })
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

/// What the folder of `id` says, with these answers. The number of its home is
/// the table's to say (`list::Line::home`).
pub fn folder(places: &Places, id: &str, answers: &Answers) -> Folder {
    let Some(s) = known(id) else {
        return wrong(id).map_or(Folder::Gone, Folder::Wrong);
    };
    let answers = s.asked().whole(|q| answers.get(q).copied());
    if let Some(why) = s.stuck(&answers, false) {
        return Folder::Wrong(why);
    }
    let chosen = chosen(std::iter::once((s, answers)), &tested::list());
    if chosen.is_empty() {
        let architecture = architecture(&this_computer());
        return Folder::Wrong(format!("{}.", no_build(&s.name, architecture)));
    }
    let address = places.addresses.of(id, homes::FIRST);
    match plan(timezone(), &chosen, address.as_ref()) {
        Ok(plan) => Folder::Right(Box::new(plan)),
        Err(why) => Folder::Wrong(why.to_string()),
    }
}

/// `by` picked `id`, presses again after something went wrong, or answers
/// anew: what is not said stays as it was. Why it cannot be, if it cannot.
pub fn add(
    places: &Places,
    id: &str,
    (said, picked): (&Answers, Picked),
    report: Option<&ContainersReport>,
    by: &str,
) -> Result<(), String> {
    let Some(s) = known(id) else {
        let none = || "There is no such app to start with.".into();
        return Err(wrong(id).unwrap_or_else(none));
    };
    if let Some(what) = s.asked().unknown(said) {
        return Err(format!("{} does not ask {what}.", s.name));
    }
    let (last, was, had) = places.last(id)?;
    let to = disks::At {
        app: id,
        name: &s.name,
        brings: &s.brings(),
        computer: &hostname(),
        report,
    };
    let disks = to.pick(was, picked)?;
    let new = |q: &str| said.get(q).or_else(|| last.get(q)).copied();
    let answers = s.asked().whole(new);
    let mut plan = match folder(places, id, &answers) {
        Folder::Right(plan) => *plan,
        Folder::Wrong(why) => return Err(why),
        Folder::Gone => return Err("There is no such app to start with.".into()),
    };
    s.stays(&mut plan, &had, architecture(&this_computer()));
    places.put_here(id, (plan, answers, disks), s.from, by)
}

/// An app as the home calls it, and whether it may be open to whoever brings its
/// key from the internet.
pub fn for_an_address(id: &str) -> Option<(&'static str, bool)> {
    let s = known(id)?;
    Some((&s.name, never_keyed(&s.manifest).is_none()))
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

/// The home, for its page.
pub fn own(shared: &Shared, places: &Places) -> Result<OwnHome, String> {
    let wanted = places.owns()?;
    let on: BTreeSet<_> = wanted.keys().cloned().collect();
    let report = shared.containers.get().unwrap_or_default();
    let opens = shared.front.report().apps;
    let runs = report
        .apps
        .iter()
        .filter(|a| a.runs.iter().all(|r| r.running) && a.addresses.iter().all(|x| x.answers));
    let runs: BTreeSet<_> = runs.map(|a| a.id.clone()).collect();
    let here = |s: &Starter| report.apps.iter().find(|a| a.id == s.id);
    let said = places.said_here()?;
    let picked = places.picked_here()?;
    let address = |id: &str| {
        let found = opens.iter().find(|o| o.id == id && o.computer.is_none());
        found.and_then(|o| o.address.clone())
    };
    let wanted = wanted.into_iter();
    let mut home = page(Stand {
        wanted: wanted
            .filter(|(id, _)| known(id).is_some())
            .map(|(id, (is, why, _))| (id, (is, why.map(|w| w.says))))
            .collect(),
        answers: &|s| {
            let said = said.get(&s.id);
            s.asked().whole(|q| said?.get(q).copied())
        },
        picked: &|s| picked.get(&s.id).cloned().unwrap_or_default(),
        disks: report.disks.clone(),
        had: &|s| here(s).map(|a| s.had(a)),
        runs: runs.clone(),
        doing: report.doing.clone(),
        problem: report.problem.clone(),
        report: &report,
        stops: checks::stops(Offer::Apps),
        server: false,
        address: &address,
    });
    for app in &mut home.apps {
        let here = report.apps.iter().find(|a| a.id == app.id);
        let stopped = here.and_then(|a| a.stopped.as_ref());
        app.says
            .extend(stopped.map(|s| s.trim_end_matches('.').into()));
    }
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
            questions: Vec::new(),
            download: 0,
            memory: 0,
            is: if runs { Is::Runs } else { Is::Off },
            others_stay: None,
            brings: Vec::new(),
            disks: Disks::new(),
            libraries: Vec::new(),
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
    /// The settings of each app, as they will be and as they were applied.
    pub settings: Value,
    pub applied: Value,
    /// Bytes free where its apps are, and the size of that disk.
    pub room: Option<(u64, u64)>,
}
/// The same page, for a server that NixOS makes.
pub fn on_server(of: Server) -> OwnHome {
    let answers = |all: &Value, s: &Starter| s.asked().in_settings(&all[&s.id]);
    let now = |s: &Starter| answers(&of.settings, s);
    let runs = of.runs.clone();
    let had = |s: &Starter| runs.contains(&s.id).then(|| answers(&of.applied, s));
    let stands = |id: String| {
        // It runs, and another answer is on its way.
        let same = known(&id).is_none_or(|s| had(s).is_some_and(|h| h == now(s)));
        let is = if same && runs.contains(&id) {
            Is::Runs
        } else {
            Is::Coming
        };
        (id, (is, None))
    };
    let disks = of
        .room
        .map(|room| vec![AppsDisk::own("This server's disk", room)]);
    page(Stand {
        disks,
        picked: &|_| Disks::new(),
        wanted: of.wanted.into_iter().map(stands).collect(),
        answers: &now,
        had: &had,
        runs: of.runs,
        doing: of.doing,
        problem: of.problem,
        report: &ContainersReport::default(),
        stops: None,
        server: true,
        address: &|id| Some(format!("http://{id}.localhost")),
    })
}

/// The first apps as "run it on this computer" reads a catalog: a home without
/// NixOS has no other, and offers its other computers the same ones.
pub fn placing(places: &Places) -> Result<Placing> {
    let here = places.owns().map_err(|e| anyhow!(e))?;
    let can = || starters().iter().filter(|s| s.cannot.is_none());
    let list = tested::list();
    let architecture = architecture(&this_computer());
    // Of each program, also of one that only a yes brings.
    let image = |s: &'static Starter| {
        let all = [s.asked().whole(|_| Some(true)), s.asked().none()];
        let mut all = (all.iter()).filter_map(|a| s.images(&list, architecture, a));
        let all = all.next().into_iter().flatten();
        all.map(|(pin, (image, _))| (pin, image))
    };
    let images: BTreeMap<_, _> = can().flat_map(image).collect();
    let app = |s: &Starter| {
        let entry = json!({
            "manifest": s.manifest, "enabled": here.contains_key(&s.id), "folders": [], "settings": {},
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
    /// How each stands, and why.
    wanted: BTreeMap<String, (Is, Option<String>)>,
    answers: &'a dyn Fn(&Starter) -> Answers,
    picked: &'a dyn Fn(&Starter) -> Disks,
    disks: Option<Vec<AppsDisk>>,
    /// The answers by what of it is here; none when it is not.
    had: &'a dyn Fn(&Starter) -> Option<Answers>,
    runs: BTreeSet<String>,
    doing: Option<String>,
    problem: Option<String>,
    /// What runs here; empty on a server.
    report: &'a ContainersReport,
    stops: Option<String>,
    server: bool,
    address: &'a dyn Fn(&str) -> Option<String>,
}
fn page(of: Stand<'_>) -> OwnHome {
    let here = this_computer();
    let wanted = || of.wanted.keys().filter_map(|id| known(id));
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
        // What it cannot do without: a yes says its own beside it.
        let none = s.asked().none();
        let (answers, had) = ((of.answers)(s), (of.had)(s));
        let kept = asking::kept(wanted(), of.answers, of.had, &s.id);
        let runs = of.runs.contains(&s.id);
        // One that is still coming counts already.
        let mut report = of.report.clone();
        let coming = wanted().filter(|o| o.id != s.id && of.wanted[&o.id].0 == Is::Coming);
        for other in coming {
            let needs = other.asked().memory(&(of.answers)(other)) / MB;
            report.expect(&other.id, needs);
        }
        let (is, why) = match of.wanted.get(&s.id) {
            // It does not answer yet.
            Some((Is::Runs, why)) if !runs => (Is::Coming, why.clone()),
            Some(stands) => stands.clone(),
            None if runs => (Is::Runs, None),
            None => (Is::Off, None),
        };
        let stuck = || s.stuck(&answers, of.server);
        HomeApp {
            address: (of.address)(&s.id).filter(|_| runs),
            problem: match is {
                Is::Off => unfit(s, &here, (&none, None), (&list, kept), of.server),
                // It runs as before that, and before its folder asked for more.
                Is::Runs => why
                    .map(|why| format!("The last change was not made. {why}"))
                    .or_else(stuck)
                    // What all of them wait for, while they go on.
                    .or_else(|| of.problem.clone().filter(|_| !of.server)),
                _ => why.or_else(stuck).or_else(|| of.problem.clone()),
            },
            id: s.id.clone(),
            name: s.name.clone(),
            does: s.does.clone(),
            says: s.says.clone(),
            icon: icon_of(&s.id),
            download: s.download(&list, architecture, &none).div_ceil(1_000_000),
            memory: s.asked().memory(&none) / MB,
            others_stay: report.others_stay(&s.id),
            brings: if of.server { Vec::new() } else { s.brings() },
            disks: (of.picked)(s),
            libraries: report.libraries_of(&s.id),
            questions: questions(
                s,
                &here,
                (is, &answers, had.as_ref()),
                (&list, kept),
                of.server,
            ),
            is,
        }
    });
    let gone = of.report.libraries.iter().filter(|l| l.left);
    OwnHome {
        apps: apps.collect(),
        disks: of.disks,
        left: gone.cloned().collect(),
        beside: of.report.beside.clone(),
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
