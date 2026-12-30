//! What an app keeps and needs at hand before it starts: its folders, here or
//! where a person put them, and its secrets.
//!
//! A folder kept elsewhere is only looked at, and a secret that was made here
//! and is gone is not made again: its app waits, and says why.

use super::render;
use super::runner::{Containers, Look, Machine};
use super::state::{Copied, Made, Stage};
use daedalus_plan::document::{App, Folder, Plan, Source};
use daedalus_plan::places::{self, Found, Place};
use std::collections::BTreeMap;

impl<M: Machine> Containers<M> {
    /// Why a folder kept elsewhere cannot be used now, in a person's words;
    /// true when only that person can put it right, not a disk's return.
    pub(super) fn elsewhere(
        &mut self,
        app: &App,
        name: &str,
        f: &Folder,
        at: &Found,
    ) -> Option<(bool, String)> {
        let path = at.path.as_str();
        if at.disk.is_some() && self.m.disk(path) != at.disk {
            return Some((
                false,
                format!(
                    "Waiting for the disk with {path}. Connect it, and the app starts by itself."
                ),
            ));
        }
        match self.m.look(path) {
            Look::Folder => {}
            Look::Nothing if at.disk.is_some() => {
                return Some((
                    false,
                    format!(
                        "The disk is here, but the folder {path} is not on it. Put it back, and the app starts by itself."
                    ),
                ))
            }
            Look::Nothing => {
                return Some((
                    true,
                    format!("The folder {path} is not there. Put it back, and the app starts by itself."),
                ))
            }
            Look::Other(what) => return Some((true, format!("{path} {what}."))),
        }
        let mut mounts = app.runs.values().flat_map(|r| &r.mounts);
        let writes = mounts.any(|m| m.folder.as_deref() == Some(name) && !m.read_only);
        let (user, group) = render::owner(f);
        let asked = self.podman(&[
            "unshare",
            "setpriv",
            &format!("--reuid={user}"),
            &format!("--regid={group}"),
            "--clear-groups",
            "--",
            "test",
            if writes { "-w" } else { "-r" },
            path,
        ]);
        if asked.is_ok() {
            return None;
        }
        let id = match self.m.host_id(user) {
            Ok(id) => id,
            Err(e) => return Some((true, e)),
        };
        let (does, may) = if writes {
            ("change", "rwX")
        } else {
            ("open", "rX")
        };
        Some((
            true,
            format!(
                "The app may not {does} the folder {path}. {}",
                self.m.give(id, may, path)
            ),
        ))
    }

    /// An app's secrets that are here, by name.
    pub(super) fn held(&mut self, id: &str, app: &App) -> Result<BTreeMap<String, String>, String> {
        let mut all = BTreeMap::new();
        for name in app.secrets.keys() {
            if let Some(text) = self.m.secret(id, name)? {
                all.insert(name.clone(), text);
            }
        }
        Ok(all)
    }

    /// A secret's value is here, and is one.
    fn holds(&mut self, app: &str, name: &str) -> Result<bool, String> {
        let text = self.m.secret(app, name)?.unwrap_or_default();
        let value = |l: &str| l.split_once('=').is_some_and(|(_, v)| !v.is_empty());
        Ok(text.lines().any(value))
    }

    /// Every secret of `plan` that is made here: made if it never was, and
    /// noted once its value is there. One that was made and is gone is left
    /// alone (`lost`).
    pub(super) fn make_secrets(&mut self, plan: &Plan) -> Result<(), String> {
        for (id, app) in &plan.apps {
            for (name, s) in &app.secrets {
                let (Source::Generated, Some(variable)) = (s.source, &s.variable) else {
                    continue;
                };
                let noted = self.m.made(id, name).is_some();
                match self.holds(id, name) {
                    Ok(true) => {}
                    Ok(false) if !noted => self.m.mint(id, name, variable)?,
                    // Its app waits, and the others do not.
                    _ => continue,
                }
                // The value is there, so the app may run; the next look
                // writes what could not be written now.
                if !noted {
                    if let Err(e) = self.m.note_made(id, name) {
                        tracing::warn!(app = %id, secret = %name, error = %e, "containers: not noted that this secret was made");
                    }
                }
            }
        }
        Ok(())
    }

    /// Why an app cannot start without a secret: one that was made here is
    /// gone, or one its settings name has no value to fill in.
    fn lost(&mut self, id: &str, app: &App) -> Option<String> {
        for (name, s) in &app.secrets {
            if s.source != Source::Generated {
                continue;
            }
            match self.holds(id, name) {
                Ok(true) => continue,
                Ok(false) => {}
                Err(why) => return Some(why),
            }
            if let Some(when) = self.m.made(id, name) {
                let on = crate::time::day(&when).map_or(String::new(), |d| format!(" on {d}"));
                return Some(format!(
                    "Its secret \"{name}\" is missing. Daedalus made it{on} and will not make another, because the old one opens what the app has kept. Bring {} back from a copy, and the app starts by itself.",
                    self.m.secret_path(id, name)
                ));
            }
        }
        match self.held(id, app) {
            Ok(held) => render::unmet(app, &held, |name| self.m.secret_path(id, name)),
            Err(why) => Some(why),
        }
    }

    /// The apps of `plan` that have to wait, for a folder or a secret that
    /// is gone, and why.
    pub fn waits(&mut self, plan: &Plan) -> Result<BTreeMap<String, String>, String> {
        let (root, places) = (self.m.root(), self.m.places()?);
        let mut waiting = self.held.clone();
        waiting.retain(|id, _| plan.apps.contains_key(id));
        for (id, app) in &plan.apps {
            if waiting.contains_key(id) {
                continue;
            }
            for (name, f) in &app.folders {
                let why = match places::find(&root, &places, id, name, f) {
                    Ok(at) if at.recorded => self.elsewhere(app, name, f, &at).map(|(_, why)| why),
                    Ok(_) => None,
                    Err(why) => Some(format!("Waiting: {why}.")),
                };
                if let Some(why) = why {
                    waiting.insert(id.clone(), why);
                    break;
                }
            }
            if !waiting.contains_key(id) {
                if let Some(why) = self.lost(id, app) {
                    waiting.insert(id.clone(), why);
                }
            }
        }
        Ok(waiting)
    }

    /// Record that a folder of `app` is at `at`, on the disk that is there
    /// now, or with None that it is in the Daedalus folder again. Nothing is
    /// moved.
    pub fn place(&mut self, app: &str, folder: &str, at: Option<&str>) -> Result<(), String> {
        let mut places = self.m.places()?;
        let root = self.m.root();
        if folder.contains('/') || ![app, folder].iter().all(|n| render::path(&format!("/{n}"))) {
            return Err(format!(
                "{app} {folder} is not an app and one of its folders"
            ));
        }
        match at {
            Some(at) => {
                if !render::path(at) {
                    return Err(format!("{at} is not a whole path, from / on"));
                }
                if render::overlap(at, &root) {
                    return Err(format!("{at} is Daedalus's own folder, or around it"));
                }
                if let Some(why) = self.m.off_limits(at) {
                    return Err(why);
                }
                match self.m.look(at) {
                    Look::Folder => {}
                    Look::Nothing => return Err(format!("{at} is not there")),
                    Look::Other(what) => return Err(format!("{at} {what}")),
                }
                let place = Place {
                    at: at.into(),
                    disk: self.m.disk(at),
                };
                places
                    .entry(app.into())
                    .or_default()
                    .insert(folder.into(), place);
            }
            None => {
                let was = places.get_mut(app).and_then(|p| p.remove(folder));
                if was.is_none() {
                    return Err(format!("no place was recorded for {folder} of {app}"));
                }
                places.retain(|_, p| !p.is_empty());
            }
        }
        let back = |c: &Copied| c.app == app && c.stage == Stage::Back;
        if self.state.copies.iter().any(back) {
            return Err(format!(
                "What {} kept is on its way back to its place. Try again once it runs.",
                self.called(app)
            ));
        }
        if let Some(plan) = self.state.current.clone() {
            let no = render::refusals(&plan, &root, &places);
            if !no.is_empty() {
                return Err(no.join("; "));
            }
        }
        self.m
            .save_places(&places)
            .map_err(|e| format!("it was not recorded: {e}"))?;
        self.keep().map_err(|e| format!("it is recorded, but {e}"))
    }

    /// Why a folder in the Daedalus folder cannot be used, if so.
    pub(super) fn folder_refusal(&mut self, app: &str, path: &str) -> Option<String> {
        match (self.m.look(path), self.state.folders.get(path)) {
            (Look::Other(what), _) => Some(format!("{path} {what}")),
            (_, Some(made)) if made.app != app => Some(format!("{path} is {}'s folder", made.app)),
            (_, Some(_)) => None,
            (Look::Folder, None) => Some(format!(
                "{path} is there already, and was not made here: move it away first"
            )),
            (Look::Nothing, None) => self
                .state
                .folders
                .iter()
                .find(|(p, made)| made.app != app && render::overlap(p, path))
                .map(|(p, made)| format!("{path} overlaps {}'s folder {p}", made.app)),
        }
    }

    /// Make a folder, or give it to who the plan says now.
    pub(super) fn folder(&mut self, app: &str, path: &str, f: &Folder) -> Result<(), String> {
        let owner = render::owner(f);
        if let Some(why) = self.folder_refusal(app, path) {
            return Err(why);
        }
        // Said before it is made, so an interrupted one is known as ours.
        if !self.state.folders.contains_key(path) {
            let made = Made {
                app: app.into(),
                owner: None,
            };
            self.state.folders.insert(path.into(), made);
            self.save()?;
        }
        let there = self.m.look(path) == Look::Folder;
        if there && self.state.folders[path].owner == Some(owner) {
            return Ok(());
        }
        // Nobody's while it changes hands: interrupted, it is done again.
        if let Some(made) = self.state.folders.get_mut(path) {
            made.owner = None;
        }
        self.save()?;
        if !there {
            self.podman(&["unshare", "mkdir", "-p", "--", path])?;
        }
        let ids = format!("{}:{}", owner.0, owner.1);
        self.podman(&["unshare", "chown", "-h", &ids, "--", path])?;
        if let Some(made) = self.state.folders.get_mut(path) {
            made.owner = Some(owner);
        }
        self.save()
    }
}
