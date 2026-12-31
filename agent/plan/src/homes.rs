//! What lives on this computer, in its plan: how an app comes, goes and stays,
//! and what is an older copy (rows.rs has the names).

use std::collections::BTreeSet;

use crate::document::Plan;
use crate::rows;

impl Plan {
    /// The number of an app's home here.
    pub fn home_of(&self, id: &str) -> Option<u32> {
        let its = self.homes.iter();
        let its = its.filter(|(thing, _)| rows::app_of(thing) == Some(id));
        its.map(|(_, number)| *number).max()
    }

    /// The app lives here with this number, every part it has now.
    pub fn lives(&mut self, id: &str, number: u32) {
        self.leaves(id);
        let parts = self.apps.get(id).into_iter().flat_map(|a| a.runs.keys());
        let parts = parts.map(|part| (rows::app(id, part), number));
        self.homes.extend(parts.collect::<Vec<_>>());
    }

    /// The app lives here no more.
    pub fn leaves(&mut self, id: &str) {
        self.homes
            .retain(|thing, _| rows::app_of(thing) != Some(id));
    }

    /// And all that lives in `now`, but for the apps that go and what this names.
    pub fn stays(&mut self, now: &Plan, going: &BTreeSet<String>) {
        for (id, app) in &now.apps {
            if going.contains(id) || self.apps.contains_key(id) {
                continue;
            }
            self.apps.insert(id.clone(), app.clone());
            let its = now.homes.iter();
            let its = its.filter(|(thing, _)| rows::app_of(thing) == Some(id));
            self.homes.extend(its.map(|(t, n)| (t.clone(), *n)));
        }
        for (thing, number) in &now.homes {
            if rows::app_of(thing).is_none() {
                self.homes.entry(thing.clone()).or_insert(*number);
            }
        }
    }

    /// What in this plan is an older copy than what the computer already had.
    pub fn older_than(&self, had: &Self) -> Vec<String> {
        let older = |(thing, had): (&String, &u32)| {
            // A newer version may name its parts otherwise.
            let now = match rows::app_of(thing) {
                Some(id) => self.home_of(id),
                None => self.homes.get(thing).copied(),
            };
            let now = now.filter(|now| now < had)?;
            Some(format!(
                "homes.{thing}: this is copy {now}, and this computer already had copy {had}. The newer one stays"
            ))
        };
        had.homes.iter().filter_map(older).collect()
    }
}
