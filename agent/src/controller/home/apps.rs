//! The apps of a home without NixOS: which are offered, whether they fit,
//! and bringing the ones that were picked.
//!
//! **A pick is a line in the site**, as on a server: `modules.<id>.enabled` in
//! `site/modules.json`. It is on the disk before anything is downloaded, and
//! one thread (`keep`) brings what is picked and does not run yet. So a window
//! that closes, a line that drops, a full disk and a restart all end the same
//! way: it goes on, and nobody is asked again.
//!
//! **The plan** is the one NixOS makes, from the same manifests and by the same
//! resolver (agent/plan), and the runner of every computer carries it out
//! (node/containers/), with its own checks before a download.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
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
use crate::controller::placing::{cannot_carry, Placing};
use crate::controller::questions::{said, Answers, Asked, Question};
use crate::core::allow::Offer;
use crate::core::facts::hostname;
use crate::core::shared::Shared;
use crate::node::checks::{self, Added, Arch, Here, Layer, MB};
use crate::node::containers::tested::{no_build, system, Tested};
use crate::node::containers::{Ask, Carry, ContainerApp, ContainersReport};
use crate::node::tested;
use crate::util::{LockExt, Shutdown};

mod asking;
mod whose;
pub use asking::{asks, questions_of};
use asking::{questions, unfit};
pub use whose::write_down;

/// After something went wrong it is tried again by itself: soon, and each time
/// later, since a try may download the app anew.
const AGAIN: Duration = Duration::from_secs(60);
const SELDOM: Duration = Duration::from_secs(15 * 60);
const LOOK: Duration = Duration::from_secs(1);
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
    pub stands: Stands,
    /// Where it opens, once it does.
    pub address: Option<String>,
    /// Before a pick, why it does not fit; after one, what went wrong.
    pub problem: Option<String>,
    /// What is asked before a pick, and can be answered anew while it runs.
    pub questions: Vec<Question>,
    /// It runs, and another answer is on its way.
    pub changing: bool,
    /// What this home does not do for it yet.
    pub says: Vec<String>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    Offered,
    /// Picked, and on its way.
    Coming,
    Runs,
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

    /// The version `version` of one of its programs: a part that comes later is
    /// of the version the others run.
    fn beside(&self, tested: &List, pin: &str, version: &str, system: &str) -> Option<String> {
        let list = self.own.as_deref().unwrap_or(tested);
        let is = |v: &str| v.split('+').next() == Some(version);
        let mut all = list.things.get(pin)?.all();
        all.find(|r| is(&r.version))?.image(system)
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
            match plan("Etc/UTC".into(), &vec![(self, images, none)]) {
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

// ── what was picked ───────────────────────────────────────────────────────

fn site() -> std::path::PathBuf {
    super::dir().join("site")
}

/// The site's modules, as they stand; a home that has none yet has an empty one.
pub(in crate::controller) fn modules(site: &Path) -> Result<Value> {
    match std::fs::read(site.join("modules.json")) {
        Ok(b) => serde_json::from_slice(&b).context("the record of your apps cannot be read"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(json!({"managedBy": daedalus_names::HOME, "version": 1, "modules": {}}))
        }
        Err(e) => Err(e).context("the record of your apps"),
    }
}

/// Everything that is on, whether this home still knows it or not.
fn on(site: &Path) -> Result<BTreeSet<String>> {
    let modules = modules(site)?;
    let all = modules["modules"].as_object().into_iter().flatten();
    let on = all.filter(|(_, m)| m["enabled"] == true);
    Ok(on.map(|(id, _)| id.clone()).collect())
}

/// Every app the home has or had.
fn named(site: &Path) -> Result<BTreeSet<String>> {
    let modules = modules(site)?;
    let all = modules["modules"].as_object().into_iter().flatten();
    Ok(all.map(|(id, _)| id.clone()).collect())
}

fn picked(site: &Path) -> Result<BTreeSet<String>> {
    let mut on = on(site)?;
    on.retain(|id| known(id).is_some());
    Ok(on)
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

fn save(site: &Path, all: &Value) -> Result<()> {
    super::put(&site.join("modules.json"), &serde_json::to_vec_pretty(all)?)
}

/// What was said of `s`; what nobody was asked is as the app says it.
fn answers(modules: &Value, s: &Starter) -> Answers {
    s.asked()
        .in_settings(&modules["modules"][&s.id]["settings"])
}

/// Kept on the disk when this returns. Picked twice is picked once, and an
/// answer given anew takes the place of the one before.
fn pick(site: &Path, id: &str, said: &Answers) -> Result<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock_ok();
    let of = known(id).context("there is no such app to start with")?;
    if let Some(what) = of.asked().unknown(said) {
        anyhow::bail!("{} does not ask \"{what}\"", of.name);
    }
    let all = modules(site)?;
    let mut new = all.clone();
    let its = &mut new["modules"][id];
    for (question, yes) in said {
        its["settings"][question] = json!(yes);
    }
    if its["enabled"] != true {
        its["enabled"] = true.into();
        its["from"] = json!(of.from);
    }
    if let Some(why) = of.stuck(&answers(&new, of), false) {
        anyhow::bail!("{why}");
    }
    if new == all {
        return Ok(());
    }
    save(site, &new)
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

/// `all` with the images that run here, or else the tested ones. An app that
/// has neither is not among them.
fn chosen<'a>(
    all: impl Iterator<Item = &'a Starter>,
    list: &List,
    here: &ContainersReport,
    answers: &dyn Fn(&Starter) -> Answers,
) -> Chosen<'a> {
    let architecture = architecture(&this_computer());
    all.filter_map(|s| {
        let app = here.apps.iter().find(|a| a.id == s.id);
        let answers = answers(s);
        let tested = s.images(list, architecture, &answers);
        let image = |(pin, run): (&str, &str)| {
            let runs = app.and_then(|a| a.runs.iter().find(|r| r.name == run));
            let version = app.and_then(|a| a.version.as_deref());
            let same = || s.beside(list, pin, version?, system(architecture));
            let tested = || Some(tested.as_ref()?.get(pin)?.0.clone());
            let image = runs.map(|r| r.image.clone()).or_else(same).or_else(tested);
            let image = image.map(|i| (pin.to_owned(), i));
            (image.is_some() || !s.waits(run)).then_some(image)
        };
        let programs = s.programs(&answers).into_iter();
        let images: Option<_> = programs.filter_map(image).collect();
        Some((s, images?, answers))
    })
    .collect()
}

/// What the plan calls this computer: not its own name, which a person changes.
const MACHINE: &str = "home";

fn plan(timezone: String, chosen: &Chosen) -> Result<Plan> {
    let row = || rows::Row {
        home: MACHINE.into(),
        number: 1,
    };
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
        domains: BTreeMap::new(),
        addresses: BTreeMap::new(),
        homes: std::iter::once("settings".to_owned())
            .chain(chosen.iter().map(|(s, ..)| s.id.clone()))
            .map(|thing| (thing, row()))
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
                    ..Choices::default()
                };
                (s.id.clone(), choices)
            })
            .collect(),
    })
    .map_err(|why| anyhow!(why.join(" ")))
}

// ── bringing them ─────────────────────────────────────────────────────────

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

/// What the thread knows beside what is on the disk.
#[derive(Default)]
struct Bringing {
    /// What was asked of the runner, and its number.
    asked: Option<u32>,
    /// Why the last try did not get there.
    problem: Option<String>,
    /// Do not wait for the next try.
    now: bool,
}
static BRINGING: Mutex<Bringing> = Mutex::new(Bringing {
    asked: None,
    problem: None,
    now: false,
});

/// Brings what is picked and does not run, for as long as the service does.
pub fn keep(shared: &Arc<Shared>, stop: &Shutdown) -> Result<()> {
    let (shared, stop) = (Arc::clone(shared), stop.clone());
    std::thread::Builder::new()
        .name("first-apps".into())
        .spawn(move || {
            let mut tries = Tries::due();
            while !stop.wait(LOOK) {
                let mut b = BRINGING.lock_ok();
                if std::mem::take(&mut b.now) {
                    tries = Tries::due();
                }
                match step(&shared, &mut b, tries.is_due()) {
                    Ok(true) => tries.made(),
                    Ok(false) => {}
                    Err(why) => {
                        b.problem = Some(format!("{why:#}"));
                        tries.made();
                    }
                }
            }
        })
        .context("bringing the apps")?;
    Ok(())
}

/// One look. True when something was asked of the runner.
fn step(shared: &Shared, b: &mut Bringing, due: bool) -> Result<bool> {
    let Some(report) = shared.containers.get().filter(|r| r.on) else {
        return Ok(false);
    };
    if report.doing.is_some() {
        return Ok(false);
    }
    if let Some(last) = report.last.as_ref().filter(|l| Some(l.id) == b.asked) {
        b.asked = None;
        b.problem = (!last.ok).then(|| last.said.clone());
    }
    let on = on(&site())?;
    let modules = modules(&site())?;
    let is_as = |s: &Starter| {
        let app = report.apps.iter().find(|a| a.id == s.id);
        app.is_some_and(|a| s.is_as(a, &answers(&modules, s)))
    };
    let here: BTreeSet<_> = report.apps.iter().map(|a| a.id.clone()).collect();
    let ours = named(&site())?;
    let left = report.leaves.iter().filter(|id| ours.contains(*id));
    let left = left.cloned().collect();
    let stuck = |s: &Starter| s.stuck(&answers(&modules, s), false).is_some();
    let wrong = |id: &str| known(id).map_or_else(|| wrong(id).is_some(), stuck);
    let known = |id: &str| known(id).is_some();
    let change = Change::of(&on, (&here, &left), &known, &wrong);
    let mut all = starters().iter().filter(|s| change.put.contains(&s.id));
    if all.all(is_as) && change.gone.is_empty() {
        b.problem = None;
        return Ok(false);
    }
    if !due {
        return Ok(false);
    }
    // One that has no version for here waits, and the others come all the same.
    let all = starters().iter().filter(|s| change.put.contains(&s.id));
    let chosen = chosen(all, &tested::list(), &report, &|s| answers(&modules, s));
    if chosen.iter().all(|(s, ..)| is_as(s)) && change.gone.is_empty() {
        b.problem = lacks(&change.put, &chosen);
        return Ok(true);
    }
    let mut put = plan(timezone(), &chosen)?;
    stay(&mut put, &report);
    let carry = Carry {
        put,
        going: change.going,
        delete: BTreeSet::new(),
        fresh: BTreeSet::new(),
        gone: change.gone,
    };
    let asked = shared.containers.ask(Ask::Carry(carry));
    b.asked = Some(asked.map_err(|e| anyhow!(e))?);
    Ok(true)
}

/// Why the first of `wanted` that is not among `chosen` does not come.
fn lacks(wanted: &BTreeSet<String>, chosen: &Chosen) -> Option<String> {
    let comes = |id: &String| chosen.iter().any(|(s, ..)| s.id == *id);
    let of = known(wanted.iter().find(|id| !comes(id))?)?;
    let architecture = architecture(&this_computer());
    Some(format!("{}.", no_build(&of.name, architecture)))
}

/// One more app moves none that is here to another version.
fn stay(plan: &mut Plan, here: &ContainersReport) {
    for app in &here.apps {
        let runs = plan.apps.get_mut(&app.id).map(|a| &mut a.runs);
        for (name, run) in runs.into_iter().flatten() {
            if let Some(now) = app.runs.iter().find(|r| r.name == *name) {
                run.image.clone_from(&now.image);
            }
        }
    }
}

/// Somebody picked `id`, presses again after something went wrong, or answers
/// anew.
pub fn add(id: &str, said: &Answers) -> Result<()> {
    pick(&site(), id, said)?;
    BRINGING.lock_ok().now = true;
    Ok(())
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
pub fn own(shared: &Shared) -> Result<OwnHome> {
    let (on, wanted) = (on(&site())?, picked(&site())?);
    let report = shared.containers.get().unwrap_or_default();
    let opens = shared.front.report().apps;
    let problem = BRINGING.lock_ok().problem.clone();
    let runs = report
        .apps
        .iter()
        .filter(|a| a.runs.iter().all(|r| r.running) && a.addresses.iter().all(|x| x.answers));
    let runs: BTreeSet<_> = runs.map(|a| a.id.clone()).collect();
    let address = |id: &str| {
        let found = opens.iter().find(|o| o.id == id && o.computer.is_none());
        found.and_then(|o| o.address.clone())
    };
    let modules = modules(&site())?;
    let here = |s: &Starter| report.apps.iter().find(|a| a.id == s.id);
    let mut home = page(Stand {
        wanted,
        answers: &|s| answers(&modules, s),
        had: &|s| here(s).map(|a| s.had(a)),
        runs: runs.clone(),
        doing: report.doing.clone(),
        problem: problem.or(report.problem.clone()),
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
            questions: Vec::new(),
            changing: false,
            download: 0,
            memory: 0,
            stands: if runs { Stands::Runs } else { Stands::Offered },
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
}
/// The same page, for a server that NixOS makes.
pub fn on_server(of: Server) -> OwnHome {
    let runs = of.runs.clone();
    page(Stand {
        wanted: of.wanted,
        answers: &|s| s.asked().in_settings(&of.settings[&s.id]),
        had: &|s| {
            let applied = || s.asked().in_settings(&of.applied[&s.id]);
            runs.contains(&s.id).then(applied)
        },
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
pub fn placing() -> Result<Placing> {
    let here = picked(&site())?;
    let can = || starters().iter().filter(|s| s.cannot.is_none());
    let list = tested::list();
    let architecture = architecture(&this_computer());
    // Of each program, also of one that only a yes brings.
    let image = |s: &'static Starter| {
        let yes = s.asked().whole(|_| Some(true));
        let none = s.asked().none();
        let all = [yes, none].into_iter();
        let mut all = all.filter_map(|a| s.images(&list, architecture, &a));
        all.next()
            .into_iter()
            .flatten()
            .map(|(pin, (i, _))| (pin, i))
    };
    let images: BTreeMap<_, _> = can().flat_map(image).collect();
    let app = |s: &Starter| {
        let entry = json!({
            "manifest": s.manifest, "enabled": here.contains(&s.id), "folders": [], "settings": {},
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
    wanted: BTreeSet<String>,
    answers: &'a dyn Fn(&Starter) -> Answers,
    /// The answers by what of it is here; none when it is not.
    had: &'a dyn Fn(&Starter) -> Option<Answers>,
    runs: BTreeSet<String>,
    doing: Option<String>,
    problem: Option<String>,
    stops: Option<String>,
    server: bool,
    address: &'a dyn Fn(&str) -> Option<String>,
}
fn page(of: Stand<'_>) -> OwnHome {
    let here = this_computer();
    let wanted = || of.wanted.iter().filter_map(|id| known(id));
    let (list, architecture) = (tested::list(), architecture(&here));
    let is_shown = |s: &&Starter| match of.server {
        true => s.on_server,
        // One of ours that cannot run here is no offer.
        false => {
            let ours = s.from == From::Daedalus;
            !ours || s.cannot.is_none() || of.wanted.contains(&s.id) || of.runs.contains(&s.id)
        }
    };
    let all = starters().iter().filter(is_shown);
    let apps = all.map(|s| {
        // What it cannot do without: a yes says its own beside it.
        let none = s.asked().none();
        let (answers, had) = ((of.answers)(s), (of.had)(s));
        let said = (&answers, had.as_ref());
        let kept = asking::kept(wanted(), of.answers, of.had, &s.id);
        let stands = match (of.runs.contains(&s.id), of.wanted.contains(&s.id)) {
            (true, _) => Stands::Runs,
            (false, true) => Stands::Coming,
            (false, false) => Stands::Offered,
        };
        let changing = stands == Stands::Runs && had.as_ref().is_some_and(|h| *h != answers);
        HomeApp {
            address: (of.address)(&s.id).filter(|_| stands == Stands::Runs),
            problem: match stands {
                Stands::Offered => unfit(s, &here, (&none, None), (&list, kept), of.server),
                Stands::Coming => of.problem.clone().or_else(|| s.stuck(&answers, of.server)),
                Stands::Runs if changing => of.problem.clone(),
                // It runs as it was before its folder asked for that.
                Stands::Runs => s.stuck(&answers, of.server),
            },
            id: s.id.clone(),
            name: s.name.clone(),
            does: s.does.clone(),
            says: s.says.clone(),
            icon: icon_of(&s.id),
            download: s.download(&list, architecture, &none).div_ceil(1_000_000),
            memory: s.asked().memory(&none) / MB,
            // While it comes nothing is asked of it.
            questions: match stands {
                Stands::Coming => Vec::new(),
                _ => questions(s, &here, said, (&list, kept), of.server),
            },
            changing,
            stands,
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

mod change;
use change::Change;
#[cfg(test)]
mod tests;
