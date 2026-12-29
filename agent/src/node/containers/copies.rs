//! A copy first: before an app moves to a version that may change what it
//! keeps, so that the one before cannot open it any more, what it keeps is
//! copied. When the new version does not start, the one before comes back
//! *with* the copy, never on what the new one left.
//!
//! **What is copied**: the app's own folders of the kind `state`. A `library`
//! holds files that are written once, so any version opens them, and a `cache`
//! is made again. A folder a person picked is theirs: nothing is deleted there,
//! so nothing can be put back there, and that update does not come.
//!
//! **Of one moment**: every part of the app is off while it is copied, and so
//! is any app that uses its folders. They stay closed to people until the new
//! version answers, so going back loses nothing anybody wrote.
//!
//! **Where**: in `.before` in the app's own folder, which no app can name. It
//! is on the same disk, so a file system that can share blocks copies at once
//! and any other one copies in its own time: `cp` finds out. Only root and the
//! apps' user get to it, it has the owners and modes of what it is a copy of,
//! and it goes with the app's data (goes.rs).
//!
//! **A cut anywhere** finds in the record how far it was (`Stage`).
//!
//! **Kept a week** once the new version runs, or until the next such update.
//! What goes wrong after that start never brings the copy back by itself: by
//! then people wrote in the new one. A person can (`go_back`).

use super::render;
use super::runner::{nothing_started, words, Containers, Look, Machine, SETTLE};
use super::state::{Copied, Stage};
use super::tested::Tested;
use super::ContainerNewer;
use crate::node::checks::KEEP_FREE;
use crate::remove::room;
use crate::time::{day, epoch_ms, now_rfc3339, rfc3339_of};
use crate::util::mint_id;
use daedalus_plan::document::{App, Kind, Plan};
use daedalus_plan::places;
use std::collections::BTreeSet;
use std::time::Duration;

/// A name no folder of a plan can have (render.rs `id`).
const BEFORE: &str = ".before";
/// A big folder on a slow disk.
const COPY: Duration = Duration::from_secs(6 * 60 * 60);
/// How long a new version has to answer when a copy stands ready: it may turn
/// all its data over at its first start. One that stops is not waited for.
pub(super) const TURNS_OVER: Duration = Duration::from_secs(30 * 60);
/// Only a sentence waits for it, so a folder that takes longer has no size.
const WEIGH: Duration = Duration::from_secs(20);
const WEIGH_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);
const KEPT_DAYS: u64 = 7;
/// How the answer begins when no copy could be made.
pub(super) const NO_COPY: &str = "No copy of its data could be made, so it was not updated";

/// Until when a copy is kept.
pub fn until(c: &Copied) -> String {
    let made = epoch_ms(&c.at).unwrap_or(0) / 1000;
    rfc3339_of(made + KEPT_DAYS * 24 * 60 * 60)
}

fn on(at: &str) -> String {
    day(at).unwrap_or_default()
}

impl<M: Machine> Containers<M> {
    fn copies_dir(&self, app: &str) -> String {
        let own = places::home(&self.m.root(), app, Kind::State);
        format!("{own}/{BEFORE}")
    }

    /// The copy of an app that stands ready for a person to go back to.
    pub fn copy_of(&self, app: &str) -> Option<&Copied> {
        let mut all = self.state.copies.iter();
        all.find(|c| c.app == app && c.stage == Stage::Kept)
    }

    /// Whether the version `app` may leave its data so that what it had here
    /// cannot open it. One nobody knows of may.
    fn turns_over(&self, id: &str, app: &App) -> bool {
        let had = self.had(id);
        had.is_none_or(|had| !Tested(&self.tested).opens_again(id, &had, app))
    }

    /// The folders of an app to copy, and those the new version is the first
    /// to have. An error is a folder that cannot be copied and put back.
    fn folders_of(&mut self, id: &str, app: &App) -> Result<(Vec<String>, Vec<String>), String> {
        let (root, places) = (self.m.root(), self.m.places()?);
        let had = self.state.current.as_ref().and_then(|p| p.apps.get(id));
        let had = had.cloned();
        let (mut copied, mut new) = (Vec::<String>::new(), Vec::new());
        for (name, f) in app.folders.iter().filter(|(_, f)| f.owner == id) {
            let before = had.as_ref().and_then(|a| a.folders.get(name));
            let state = f.kind == Kind::State || before.is_some_and(|f| f.kind == Kind::State);
            let at = places::find(&root, &places, id, name, f)?;
            if at.recorded {
                if state && before.is_some() {
                    return Err(format!(
                        "The new version may change what {} keeps in {}. That folder is yours, so Daedalus cannot put a copy back there if the new version does not start. {} stays on the version it has.",
                        app.name, at.path, app.name
                    ));
                }
                continue;
            }
            let there =
                self.state.folders.contains_key(&at.path) && self.m.look(&at.path) == Look::Folder;
            match there {
                true if state => copied.push(at.path),
                true => {}
                false => new.push(at.path),
            }
        }
        // One in another comes with it.
        let all = copied.clone();
        copied.retain(|p| !all.iter().any(|over| p.starts_with(&format!("{over}/"))));
        Ok((copied, new))
    }

    /// The copies to make before `plan` runs. An error when there is no room
    /// for them, or one cannot be: nothing was touched then.
    pub(super) fn copies_for(&mut self, plan: &Plan) -> Result<Vec<Copied>, String> {
        let (mut all, mut names) = (Vec::new(), Vec::new());
        for (id, app) in &plan.apps {
            if self
                .had(id)
                .is_some_and(|had| had == super::runner::images(app))
            {
                continue;
            }
            if let Some(why) = self.held.get(id) {
                return Err(nothing_started(why));
            }
            if !self.turns_over(id, app) {
                continue;
            }
            let (folders, new) = self.folders_of(id, app).map_err(|e| nothing_started(&e))?;
            if folders.is_empty() {
                continue;
            }
            let mut bytes = 0;
            for path in &folders {
                bytes += self.weigh(path, COPY)?;
            }
            names.push(app.name.as_str());
            all.push(Copied {
                app: id.clone(),
                id: mint_id(),
                stage: Stage::Making,
                images: self.had(id).unwrap_or_default(),
                folders,
                new,
                bytes,
                at: now_rfc3339(),
            });
        }
        let Some(first) = all.first() else {
            return Ok(all);
        };
        let needs = all.iter().map(|c| c.bytes).sum::<u64>() + KEEP_FREE;
        let free = self.m.room();
        if free.is_none_or(|free| free < needs) && !self.at_once(&first.app.clone()) {
            let found = free.map_or("how much is free could not be read".into(), |free| {
                format!("{} is free", room(free))
            });
            return Err(nothing_started(&format!(
                "The new version may change what {} keeps, so a copy is made first. That takes {} of free disk, and {found}. Make room, and try again.",
                names.join(" and "),
                room(needs)
            )));
        }
        Ok(all)
    }

    /// Whether the disk makes a copy that takes no room: asked of the disk
    /// itself, with a file of a few lines.
    fn at_once(&mut self, app: &str) -> bool {
        let dir = self.copies_dir(app);
        let at = format!("{dir}/try");
        let (one, two) = (format!("{at}/one"), format!("{at}/two"));
        let asked = self
            .podman(&["unshare", "mkdir", "-p", "-m", "700", "--", &dir, &at])
            .and_then(|_| self.podman(&["unshare", "cp", "--", "/etc/passwd", &one]))
            .and_then(|_| self.podman(&["unshare", "cp", "--reflink=always", "--", &one, &two]));
        let _ = self.gone(&at);
        asked.is_ok()
    }

    /// The bytes in a folder.
    pub(super) fn weigh(&mut self, path: &str, limit: Duration) -> Result<u64, String> {
        let ask = words(&["unshare", "du", "-sx", "-B1", "--", path]);
        let said = self.m.podman(&ask, None, limit)?;
        let bytes = said.split_whitespace().next().and_then(|n| n.parse().ok());
        bytes.ok_or("the size of its data was not said".into())
    }

    fn gone(&mut self, path: &str) -> Result<(), String> {
        let args = words(&["unshare", "rm", "-rf", "--one-file-system", "--", path]);
        self.m.podman(&args, None, COPY).map(|_| ())
    }

    /// An app off, and every app that uses its folders: nothing writes there.
    /// `up` makes them again.
    fn still(&mut self, app: &str) -> Result<(), String> {
        let all: BTreeSet<String> = self.who_uses(app);
        let names: Vec<String> = all.iter().map(|id| render::container(id, "")).collect();
        for name in self.ours()? {
            if names.iter().any(|of| name.starts_with(of)) {
                self.remove(&name)?;
            }
        }
        Ok(())
    }

    fn who_uses(&self, app: &str) -> BTreeSet<String> {
        let plans = [&self.state.current, &self.state.next];
        let apps = plans.into_iter().flatten().flat_map(|p| &p.apps);
        let uses = |a: &App| a.folders.values().any(|f| f.owner == app);
        let all = apps.filter(|(id, a)| *id == app || uses(a));
        all.map(|(id, _)| id.clone()).collect()
    }

    /// Make the copies. Written down first, each in a folder of its own: a
    /// `cp` that a killed agent left behind writes into none that counts.
    pub(super) fn copy(&mut self, all: &[Copied]) -> Result<(), String> {
        if all.is_empty() {
            return Ok(());
        }
        self.state.copies.extend_from_slice(all);
        self.save()?;
        let closed: BTreeSet<String> = all.iter().flat_map(|c| self.who_uses(&c.app)).collect();
        if let Some(close) = &self.close {
            close(&closed);
        }
        let made = all.iter().try_for_each(|c| {
            self.still(&c.app)?;
            let dir = self.copies_dir(&c.app);
            for path in &c.folders {
                let to = self.copy_at(c, path);
                let over = to.rsplit_once('/').map_or("", |(over, _)| over);
                let own = format!("{dir}/{}", c.id);
                self.podman(&[
                    "unshare", "mkdir", "-p", "-m", "700", "--", &dir, &own, over,
                ])?;
                let args = ["unshare", "cp", "--archive", "--reflink=auto", "-T", "--"];
                let args = words(&[&args[..], &[path, &to]].concat());
                self.m.podman(&args, None, COPY)?;
            }
            Ok(())
        });
        // On the disk before the new version changes a byte.
        made.and_then(|()| self.m.written())
            .map_err(|e: String| format!("{NO_COPY}: {e}"))?;
        self.turn(Stage::Making, Stage::Trial);
        self.save()
    }

    /// Where the copy of the folder `path` is.
    fn copy_at(&self, c: &Copied, path: &str) -> String {
        let own = places::home(&self.m.root(), &c.app, Kind::State);
        let name = path.strip_prefix(&own).unwrap_or(path);
        format!("{}/{}{name}", self.copies_dir(&c.app), c.id)
    }

    fn turn(&mut self, from: Stage, to: Stage) {
        for c in self.state.copies.iter_mut().filter(|c| c.stage == from) {
            c.stage = to;
        }
    }

    /// How long what just started has to answer, also in words.
    pub(super) fn patience(&self) -> (Duration, &'static str) {
        match self.state.copies.iter().any(|c| c.stage == Stage::Trial) {
            true => (TURNS_OVER, "half an hour"),
            false => (SETTLE, "three minutes"),
        }
    }

    /// The new version runs: its copy is kept a while, and the one before it
    /// goes. Saved by the caller, with the plan that runs now.
    pub(super) fn proven(&mut self) {
        let proven = self.state.copies.iter().filter(|c| c.stage == Stage::Trial);
        let proven: BTreeSet<_> = proven.map(|c| c.app.clone()).collect();
        for c in &mut self.state.copies {
            if c.stage == Stage::Kept && proven.contains(&c.app) {
                c.stage = Stage::Gone;
            }
        }
        self.turn(Stage::Trial, Stage::Kept);
    }

    /// Whatever a change that did not come to its end left, put right before
    /// anything is started: a copy half made goes, and a whole one takes its
    /// place back. An app whose data is not back waits, and is tried again at
    /// the next look; the others run.
    pub(super) fn put_back(&mut self) -> Result<(), String> {
        self.held.clear();
        self.turn(Stage::Making, Stage::Gone);
        self.turn(Stage::Trial, Stage::Back);
        self.save()?;
        for c in self.state.copies.clone() {
            if c.stage != Stage::Back {
                continue;
            }
            let back = self.bring(&c);
            if let Err(why) = back {
                if self.m.stopping() {
                    return Err(why);
                }
                tracing::warn!(app = %c.app, error = %why, "containers: a copy is not back in its place");
                self.held.insert(c.app, format!("Daedalus is putting back what it kept before the update, and is not done: {why}. It is tried again, and the app starts by itself."));
                continue;
            }
            for one in self.state.copies.iter_mut().filter(|one| one.id == c.id) {
                one.stage = Stage::Gone;
            }
            self.save()?;
        }
        self.tidy();
        Ok(())
    }

    /// One copy in the place of what the new version left. Done again from
    /// anywhere: a copy that is not there any more is in its place already.
    fn bring(&mut self, c: &Copied) -> Result<(), String> {
        self.still(&c.app)?;
        for path in &c.folders {
            let (copy, left) = (self.copy_at(c, path), format!("{}~", self.copy_at(c, path)));
            match (self.m.look(&copy), self.m.look(path)) {
                (Look::Folder, there) => {
                    if there != Look::Nothing {
                        self.gone(&left)?;
                        self.podman(&["unshare", "mv", "-T", "--", path, &left])?;
                    }
                    self.podman(&["unshare", "mv", "-T", "--", &copy, path])?;
                }
                (Look::Nothing, Look::Folder) => {}
                _ => return Err(format!("neither {path} nor its copy {copy} can be used")),
            }
            // The new version may have wanted another owner.
            if let Some(made) = self.state.folders.get_mut(path) {
                made.owner = None;
            }
        }
        // What the new version began, and what is made again: neither is of the
        // version that comes back.
        let cache = places::home(&self.m.root(), &c.app, Kind::Cache) + "/";
        let made = self.state.folders.iter();
        let made = made.filter(|(at, _)| at.starts_with(&cache));
        let made: Vec<String> = made.map(|(at, _)| at.clone()).collect();
        for path in c.new.iter().chain(&made) {
            self.gone(path)?;
            self.state.folders.remove(path);
        }
        self.m.written()
    }

    /// Copies nobody needs any more, gone: here, so that a disk that is full
    /// has room before anything starts.
    pub(super) fn tidy(&mut self) {
        let now = epoch_ms(&now_rfc3339());
        for c in &mut self.state.copies {
            if c.stage == Stage::Kept && epoch_ms(&until(c)) < now {
                c.stage = Stage::Gone;
            }
        }
        for c in self.state.copies.clone() {
            if c.stage != Stage::Gone {
                continue;
            }
            let dir = format!("{}/{}", self.copies_dir(&c.app), c.id);
            match self.gone(&dir) {
                Ok(()) => self.state.copies.retain(|one| one.id != c.id),
                Err(e) => {
                    tracing::warn!(app = %c.app, error = %e, "containers: an old copy is not gone");
                }
            }
        }
        if let Err(e) = self.save() {
            tracing::warn!(error = %e, "containers: a copy that is gone is still on the record");
        }
    }

    /// `undo`, with the copies of the apps that need theirs when a person said
    /// `copy`. An old version is never started on what a newer one left.
    pub fn go_back(&mut self, copy: bool) -> Result<(), String> {
        self.recover()?;
        let back = self.state.previous.clone();
        let back = back.ok_or("there is nothing to go back to")?;
        let mut bring = BTreeSet::new();
        for (id, app) in &back.apps {
            let images = super::runner::images(app);
            if self.had(id).is_some_and(|had| had == images)
                || !self.turns_over(id, app)
                || self
                    .folders_of(id, app)
                    .is_ok_and(|(state, _)| state.is_empty())
            {
                continue;
            }
            let name = &app.name;
            match self.copy_of(id).filter(|c| c.images == images) {
                Some(c) if copy => {
                    bring.insert(c.id.clone());
                }
                Some(c) => {
                    return Err(format!(
                        "{name} may have changed what it keeps, and the version before cannot open that. It can go back to the copy of {}; what was saved in it since then is lost. If that is meant: daedalus-agent containers undo with-copy",
                        on(&c.at)
                    ))
                }
                None => {
                    return Err(format!(
                        "{name} may have changed what it keeps, and the version before cannot open that. There is no copy from before, so it stays as it is"
                    ))
                }
            }
        }
        for c in self
            .state
            .copies
            .iter_mut()
            .filter(|c| bring.contains(&c.id))
        {
            c.stage = Stage::Back;
        }
        self.state.previous = None;
        self.now_runs(back.clone());
        self.save()?;
        let touched = self.back(true)?;
        self.settle(&back, &touched)
    }

    /// The newer tested version of an app, with what is done before it comes.
    pub fn newer(&mut self, id: &str, app: &App) -> Option<ContainerNewer> {
        let tested = self.tested.clone();
        let mut newer = Tested(&tested).newer(id, app, self.m.architecture())?;
        if !newer.changes_data || newer.waits.is_some() {
            return Some(newer);
        }
        match self.folders_of(id, app) {
            Err(why) => newer.waits = Some(why),
            Ok((folders, _)) => {
                let now = self.m.now();
                let due = |at| now.duration_since(at) >= WEIGH_AGAIN;
                if self.weighed.get(id).is_none_or(|(at, _)| due(*at)) {
                    let all = folders.iter().map(|path| self.weigh(path, WEIGH).ok());
                    let bytes = all.sum();
                    self.weighed.insert(id.into(), (now, bytes));
                }
                newer.copy = self.weighed[id].1;
            }
        }
        Some(newer)
    }
}

/// What to add to the answer of an update that left a copy.
pub fn said(c: &Copied) -> String {
    format!(" A copy from before is kept until {}.", on(&until(c)))
}
