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
    /// Nobody said which version works.
    pub fn no_version(&self) -> String {
        says::NO_VERSION.with(&[("folder", &self.app.id)])
    }
}

/// The makers have no build for this kind of computer.
pub fn not_here(name: &str, platform: &str) -> String {
    says::NOT_HERE.with(&[("name", &name), ("platform", &platform)])
}

/// The folder of an app that is on is not there any more. `bytes`: its data,
/// where somebody counted.
pub fn gone(name: &str, bytes: Option<u64>) -> String {
    let size = bytes.map_or(String::new(), |b| match b {
        0..1_000_000_000 => format!(" ({} MB)", b.div_ceil(1_000_000)),
        _ => format!(" ({:.1} GB)", b as f64 / 1e9),
    });
    says::GONE.with(&[("name", &name), ("size", &size)])
}
