//! The words agents 0.50 and 0.51 have for what is an offer or a duty today.
//! Where one of them is at the other end it hears and says its own; the step
//! that moves a computer's saved files once (agent/src/node/moved.rs) reads
//! them here too. Nothing else knows them.
//!
//! **Goes** in `GOES_IN`: this file, `Hello::capabilities`, what the compiler then
//! names, and all else that is only for 0.50 and 0.51. By then no computer runs
//! them, and each has started a newer one once. If one is left, the number moves;
//! it is said nowhere else.
//!
//! | what | where |
//! |---|---|
//! | the line | `net/line/before.rs`, `net/home/before.rs`, `meeting/before.rs`, `src/line/before.rs` |
//! | which app is on which computer | `src/list/before.rs`, `src/controller/placed/say/before.rs`, `src/node/list/talk/before.rs` |
//! | the files | `src/node/moved.rs` |
//! | the plans | `plan/src/older.rs` |
//! | the pages | `src/service/web/before.rs`, `ui/src/lib/before.ts` |

/// The agent that has none of it. A test says so when that one is made
/// (src/node/moved/tests.rs).
pub const GOES_IN: (u64, u64) = (0, 53);

/// The four offers whose names moved: as `allow` had them, and as they are.
const NAMES: [(&str, &str); 4] = [
    ("claude_sessions", "claude-sessions"),
    ("remote_control", "remote-control"),
    ("runners", "builds"),
    ("providers", "models"),
];

/// What a hello called a capability, and the offer it was of. An agent that
/// had one word for `models` had the other.
const CAPABILITIES: [(&str, &str); 7] = [
    ("claude.remote_control", "remote-control"),
    ("claude.sessions", "claude-sessions"),
    ("tools", "tools"),
    ("providers.residency", "models"),
    ("providers.lifecycle", "models"),
    ("inventory", "inventory"),
    ("runners", "builds"),
];

/// The name of today for one in an `allow` of before.
pub fn offer(before: &str) -> &str {
    let named = NAMES.iter().find(|(was, _)| *was == before);
    named.map_or(before, |(_, is)| is)
}

/// And the other way.
pub fn name(offer: &str) -> &str {
    let named = NAMES.iter().find(|(_, is)| *is == offer);
    named.map_or(offer, |(was, _)| was)
}

/// An agent's status document, with the offers it allows and refuses under both
/// names: a home of today reads the two as one, and one of before the old alone.
pub fn both(status: &mut serde_json::Value) {
    for list in ["entries", "policy_refused"] {
        let list = status.pointer_mut(&format!("/allow/{list}"));
        let Some(names) = list.and_then(serde_json::Value::as_array_mut) else {
            continue;
        };
        for i in 0..names.len() {
            let old = names[i].as_str().map(name).unwrap_or_default();
            if names[i] != old {
                names.push(old.into());
            }
        }
    }
}

/// `Hello::capabilities` for these offers.
pub fn capabilities(offers: &[String]) -> Vec<String> {
    let theirs = CAPABILITIES.iter();
    theirs
        .filter(|(_, is)| offers.iter().any(|o| o == is))
        .map(|(was, _)| (*was).into())
        .collect()
}

/// The offers in a hello that has only capabilities.
pub fn offers(capabilities: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (was, is) in CAPABILITIES {
        if capabilities.iter().any(|c| c == was) && !out.iter().any(|o| o == is) {
            out.push(is.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(all: &[&str]) -> Vec<String> {
        all.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn a_name_goes_there_and_back() {
        for (was, is) in NAMES {
            assert_eq!((offer(was), name(is)), (is, was));
            assert_eq!((offer(is), name(was)), (is, was));
        }
        assert_eq!((offer("state"), name("a-game")), ("state", "a-game"));
    }

    #[test]
    fn a_status_document_says_a_moved_name_twice() {
        let mut s = serde_json::json!({"allow": {"entries": ["state", "builds"],
            "policy_refused": ["models"]}});
        both(&mut s);
        let want = serde_json::json!({"allow": {"entries": ["state", "builds", "runners"],
            "policy_refused": ["models", "providers"]}});
        assert_eq!(s, want);
        // No list: everything is allowed.
        let mut all = serde_json::json!({"allow": {"entries": null}});
        both(&mut all);
        assert_eq!(all, serde_json::json!({"allow": {"entries": null}}));
    }

    #[test]
    fn what_a_hello_offers_reads_the_same_from_both() {
        // Agent 0.51 on a Mac, word for word.
        let theirs = words(&[
            "claude.remote_control",
            "claude.sessions",
            "tools",
            "telemetry.full",
            "providers.residency",
            "providers.lifecycle",
            "inventory",
            "runners",
        ]);
        let ours = words(&[
            "remote-control",
            "claude-sessions",
            "tools",
            "models",
            "inventory",
            "builds",
        ]);
        assert_eq!(offers(&theirs), ours);
        let back: Vec<String> = theirs
            .into_iter()
            .filter(|c| c != "telemetry.full")
            .collect();
        assert_eq!(capabilities(&ours), back);
        // A phone's.
        assert!(offers(&words(&["telemetry.minimal"])).is_empty());
        assert!(capabilities(&words(&["state", "awake"])).is_empty());
    }
}
