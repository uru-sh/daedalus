//! The list of tested versions (node/tested.rs) against what an app runs.
//!
//! An app runs a version of the list when its image has the list's fingerprint,
//! and else the version its tag says. What cannot be compared (a home's own
//! choice, another kind of the same image) is left as it is: nothing newer is
//! offered for it, and nothing is ever put back.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use daedalus_pins::version::{compare, of_tag};
#[cfg(feature = "controller")]
use daedalus_pins::Build;
use daedalus_pins::{Data, List, Next, Release, Thing};
use daedalus_plan::document::{App, Kind, Plan};

use super::ContainerNewer;

/// What this agent knows how to do for a version that `needs` it.
const CAN: [&str; 0] = [];

/// The system a container's image is for, wherever it runs.
pub fn system(architecture: &str) -> &'static str {
    match architecture {
        "arm64" | "aarch64" => "linux-arm64",
        _ => "linux-x64",
    }
}

/// `repository:tag@digest`, the tag where there is one.
fn parts(image: &str) -> Option<(&str, Option<&str>, &str)> {
    let (name, digest) = image.split_once('@')?;
    let (repository, tag) = named(name);
    Some((repository, tag, digest))
}

fn named(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => (repository, Some(tag)),
        _ => (name, None),
    }
}

/// A version for a person: that it was built again is not in its name.
fn called(version: &str) -> &str {
    version.split('+').next().unwrap_or(version)
}

pub struct Tested<'a>(pub &'a List);

impl<'a> Tested<'a> {
    /// The thing an app's image is. Two may share a repository: then the app's
    /// own, or none.
    fn of(&self, app: &str, image: &str) -> Option<&'a Thing> {
        let (repository, ..) = parts(image)?;
        let its = |t: &Thing| {
            let from = t.all().filter_map(|r| r.from.as_deref());
            from.map(named).any(|(r, _)| r == repository)
        };
        let all: Vec<_> = self.0.things.iter().filter(|(_, t)| its(t)).collect();
        let own = |pin: &str| pin == app || pin.starts_with(&format!("{app}-"));
        let own: Vec<_> = all.iter().filter(|(pin, _)| own(pin)).collect();
        match (&all[..], &own[..]) {
            ([one], _) => Some(one.1),
            (_, [one]) => Some(one.1),
            _ => None,
        }
    }

    /// The version of the list with this very fingerprint.
    fn release(&self, app: &str, image: &str) -> Option<&'a Release> {
        let (_, _, digest) = parts(image)?;
        let has = |r: &&Release| r.builds.values().any(|b| b.digest == digest);
        self.of(app, image)?.all().find(has)
    }

    fn version_of(&self, app: &str, image: &'a str) -> Option<&'a str> {
        let listed = self.release(app, image).map(|r| r.version.as_str());
        listed.or_else(|| of_tag(parts(image)?.1?))
    }

    /// The version an app says it runs: that of the part people open, or of
    /// its first.
    pub fn version(&self, id: &str, app: &App) -> Option<String> {
        let image = main(app)?;
        let listed = self.release(id, image).map(|r| r.version.as_str());
        let tag = parts(image)?.1;
        let said = listed.or_else(|| tag.and_then(of_tag)).or(tag);
        said.map(|v| called(v).to_owned())
    }

    /// The version of each part's image that comes next, in the parts' order;
    /// a part that has it already has none. None when nothing is newer or a
    /// part is not of the list; else the reason a newer one cannot come.
    #[allow(clippy::type_complexity)]
    fn next(
        &self,
        id: &str,
        app: &App,
        system: &str,
    ) -> Option<Result<Vec<Option<&'a Release>>, (Next<'a>, String)>> {
        let mut to = Vec::new();
        for run in app.runs.values() {
            let thing = self.of(id, &run.image)?;
            let listed = self.release(id, &run.image).map(|r| r.version.clone());
            let running = listed.or_else(|| of_tag(parts(&run.image)?.1?).map(Into::into))?;
            // An update is of the image that runs, never one of another maker.
            let same = |r: &Release| {
                let to = r.from.as_deref().map(|f| named(f).0);
                to.is_some_and(|to| parts(&run.image).is_some_and(|(is, ..)| is == to))
            };
            to.push(match thing.next(&running, system, &CAN) {
                Next::Nothing => None,
                Next::To(r) if same(r) => Some(r),
                Next::To(_) => return None,
                not => return Some(Err((not, running))),
            });
        }
        to.iter().any(Option::is_some).then_some(Ok(to))
    }

    /// The tested version an app may move on to here, or why it cannot.
    pub fn newer(&self, id: &str, app: &App, architecture: &str) -> Option<ContainerNewer> {
        let system = system(architecture);
        let to = match self.next(id, app, system)? {
            Ok(to) => to,
            Err((not, running)) => return why_not(&app.name, not, &running, architecture),
        };
        let one_way = to.iter().flatten().any(|r| r.data == Data::OneWay);
        let keeps = app.folders.values().any(|f| f.kind == Kind::State);
        let mut next = app.clone();
        put(&mut next, &to, system);
        let version = self.version(id, &next).unwrap_or_default();
        let another = self.version(id, app).as_ref() != Some(&version);
        let release = main(&next).and_then(|image| self.release(id, image));
        Some(ContainerNewer {
            changes_data: one_way && keeps,
            copy: None,
            waits: None,
            notes: release.filter(|_| another).and_then(|r| r.notes.clone()),
            version,
        })
    }

    /// `plan` with the app `id` on its next tested version.
    pub fn updated(&self, plan: &Plan, id: &str, architecture: &str) -> Result<Plan, String> {
        let system = system(architecture);
        let mut plan = plan.clone();
        let app = plan.apps.get_mut(id);
        let app = app.ok_or_else(|| format!("no app {id} runs on this computer"))?;
        match self.next(id, app, system) {
            Some(Ok(to)) => put(app, &to, system),
            Some(Err((not, running))) => {
                let why = why_not(&app.name, not, &running, architecture);
                return Err(why.and_then(|n| n.waits).unwrap_or_default());
            }
            None => return Err(format!("There is no newer tested version of {}.", app.name)),
        }
        Ok(plan)
    }

    /// Whether what `had` kept is still open to it once `app` ran: `app` is the
    /// same version, or a later one whose list says so. What no list says may
    /// have changed everything, and so may a part it had not; one less may not.
    pub fn opens_again(&self, id: &str, had: &BTreeMap<String, String>, app: &App) -> bool {
        app.runs.iter().all(|(run, r)| {
            let Some(had) = had.get(run) else {
                return false;
            };
            if *had == r.image {
                return true;
            }
            let (from, to) = (self.version_of(id, had), self.version_of(id, &r.image));
            let listed = self.release(id, &r.image);
            match from.zip(to).and_then(|(from, to)| compare(to, from)) {
                Some(Ordering::Equal) => listed.or_else(|| self.release(id, had)).is_some(),
                Some(Ordering::Greater) => listed.is_some_and(|r| {
                    let far = r.comes_from.as_deref().zip(from);
                    let far = far.and_then(|(least, from)| compare(from, least));
                    r.data != Data::OneWay && far != Some(Ordering::Less)
                }),
                _ => false,
            }
        })
    }

    /// Leave `app`, as a home orders it, on the versions it `had` here where
    /// those are the newer ones. What the list does not know is the home's to say.
    pub fn not_back(
        &self,
        id: &str,
        app: &mut App,
        had: &BTreeMap<String, String>,
        architecture: &str,
    ) {
        let mut newer = false;
        for (run, r) in &app.runs {
            let Some(had) = had.get(run) else { continue };
            let versions = || {
                self.of(id, &r.image)
                    .filter(|_| self.of(id, had).is_some())?;
                Some((self.version_of(id, &r.image)?, self.version_of(id, had)?))
            };
            let Some((to, is)) = versions() else { return };
            match compare(is, to) {
                Some(Ordering::Greater) => newer = true,
                Some(Ordering::Equal) => {}
                _ => return,
            }
        }
        if newer {
            self.stay(id, app, had, architecture);
        }
    }

    /// Leave `app`, as a home orders it, on the images it `had` here. A part it
    /// had not comes in the version of the part it was ordered beside.
    pub fn stay(
        &self,
        id: &str,
        app: &mut App,
        had: &BTreeMap<String, String>,
        architecture: &str,
    ) {
        let version = |image: &str| self.version_of(id, image).map(|v| called(v).to_string());
        // The version ordered of each part that has another one, and that one.
        let others: Vec<(String, String)> = (app.runs.iter())
            .filter_map(|(run, r)| Some((version(&r.image)?, version(had.get(run)?)?)))
            .filter(|(ordered, is)| ordered != is)
            .collect();
        let beside = |image: &str| {
            let to = version(image)?;
            let (_, is) = others.iter().find(|(ordered, _)| *ordered == to)?;
            let mut all = self.of(id, image)?.all();
            let same = all.find(|r| called(&r.version) == is)?;
            same.image(system(architecture))
        };
        let images: Vec<_> = (app.runs.iter())
            .map(|(run, r)| had.get(run).cloned().or_else(|| beside(&r.image)))
            .collect();
        for (r, image) in app.runs.values_mut().zip(images) {
            r.image = image.unwrap_or_else(|| r.image.clone());
        }
    }

    /// Why an app cannot come here, when the list says so by itself: no build
    /// for this processor. Known without the internet.
    pub fn no_build(&self, id: &str, app: &App, architecture: &str) -> Option<String> {
        let lacks = |image: &str| {
            let listed = self.release(id, image);
            listed.is_some_and(|r| !r.builds.contains_key(system(architecture)))
        };
        let mut runs = app.runs.values();
        runs.any(|r| lacks(&r.image))
            .then(|| no_build(&app.name, architecture))
    }

    /// The version of an app that a computer without it starts with.
    #[cfg(feature = "controller")]
    pub fn first(&self, id: &str, system: &str) -> Option<(&'a Release, &'a Build)> {
        match self.0.things.get(id)?.first(system, &CAN) {
            Next::To(r) => Some((r, r.builds.get(system)?)),
            _ => None,
        }
    }
}

/// `image` for a computer of `architecture`: a fingerprint of a list is that of
/// one processor, and the same version may have another for this one. Looked for
/// in each of `lists`; None when that version has no build for it. One that no
/// list has is as the home's own lock says, for every processor.
#[cfg(feature = "controller")]
pub fn on(lists: &[&List], image: &str, architecture: &str) -> Option<String> {
    let Some((_, _, digest)) = parts(image) else {
        return Some(image.to_owned());
    };
    let all = lists.iter().flat_map(|l| l.things.values());
    let its = |r: &&Release| r.builds.values().any(|b| b.digest == digest);
    let mut its = all.flat_map(Thing::all).filter(its).peekable();
    if its.peek().is_none() {
        return Some(image.to_owned());
    }
    its.find_map(|r| r.image(system(architecture)))
}

/// What an image of one of `lists` is downloaded in, in bytes.
#[cfg(feature = "controller")]
pub fn size(lists: &[&List], image: &str) -> Option<u64> {
    let (_, _, digest) = parts(image)?;
    let things = lists.iter().flat_map(|l| l.things.values());
    let mut builds = things.flat_map(Thing::all).flat_map(|r| r.builds.values());
    builds.find(|b| b.digest == digest).map(|b| b.size)
}

/// The images of `to` in `app`, in the order of its parts.
fn put(app: &mut App, to: &[Option<&Release>], system: &str) {
    for (run, to) in app.runs.values_mut().zip(to) {
        if let Some(image) = to.and_then(|r| r.image(system)) {
            run.image = image;
        }
    }
}

/// A newer version that cannot come now, and why.
fn why_not(name: &str, not: Next<'_>, running: &str, architecture: &str) -> Option<ContainerNewer> {
    let (version, why) = match not {
        Next::NewerReader(r) => (
            &r.version,
            "This computer needs a newer Daedalus first.".to_owned(),
        ),
        Next::NoBuild(r) => (
            &r.version,
            format!("Its maker has no build of it for this computer’s processor ({architecture})."),
        ),
        Next::TooOld(r) => (
            &r.version,
            format!(
                "{name} cannot go there from version {}, which runs here.",
                called(running)
            ),
        ),
        Next::Nothing | Next::To(_) => return None,
    };
    Some(ContainerNewer {
        version: called(version).to_owned(),
        changes_data: false,
        copy: None,
        waits: Some(why),
        notes: None,
    })
}

/// The image of the part people open, or of the first.
fn main(app: &App) -> Option<&str> {
    let of = |address: &str| app.addresses.get(address).map(|a| a.run.as_str());
    let opened = app.route.as_ref().and_then(|r| of(&r.address));
    let opened = opened.or_else(|| app.addresses.values().next().map(|a| a.run.as_str()));
    let run = opened.and_then(|r| app.runs.get(r));
    run.or_else(|| app.runs.values().next())
        .map(|r| r.image.as_str())
}

pub fn no_build(name: &str, architecture: &str) -> String {
    format!(
        "{name} does not run on this computer: its maker has no build for its processor ({architecture})"
    )
}
