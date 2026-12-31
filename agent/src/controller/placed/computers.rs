//! What the home knows of the computer a row names.

use std::collections::BTreeMap;

use daedalus_core::meeting::signed::Bytes32;

use super::{Computer, Registry, Row};
use crate::api::wire::NodeSummary;
use crate::link::wire::NodeState;
use crate::node::containers::ContainersReport;

/// Why this computer may not have an app that is one person's alone.
pub(super) fn foreign(registry: &Registry, only: Option<i64>, on: &Computer) -> Option<String> {
    let only = only?;
    (registry.owner_of(&on.key.0) != Some(only)).then(|| {
        format!(
            "This app is private: it runs only on the computers of the person it belongs to, and {} is someone else's.",
            on.name
        )
    })
}

pub(super) fn is(node: &NodeSummary, key: &Bytes32) -> bool {
    (node.public_key).eq_ignore_ascii_case(&hex::encode(key.0))
}

pub(super) fn says(
    rows: &BTreeMap<String, Row>,
    node: &NodeSummary,
    app: &str,
) -> Option<ContainersReport> {
    let mut said = node.status.as_ref()?.containers.clone()?;
    for (other, row) in rows.iter().filter(|(_, r)| is(node, &r.on.key)) {
        if row.wanted && !row.settled() && other != app {
            said.expect(other, row.memory);
        }
    }
    Some(said)
}

/// What the list of computers has of this one.
pub(super) fn summary(registry: &Registry, on: &Computer) -> Option<NodeSummary> {
    let mut all = registry.list().into_iter();
    all.find(|n| is(n, &on.key))
}

/// The Daedalus on that computer, once it said a number.
pub(super) fn version(registry: &Registry, on: &Computer) -> Option<String> {
    let said = summary(registry, on)?.agent_version?;
    said.starts_with(|c: char| c.is_ascii_digit())
        .then_some(said)
}

/// What a computer of the home is called today; None when it left.
pub(super) fn called(registry: &Registry, on: &Computer) -> Option<String> {
    let there = summary(registry, on).filter(|n| matches!(n.state, NodeState::Approved))?;
    Some(registry.node_name(&there.id).unwrap_or(on.name.clone()))
}
