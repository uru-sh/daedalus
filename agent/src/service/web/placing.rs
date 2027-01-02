//! "Run it on this computer" (Daedalus 1.0 card 11.6): where an app of the
//! catalog is, which computers can have it and why the others cannot, and the
//! choices a person makes for it. What is known of an app comes from its own
//! files (controller/placing.rs); where it is, from the home's record
//! (controller/placed.rs).
//!
//! An app has one home. One that is on at the server, or whose data is there,
//! or that another computer has, is put nowhere else: moving is not built.
//!
//! What a person enters is checked here, handed to the record, and in no
//! answer and no log.
use super::before;
use super::operations::{ignored, input, output, Context, OpError, Reply};
use super::site::actor;
use crate::api::wire::{NodeKind, NodeSummary};
use crate::controller::link::Registry;
use crate::controller::placed::disks::{self, Picked};
use crate::controller::placed::{has, mark, stays_on, Computer, Placed, Places, Put};
use crate::controller::placing::{Asks, Entry, Placing, There};
use crate::controller::questions::{Answers, Question};
use crate::link::wire::NodeState;
use crate::list::Is;
use crate::node::checks::short_of;
use crate::node::containers::{
    brought, needs_mb, AppLibrary, AppsDisk, ContainersReport, OthersStay,
};
use anyhow::{ensure, Result};
use daedalus_core::meeting::signed::Bytes32;
use daedalus_folders::home::not_held;
use daedalus_store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{future::Future, pin::Pin};

type Boxed<'a> = Pin<Box<dyn Future<Output = Reply> + Send + 'a>>;

/// The longest value a person enters.
const VALUE: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Export {
    domain: String,
    schema_version: u32,
    data: Placing,
}

/// What NixOS says of the apps of its computer.
fn said(export: &Path) -> Result<Placing> {
    let text = std::fs::read(export.join("placing.json"))?;
    let export: Export = serde_json::from_slice(&text)?;
    let known = export.domain == "placing" && export.schema_version == 1;
    ensure!(known, "it is of another version");
    Ok(export.data)
}

async fn placing(ctx: &Context) -> Option<Placing> {
    let warn = |e| tracing::warn!(error = format!("{e:#}"), "placing: what the host says");
    if super::own_home::here() {
        let read = work(|_, record| Ok(crate::controller::home::apps::placing(record)));
        return read.await.ok()?.map_err(warn).ok();
    }
    let export = ctx.export.clone()?;
    let read = tokio::task::spawn_blocking(move || said(&export));
    read.await.ok()?.map_err(warn).ok()
}

/// The same, on a thread that may wait.
pub(super) fn placing_now(ctx: &Context, record: &Places) -> Option<Placing> {
    let read = match super::own_home::here() {
        true => crate::controller::home::apps::placing(record),
        false => said(ctx.export.as_ref()?),
    };
    let warn = |e| tracing::warn!(error = format!("{e:#}"), "placing: what the host says");
    read.map_err(warn).ok()
}

/// Why an app stays at a first computer that NixOS makes, asked again just
/// before another one gets it (controller/placed/lives.rs).
pub(crate) fn at_first(app: &str) -> Result<Option<String>, String> {
    let export = std::env::var_os("DAEDALUS_CONTROLLER_EXPORT").map(PathBuf::from);
    let export = export.filter(|_| !super::own_home::here());
    let export = export.ok_or("Daedalus is still starting.")?;
    let placing = said(&export);
    let placing = placing.map_err(|e| {
        format!("Whether it is on at the first computer cannot be seen now: {e:#}.")
    })?;
    Ok(placing.stays(app))
}

fn registry() -> Result<Arc<Registry>, OpError> {
    let api = super::machines::api().ok_or(OpError::Unavailable)?;
    api.registry().cloned().ok_or(OpError::Unavailable)
}

/// One piece of work with the record, off the page's own thread.
pub(super) async fn work<T: Send + 'static>(
    f: impl FnOnce(&Registry, &Arc<Places>) -> Result<T, OpError> + Send + 'static,
) -> Result<T, OpError> {
    let registry = registry()?;
    tokio::task::spawn_blocking(move || {
        let places = registry.placed().ok_or(OpError::Unavailable)?;
        f(&registry, places)
    })
    .await
    .map_err(|_| OpError::Failed)?
}

/// `{ ok: true }`, or why not.
fn done(did: Result<(), String>) -> Reply {
    output(&match did {
        Ok(()) => json!({ "ok": true }),
        Err(reason) => json!({ "ok": false, "reason": reason }),
    })
}

/// A computer of the home as the page offers it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "PlaceComputer"))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Offered {
    id: String,
    name: String,
    /// It is on its line now; else it is asked when it is back.
    reached: bool,
    /// Why it cannot have the app.
    why: Option<String>,
    /// What is asked for it there.
    questions: Vec<Question>,
    /// What it may ask for while the other apps there run on.
    others_stay: Option<OthersStay>,
    /// Where what people bring to the app can be there, its own disk first. Null:
    /// it did not say (an older one does not), and its own is used.
    disks: Option<Vec<AppsDisk>>,
    /// What people brought to the app there, also if it is gone.
    libraries: Vec<AppLibrary>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppPlaces {
    app: String,
    name: String,
    private: bool,
    /// The server, by name.
    server: String,
    /// What of it is at the server.
    there: Option<There>,
    /// Another computer has it, and the home did not put it there.
    elsewhere: Option<String>,
    /// Why no other computer can run it.
    cannot: Vec<String>,
    /// What it does without, on another computer.
    without: Vec<String>,
    asks: Vec<Asks>,
    /// Its folders with what people bring to it, by name: a disk can be picked
    /// for each.
    brings: Vec<String>,
    placed: Option<Placed>,
    /// That it says it needs no internet, and has it there: it was put there
    /// before a computer could hold it back.
    not_held: Option<String>,
    /// The catalog has another version than the one that runs there.
    newer: bool,
    /// The MB it says it needs, with a no to each question.
    #[cfg_attr(test, ts(type = "number"))]
    memory: u64,
    computers: Vec<Offered>,
}

/// What is known of a computer when an app is put on it.
pub(super) struct Known {
    node: NodeSummary,
    name: String,
    owner: Option<i64>,
    reached: bool,
}

impl Known {
    /// None while the computer has not said it.
    fn processor(&self) -> Option<&str> {
        self.node.arch.as_deref().filter(|a| *a != "unknown")
    }

    /// Its person lets it run apps.
    fn runs_apps(&self) -> bool {
        self.apps().is_some_and(|c| c.on)
    }

    fn apps(&self) -> Option<&ContainersReport> {
        self.node.status.as_ref()?.containers.as_ref()
    }
}

fn processor<'a>(all: &'a [Known], id: &str) -> Option<&'a str> {
    all.iter().find(|k| k.node.id == id)?.processor()
}

/// An app that runs is shown with the parts its computer says it runs: the
/// record can be behind, after a word that never came. How a computer is comes
/// seconds after its word on a choice, so until then the record is right.
fn as_it_runs(mut p: Placed, entry: &Entry, all: &[Known]) -> Placed {
    let k = all.iter().find(|k| k.node.id == p.computer);
    let k = k.filter(|k| p.ended.is_none() || k.node.status_at > p.ended);
    let app = k.and_then(|k| has(&k.node, &p.app));
    let app = app.filter(|a| !a.runs.is_empty() && p.is == Is::Runs);
    if let Some(app) = app {
        let asked = entry.asked();
        let on = |q: &str| app.runs.iter().any(|r| asked.of(&r.name) == Some(q));
        p.answers = asked.whole(|q| Some(on(q)));
        p.had = Some(p.answers.clone());
    }
    p
}

/// What `app` asks on this computer. One that never said how much memory it
/// has free is asked itself, when the app goes there.
fn questions(placing: &Placing, app: &str, k: &Known, placed: Option<&Placed>) -> Vec<Question> {
    let entry = &placing.apps[app];
    let asked = entry.asked();
    let placed = placed.filter(|p| p.computer == k.node.id);
    let had = placed.and_then(|p| p.had.as_ref());
    let had = had.map_or(0, |a| asked.memory(&entry.answers(a)));
    let free = k.apps().and_then(|c| c.memory_free);
    let every = every(entry);
    let not = |a: &Answers| {
        let plan = placing.plan(app, &k.name, k.processor(), &every, a);
        let needs = asked.memory(a).saturating_sub(had);
        let short = || short_of(entry.name(), needs, &k.name, free?);
        plan.err().map(|why| why.join(" ")).or_else(short)
    };
    let now = entry.answers(placed.map_or(&Answers::new(), |p| &p.answers));
    let mut all = asked.ask(&now, not);
    for q in &mut all {
        // It runs with it or is to, whether it fits or not: it can be taken back.
        q.yes |= placed.is_some_and(|p| matches!(p.is, Is::Runs | Is::Coming)) && now[&q.id];
        let size = |a: &Answers| {
            let plan = placing.plan(app, &k.name, k.processor(), &every, a).ok()?;
            Some(placing.download(&plan))
        };
        let (none, with) = (asked.none(), asked.whole(|id| Some(id == q.id)));
        // A fingerprint of the list is of one processor.
        let sizes = k.processor().and_then(|_| size(&with).zip(size(&none)));
        q.download = sizes.map_or(0, |(with, none)| with.saturating_sub(none) / 1_000_000);
    }
    all
}

/// Everything a person can enter for it.
fn every(entry: &Entry) -> Vec<String> {
    entry.asks().into_iter().map(|a| a.id).collect()
}

/// Every computer of the home, for a question about `app`.
pub(super) fn known(registry: &Registry, record: &Places, app: &str) -> Vec<Known> {
    let line = registry.line();
    let all = registry.list().into_iter();
    let mine = all.filter(|n| n.kind == NodeKind::Agent && n.state == NodeState::Approved);
    let known = mine.filter_map(|mut node| {
        let key = key(&node)?;
        let there = record.there(&node, app);
        if let Some(status) = &mut node.status {
            status.containers = there;
        }
        Some(Known {
            name: registry.node_name(&node.id).unwrap_or(node.id.clone()),
            owner: registry.owner_of(&key),
            reached: line.as_ref().is_some_and(|l| l.held(&key).is_some()),
            node,
        })
    });
    known.collect()
}

pub(super) fn key(node: &NodeSummary) -> Option<[u8; 32]> {
    hex::decode(&node.public_key).ok()?.try_into().ok()
}

/// Why this computer cannot have an app now. One that never said how it is
/// may be asked: it answers for itself.
fn why_not(k: &Known, only: Option<Option<i64>>) -> Option<String> {
    let name = &k.name;
    if let Some(person) = only {
        if person.is_none() || k.owner != person {
            return Some("The app is private, and this computer is someone else’s.".into());
        }
    }
    if k.node.os.as_deref() == Some("windows") {
        return Some(crate::node::checks::NOT_ON_WINDOWS.into());
    }
    let status = k.node.status.as_ref()?;
    match &status.containers {
        None => Some(format!(
            "{name} is not allowed to run apps. Turn that on in Daedalus on {name}."
        )),
        Some(c) if !c.on => Some(format!(
            "{name} is not allowed to run apps. Turn that on in Daedalus on {name}."
        )),
        Some(c) if !c.takes_orders => Some(format!("Update Daedalus on {name} first.")),
        Some(_) => None,
    }
}

/// A computer that runs the app without the home having put it there.
fn runs_at(all: &[Known], app: &str, placed: Option<&Placed>) -> Option<String> {
    let mut there = all.iter().filter(|k| has(&k.node, app).is_some());
    let other = there.find(|k| placed.is_none_or(|p| p.computer != k.node.id))?;
    Some(other.name.clone())
}

fn places(
    app: &str,
    placing: &Placing,
    all: &[Known],
    placed: Option<Placed>,
    person: Option<i64>,
) -> Option<AppPlaces> {
    let entry = placing.apps.get(app)?;
    let placed = placed.map(|p| as_it_runs(p, entry, all));
    let asks = entry.asks();
    let none = entry.asked().none();
    let plan = placing.plan(app, "another-computer", None, &every(entry), &none);
    let without = plan.as_ref().ok();
    let without = without.and_then(|p| p.apps.get(app).map(|a| a.goes_without()));
    // As it would be put there today, with what that computer has.
    let today = placed.as_ref().and_then(|p| {
        let entered: Vec<String> = p.entered.iter().cloned().collect();
        placing
            .plan_at(
                app,
                &p.computer_name,
                processor(all, &p.computer),
                &entered,
                &entry.answers(&p.answers),
                p.opened.as_ref(),
            )
            .ok()
    });
    let newer = match (&placed, today) {
        (Some(p), Some(plan)) => p.is == Is::Runs && p.mark != mark(&plan, app),
        _ => false,
    };
    let open = placed.as_ref().filter(|p| p.is == Is::Runs && !p.held);
    let not_held = open.zip(plan.as_ref().ok()).and_then(|(p, plan)| {
        let runs = plan.apps[app].runs.iter();
        let runs = runs.map(|(run, r)| (run, r.without_internet));
        let says = not_held(entry.name(), &p.computer_name, runs);
        (!says.is_empty()).then(|| says.join(". ") + ".")
    });
    let only = entry.private().then_some(person);
    let its = plan.as_ref().ok().and_then(|p| p.apps.get(app));
    let memory = its.map_or(0, needs_mb);
    let brings = its.map(|a| brought(app, a)).unwrap_or_default();
    Some(AppPlaces {
        app: app.into(),
        name: entry.name().into(),
        private: entry.private(),
        server: placing.computer.clone(),
        there: placing.at_the_server(app),
        elsewhere: runs_at(all, app, placed.as_ref()),
        cannot: plan.err().unwrap_or_default(),
        without: without.unwrap_or_default(),
        asks,
        brings,
        not_held,
        newer,
        memory,
        computers: all
            .iter()
            .map(|k| Offered {
                id: k.node.id.clone(),
                name: k.name.clone(),
                reached: k.reached,
                why: why_not(k, only),
                questions: questions(placing, app, k, placed.as_ref()),
                others_stay: k.apps().and_then(|c| c.others_stay(app)),
                disks: k.apps().and_then(|c| c.disks.clone()),
                libraries: k.apps().map(|c| c.libraries_of(app)).unwrap_or_default(),
            })
            .collect(),
        placed,
    })
}

/// The person at the page, as the computers' owners are known.
fn person(actor: &str) -> Option<i64> {
    let file = std::env::var_os("DAEDALUS_CONTROLLER_STORE")?;
    let named = Store::open(file.as_ref()).and_then(|mut s| s.person_named(actor));
    named
        .map_err(|e| tracing::warn!(error = %format!("{e:#}"), "placing: who asks"))
        .ok()?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct App {
    app: String,
}

/// `apps.places`: one app of the catalog, and where it can be. Null for what
/// is no app, or where the host says nothing of its catalog.
pub(super) fn places_entry(ctx: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let App { app } = input(value)?;
        let actor = actor()?;
        let Some(placing) = placing(ctx).await else {
            return output(&Value::Null);
        };
        let found = work(move |registry, record| {
            let rows = record.all(registry).map_err(|_| OpError::Failed)?;
            let placed = rows.into_iter().find(|p| p.app == app);
            let all = known(registry, record, &app);
            Ok(places(&app, &placing, &all, placed, person(&actor)))
        });
        let mut found = json!(found.await?);
        before::placed(&mut found["placed"]);
        output(&found)
    })
}

/// `apps.placed`: every app a person put on another computer.
pub(super) fn placed_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        let all = work(|registry, record| record.all(registry).map_err(|_| OpError::Failed));
        let mut all = json!(all.await?);
        (all.as_array_mut().into_iter().flatten()).for_each(before::placed);
        output(&all)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PutIn {
    pub(super) app: String,
    pub(super) computer: String,
    /// What was entered, by the secret's name.
    #[serde(default)]
    pub(super) values: BTreeMap<String, String>,
    /// Yes or no, by the setting. One that is not said stays as it was.
    #[serde(default)]
    pub(super) answers: Answers,
    /// The disk for each folder people bring things to; null: that computer's
    /// own. One that is not said stays as it was.
    #[serde(default)]
    pub(super) disks: Picked,
}

/// What was entered as the lines the computer keeps, or what is wrong with
/// it. The value is in no message.
fn lines(asks: &Asks, value: &str) -> Result<String, String> {
    let what = asks.variable.as_deref().unwrap_or(&asks.id);
    if value.len() > VALUE || value.contains('\0') {
        return Err(format!("What was entered for {what} is too long."));
    }
    if let Some(variable) = &asks.variable {
        let value = value.trim();
        if value.contains(['\n', '\r']) {
            return Err(format!("{what} is one line."));
        }
        return Ok(format!("{variable}={value}\n"));
    }
    let named = |line: &str| {
        let name = line.split_once('=').map(|(name, _)| name);
        name.is_some_and(|n| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
    };
    let text = value.replace("\r\n", "\n");
    let mut said = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    match said.all(named) {
        true => Ok(format!("{}\n", text.trim_end())),
        false => Err(format!("Each line for {what} is NAME=value.")),
    }
}

/// Why it can be put nowhere but where it is.
fn at_home(p: &AppPlaces, placing: &Placing) -> Option<String> {
    let elsewhere = || Some(stays_on(&p.name, p.elsewhere.as_ref()?));
    placing.stays(&p.app).or_else(elsewhere)
}

/// What a person asked, as the record takes it; or why it cannot be.
pub(super) fn decide(
    PutIn {
        app,
        computer,
        values,
        answers,
        disks,
    }: PutIn,
    placing: &Placing,
    all: &[Known],
    had: Option<Placed>,
    person: Option<i64>,
    wanted: bool,
) -> Result<Put, String> {
    let now = places(&app, placing, all, had, person);
    let now = now.ok_or("The catalog has no such app.")?;
    if let Some(why) = at_home(&now, placing) {
        return Err(why);
    }
    let (name, server) = (&now.name, &now.server);
    if wanted {
        return Err(format!(
            "{name} is to be added on {server} when you apply. Leave that as it was first."
        ));
    }
    if !now.cannot.is_empty() {
        return Err(now.cannot.join(" "));
    }
    let k = all.iter().find(|k| k.node.id == computer);
    let k = k.ok_or("That is not one of your computers.")?;
    let only = placing.apps[&app].private().then_some(person);
    if let Some(why) = why_not(k, only) {
        return Err(why);
    }
    let key = key(&k.node).ok_or("That is not one of your computers.")?;
    let had = now.placed.clone().filter(|p| p.computer == computer);
    let entry = &placing.apps[&app];
    if let Some(what) = entry.asked().unknown(&answers) {
        return Err(format!("{name} does not ask {what}."));
    }
    let mut said = had
        .as_ref()
        .map_or_else(Answers::new, |p| p.answers.clone());
    said.extend(answers);
    let was = had.as_ref().map(|p| p.disks.clone()).unwrap_or_default();
    let to = disks::At {
        app: &app,
        name,
        brings: &now.brings,
        computer: &k.name,
        report: k.apps(),
    };
    let disks = to.pick(was, disks)?;
    // Said once, it stays so when the app itself says another later.
    let answers = entry.answers(&said);
    // Its address stays at its computer: another one gets the app without.
    let opened = had.as_ref().and_then(|p| p.opened.clone());
    let mut entered: Vec<String> = had
        .map(|p| p.entered.into_iter().collect())
        .unwrap_or_default();
    let mut kept = BTreeMap::new();
    for (id, value) in &values {
        let asks = now.asks.iter().find(|a| a.id == *id);
        let asks = asks.ok_or_else(|| format!("{name} asks for no {id}."))?;
        if value.trim().is_empty() {
            continue;
        }
        kept.insert(id.clone(), lines(asks, value)?);
        entered.push(id.clone());
    }
    if let Some(a) = now
        .asks
        .iter()
        .find(|a| a.needed(&answers) && !entered.contains(&a.id))
    {
        let what = a.variable.as_deref().unwrap_or(&a.id);
        return Err(format!("{name} needs {what}. Enter it first."));
    }
    let plan = placing
        .plan_at(
            &app,
            &k.name,
            k.processor(),
            &entered,
            &answers,
            opened.as_ref(),
        )
        .map_err(|why| why.join(" "))?;
    let on = Computer {
        id: computer,
        key: Bytes32(key),
        name: k.name.clone(),
    };
    let only = only.flatten();
    Ok(Put {
        by: String::new(),
        app,
        on,
        plan,
        values: kept,
        only,
        answers,
        disks,
    })
}

/// `apps.put`: run it there from now on; again, with what the catalog has now.
pub(super) fn put_entry(ctx: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let asked: PutIn = input(value)?;
        let actor = actor()?;
        let Some(placing) = placing(ctx).await else {
            return Err(OpError::Unavailable);
        };
        // A home without NixOS has no change that waits for an Apply.
        let wanted = !super::own_home::here() && super::site::wanted(ctx, &asked.app).await?;
        let did = work(move |registry, record| {
            let rows = record.all(registry).map_err(|_| OpError::Failed)?;
            let had = rows.into_iter().find(|p| p.app == asked.app);
            let (all, person) = (known(registry, record, &asked.app), person(&actor));
            let put = decide(asked, &placing, &all, had, person, wanted);
            Ok(put.and_then(|put| record.put(registry, Put { by: actor, ..put })))
        });
        done(did.await?)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OffIn {
    app: String,
    /// Its data goes too.
    delete: bool,
}

/// `apps.take_off`: its data stays there, or goes as well.
pub(super) fn take_off_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let OffIn { app, delete } = input(value)?;
        actor()?;
        done(work(move |_, record| Ok(record.take_off(&app, delete))).await?)
    })
}

/// `apps.forget_place`: its computer left the home, and what it had there is
/// given up.
pub(super) fn forget_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let App { app } = input(value)?;
        actor()?;
        done(work(move |registry, record| Ok(record.forget(registry, &app))).await?)
    })
}

/// `app` is turned on at the first computer: it lives there from now on, or
/// this is why it cannot.
pub(super) async fn comes_home(app: &str) -> Result<Option<String>, OpError> {
    let (app, by) = (app.to_owned(), actor()?);
    let moved = work(move |registry, record| Ok(record.comes_home(registry, &app, &by).err()));
    match moved.await {
        // No record here is a home without other computers.
        Err(OpError::Unavailable) => Ok(None),
        said => said,
    }
}

/// Why an app cannot be turned on at the server: another computer has it.
pub(super) async fn elsewhere(app: &str) -> Option<String> {
    let app = app.to_owned();
    // No record here is a home without other computers.
    work(move |registry, record| Ok(record.elsewhere(registry, &app)))
        .await
        .ok()?
}

pub(crate) mod lives;
#[cfg(test)]
mod tests;
