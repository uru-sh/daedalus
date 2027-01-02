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
//! then people wrote in the new one. A person can (`go_back`), app by app.

use super::render;
use super::runner::{in_words, nothing_started, words, Containers, Look, Machine, SETTLE};
use super::state::{nothing, Copied, Stage};
use super::tested::Tested;
use super::{ContainerNewer, ContainersReport};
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

    /// The version a copy is of, where that is known.
    pub fn version_of(&self, c: &Copied) -> Option<String> {
        Tested(&self.tested).version(&c.app, c.was.as_ref()?)
    }

    /// A copy, in words.
    fn called_copy(&self, c: &Copied) -> String {
        let of = self.version_of(c);
        let of = of.map_or(String::new(), |v| format!(", of version {v}"));
        format!("the copy of {}{of}", on(&c.at))
    }

    /// That not all of a copy is there, or in its place already: a move leaves
    /// what it replaced beside it, so without that nothing was moved.
    fn missing(&mut self, c: &Copied) -> Option<String> {
        for path in &c.folders {
            let at = self.copy_at(c, path);
            if self.m.look(&at) != Look::Folder && self.m.look(&format!("{at}~")) != Look::Folder {
                let made = on(&c.at);
                return Some(format!("The copy of {made} is not there any more ({at})."));
            }
        }
        None
    }

    /// What to run to go back to the copy `c`: this app at the version it is of.
    fn back_of(&mut self, c: &Copied, name: &str) -> Result<App, String> {
        let stays = format!("{name} stays as it is.");
        if let Some(why) = self.missing(c) {
            return Err(format!("{why} {stays}"));
        }
        let Some(was) = c.was.clone() else {
            return Err(format!(
                "It is not known which version of {name} opens that copy. {stays}"
            ));
        };
        // The copy goes where the folder was. A version that has it elsewhere
        // by now would start on what the newer one left there.
        let (root, places) = (self.m.root(), self.m.places()?);
        for (folder, f) in was.folders.iter().filter(|(_, f)| f.owner == c.app) {
            let now = places::find(&root, &places, &c.app, folder, f)?;
            let was = format!("{}/{folder}", places::home(&root, &c.app, f.kind));
            let copied = c.folders.iter().any(|p| render::overlap(p, &was));
            if now.recorded && (copied || f.kind == Kind::State) {
                return Err(format!(
                    "{name} keeps its data in {} now, and the copy is from before that. {stays}",
                    now.path
                ));
            }
        }
        Ok(was)
    }

    /// The app whose `state` folder `app` writes in, if one is: its data is
    /// not `app`'s, so none of it is copied or put back for `app`.
    fn writes_in<'a>(id: &str, app: &'a App) -> Option<&'a str> {
        let mut mounts = app.runs.values().flat_map(|r| &r.mounts);
        mounts.find_map(|m| {
            let name = m.folder.as_ref().filter(|_| !m.read_only)?;
            let f = app.folders.get(name)?;
            let lent = f.owner != id && f.person().is_none() && f.kind == Kind::State;
            lent.then_some(f.owner.as_str())
        })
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
        if let Some(owner) = Self::writes_in(id, app).filter(|_| self.had(id).is_some()) {
            return Err(format!(
                "The new version may change what {} keeps, which {} writes in too, so no copy can be put back if it does not start. {} stays on the version it has.",
                self.called(owner), app.name, app.name
            ));
        }
        let (root, places) = (self.m.root(), self.m.places()?);
        let had = self.state.current.as_ref().and_then(|p| p.apps.get(id));
        let had = had.cloned();
        let (mut copied, mut new) = (Vec::<String>::new(), Vec::new());
        for (name, f) in app.folders.iter().filter(|(_, f)| f.owner == id) {
            let before = had.as_ref().and_then(|a| a.folders.get(name));
            let state = f.kind == Kind::State || before.is_some_and(|f| f.kind == Kind::State);
            let at = places::find(&root, &places, id, name, f)?;
            if at.recorded {
                if state && self.had(id).is_some() {
                    return Err(format!(
                        "The new version may change what {} keeps in {}. That folder is yours, so Daedalus cannot put a copy back there if the new version does not start. {} stays on the version it has.",
                        app.name, at.path, app.name
                    ));
                }
                continue;
            }
            if let Some(disk) = self.m.mounted_in(&at.path).filter(|_| state) {
                return Err(format!(
                    "Another disk is connected at {disk}, in what {} keeps, so no copy can be made. Disconnect it, and try again.",
                    app.name
                ));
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
        match self.state.unread.clone().filter(|_| !copied.is_empty()) {
            Some(why) => Err(why),
            None => Ok((copied, new)),
        }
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
                bytes += self.weigh(path, COPY).map_err(|e| {
                    let why = "could not all be read, so no copy can be made";
                    nothing_started(&format!("What {} keeps {why}: {e}.", app.name))
                })?;
            }
            names.push(app.name.as_str());
            all.push(Copied {
                app: id.clone(),
                id: mint_id(),
                stage: Stage::Making,
                was: self.was(id, app),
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

    /// The app as it was here before `app`. One that left is known by its
    /// images alone.
    fn was(&self, id: &str, app: &App) -> Option<App> {
        let now = self.state.current.as_ref().and_then(|p| p.apps.get(id));
        now.cloned().or_else(|| {
            let (mut was, had) = (app.clone(), self.had(id)?);
            for (run, r) in &mut was.runs {
                r.image = had.get(run)?.clone();
            }
            Some(was)
        })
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
    pub(super) fn still(&mut self, app: &str) -> Result<(), String> {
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
        made.and_then(|()| self.m.written())?;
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
        // First: what half a copy took may be the room the record needs.
        self.tidy();
        self.save()?;
        for c in self.state.copies.clone() {
            if c.stage != Stage::Back {
                continue;
            }
            if let Some(why) = self.missing(&c) {
                let name = self.called(&c.app);
                let why = format!("{why} {name} stays off: the version before cannot open what the newer one left. Bring the copy back there, and the app starts by itself.");
                self.held.insert(c.app, why);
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
            // What it replaced goes only once this is on the disk: a cut finds
            // by it that the copy is in its place.
            self.note(|r| {
                for one in r.state.copies.iter_mut().filter(|one| one.id == c.id) {
                    one.stage = Stage::Gone;
                }
            })?;
        }
        self.tidy();
        self.save()
    }

    /// One copy in the place of what the new version left, which goes beside it
    /// first. Done again from anywhere: that says how far it was (`missing`).
    fn bring(&mut self, c: &Copied) -> Result<(), String> {
        self.still(&c.app)?;
        for path in &c.folders {
            let (copy, left) = (self.copy_at(c, path), format!("{}~", self.copy_at(c, path)));
            match (self.m.look(&copy), self.m.look(path)) {
                (Look::Folder, there) => {
                    if there != Look::Nothing {
                        self.gone(&left)?;
                        self.podman(&["unshare", "mv", "-T", "--", path, &left])?;
                    } else if self.m.look(&left) == Look::Nothing {
                        self.podman(&["unshare", "mkdir", "-p", "--", &left])?;
                    }
                    self.podman(&["unshare", "mv", "-T", "--", &copy, path])?;
                }
                (Look::Nothing, Look::Folder) => {}
                _ => return Err(format!("neither {path} nor its copy {copy} can be used")),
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
    /// has room before anything starts. The caller saves.
    pub(super) fn tidy(&mut self) {
        let now = epoch_ms(&now_rfc3339());
        let mut old = false;
        for c in &mut self.state.copies {
            if c.stage == Stage::Kept && epoch_ms(&until(c)) < now {
                (c.stage, old) = (Stage::Gone, true);
            }
        }
        // Written down first: half a copy is none to go back to. On a full
        // disk its room comes first.
        if let Some(e) = old.then(|| self.save().err()).flatten() {
            tracing::warn!(error = %e, "containers: an old copy goes");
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
    }

    /// `undo`: one app as it was before the last change here, on what it keeps
    /// now, or with `copy` as it was when its copy was made, *with* the copy. No
    /// other app is touched. An old version is never started on what a newer one
    /// left.
    pub fn go_back(&mut self, id: &str, copy: bool) -> Result<(), String> {
        self.recover()?;
        let mut plan = self.state.current.clone().unwrap_or_else(|| nothing(""));
        let now = plan.apps.get(id).cloned();
        let was = self.state.previous.as_ref();
        let was = was.and_then(|p| p.apps.get(id)).cloned();
        let name = now.as_ref().or(was.as_ref());
        let name = name.map_or(id.to_string(), |a| a.name.clone());
        let kept = self.copy_of(id).cloned();
        let to = if copy {
            let Some(c) = &kept else {
                let no = format!("There is no copy of what {name} kept.");
                return Err(self.state.unread.clone().unwrap_or(no));
            };
            if now.is_none() {
                return Err(format!(
                    "{name} is off this computer. Put it on again first: {} is kept until {}.",
                    self.called_copy(c),
                    on(&until(c))
                ));
            }
            self.back_of(c, &name)?
        } else {
            self.on_what_is_there(id, &name, now.as_ref(), was, kept.as_ref())?
        };
        plan.apps.insert(id.into(), to.clone());
        let mut previous = self.state.previous.clone();
        let before = || previous.as_ref()?.home_of(id);
        // Its parts may be others than the ones that ran.
        let number = plan.home_of(id).or_else(before).unwrap_or(1);
        plan.lives(id, number);
        if let Some(before) = &mut previous {
            if plan.machine.is_empty() {
                plan.machine = before.machine.clone();
            }
            // Each other app of that change can still go back.
            before.apps.insert(id.into(), to.clone());
            before.lives(id, number);
        }
        let no = render::refusals(&plan, &self.m.root(), &self.m.places()?);
        if !no.is_empty() {
            return Err(nothing_started(&format!("{}.", no.join("; "))));
        }
        self.answered = None;
        if now.is_none() {
            // It comes, as any other. Room is not asked for: going back is never
            // refused for that.
            self.more(&plan)
                .map_err(|why| nothing_started(&format!("{why}.")))?;
            if let Err(why) = self.follow(&plan) {
                let back = self.back(true).map(|_| self.others_back());
                let not = back.err().or(self.not_back());
                let not = not.unwrap_or("What ran before runs again.".into());
                return Err(format!("{name} stays off. {why}. {not}"));
            }
        }
        self.note(|r| {
            for c in &mut r.state.copies {
                if copy && c.app == id && c.stage == Stage::Kept {
                    c.stage = Stage::Back;
                }
            }
            r.state.previous = previous.filter(|p| p.apps != plan.apps);
            r.now_runs(plan.clone());
            r.goes_on();
        })
        .map_err(|e| format!("{name} stays as it is: {e}."))?;
        let up = self
            .back(true)
            .and_then(|touched| self.settle(&plan, &touched));
        self.others_back();
        if let Some(why) = self.held.get(id) {
            return Err(format!("{name} is not back yet. {why}"));
        }
        let Err(why) = up else { return Ok(()) };
        let why = in_words(id, &to, why);
        if self
            .state
            .copies
            .iter()
            .any(|c| c.app == id && c.stage == Stage::Back)
        {
            return Err(format!("{name} is not back yet. It is tried again: {why}."));
        }
        let back = match kept.filter(|_| copy) {
            Some(c) => format!(
                "has what it kept in {}, and what was saved in it since then is gone",
                self.called_copy(&c)
            ),
            None => "is the version before again".into(),
        };
        Err(format!(
            "{name} {back}. But not all runs, and it is tried again: {why}."
        ))
    }

    /// The app `was` as it ran before, when it opens what `now` left.
    fn on_what_is_there(
        &mut self,
        id: &str,
        name: &str,
        now: Option<&App>,
        was: Option<App>,
        kept: Option<&Copied>,
    ) -> Result<App, String> {
        let price = |c: &Copied| {
            format!(
                "It can go back to {}; what was saved in it since then is lost. If that is meant: {} containers undo {id} with-copy",
                self.called_copy(c),
                crate::called::mine().service
            )
        };
        let unread = self.state.unread.clone();
        let Some(was) = was.filter(|was| now != Some(was)) else {
            let none = "Its last change was not the last one here.".into();
            let what = kept.map_or(unread.unwrap_or(none), price);
            return Err(format!("{name} has nothing to go back to. {what}"));
        };
        let images = super::runner::images(&was);
        let opens = match now {
            Some(now) => Tested(&self.tested).opens_again(id, &images, now),
            None => self.had(id).map_or(unread.is_none(), |had| had == images),
        };
        let price = kept.map(price);
        if opens || matches!(self.folders_of(id, &was), Ok((state, _)) if state.is_empty()) {
            return Ok(was);
        }
        let none = "There is no copy from before, so it stays as it is".into();
        let what = price.or(unread).unwrap_or(none);
        Err(format!("{name} may have changed what it keeps, and the version before cannot open that. {what}"))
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

impl ContainersReport {
    /// What to know before the app `id` is updated, when a copy is made first.
    pub fn copy_first(&self, id: &str) -> Option<String> {
        let app = self.apps.iter().find(|a| a.id == id)?;
        let (name, newer) = (&app.name, app.newer.as_ref()?);
        if !newer.changes_data || newer.waits.is_some() {
            return None;
        }
        let size = newer.copy.map_or("as much as it keeps".into(), room);
        Some(format!("The new version may change what {name} has kept, so a copy is made first. It may take {size} of free disk, and the larger it is the longer. {name} is closed until the new version answers."))
    }
}
