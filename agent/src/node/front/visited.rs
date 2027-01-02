//! The addresses on the internet as the home hears of them: what is open, and
//! when somebody with the key was let in last.

use std::collections::BTreeMap;

use super::{Front, Now};
use crate::address::Here;
use crate::util::LockExt;

/// A visit this much later is written down again. A page is many visits.
const AGAIN: u64 = 60;

/// By app, in seconds.
pub(super) type Visited = BTreeMap<String, u64>;

impl Now {
    /// Somebody with the key of `app` was let in. True: worth a write.
    pub(super) fn visited(&mut self, app: &str, at: u64) -> bool {
        let last = self.kept.visited.get(app).copied();
        let new = last.is_none_or(|l| at < l || at - l >= AGAIN);
        if new {
            self.kept.visited.insert(app.into(), at);
        }
        new
    }
}

impl Front {
    /// The same address by the name this computer says on its network: a number
    /// there is another one some day, and a phone keeps what was typed.
    fn at_home(&self, address: String) -> Option<String> {
        let name = &self.ways.computer;
        let port = address.rsplit_once(':')?.1;
        Some(match name.ends_with(".local") {
            true => format!("http://{}:{port}", name.to_ascii_lowercase()),
            false => address,
        })
    }

    /// Each app of this computer that the plan opens to a key, or that has one.
    pub fn addresses(&self) -> Vec<Here> {
        let opens = self.report().apps;
        let now = self.now.lock_ok();
        let its = |app: &super::App| {
            let kept = now.kept.public.get(&app.id);
            if app.public.is_none() && kept.is_none() {
                return None;
            }
            let here = opens
                .iter()
                .find(|o| o.id == app.id && o.computer.is_none());
            Some(Here {
                app: app.id.clone(),
                name: app.public.clone(),
                // Also while the plan is on its way: what is open stays to be closed.
                open: kept.is_some_and(super::public::Address::is_open),
                last: now.kept.visited.get(&app.id).copied(),
                at_home: here.and_then(|o| self.at_home(o.network_address.clone()?)),
            })
        };
        now.here.iter().filter_map(its).collect()
    }
}
