//! What a round changes on this computer: which apps come, stop, or go for good.

use std::collections::BTreeSet;

/// What is asked of the runner. An app it does not name stays as it runs: one
/// whose folder is wrong keeps its last good words, and one somebody put here
/// by hand is not this home's to take away.
#[derive(Debug, PartialEq)]
pub(super) struct Change {
    pub(super) put: BTreeSet<String>,
    pub(super) going: BTreeSet<String>,
    /// The folder of one that is on, or was, is not here any more: what is here
    /// of it goes, but its data.
    pub(super) gone: BTreeSet<String>,
}
impl Change {
    /// `here`: what runs, and those of this home that do not and left something.
    pub(super) fn of(
        on: &BTreeSet<String>,
        (here, left): (&BTreeSet<String>, &BTreeSet<String>),
        known: &dyn Fn(&str) -> bool,
        wrong: &dyn Fn(&str) -> bool,
    ) -> Self {
        let good = on.iter().filter(|id| known(id) && !wrong(id));
        let none = |id: &String| !known(id) && !wrong(id);
        let gone = |id: &String| on.contains(id) && none(id);
        let left = left.iter().filter(|id| none(id));
        // Off, and its folder is here to say it was ours.
        let off = |id: &String| !on.contains(id) && known(id);
        let going = here.iter().filter(|id| gone(id) || off(id));
        Self {
            put: good.cloned().collect(),
            going: going.cloned().collect(),
            gone: here
                .iter()
                .filter(|id| gone(id))
                .chain(left)
                .cloned()
                .collect(),
        }
    }
}
