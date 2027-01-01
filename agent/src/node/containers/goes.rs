//! One app leaves this computer, and what it kept with it if a person says
//! that too. Both words are asked for by name: without the second, the data
//! stays where it is and the app finds it when it comes back.
//!
//! What goes with the data: the app's folders in the Daedalus folder with the
//! copy an update left there, its
//! secrets and their notes, its networks, and its images no other app uses.
//! An app whose folder the home has no more leaves its data and its secrets,
//! and nothing else (`forget`).
//! A library stays where it is, here too (library.rs).
//! A folder a person picked is not Daedalus's: only the record of where it is
//! goes, and that of a library stays.
//! It is written down first, so a cut anywhere is finished at the next look
//! (`recover`).

use std::collections::{BTreeMap, BTreeSet};

use super::needs_mb;
use super::render;
use super::runner::{images, Containers, Look, Machine};
use super::state::{nothing, Removing};
use crate::remove::room;
use daedalus_plan::document::{Kind, Plan};
use daedalus_plan::places;
use std::time::Duration;

/// A big folder takes its time.
const WIPE: Duration = Duration::from_secs(60 * 60);

impl<M: Machine> Containers<M> {
    /// What an app has in the Daedalus folder: what it keeps, and what it
    /// makes again. Only names that were checked become a path.
    fn own_folders(&self, app: &str) -> Result<[String; 2], String> {
        if app.contains('/') || !render::path(&format!("/{app}")) {
            return Err(format!("{app} is not an app"));
        }
        let root = self.m.root();
        Ok([Kind::State, Kind::Cache].map(|kind| places::home(&root, app, kind)))
    }

    pub(super) fn runs(&self, app: &str) -> bool {
        let plan = self.state.current.as_ref();
        plan.is_some_and(|p| p.apps.contains_key(app))
    }

    /// The images an app has here, or had when it left what it kept here.
    pub(super) fn had(&self, id: &str) -> Option<BTreeMap<String, String>> {
        let now = self.state.current.as_ref().and_then(|p| p.apps.get(id));
        let now = now.map(images);
        now.or_else(|| self.state.moved.get(id).cloned())
    }

    /// `plan` runs from now on. Of an app that leaves, and what it kept does
    /// not, it is noted what can open that.
    pub(super) fn now_runs(&mut self, plan: Plan) {
        for (id, app) in self.state.current.take().into_iter().flat_map(|p| p.apps) {
            let state =
                |f: &daedalus_plan::document::Folder| f.owner == id && f.kind == Kind::State;
            let kept = self.state.folders.values().any(|made| made.app == id)
                || app.folders.values().any(state);
            if kept && !plan.apps.contains_key(&id) {
                self.state.moved.insert(id, images(&app));
            }
        }
        self.state.current = Some(plan);
    }

    /// The apps that are gone and whose data is still here.
    pub fn kept(&mut self) -> Vec<String> {
        let mut all: BTreeSet<String> = self.m.with_secrets().into_iter().collect();
        let made = self.state.folders.values().map(|made| &made.app);
        all.extend(made.filter(|app| self.state.keeps(app)).cloned());
        all.retain(|app| !self.runs(app));
        all.into_iter().collect()
    }

    /// The apps that do not run and left more than their data.
    pub(super) fn leaves(&self) -> Vec<String> {
        let root = self.m.root();
        let cache = |app: &str| places::home(&root, app, Kind::Cache) + "/";
        let made = self.state.folders.iter();
        let made = made.filter(|(at, made)| at.starts_with(&cache(&made.app)));
        let before = self.state.previous.iter().flat_map(|p| p.apps.keys());
        let all = made.map(|(_, made)| &made.app).chain(before);
        let all: BTreeSet<&String> = all.filter(|app| !self.runs(app)).collect();
        all.into_iter().cloned().collect()
    }

    /// The home has no such app any more: what it can make again goes, and
    /// its images. Its data waits for it.
    pub(super) fn let_go(&mut self, app: &str) -> Result<(), String> {
        let [_, cache] = self.own_folders(app)?;
        if self.runs(app) {
            return Err(format!("{app} runs, so nothing of it was removed"));
        }
        self.no_way_back(app)?;
        self.stands(app, std::slice::from_ref(&cache))?;
        self.clear(app, &cache)?;
        self.save()
    }

    /// Why one of these folders of it cannot go, if so: nothing is stopped then.
    fn stands(&mut self, app: &str, dirs: &[String]) -> Result<(), String> {
        for dir in dirs {
            let user = self
                .state
                .current
                .iter()
                .flat_map(|p| &p.apps)
                .find(|(id, a)| {
                    let uses = |name: &String, f| {
                        let places = BTreeMap::new();
                        daedalus_plan::places::find(&self.m.root(), &places, id, name, f)
                            .is_ok_and(|found| render::overlap(&found.path, dir))
                    };
                    *id != app && a.folders.iter().any(|(name, f)| uses(name, f))
                });
            if let Some((_, a)) = user {
                return Err(format!(
                    "{} uses a folder of it: remove that one first, or keep the data",
                    a.name
                ));
            }
            if let Look::Other(what) = self.m.look(dir) {
                return Err(format!("{dir} {what}, so it is left as it is"));
            }
            if let Some(at) = self.m.mounted_in(dir) {
                return Err(format!(
                    "another disk is connected at {at}, in its folder: disconnect it first"
                ));
            }
        }
        Ok(())
    }

    /// The bytes an app keeps here beside its libraries, by folder.
    fn sizes(&mut self, app: &str) -> Result<Vec<(String, u64)>, String> {
        let mut all = Vec::new();
        for dir in self.own_folders(app)? {
            if self.m.look(&dir) == Look::Nothing {
                continue;
            }
            let mut bytes = self.weigh(&dir, WIPE)?;
            for path in self.state.libraries_in(app, Some(&dir)) {
                if self.m.look(&path) != Look::Nothing {
                    bytes = bytes.saturating_sub(self.weigh(&path, WIPE)?);
                }
            }
            all.push((dir, bytes));
        }
        Ok(all)
    }

    /// What of an app is here and what would become of it, in words. Nothing
    /// is changed.
    pub fn goes(&mut self, app: &str) -> Result<String, String> {
        self.here(app)?;
        let sizes = self.sizes(app)?;
        let mut said = match sizes.iter().map(|(_, bytes)| bytes).sum::<u64>() {
            _ if sizes.is_empty() => "It has no data here.".to_string(),
            bytes => {
                let mut at: Vec<_> = sizes.iter().map(|(at, _)| self.m.where_is(at)).collect();
                at.dedup();
                format!("Its data is {} {}.", room(bytes), at.join(" and "))
            }
        };
        if self.m.with_secrets().iter().any(|a| a == app) {
            said += " It has passwords and keys of its own, which go with its data.";
        }
        said += &self.libraries_said(app);
        for at in self.picked(app)? {
            said += &format!(" {at} is yours and stays in either case.");
        }
        if self.others_wait(app) {
            said += " Your other apps here are away for a minute or more when it goes.";
        }
        let dirs = self.own_folders(app)?;
        if let Err(why) = self.stands(app, &dirs) {
            said += &format!(" Its data cannot go now: {why}.");
        }
        Ok(said)
    }

    /// A Mac has less to give once `app` left, and starts the others again.
    fn others_wait(&self, app: &str) -> bool {
        let Some(plan) = &self.state.current else {
            return false;
        };
        let mb = plan.apps.get(app).map_or(0, needs_mb);
        plan.apps.keys().any(|id| id != app) && self.memory().is_some_and(|m| m.shrinks(mb))
    }

    fn here(&mut self, app: &str) -> Result<(), String> {
        self.own_folders(app)?;
        let has = self.kept().iter().any(|a| a == app);
        if has || self.runs(app) || !self.state.libraries_in(app, None).is_empty() {
            return Ok(());
        }
        Err(format!("{app} is not on this computer"))
    }

    /// The folders a person picked for it.
    fn picked(&mut self, app: &str) -> Result<Vec<String>, String> {
        let places = self.m.places()?;
        let own = places.get(app).into_iter().flat_map(|f| f.values());
        Ok(own.map(|p| p.at.clone()).collect())
    }

    /// Take an app off this computer. What became of it, in words.
    pub fn remove_app(&mut self, app: &str, data: bool) -> Result<String, String> {
        self.here(app)?;
        if !data && !self.runs(app) {
            return Err(format!("{app} does not run here, and its data was kept"));
        }
        let plans = [&self.state.current, &self.state.previous];
        let name = plans.into_iter().flatten().find_map(|p| p.apps.get(app));
        let name = name.map_or(app.to_string(), |a| a.name.clone());
        let picked = self.picked(app)?;
        if data {
            let dirs = self.own_folders(app)?;
            self.stands(app, &dirs)?;
        }
        self.state.removing = Some(Removing {
            app: app.into(),
            data,
        });
        self.save()?;
        self.finish_removing()?;
        let mut said = if data {
            format!("{name} is gone, and its data with it.") + &self.libraries_said(app)
        } else {
            let [keeps, _] = self.own_folders(app)?;
            let at = self.m.where_is(&keeps);
            format!("{name} is gone. Its data is {at}: install it again and it is there.")
        };
        for at in picked {
            said += &format!(" {at} is yours and was not touched.");
        }
        Ok(said)
    }

    /// Go on with a removal, from wherever it was. True when there was one.
    pub(super) fn finish_removing(&mut self) -> Result<bool, String> {
        let Some(Removing { app, data }) = self.state.removing.clone() else {
            return Ok(false);
        };
        self.m.left(&app)?;
        if self.runs(&app) {
            let was = self.state.current.clone().unwrap_or_else(|| nothing(""));
            let mut plan = was.clone();
            plan.apps.remove(&app);
            self.now_runs(plan);
            self.state.previous = Some(was);
        }
        if data {
            // Going back to it would start it on nothing.
            let has = |p: &Plan| p.apps.contains_key(&app);
            self.state.previous = self.state.previous.take().filter(|p| !has(p));
        }
        self.save()?;
        if let Some(plan) = self.state.current.clone() {
            self.prune(&plan)?;
        }
        if data {
            self.wipe(&app)?;
        }
        self.smaller();
        self.state.removing = None;
        self.save()?;
        Ok(true)
    }

    /// One of an app's own folders and all in it but its libraries, gone.
    fn clear(&mut self, app: &str, dir: &str) -> Result<(), String> {
        if self.m.look(dir) != Look::Nothing {
            if self.clear_around(app, dir, WIPE)? {
                return Ok(());
            }
            // As the apps' own user, whose files they are: a link an app
            // left in it is removed, and never followed.
            let gone = ["unshare", "rm", "-rf", "--one-file-system", "--", dir];
            self.m
                .podman(&gone.map(String::from), None, WIPE)
                .map_err(|e| format!("not all of {dir} is gone: {e}"))?;
            // What holds every app's, once it is empty; it stays while it is not.
            let over = dir.rsplit_once('/').map_or("", |(over, _)| over);
            let _ = self.podman(&["unshare", "rmdir", "--", over]);
        }
        let inside = format!("{dir}/");
        (self.state.folders).retain(|at, _| at != dir && !at.starts_with(&inside));
        Ok(())
    }

    /// An app that is off, and all it kept, gone.
    pub(super) fn delete(&mut self, app: &str) -> Result<(), String> {
        // Nothing goes back to an app whose data is gone.
        self.no_way_back(app)?;
        self.wipe(app)
    }

    /// The plan before this one goes when it names `app`, and with it the
    /// images nobody else uses.
    fn no_way_back(&mut self, app: &str) -> Result<(), String> {
        let had = self.state.previous.as_ref();
        if had.is_some_and(|p| p.apps.contains_key(app)) {
            self.state.previous = None;
            self.save()?;
            if let Some(plan) = self.state.current.clone() {
                self.prune(&plan)?;
            }
        }
        Ok(())
    }

    /// Everything an app that is off kept here.
    pub(super) fn wipe(&mut self, app: &str) -> Result<(), String> {
        let dirs = self.own_folders(app)?;
        self.stands(app, &dirs)?;
        dirs.iter().try_for_each(|dir| self.clear(app, dir))?;
        self.m
            .forget_secrets(app)
            .map_err(|e| format!("its passwords and keys are not gone: {e}"))?;
        let mut places = self.m.places()?;
        let was = places.clone();
        if let Some(its) = places.get_mut(app) {
            // Installed again it is looked for there.
            let libraries = self.state.libraries_in(app, None);
            its.retain(|_, p| libraries.iter().any(|at| render::overlap(at, &p.at)));
        }
        places.retain(|_, its| !its.is_empty());
        if places != was {
            self.m.save_places(&places)?;
        }
        self.libraries_stay(app);
        self.state.moved.remove(app);
        self.state.copies.retain(|c| c.app != app);
        self.held.remove(app);
        self.save()
    }
}
