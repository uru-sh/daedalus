//! Which image of the small Linux a Mac takes of the tested lists. What is done
//! with it is macos/linux.rs; this part is not of a Mac, so it is tried anywhere.

use daedalus_pins::{List, Release, Thing};

use super::brought::not_any_more;
/// How the agent and the Linux it starts talk (node/containers/calls.rs).
pub const PROTOCOL: u32 = 2;

/// What an image asks of the agent that starts it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    /// How the two talk: `linux-2`.
    Talk,
    /// That it brings what apps kept on the disk of an older Linux before it starts
    /// any (os/brought.rs). 0.5.4 and 0.5.5 cannot, and start such an image with
    /// empty folders: they do not know the word, so they stay with the one they have.
    Brings,
}

impl Word {
    fn said(self) -> String {
        match self {
            Word::Talk => format!("linux-{PROTOCOL}"),
            Word::Brings => "linux-3".into(),
        }
    }
}

/// What an image made now needs, and so what this agent can do.
pub fn needs() -> Vec<String> {
    [Word::Talk, Word::Brings].map(Word::said).into()
}

/// Whether this agent can start it.
pub fn can(r: &Release) -> bool {
    let (can, talk) = (needs(), Word::Talk.said());
    let can: Vec<&str> = can.iter().map(String::as_str).collect();
    r.known(&can) && r.needs.contains(&talk)
}

/// The image for `system` of the first list that has one, when `runs` is here; None:
/// that one stays. Those no agent starts any more stay on the list for older ones.
pub fn listed(lists: &[&List], runs: Option<&Release>, system: &str) -> Option<Release> {
    let things: Vec<Thing> = lists.iter().filter_map(|l| ours(l)).collect();
    let can = needs();
    let can: Vec<&str> = can.iter().map(String::as_str).collect();
    daedalus_pins::by_itself(&things, runs, system, &can).cloned()
}

fn ours(list: &List) -> Option<Thing> {
    let old = |r: &&Release| r.builds.values().any(|b| not_any_more(b.hex()));
    let mut all = list
        .things
        .get("mac-linux")?
        .all()
        .filter(|r| !old(r))
        .cloned();
    let now = all.next()?;
    Some(Thing {
        now,
        before: all.collect(),
    })
}

/// What is written beside an image that is here. An agent that is put back to 0.5.5
/// reads it too: it goes on with this image, which has all the apps keep, and not with
/// the one before, where they would begin empty.
pub fn beside_it(r: &Release) -> Release {
    let mut r = r.clone();
    r.needs.retain(|n| *n != Word::Brings.said());
    r
}

#[cfg(test)]
#[path = "mac_linux_tests.rs"]
mod tests;
