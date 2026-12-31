//! What an app asks before it comes, and what of it is there with which answers.

use super::*;
use daedalus_plan::resolve::questions_of as questions_of_secret;

impl Starter {
    pub(super) fn asked(&self) -> Asked<'_> {
        Asked(&self.manifest)
    }

    /// Each program of it with these answers, by the name its version is held
    /// under, and the container that runs it.
    pub(super) fn programs(&self, answers: &Answers) -> BTreeMap<&str, &str> {
        let m = &self.manifest;
        let pin = |thing: &Value| m["components"][thing.as_str()?]["pin"].as_str();
        let runs = m["runs"].as_object().into_iter().flatten();
        let runs = runs.filter(|(name, _)| self.asked().runs_with(name, answers));
        runs.filter_map(|(name, r)| Some((pin(&r["component"])?, name.as_str())))
            .collect()
    }

    /// Why it does not run here with these answers, whatever fits. Only a
    /// `server` has a place where a secret is entered.
    pub(super) fn stuck(&self, answers: &Answers, server: bool) -> Option<String> {
        let entered = self.manifest["secrets"].as_object().into_iter().flatten();
        let mut needed = entered.filter(|(id, s)| {
            let on = questions_of_secret(&self.manifest, &BTreeMap::new(), id);
            let must = s["source"] == "entered" && s["required"] != false;
            must && on.iter().any(|q| answers.get(q) == Some(&true))
        });
        self.cannot.clone().or_else(|| {
            let (id, s) = needed.next().filter(|_| !server)?;
            let what = s["variable"].as_str().unwrap_or(id);
            Some(format!(
                "It needs {what}, and there is no place to enter that here yet."
            ))
        })
    }

    /// A part that is for a need the app can go without.
    pub(super) fn waits(&self, run: &str) -> bool {
        !self.manifest["runs"][run]["when"].is_null() && self.asked().of(run).is_none()
    }

    /// The answers by what of it is here.
    pub(super) fn had(&self, app: &ContainerApp) -> Answers {
        let runs = app.runs.iter().filter_map(|r| self.asked().of(&r.name));
        let runs: BTreeSet<_> = runs.collect();
        self.asked().whole(|q| Some(runs.contains(q)))
    }

    /// `plan` is another choice for this computer, where it `had` these images:
    /// an app whose folder says its versions is there still in those of then. Of
    /// all others the runner knows the list.
    pub(super) fn stays(
        &self,
        plan: &mut Plan,
        had: &BTreeMap<String, String>,
        architecture: &str,
    ) {
        if let Some((own, app)) = self.own.as_deref().zip(plan.apps.get_mut(&self.id)) {
            Tested(own).stay(&self.id, app, had, architecture);
        }
    }

    /// What it runs on a computer of `architecture`, from `tested` unless its
    /// folder says it. None when a program of it has no build there. A part that
    /// waits for a need is left out instead: the app runs without it.
    pub(super) fn images(
        &self,
        tested: &List,
        architecture: &str,
        answers: &Answers,
    ) -> Option<Images> {
        let (list, system) = (self.own.as_deref().unwrap_or(tested), system(architecture));
        let programs = self.programs(answers).into_iter().filter_map(|(pin, run)| {
            let found = Tested(list).first(pin, system);
            let image = found.and_then(|(release, build)| {
                Some((pin.to_owned(), (release.image(system)?, build.clone())))
            });
            (image.is_some() || !self.waits(run)).then_some(image)
        });
        programs.collect()
    }

    /// What it downloads with these answers, in bytes; 0 with no build there.
    pub(super) fn download(&self, tested: &List, architecture: &str, answers: &Answers) -> u64 {
        let images = self.images(tested, architecture, answers);
        let all = images.iter().flat_map(|i| i.values());
        all.map(|(_, b)| b.size).sum()
    }
}

/// What the apps that are wanted were given or will be, for a question of the
/// app `of`: that one as it runs, for what another answer takes is counted
/// beside that. Of the others the larger, while an answer is on its way.
pub(super) fn kept<'a>(
    wanted: impl Iterator<Item = &'a Starter>,
    answers: &dyn Fn(&Starter) -> Answers,
    had: &dyn Fn(&Starter) -> Option<Answers>,
    of: &str,
) -> u64 {
    let given = |s: &Starter| {
        let will = s.asked().memory(&answers(s));
        match had(s).map(|h| s.asked().memory(&h)) {
            Some(is) if s.id == of => is,
            Some(is) => is.max(will),
            None if s.id == of => 0,
            None => will,
        }
    };
    wanted.map(given).sum()
}

/// Why `s` does not fit here now with these answers, in the words of the
/// checks. `had`: those it runs with, so only what it takes beside that is
/// asked. `kept`: what the apps that are here were given. `server`: NixOS
/// brings what apps run on, so that is no question there.
pub(super) fn unfit(
    s: &Starter,
    here: &Here,
    (answers, had): (&Answers, Option<&Answers>),
    (list, kept): (&List, u64),
    server: bool,
) -> Option<String> {
    let stuck = s.stuck(answers, server);
    if stuck.is_some() {
        return stuck;
    }
    let Some(mut images) = s.images(list, architecture(here), answers) else {
        return Some(format!("{}.", no_build(&s.name, architecture(here))));
    };
    let has = |a: &Answers| s.asked().memory(a);
    let added = Added {
        names: vec![s.name.clone()],
        memory: has(answers).saturating_sub(had.map_or(0, has)),
    };
    let there = had.map(|h| s.programs(h)).unwrap_or_default();
    images.retain(|pin, _| !there.contains_key(pin.as_str()));
    let mut all = checks::adding(here, &added, kept);
    all.retain(|c| !server || c.id != "system");
    let layer = |(_, build): &(String, Build)| Layer {
        digest: build.digest.clone(),
        size: build.size,
    };
    let layers: Vec<_> = images.values().map(layer).collect();
    all.push(checks::fits(here, &added, &layers, here.disk));
    checks::wrong(&all)
}

/// What `s` asks here. `now`: the answers it has or would get, `had`: those it
/// runs with.
pub(super) fn questions(
    s: &Starter,
    here: &Here,
    (is, now, had): (Is, &Answers, Option<&Answers>),
    (list, kept): (&List, u64),
    server: bool,
) -> Vec<Question> {
    let not = |a: &Answers| unfit(s, here, (a, had), (list, kept), server);
    let mut all = s.asked().ask(now, not);
    for q in &mut all {
        // It runs with it or is to, whether it fits or not: it can be taken back.
        q.yes |= matches!(is, Is::Runs | Is::Coming) && now[&q.id];
        let with = s.asked().whole(|id| Some(id == q.id));
        let size = |a: &Answers| s.download(list, architecture(here), a);
        q.download = size(&with).saturating_sub(size(&s.asked().none())) / 1_000_000;
    }
    all
}

/// The same for one app of a server, whose settings are `now` and were applied
/// as `applied`.
pub fn questions_of(id: &str, now: &Value, applied: Option<&Value>) -> Vec<Question> {
    let Some(s) = known(id).filter(|s| s.cannot.is_none()) else {
        return Vec::new();
    };
    let had = applied.map(|a| s.asked().in_settings(a));
    let is = if had.is_some() { Is::Runs } else { Is::Off };
    let answers = (is, &s.asked().in_settings(now), had.as_ref());
    questions(s, &this_computer(), answers, (&tested::list(), 0), true)
}

/// Whether all of `said` is asked for this app.
pub fn asks(id: &str, said: &Answers) -> bool {
    known(id).is_some_and(|s| s.asked().unknown(said).is_none())
}
