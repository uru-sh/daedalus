//! A change of what runs here, from the plan that was checked to its end: the
//! new one runs, or what ran before does. What is said of it is said of what
//! became of it (`Ended`), never of what was meant.

use super::runner::{nothing_started, Containers, Machine};
use super::state::nothing;
use std::collections::BTreeMap;

/// Why a change did not come, and what runs now.
pub(super) enum Ended {
    /// What ran runs on.
    Untouched(String),
    /// What ran before runs again: with all it had, when there was no copy to make.
    NoCopy(String),
    /// The same, and true when what it kept came back too.
    Back(String, bool),
    /// It is not all back, and why.
    NotBack(String, String),
}

impl Ended {
    /// What is said when `what` did not start: a plan's words, or an app's.
    pub(super) fn said(self, app: Option<&str>) -> String {
        const ALL: &str = ", with everything as it was";
        match (self, app) {
            (Self::Untouched(why), _) => why,
            (Self::NoCopy(why), _) => format!("No copy of its data could be made, so it was not updated: {why}. What ran before runs again{ALL}."),
            (Self::Back(why, copy), Some(_)) => {
                let all = if copy { ALL } else { "" };
                format!("The new version did not start, so the one before runs again{all}: {why}")
            }
            (Self::Back(why, copy), None) => {
                let all = if copy { ALL } else { "" };
                format!("{why}. What ran before runs again{all}.")
            }
            (Self::NotBack(why, not), Some(name)) => {
                format!("The new version did not start, and {name} is not back yet. {not} It did not start because: {why}")
            }
            (Self::NotBack(why, not), None) => {
                format!("{why}. What ran before is not all back. {not}")
            }
        }
    }
}

impl<M: Machine> Containers<M> {
    /// The plan that was checked, or what ran before it.
    pub(super) fn change(&mut self) -> Result<(), Ended> {
        let refused = Ended::Untouched;
        let next = self
            .checked
            .take()
            .ok_or(refused("no plan was checked".into()))?;
        if self.state.current.as_ref() == Some(&next) {
            return self.keep().map_err(refused);
        }
        let added = self.added(&next).0.names;
        if !added.is_empty() {
            self.room_for(&next, &[]).map_err(refused)?;
        }
        let copies = self.copies_for(&next).map_err(refused)?;
        if !copies.is_empty() {
            // One that waits would not start, and so not show that it can.
            let waits = self.waits(&next).map_err(refused)?;
            if let Some(why) = copies.iter().find_map(|c| waits.get(&c.app)) {
                return Err(refused(nothing_started(why)));
            }
        }
        self.state.next = Some(next.clone());
        self.save().map_err(refused)?;
        let copied = self.copy(&copies);
        let no_copy = copied.is_err();
        let up = copied
            .and_then(|()| self.up(&next, true))
            .and_then(|touched| self.settle(&next, &touched))
            .and_then(|()| {
                let waits = copies.iter().find_map(|c| self.waiting.get(&c.app));
                waits.map_or(Ok(()), |why| Err(why.trim_end_matches('.').into()))
            })
            // An image makes its files at its first start and may not see them
            // onto the disk: half of them after a power cut is broken for good.
            .and_then(|()| self.m.written());
        if let Err(why) = up {
            if self.m.stopping() {
                return Err(refused(why));
            }
            let back = self.back(true).and_then(|touched| {
                let plan = self.state.current.clone();
                plan.map_or(Ok(()), |p| self.settle(&p, &touched))
            });
            let not = match back {
                Err(e) => Some(format!("{e}. It is tried again.")),
                Ok(()) => (next.apps.iter())
                    .filter(|(_, a)| added.contains(&a.name))
                    .find_map(|(id, _)| self.waiting.get(id).cloned()),
            };
            return Err(match not {
                Some(not) => Ended::NotBack(why, not),
                None if no_copy => Ended::NoCopy(why),
                None => Ended::Back(why, !copies.is_empty()),
            });
        }
        let was = self.state.current.clone();
        self.state.previous = Some(was.unwrap_or_else(|| nothing(&next.machine)));
        self.now_runs(next.clone());
        self.state.next = None;
        self.proven();
        self.save().map_err(refused)?;
        self.tidy();
        self.prune(&next).map_err(|e| {
            refused(format!(
                "it runs, but what it replaced is not all removed: {e}"
            ))
        })
    }
}

/// What was done, or that not all of it runs: what waits did not start.
pub(super) fn done_or_waits(
    done: String,
    starts: bool,
    waiting: &BTreeMap<String, String>,
) -> String {
    let said = match starts && !waiting.is_empty() {
        true => "Not all of it runs yet.".into(),
        false => done,
    };
    let all = waiting.iter();
    all.fold(said, |said, (app, why)| format!("{said} {app}: {why}"))
}
