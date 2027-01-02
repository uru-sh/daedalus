//! The disks an app's files are on: what a computer tells its home of them, and
//! the one a person picked there for what they bring to an app.
//!
//! - **A `library` alone** goes on another disk. What an app keeps for itself
//!   stays in the Daedalus folder, where a copy is made before an update.
//! - **Daedalus makes the folder**, `<disk>/uru-apps/<app>/<folder>`, empty and
//!   once. It is written down first (`places.json`, with the disk's ID); from
//!   its first start on it is never made again: with the disk away, or the
//!   folder gone from it, the app waits (keeps.rs). A folder that has files
//!   already is a person's, who names it at the computer itself
//!   (`containers place`).
//! - **Nothing is moved.** A library with anything in it stays on its disk.

use std::collections::BTreeSet;

use daedalus_plan::document::{App, Kind};
use daedalus_plan::places::{own_name, Place};
use serde::{Deserialize, Serialize};

use super::render;
use super::runner::{Containers, Look, Machine};
use super::{Carry, ContainersReport, LeftAsk};
use crate::node::checks::{self, Room};
use crate::os::Disk;

/// A disk apps can have, as the home sees it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppsDisk {
    /// Null: the one apps are on by themselves. Always there, and the first.
    pub id: Option<String>,
    pub name: String,
    /// Where it is connected; null where that is no place a person goes to.
    pub at: Option<String>,
    /// Bytes apps can still take, rounded down.
    #[cfg_attr(test, ts(type = "number"))]
    pub free: u64,
    #[cfg_attr(test, ts(type = "number"))]
    pub size: u64,
    pub room: Room,
    /// One line, once it is nearly full.
    #[serde(default)]
    pub says: Option<String>,
    /// Why no library can be put on it, and what to do; null when one can.
    #[serde(default)]
    pub why: Option<String>,
}

/// What people brought to an app, and where it is.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppLibrary {
    pub app: String,
    /// The app's name, also once it is gone.
    pub name: String,
    /// The folder's name in the app.
    pub folder: String,
    /// Where it is, to end a sentence: "in /mnt/films".
    pub place: String,
    /// The disk it is on (`AppsDisk::id`); null for the apps' own. One that is
    /// in no list is away, or a person named the folder at the computer.
    pub disk: Option<String>,
    /// Its disk is not connected.
    pub away: bool,
    /// The app is on this computer.
    pub runs: bool,
    /// The app went with its data, and this stayed.
    pub left: bool,
    /// Somebody chose its folder at the computer: Daedalus does not delete it.
    #[serde(default)]
    pub yours: bool,
    /// It is being deleted.
    #[serde(default)]
    pub going: bool,
    /// Why not all of it was deleted, the last time that was asked.
    #[serde(default)]
    pub stays: Option<String>,
    /// Bytes in it, of one that is left, once they were counted.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[serde(default)]
    pub size: Option<u64>,
    /// Bytes left beside it, rounded down; null while it is away.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub free: Option<u64>,
    pub room: Room,
    /// One line, once its disk is nearly full.
    #[serde(default)]
    pub says: Option<String>,
}

/// The folders of `app` that people bring things to, by name.
pub fn brought(id: &str, app: &App) -> Vec<String> {
    let all = app.folders.iter();
    let all = all.filter(|(_, f)| f.owner == id && f.kind == Kind::Library);
    let all: BTreeSet<&str> = all.map(|(name, _)| own_name(name)).collect();
    all.into_iter().map(String::from).collect()
}

impl ContainersReport {
    pub fn libraries_of(&self, app: &str) -> Vec<AppLibrary> {
        let its = self.libraries.iter().filter(|l| l.app == app);
        its.cloned().collect()
    }
}

fn steps(bytes: u64) -> u64 {
    bytes - bytes % checks::FREE_STEP
}

/// What is under a disk for an app's library.
pub(super) fn parts<'a>(app: &'a str, folder: &'a str) -> [&'a str; 3] {
    ["uru-apps", app, folder]
}

/// The disk's own place, when `at` is a folder Daedalus makes on one.
pub(super) fn made_on<'a>(at: &'a str, app: &str, folder: &str) -> Option<&'a str> {
    at.strip_suffix(&format!("/{}", parts(app, folder).join("/")))
}

impl AppsDisk {
    /// The one apps are on by themselves, with `free` of `size` bytes for them.
    pub fn own(name: &str, (free, size): (u64, u64)) -> Self {
        let room = Room::of(free, size);
        Self {
            id: None,
            name: name.into(),
            at: None,
            free: steps(free),
            size,
            room,
            says: room.said("Apps have", free),
            why: None,
        }
    }
}

/// The disks apps can have; None when it cannot be read.
pub(super) fn disks<M: Machine>(r: &mut Containers<M>) -> Option<Vec<AppsDisk>> {
    let own = r.m.own_disk()?;
    let mut all = vec![AppsDisk::own(r.m.own_disk_name(), own)];
    for d in r.m.disks() {
        let room = Room::of(d.free, d.size);
        let full = (d.why.is_none() && room != Room::Enough).then(|| too_full(&d));
        all.push(AppsDisk {
            free: steps(d.free),
            size: d.size,
            room,
            // One nothing can be kept on is nobody's worry here.
            says: (room.said(&format!("{} has", d.name), d.free)).filter(|_| d.why.is_none()),
            why: d.why.or(full),
            id: Some(d.id),
            name: d.name,
            at: Some(d.at),
        });
    }
    Some(all)
}

fn too_full(d: &Disk) -> String {
    let left = checks::tenths(d.free, false);
    format!("It is nearly full: {left} are left on it. Make room on it first.")
}

/// Every library here, of the apps that run and of those that are gone.
pub(super) fn libraries<M: Machine>(
    r: &mut Containers<M>,
    own: Option<&AppsDisk>,
) -> Vec<AppLibrary> {
    let places = r.m.places().unwrap_or_default();
    let known = r.state.libraries.clone();
    let mut all: Vec<AppLibrary> = Vec::new();
    for (path, l) in known {
        if all.iter().any(|a| a.app == l.app && a.folder == l.folder) {
            continue;
        }
        let place = places.get(&l.app).and_then(|p| p.get(&l.folder));
        let place = place.filter(|p| render::overlap(&p.at, &path)).cloned();
        let disk = place.as_ref().and_then(|p| p.disk.clone());
        let away = disk.is_some() && r.m.disk(&path) != disk;
        // Of a folder on the apps' own disk, what that one has.
        let (free, room) = match &place {
            None => (own.map(|o| o.free), own.map(|o| o.room)),
            Some(_) if away => (None, None),
            Some(p) => {
                let (free, size) = r.m.space_at(&p.at).unzip();
                (
                    free,
                    free.zip(size).map(|(free, size)| Room::of(free, size)),
                )
            }
        };
        let room = room.unwrap_or_default();
        let name = l.name;
        let ask = LeftAsk {
            app: l.app,
            folder: l.folder,
        };
        all.push(AppLibrary {
            says: free.and_then(|left| room.said(&format!("{name} has"), left)),
            runs: r.runs(&ask.app),
            yours: !r.is_ours(&ask, &path, place.as_ref()),
            size: l.size,
            going: l.going,
            stays: l.stays,
            place: r.m.where_is(&path),
            free: free.map(steps),
            app: ask.app,
            folder: ask.folder,
            left: l.left,
            name,
            disk,
            away,
            room,
        });
    }
    all
}

impl<M: Machine> Containers<M> {
    /// The libraries of what is put here, each on the disk picked for it.
    /// Done again, it changes nothing.
    pub(super) fn choose(&mut self, c: &Carry) -> Result<(), String> {
        for (id, folders) in &c.disks {
            let Some(app) = c.put.apps.get(id) else {
                continue;
            };
            for (folder, disk) in folders {
                self.put_on(id, app, folder, disk)?;
            }
        }
        Ok(())
    }

    fn put_on(&mut self, id: &str, app: &App, folder: &str, disk: &str) -> Result<(), String> {
        let name = &app.name;
        let library = |(n, f): &(&String, &daedalus_plan::document::Folder)| {
            own_name(n) == folder && f.owner == id && f.kind == Kind::Library
        };
        let Some((_, f)) = app.folders.iter().find(library) else {
            return Err(format!(
                "\"{folder}\" of {name} is not something people bring to it, so it stays with the other apps."
            ));
        };
        let stays = format!(
            "What people brought to {name} is on this computer already, and Daedalus cannot move it to another disk yet."
        );
        let mut places = self.m.places()?;
        let was = places.get(id).and_then(|p| p.get(folder)).cloned();
        if let Some(was) = &was {
            let used = self.state.libraries.contains_key(&was.at)
                || made_on(&was.at, id, folder).is_none();
            match was.disk.as_deref() == Some(disk) {
                // Away, or gone from it: the app waits, and says so.
                true if used => return Ok(()),
                false if used => return Err(stays),
                // The power went before there was anything.
                _ => {}
            }
        } else if self.runs(id) {
            return Err(stays);
        }
        if let Some(why) = self.m.no_other_disk() {
            return Err(why);
        }
        let Some(d) = self.m.disks().into_iter().find(|d| d.id == disk) else {
            return Err(format!(
                "The disk picked for {name} is not connected to this computer. Connect it and try again."
            ));
        };
        let full = Room::of(d.free, d.size) != Room::Enough;
        if let Some(why) = d.why.clone().or_else(|| full.then(|| too_full(&d))) {
            return Err(format!("{name} cannot use the disk {}. {why}", d.name));
        }
        let root = self.m.root();
        for path in self.state.libraries_in(id, Some(&root)) {
            if self.state.libraries[&path].folder == folder && !self.drop_empty(&path)? {
                return Err(stays);
            }
            self.save()?;
        }
        let top = d.at.trim_end_matches('/');
        let at = format!("{top}/{}", parts(id, folder).join("/"));
        let (user, group) = render::owner(f);
        let ids = (self.m.host_id(user)?, self.m.host_id(group)?);
        // Said before it is made, so an interrupted one is known as ours.
        let before = places.clone();
        let place = Place {
            at,
            disk: Some(disk.into()),
        };
        places
            .entry(id.into())
            .or_default()
            .insert(folder.into(), place);
        self.m.save_places(&places)?;
        if let Err(why) = self.m.make_on(top, parts(id, folder), ids) {
            self.m.save_places(&before)?;
            return Err(format!("{name} cannot use the disk {}: {why}.", d.name));
        }
        Ok(())
    }

    /// An app that did not start here: what was made for it on another disk,
    /// and nobody put anything in, gone.
    pub(super) fn unchoose(&mut self, id: &str) -> Result<(), String> {
        let mut places = self.m.places()?;
        let Some(its) = places.get(id).cloned() else {
            return Ok(());
        };
        let mut gone = Vec::new();
        for (folder, p) in its {
            let Some(top) = made_on(&p.at, id, &folder) else {
                continue;
            };
            if self.m.disk(&p.at) != p.disk {
                continue;
            }
            self.m.unmake_on(top, parts(id, &folder));
            if self.m.look(&p.at) == Look::Nothing {
                gone.push((folder, p.at));
            }
        }
        if gone.is_empty() {
            return Ok(());
        }
        for (folder, at) in gone {
            self.state.libraries.remove(&at);
            if let Some(its) = places.get_mut(id) {
                its.remove(&folder);
            }
        }
        places.retain(|_, its| !its.is_empty());
        // The place first: one that is written down and not there is made again.
        self.m.save_places(&places)?;
        self.save()
    }
}
