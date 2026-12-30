//! What holds back an app that says it needs no internet, beside its closed
//! network (render.rs).

use super::render::{self, Rendered};
use super::runner::{words, Containers, Have, Machine, STOP};
use daedalus_plan::document::Plan;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// The order of the two rules of `shut`: before every other, which begin at
/// 32766.
const SAID: u32 = 1712;
const SHUT: u32 = 1713;

#[derive(Deserialize)]
pub(super) struct ListedNetwork {
    pub name: String,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    subnets: Vec<Subnet>,
}

#[derive(Deserialize)]
struct Subnet {
    subnet: String,
}

impl<M: Machine> Containers<M> {
    pub(super) fn listed_networks(&mut self) -> Result<Vec<ListedNetwork>, String> {
        let text = self.podman(&["network", "ls", "--format=json"])?;
        let all: Option<Vec<ListedNetwork>> =
            serde_json::from_str(&text).map_err(|e| format!("podman network ls answered: {e}"))?;
        Ok(all.unwrap_or_default())
    }

    /// The range of each network, which podman chose.
    pub(super) fn ranges(&mut self) -> Result<BTreeMap<String, String>, String> {
        let all = self.listed_networks()?.into_iter();
        let range = |n: ListedNetwork| Some((n.name, n.subnets.into_iter().next()?.subnet));
        Ok(all.filter_map(range).collect())
    }

    /// Nothing from outside a closed network gets into it. Podman gives it no
    /// way out, and still carries a datagram of another network in: these two
    /// rules drop it, in the apps' own network and nowhere else of the
    /// computer. They are gone when the last app stops, so each look asks.
    pub(super) fn shut(&mut self, plan: &Plan) -> Result<(), String> {
        let ranges = self.ranges()?;
        let networks = plan.apps.iter().flat_map(|(id, a)| render::networks(id, a));
        let closed = networks.filter(|(_, closed)| *closed);
        let mut want: BTreeSet<String> = closed
            .filter_map(|(name, _)| ranges.get(&name))
            .map(|range| format!("{SHUT}: from all to {range} unreachable"))
            .collect();
        if !want.is_empty() {
            // What this side says itself: a visit, and the names.
            want.insert(format!("{SAID}: from all iif lo lookup main"));
        }
        let have: BTreeSet<String> = self
            .rules(&["list"])?
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| [SAID, SHUT].iter().any(|p| l.starts_with(&format!("{p}:"))))
            .collect();
        // A range that another network has by now would be shut with it.
        let gone = have.difference(&want).map(|rule| ("del", rule));
        for (what, rule) in gone.chain(want.difference(&have).map(|rule| ("add", rule))) {
            let rule = rule.replacen(':', "", 1);
            let mut args = vec![what, "pref"];
            args.extend(rule.split(' '));
            self.rules(&args)?;
        }
        Ok(())
    }

    /// Before any start: podman starts by itself those that ran. Where nothing
    /// holds them back the closed ones stop, and the others go on. Says why.
    pub(super) fn hold(
        &mut self,
        plan: &Plan,
        have: &BTreeMap<String, Have>,
    ) -> Result<Option<String>, String> {
        let closed = plan.apps.iter().filter(|(id, app)| render::closes(id, app));
        let closed = closed.flat_map(|(id, app)| app.runs.keys().map(|r| render::container(id, r)));
        let closed: Vec<String> = closed.collect();
        if closed.is_empty() {
            return Ok(None);
        }
        let open = self.shut(plan).err();
        if open.is_some() {
            for name in closed {
                if have.get(&name).is_some_and(|c| c.ours && c.running) {
                    self.m.podman(&words(&["stop", &name]), None, STOP)?;
                }
            }
        }
        Ok(open)
    }

    /// Starts a part: one of a closed app only while it is held back.
    pub(super) fn start_held(
        &mut self,
        plan: &Plan,
        id: &str,
        r: &Rendered,
        was: Option<&Have>,
        open: Option<&String>,
    ) -> Result<(), String> {
        if !render::closes(id, &plan.apps[id]) {
            return self.start(r, was);
        }
        if let Some(why) = open {
            return Err(why.clone());
        }
        self.start(r, was)?;
        self.shut(plan).inspect_err(|_| {
            let _ = self.remove(&r.name);
        })
    }

    pub(super) fn rules(&mut self, args: &[&str]) -> Result<String, String> {
        let mut all = vec!["unshare", "--rootless-netns", "ip", "rule"];
        all.extend(args);
        self.podman(&all).map_err(|e| {
            format!("an app that says it needs no internet cannot be held back here. Daedalus needs the program ip for it (iproute2): {e}")
        })
    }
}
