//! What is only wrong in one home: a folder can be right, and still not run
//! here. The same sentences, for whoever finds out.

use crate::needs;
use crate::says;
use crate::{Entry, Index};
use std::collections::BTreeSet;

impl Index {
    /// The needs of `id` that nothing does, where it cannot be without. `does`:
    /// the jobs that are done here, by the home itself or by an app that is on.
    pub fn unmet(&self, id: &str, does: &BTreeSet<&str>) -> Vec<String> {
        let Some(entry) = self.apps.get(id) else {
            return Vec::new();
        };
        let needs = entry.app.needs.iter();
        needs
            .filter(|(offer, need)| need.optional.is_none() && !does.contains(offer.as_str()))
            .map(|(offer, _)| self.nobody(&entry.app.name, offer))
            .collect()
    }

    /// That no app here does this job, with one that could.
    pub fn nobody(&self, name: &str, offer: &str) -> String {
        let mut could = self.apps.values().map(|e| &e.app);
        let who = could.find(|a| a.offers.contains_key(offer));
        let who = who.map_or("an app".into(), |a| format!("{}, or another app", a.name));
        let need = needs::known(offer).map_or(format!("\"{offer}\""), |o| o.a.into());
        says::UNMET.with(&[
            ("name", &name),
            ("need", &need),
            ("who", &who),
            ("offer", &offer),
        ])
    }
}

impl Entry {
    /// What it is told of, and no home does yet: a part that needs no internet
    /// has it all the same (17.12), its own page (17.2), and some jobs.
    pub fn not_yet(&self) -> Vec<String> {
        let runs = &self.app.runs;
        let without = runs.iter().filter(|(_, r)| !r.internet);
        let mut who: Vec<_> = without.map(|(run, _)| format!("The part {run}")).collect();
        if !who.is_empty() && who.len() == runs.len() {
            who = vec![self.app.name.clone()];
        }
        let say = |name: &String| says::NOT_HELD.with(&[("name", name)]);
        let page = self.page.iter().map(|_| not_drawn(&self.app.name));
        let later = needs::LATER
            .iter()
            .filter(|o| **o != "assistants" || !self.has_tools());
        let later = later.filter_map(|offer| {
            let lost = self.app.needs.get(*offer)?.optional.as_ref()?;
            Some(says::NOT_GIVEN.with(&[
                ("name", &self.app.name),
                ("need", &needs::known(offer)?.a),
                ("lost", &lost.trim_end_matches('.')),
            ]))
        });
        who.iter().map(say).chain(page).chain(later).collect()
    }

    /// Code of ours answers an assistant itself.
    pub fn has_tools(&self) -> bool {
        self.brings.as_ref().is_some_and(|c| c.connector.is_some())
    }

    /// Nobody said which version works.
    pub fn no_version(&self) -> String {
        says::NO_VERSION.with(&[("folder", &self.app.id)])
    }
}

/// `page.json` of an app or a group.
pub fn not_drawn(name: &str) -> String {
    says::NOT_DRAWN.with(&[("name", &name)])
}

/// What is said where the name is taken by somebody who is no folder: `{folder}`
/// asks for `{name}`, which `{what}` has. Whoever compares fills them in.
pub fn meets() -> &'static str {
    says::MEETS.text
}

/// The makers have no build for this kind of computer.
pub fn not_here(name: &str, platform: &str) -> String {
    says::NOT_HERE.with(&[("name", &name), ("platform", &platform)])
}

/// The folder of an app that is on is not there any more.
pub fn gone(name: &str) -> String {
    says::GONE.with(&[("name", &name)])
}
