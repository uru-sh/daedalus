//! The plans of a Daedalus from before version 4: what it wrote on a disk or
//! says is read here, and it is told in its own words. All that is translated
//! is in this file.
//!
//! **Goes** with all that is for 0.50 and 0.51 (../../core/src/link/before.rs,
//! `GOES_IN`).
//!
//! Before version 4 `homes` had an app under its ID alone, with the number of
//! the order that put it there, which rose at every choice. Nothing with data
//! had ever moved, so each of those homes is the first.

use crate::document::{App, Plan, Who, VERSION};
use crate::rows::DUTIES;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// A plan as any version wrote it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    version: u32,
    machine: String,
    homes: BTreeMap<String, u32>,
    timezone: Option<String>,
    apps: BTreeMap<String, App>,
}

impl From<Written> for Plan {
    fn from(was: Written) -> Self {
        let mut plan = Plan {
            version: VERSION,
            machine: was.machine,
            homes: was.homes,
            timezone: was.timezone,
            apps: was.apps,
        };
        if was.version < 4 {
            let had = std::mem::take(&mut plan.homes);
            let other = |thing: &String| thing.contains('/') || DUTIES.contains(&&**thing);
            plan.homes
                .extend(had.clone().into_iter().filter(|(t, _)| other(t)));
            let here = plan.apps.keys().filter(|id| had.contains_key(*id));
            for id in here.cloned().collect::<Vec<_>>() {
                plan.lives(&id, 1);
            }
        }
        plan
    }
}

/// The first Daedalus on a computer that reads version 4.
const READS_4: (u64, u64) = (0, 52);
/// The first that knows `Who::Keyed`. 0.52 reads version 4 without that word.
const KNOWS_KEYS: (u64, u64) = (0, 53);

/// Whether `theirs` is `first` or newer. One that is not known is not.
fn since(theirs: Option<&str>, first: (u64, u64)) -> bool {
    let mut parts = theirs.unwrap_or_default().split('.').map(str::parse);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= first,
        _ => false,
    }
}

impl Plan {
    /// The document as a computer with this Daedalus reads it, or why there is
    /// none. One whose version is not known is taken for an old one, which every
    /// newer one reads too. `order` is the number of the order it goes with.
    pub fn for_daedalus(&self, theirs: Option<&str>, order: u64) -> Result<Value, String> {
        self.knows_its_words(theirs)?;
        let mut plan = self.clone();
        plan.version = VERSION;
        if !since(theirs, READS_4) {
            // It would run the app and leave it the internet.
            let held = |a: &&crate::document::App| a.runs.values().any(|r| r.without_internet);
            if let Some(app) = self.apps.values().find(held) {
                return Err(format!(
                    "{} says it needs no internet, and the Daedalus on {} cannot hold it back yet. Update Daedalus there, then start it again",
                    app.name, self.machine
                ));
            }
            // Theirs is a word it does not know, and nobody there asks for it.
            plan.apps.values_mut().for_each(|a| a.assistants = None);
            for id in self.apps.keys() {
                plan.leaves(id);
                plan.homes.insert(id.clone(), order as u32);
            }
            plan.version = 3;
        }
        serde_json::to_value(plan).map_err(|e| e.to_string())
    }

    /// Why the Daedalus `theirs` cannot have this plan, in whatever way it is
    /// said there. Said as its person's devices, `keyed` would be a yes to what
    /// was not asked.
    pub fn knows_its_words(&self, theirs: Option<&str>) -> Result<(), String> {
        let keyed = |a: &&App| a.route.as_ref().is_some_and(|r| r.who == Who::Keyed);
        match self.apps.values().find(keyed) {
            Some(app) if !since(theirs, KNOWS_KEYS) => Err(format!(
                "{} opens to whoever brings its key, and the Daedalus on {} does not know keys yet. Update Daedalus there, then start it again",
                app.name, self.machine
            )),
            _ => Ok(()),
        }
    }

    /// What a home said in `document`, as this computer takes it. An older home
    /// does not know the number of an app's home: it stays what it is here.
    pub fn heard(document: &Value, here: Option<&Plan>) -> Result<Self, String> {
        let mut plan = Plan::read(document)?;
        if document["version"].as_u64() < Some(4) {
            for id in plan.apps.keys().cloned().collect::<Vec<_>>() {
                if let Some(number) = here.and_then(|p| p.home_of(&id)) {
                    plan.lives(&id, number);
                }
            }
        }
        Ok(plan)
    }
}

/// The files of a data folder that have plans in them.
pub const FILES: [&str; 3] = [
    "containers/state.json",
    "containers/orders.json",
    "placed.json",
];

/// Every plan in a saved file as the Daedalus before this one reads it, for an
/// update that goes back. `order`: the number of the last order around it.
pub fn back(saved: &mut Value, order: u64) {
    let order = saved["number"].as_u64().unwrap_or(order);
    if saved["version"] == VERSION && saved.get("machine").is_some() {
        let plan = Plan::deserialize(&*saved).map_err(|e| e.to_string());
        if let Ok(before) = plan.and_then(|p| p.for_daedalus(None, order)) {
            *saved = before;
        }
        return;
    }
    let inside: Vec<_> = match saved {
        Value::Object(all) => all.values_mut().collect(),
        Value::Array(all) => all.iter_mut().collect(),
        _ => return,
    };
    inside.into_iter().for_each(|v| back(v, order));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Assistants, Need};
    use serde_json::json;

    fn saved() -> Value {
        serde_json::from_str(include_str!("../../../nix/tests/plan.json")).unwrap()
    }

    /// The same plan as 0.51 writes it: an app under its ID.
    fn in_old_words(doc: &Value, number: u64) -> Value {
        let mut old = doc.clone();
        old["version"] = 3.into();
        let homes = old["homes"].as_object_mut().unwrap();
        homes.retain(|thing, _| !thing.starts_with("app/"));
        for id in Plan::read(doc).unwrap().apps.keys() {
            homes.insert(id.clone(), number.into());
        }
        old
    }

    /// What 0.51 left on the disk is read; a number that rose at each choice is
    /// no number of moves.
    #[test]
    fn a_plan_of_before_says_each_part_lives_here_for_the_first_time() {
        let doc = saved();
        let mut old = in_old_words(&doc, 9);
        old["homes"]["gone"] = 4.into();
        let plan = Plan::read(&old).unwrap();
        assert_eq!(serde_json::to_value(&plan).unwrap(), doc);
        assert_eq!(serde_json::from_value::<Plan>(old).unwrap(), plan);

        // An order of an older home does not take a number back.
        let mut here = plan.clone();
        let id = plan.apps.keys().next().unwrap();
        here.lives(id, 3);
        let theirs = in_old_words(&doc, 12);
        let heard = Plan::heard(&theirs, Some(&here)).unwrap();
        assert_eq!(heard.home_of(id), Some(3));
        assert_eq!(Plan::heard(&theirs, None).unwrap(), plan);
        assert_eq!(Plan::heard(&doc, Some(&here)).unwrap(), plan);
    }

    /// The files of an update that goes back, wherever a plan is in them.
    #[test]
    fn a_file_of_plans_goes_back_to_the_old_words() {
        let doc = saved();
        let file = |plan: &dyn Fn(u64) -> Value| {
            json!({
                "placed": {"notes": {"number": 5, "now": {"plan": plan(5)}}},
                "waits": [{"number": 6, "plan": plan(6)}, {"plan": plan(1)}],
                "version": 4,
            })
        };
        let mut saved = file(&|_| doc.clone());
        back(&mut saved, 1);
        assert_eq!(saved, file(&|number| in_old_words(&doc, number)));
        let again = saved.clone();
        back(&mut saved, 1);
        assert_eq!(saved, again);
    }

    /// Computers of 0.50 and 0.51 read version 3.
    #[test]
    fn an_old_computer_gets_the_old_form_and_never_an_app_it_cannot_hold() {
        let doc = saved();
        let mut plan = Plan::read(&doc).unwrap();
        let before = in_old_words(&doc, 7);
        for old in [None, Some("0.50.0"), Some("0.51.7"), Some("dev")] {
            assert_eq!(plan.for_daedalus(old, 7).unwrap(), before, "{old:?}");
        }
        let mut offers = plan.clone();
        offers.apps.values_mut().next().unwrap().assistants = Some(Assistants {
            name: "Notes".into(),
            about: "What is written.".into(),
            run: "notes".into(),
            port: 8080,
            path: "/mcp".into(),
            to: "gateway".into(),
        });
        assert_eq!(offers.for_daedalus(Some("0.51.0"), 7).unwrap(), before);
        for new in ["0.52.0", "1.0.0"] {
            assert_eq!(plan.for_daedalus(Some(new), 7).unwrap(), doc, "{new}");
        }

        let mut keyed = plan.clone();
        let app = keyed.apps.values_mut().find(|a| a.route.is_some());
        app.unwrap().route.as_mut().unwrap().who = Who::Keyed;
        let new = keyed.for_daedalus(Some("0.53.0"), 7).unwrap();
        assert_eq!(Plan::read(&new).unwrap(), keyed);
        for old in [None, Some("0.51.0"), Some("0.52.0"), Some("0.52.9")] {
            let why = keyed.for_daedalus(old, 7).unwrap_err();
            assert!(why.contains(" opens to whoever brings its key"), "{why}");
        }

        let app = plan.apps.values_mut().next().unwrap();
        app.runs.values_mut().next().unwrap().without_internet = true;
        let says = format!("{} says it needs no internet", app.name);
        let new = plan.for_daedalus(Some("0.52.0"), 7).unwrap();
        assert_eq!(Plan::read(&new).unwrap().apps, plan.apps);
        let why = plan.for_daedalus(Some("0.51.0"), 7).unwrap_err();
        assert!(why.starts_with(&says), "{why}");
        let needs = plan.needs();
        assert!(needs
            .iter()
            .any(|(at, n)| *n == Need::WithoutInternet && at.ends_with("withoutInternet")));
    }
}
