//! The next release held back (phase 16, card 16.8). One release moves a computer
//! to its new name (node/moving/), and what comes after it knows only the new one.
//! So a computer from before it is asked for that release and for no other, and by
//! its exact version: its own list is GitHub's last releases, which that one leaves.
use crate::api::wire::{NodeKind, SetDesired};
use semver::Version;
use serde_json::Value;
use std::{collections::BTreeSet, sync::Mutex};

/// The release that moves a computer, set in the commit that turns the move on
/// (`called::ON`). It stays in every release after that.
pub const BRIDGE: Option<&str> = None;

/// The connected computers that install a new version by themselves.
static BY_ITSELF: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// What the computer with `id` said of itself (`nodes.get`).
pub fn seen(id: &str, detail: &Value) {
    if let Some(manual) = detail["status"]["manual_updates"].as_bool() {
        let mut all = BY_ITSELF.lock().unwrap_or_else(|e| e.into_inner());
        match manual {
            true => all.remove(id),
            false => all.insert(id.to_owned()),
        };
    }
}

/// `set` with the bridge in the place of what came after it. `runs` is the version
/// of a computer by its id.
pub fn over(set: &mut SetDesired, runs: impl Fn(&str) -> Option<String>) {
    let by_itself = BY_ITSELF.lock().unwrap_or_else(|e| e.into_inner());
    over_the(BRIDGE, set, runs, &by_itself);
}

fn over_the(
    bridge: Option<&str>,
    set: &mut SetDesired,
    runs: impl Fn(&str) -> Option<String>,
    by_itself: &BTreeSet<String>,
) {
    let Some(bridge) = bridge.and_then(|b| Version::parse(b).ok()) else {
        return;
    };
    for n in set
        .nodes
        .iter_mut()
        .filter(|n| n.kind != Some(NodeKind::Light))
    {
        let before =
            |v: Version| (v.major, v.minor, v.patch) < (bridge.major, bridge.minor, bridge.patch);
        let runs = runs(&n.id).and_then(|v| Version::parse(&v).ok());
        let Some(p) = n.policy.as_mut().filter(|_| runs.is_some_and(before)) else {
            continue;
        };
        let asked = p.policy.agent_pin.as_deref();
        let after = asked
            .and_then(|v| Version::parse(v).ok())
            .is_some_and(|v| v > bridge);
        if after || by_itself.contains(&n.id) {
            p.policy.agent_pin = Some(bridge.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(runs: &str, pin: Option<&str>, by_itself: bool) -> Option<String> {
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
        let itself = by_itself.then(|| id.clone()).into_iter().collect();
        let runs = |of: &str| (of == id).then(|| runs.to_owned());
        over_the(Some("0.53.0"), &mut set, runs, &itself);
        set.nodes.swap_remove(at).policy.unwrap().policy.agent_pin
    }

    #[test]
    fn a_computer_from_before_the_bridge_is_asked_for_nothing_after_it() {
        let bridge = Some("0.53.0".to_owned());
        for before in ["0.48.0", "0.52.0", "0.52.0+g1a2b"] {
            assert_eq!(asked(before, Some("0.61.0"), false), bridge, "{before}");
            // However many releases later: its own list no longer has it.
            assert_eq!(asked(before, None, true), bridge, "{before}");
        }
        // One that waits for a press waits, and an older ask stays as it is.
        assert_eq!(asked("0.52.0", None, false), None);
        assert_eq!(
            asked("0.48.0", Some("0.50.0"), false).as_deref(),
            Some("0.50.0")
        );
        // Over it, whatever was asked is asked.
        for on in ["0.53.0", "0.53.0+g1a2b", "0.60.0"] {
            assert_eq!(asked(on, Some("0.61.0"), true).as_deref(), Some("0.61.0"));
            assert_eq!(asked(on, None, true), None);
        }
    }

    #[test]
    fn it_is_known_once_a_release_moves_computers() {
        assert_eq!(BRIDGE.is_some(), crate::called::ON);
        if let Some(bridge) = BRIDGE {
            let bridge = Version::parse(bridge).unwrap();
            assert!(bridge <= Version::parse(crate::VERSION).unwrap());
        }
    }
}
