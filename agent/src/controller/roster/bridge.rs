//! The next release held back (phase 16, card 16.8). One release moves a computer
//! to its new name (node/moving/), and what comes after it knows only the new one.
//! So a computer that goes by the old name is asked for a release in the old words and
//! for no other, and by its exact version: its own list is GitHub's last releases,
//! which that one leaves.
//!
//! **More than one.** A computer that undid the bridge refuses it from then on, and one
//! where the move failed stays under the old name on it. Both go on with the next
//! release in the old words: `last`. Nothing else about it is different.
use crate::api::wire::{NodeKind, SetDesired};
use crate::called;
use semver::Version;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Mutex};

/// The releases in the old words that move a computer.
pub struct Bridge {
    pub first: &'static str,
    /// The one that is asked for. The same as `first` until there is a second.
    pub last: &'static str,
}

/// Set in the commit that turns the move on (`called::ON`), and `last` in each release
/// in the old words after that one. It stays in every release after.
pub const BRIDGE: Option<Bridge> = None;

/// What a connected computer said of itself.
#[derive(Clone, Copy, Default)]
struct Said {
    /// It installs a new version by itself.
    by_itself: bool,
    /// Whether it goes by the new name; None where it did not say.
    new: Option<bool>,
}
static SAID: Mutex<BTreeMap<String, Said>> = Mutex::new(BTreeMap::new());

/// What the computer with `id` said of itself (`nodes.get`).
pub fn seen(id: &str, detail: &Value) {
    let status = &detail["status"];
    if let Some(manual) = status["manual_updates"].as_bool() {
        let said = Said {
            by_itself: !manual,
            new: status["agent"].as_str().map(|a| a == called::NEW.service),
        };
        let mut all = SAID.lock().unwrap_or_else(|e| e.into_inner());
        all.insert(id.to_owned(), said);
    }
}

/// `set` with the bridge in the place of what came after it. `runs` is the version
/// of a computer by its id.
pub fn over(set: &mut SetDesired, runs: impl Fn(&str) -> Option<String>) {
    let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    over_the(BRIDGE, set, runs, &said);
}

fn over_the(
    bridge: Option<Bridge>,
    set: &mut SetDesired,
    runs: impl Fn(&str) -> Option<String>,
    said: &BTreeMap<String, Said>,
) {
    let read = |v: &str| Version::parse(v).ok();
    let Some((first, last)) = bridge.and_then(|b| Some((read(b.first)?, read(b.last)?))) else {
        return;
    };
    for n in &mut set.nodes {
        if n.kind == Some(NodeKind::Light) {
            continue;
        }
        let said = said.get(&n.id).copied().unwrap_or_default();
        let (Some(p), Some(runs)) = (n.policy.as_mut(), runs(&n.id).and_then(|v| read(&v))) else {
            continue;
        };
        // A build of a version is that version.
        let before =
            |v: &Version| (runs.major, runs.minor, runs.patch) < (v.major, v.minor, v.patch);
        // From before the first it has the old name, whatever it did not say.
        let old = said.new.map_or(before(&first), |new| !new);
        if !old {
            continue;
        }
        let asked = p.policy.agent_pin.as_deref().and_then(read);
        let late = asked.as_ref().is_some_and(|v| *v > last);
        let named = asked.is_some_and(|v| v >= first && v <= last);
        if late || (said.by_itself && !named && before(&last)) {
            p.policy.agent_pin = Some(last.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a computer is asked for, with bridges from 0.53.0 to `last`.
    fn asked(last: &'static str, runs: &str, pin: Option<&str>, said: Said) -> Option<String> {
        let fixture: Value = serde_json::from_str(include_str!("roster.json")).unwrap();
        let mut set: SetDesired =
            serde_json::from_value(serde_json::json!({ "nodes": fixture["desired"] })).unwrap();
        let at = set
            .nodes
            .iter()
            .position(|n| n.policy.is_some() && n.kind.is_none())
            .unwrap();
        let id = set.nodes[at].id.clone();
        set.nodes[at].policy.as_mut().unwrap().policy.agent_pin = pin.map(str::to_owned);
        let first = "0.53.0";
        let said = BTreeMap::from([(id.clone(), said)]);
        let runs = |of: &str| (of == id).then(|| runs.to_owned());
        over_the(Some(Bridge { first, last }), &mut set, runs, &said);
        set.nodes.swap_remove(at).policy.unwrap().policy.agent_pin
    }
    fn said(by_itself: bool, new: Option<bool>) -> Said {
        Said { by_itself, new }
    }
    const OLD: Option<bool> = Some(false);
    const NEW: Option<bool> = Some(true);

    #[test]
    fn a_computer_from_before_the_bridge_is_asked_for_nothing_after_it() {
        let one = |runs, pin, by_itself| asked("0.53.0", runs, pin, said(by_itself, None));
        let bridge = Some("0.53.0".to_owned());
        for before in ["0.48.0", "0.52.0", "0.52.0+g1a2b"] {
            assert_eq!(one(before, Some("0.61.0"), false), bridge, "{before}");
            // However many releases later: its own list no longer has it.
            assert_eq!(one(before, None, true), bridge, "{before}");
        }
        // One that waits for a press waits, and an older ask stays as it is.
        assert_eq!(one("0.52.0", None, false), None);
        let older = one("0.48.0", Some("0.50.0"), false);
        assert_eq!(older.as_deref(), Some("0.50.0"));
        // Over it, whatever was asked is asked.
        for on in ["0.53.0", "0.53.0+g1a2b", "0.60.0"] {
            assert_eq!(one(on, Some("0.61.0"), true).as_deref(), Some("0.61.0"));
            assert_eq!(one(on, None, true), None);
        }
    }

    /// The second one is the way on: for who undid the first and refuses it, and for
    /// who could not go to the new name on it.
    #[test]
    fn a_second_bridge_is_for_whoever_the_first_did_not_move() {
        let second = Some("0.55.0".to_owned());
        for runs in ["0.52.0", "0.53.0", "0.54.1"] {
            for pin in [None, Some("0.61.0"), Some("0.50.0")] {
                let is = asked("0.55.0", runs, pin, said(true, OLD));
                assert_eq!(is, second, "{runs} {pin:?}");
            }
            // One that waits for a press is asked for it once somebody does.
            let pressed = asked("0.55.0", runs, Some("0.61.0"), said(false, OLD));
            assert_eq!(pressed, second, "{runs}");
            assert_eq!(asked("0.55.0", runs, None, said(false, OLD)), None);
            // And for the one between that somebody asks for by hand.
            let by_hand = asked("0.55.0", runs, Some("0.53.1"), said(true, OLD));
            assert_eq!(by_hand.as_deref(), Some("0.53.1"), "{runs}");
        }
        // It is there, and the old name too: nothing after it, and nothing again.
        assert_eq!(
            asked("0.55.0", "0.55.0", Some("0.61.0"), said(true, OLD)),
            second
        );
        assert_eq!(asked("0.55.0", "0.55.0", None, said(true, OLD)), None);
    }

    #[test]
    fn a_computer_that_moved_is_never_held_back() {
        for last in ["0.53.0", "0.55.0"] {
            for runs in ["0.53.0", "0.54.0", "0.60.0"] {
                let is = asked(last, runs, Some("0.61.0"), said(true, NEW));
                assert_eq!(is.as_deref(), Some("0.61.0"), "{runs}");
                assert_eq!(asked(last, runs, None, said(true, NEW)), None, "{runs}");
                // Nor one that did not say yet which it is.
                let is = asked(last, runs, Some("0.61.0"), said(false, None));
                assert_eq!(is.as_deref(), Some("0.61.0"), "{runs}");
            }
        }
    }

    #[test]
    fn a_computer_says_which_name_it_goes_by() {
        let id = "01J-says";
        for (agent, new) in [("daedalus-agent", false), ("uru", true)] {
            let status = serde_json::json!({"agent": agent, "manual_updates": false});
            seen(id, &serde_json::json!({ "status": status }));
            let said = SAID.lock().unwrap()[id];
            assert!(said.by_itself && said.new == Some(new), "{agent}");
        }
    }

    #[test]
    fn it_is_known_once_a_release_moves_computers() {
        assert_eq!(BRIDGE.is_some(), called::ON);
        if let Some(Bridge { first, last }) = BRIDGE {
            let [first, last] = [first, last].map(|v| Version::parse(v).unwrap());
            assert!(first <= last);
            // This one is the last in the old words, while they are what it goes by.
            assert!(last <= Version::parse(crate::VERSION).unwrap());
        }
    }
}
