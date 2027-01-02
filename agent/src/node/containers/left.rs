//! What people brought to an app that is gone, deleted for good: a thing of its
//! own, asked for by that name, and never a part of another (library.rs).
//!
//! **No path is ever sent here.** Whoever asks says the app and its folder; which
//! folder on the disk that is, this computer reads in its own record. It deletes
//! one that Daedalus made and that its app left, and no other: not while an app
//! has anything to do with it, nor one a person chose at the computer.
//!
//! **No link is followed**, on the way to it or in it, and no other disk is
//! entered. What is meant is written down first: a cut goes on at the next start.

use std::time::Duration;

use daedalus_plan::document::Plan;
use daedalus_plan::places::{find, Place, Places};

use super::disks::{made_on, parts};
use super::library::COUNT;
use super::render;
use super::runner::{words, Containers, Look, Machine};
use super::{AppLibrary, ContainersReport};

/// Photos of many years are many files.
const LONG: Duration = Duration::from_secs(6 * 60 * 60);

pub use crate::link::wire::LeftParams as LeftAsk;

impl AppLibrary {
    /// Why it is not deleted now, before the computer looks again.
    fn stays_now(&self) -> Result<(), String> {
        let (name, place) = (&self.name, &self.place);
        if self.runs {
            return Err(in_use(name));
        }
        if !self.left {
            return Err(has_more(name));
        }
        if self.yours {
            return Err(chosen(name, place));
        }
        if self.away {
            return Err(AWAY.into());
        }
        match self.going {
            true => Err("It is being deleted already.".into()),
            false => Ok(()),
        }
    }
}

impl ContainersReport {
    /// What is left of `app` under this name, when it can be deleted.
    pub fn may_delete(&self, LeftAsk { app, folder }: &LeftAsk) -> Result<&AppLibrary, String> {
        let its = |l: &&AppLibrary| l.app == *app && l.folder == *folder;
        let found = self.libraries.iter().find(its).ok_or(NOTHING)?;
        found.stays_now().map(|()| found)
    }
}

impl super::ContainersHub {
    /// Taken, when it can be; how it goes is in the report.
    pub fn delete_left(&self, ask: LeftAsk) -> Result<(), String> {
        let report = self.get().ok_or(NOTHING)?;
        report.may_delete(&ask)?;
        self.ask(super::Ask::Left(ask)).map(drop)
    }
}

const NOTHING: &str = "It is not there any more.";
const AWAY: &str = "Its disk is not connected. Connect it and try again.";

fn in_use(name: &str) -> String {
    format!("{name} uses it. Delete {name} and its data first.")
}
fn has_more(name: &str) -> String {
    format!("All that {name} kept is still there, and needs it. Delete its data first.")
}
fn chosen(name: &str, place: &str) -> String {
    format!("Somebody chose that folder for {name} at the computer, so Daedalus does not delete it. It is {place}.")
}

/// Where a folder Daedalus made is, and what it is in.
struct Own {
    path: String,
    /// The disk's own place; None on the apps' own disk.
    on: Option<String>,
}

impl<M: Machine> Containers<M> {
    /// The place written down for `folder` of `app`, when it is of `path`.
    fn place_of(places: &Places, (app, folder, path): (&str, &str, &str)) -> Option<Place> {
        let place = places.get(app).and_then(|its| its.get(folder));
        place.filter(|p| render::overlap(&p.at, path)).cloned()
    }

    fn inside_ours(&self, path: &str) -> bool {
        path.starts_with(&format!("{}/", self.m.root()))
    }

    /// Whether Daedalus made this library, and no person chose its folder.
    pub(super) fn is_ours(&self, l: &LeftAsk, path: &str, place: Option<&Place>) -> bool {
        match place {
            None => self.inside_ours(path),
            Some(p) => {
                p.at == path && p.disk.is_some() && made_on(path, &l.app, &l.folder).is_some()
            }
        }
    }

    /// The folder to delete, or why it stays. Everything is looked at anew.
    fn may_go(&mut self, ask: &LeftAsk) -> Result<Own, String> {
        let its = |l: &super::Library| l.app == ask.app && l.folder == ask.folder;
        let found = self.state.libraries.iter().find(|(_, l)| its(l));
        let (path, l) = found.map(|(p, l)| (p.clone(), l.clone())).ok_or(NOTHING)?;
        if self.runs(&l.app) {
            return Err(in_use(&l.name));
        }
        if !l.left {
            return Err(has_more(&l.name));
        }
        let places = self.m.places()?;
        if let Some(name) = self.who_has(&places, &l.app, &path) {
            return Err(format!("{name} uses it. It stays while it does."));
        }
        let place = Self::place_of(&places, (&l.app, &l.folder, &path));
        if !self.is_ours(ask, &path, place.as_ref()) {
            return Err(chosen(&l.name, &self.m.where_is(&path)));
        }
        let on = place
            .as_ref()
            .and_then(|p| made_on(&p.at, &l.app, &l.folder));
        let on = on.map(String::from);
        if place.is_some_and(|p| self.m.disk(&path) != p.disk) {
            return Err(AWAY.into());
        }
        // Also a link on the way to it is none of ours.
        if let Look::Other(what) = self.m.look(&path) {
            return Err(format!("{path} {what}, so it is left as it is."));
        }
        if let Some(at) = self.m.mounted_in(&path) {
            return Err(format!(
                "Another disk is connected at {at}, in that folder. Disconnect it first."
            ));
        }
        Ok(Own { path, on })
    }

    /// Who else has to do with `path`: an app that runs or may come back, one
    /// whose folder was put there, or what another one left.
    fn who_has(&self, places: &Places, app: &str, path: &str) -> Option<String> {
        let root = self.m.root();
        let s = &self.state;
        let plans = [&s.current, &s.next, &s.previous].into_iter().flatten();
        for (id, a) in plans.flat_map(|p: &Plan| &p.apps) {
            let all = a.folders.iter();
            let mut all = all.filter_map(|(name, f)| find(&root, places, id, name, f).ok());
            if all.any(|f| render::overlap(&f.path, path)) {
                return Some(a.name.clone());
            }
        }
        let others = places.iter().filter(|(id, _)| *id != app);
        for (id, its) in others {
            if its.values().any(|p| render::overlap(&p.at, path)) {
                return Some(id.clone());
            }
        }
        let others = s.libraries.iter().filter(|(at, _)| *at != path);
        let mut its = others.filter(|(at, _)| render::overlap(at, path));
        its.next().map(|(_, l)| l.name.clone())
    }

    /// What an app that is gone left in `folder`, deleted for good.
    pub(super) fn delete_left(&mut self, ask: &LeftAsk) -> Result<String, String> {
        let own = self.may_go(ask)?;
        let name = self.state.libraries[&own.path].name.clone();
        self.marked(&own.path, true, None)?;
        match self.take_away(ask, &own) {
            Ok(()) => {
                self.forgotten(ask, &own.path)?;
                Ok(format!("What people brought to {name} is deleted."))
            }
            Err(why) => {
                let why = format!("Not all of it was deleted. {why}")
                    .trim_end()
                    .to_owned();
                self.marked(&own.path, false, Some(why.clone()))?;
                Err(why)
            }
        }
    }

    fn marked(&mut self, path: &str, going: bool, stays: Option<String>) -> Result<(), String> {
        let size = stays.as_ref().map(|_| self.weigh(path, COUNT).ok());
        if let Some(l) = self.state.libraries.get_mut(path) {
            (l.going, l.stays) = (going, stays);
            l.size = size.unwrap_or(l.size);
        }
        self.save()
    }

    /// As the apps' own user, whose files they are.
    fn take_away(&mut self, ask: &LeftAsk, Own { path, on }: &Own) -> Result<(), String> {
        if self.m.look(path) == Look::Nothing {
            return Ok(());
        }
        // What holds it on another disk is not that user's, so the folder itself
        // is taken away after, and only when it is empty.
        let gone = match on {
            None => words(&["unshare", "rm", "-rf", "--one-file-system", "--", path]),
            Some(_) => words(&[
                "unshare",
                "find",
                path,
                "-mindepth",
                "1",
                "-xdev",
                "-delete",
            ]),
        };
        self.m.podman(&gone, None, LONG)?;
        if let Some(top) = on {
            self.m.unmake_on(top, parts(&ask.app, &ask.folder));
        } else if let Some((over, _)) = path.rsplit_once('/') {
            // What held all of the app's, once it is empty.
            let _ = self.podman(&["unshare", "rmdir", "--", over]);
        }
        match self.m.look(path) {
            Look::Nothing => Ok(()),
            // The list says where it is.
            _ => Err(String::new()),
        }
    }

    /// It is gone, and nothing here speaks of it any more. Its place first: a
    /// record of something to delete, whose place is gone, is done (`finish_left`).
    fn forgotten(&mut self, LeftAsk { app, folder }: &LeftAsk, path: &str) -> Result<(), String> {
        let mut places = self.m.places()?;
        if Self::place_of(&places, (app, folder, path)).is_some() {
            if let Some(its) = places.get_mut(app) {
                its.remove(folder);
            }
            places.retain(|_, its| !its.is_empty());
            self.m.save_places(&places)?;
        }
        let inside = format!("{path}/");
        (self.state.folders).retain(|at, _| at != path && !at.starts_with(&inside));
        self.state.libraries.remove(path);
        self.save()
    }

    /// Go on with what a cut stopped.
    pub(super) fn finish_left(&mut self) -> Result<(), String> {
        let all = self.state.libraries.iter().filter(|(_, l)| l.going);
        let all: Vec<_> = all.map(|(p, l)| (p.clone(), l.clone())).collect();
        for (path, l) in all {
            let ask = LeftAsk {
                app: l.app,
                folder: l.folder,
            };
            let places = self.m.places()?;
            let place = Self::place_of(&places, (&ask.app, &ask.folder, &path));
            if place.is_none() && !self.inside_ours(&path) {
                self.forgotten(&ask, &path)?;
            } else if let Err(why) = self.delete_left(&ask) {
                // It was not begun again: a person asks for it once more.
                let said = self
                    .state
                    .libraries
                    .get(&path)
                    .and_then(|l| l.stays.clone());
                self.marked(&path, false, said.or(Some(why)))?;
            }
        }
        Ok(())
    }

    /// The app works with its other folder; the one it had is kept beside it.
    pub(super) fn other(&mut self, app: &str) -> Result<(), String> {
        let name = self.called(app).to_string();
        if !self.m.beside().iter().any(|b| b.app == app) {
            return Err(format!("There is no other folder of {name} here."));
        }
        let plan = self.state.current.as_ref();
        let runs = plan.and_then(|p| p.apps.get(app)).map(|a| a.runs.keys());
        let all: Vec<_> = (runs.into_iter().flatten())
            .map(|run| render::container(app, run))
            .collect();
        for one in all {
            if self.ours()?.contains(&one) {
                self.remove(&one)?;
            }
        }
        // It starts again either way.
        let did = self.m.other(app);
        self.keep().and(did)
    }
}
