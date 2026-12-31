//! Where an app lives, when the home's table, its record of choices and the
//! computers do not say the same: which of them is right, and what waits.

use daedalus_core::meeting::signed::Bytes32;

use super::{foreign, summary, version, Computer, Places, Registry, Row, Why, Word};
use crate::api::wire::{NodeKind, NodeSummary};
use crate::controller::homes::{self, DAEDALUS};
use crate::link::wire::NodeState;
use crate::node::containers::ContainerApp;

/// Why an app does not go where it was chosen to go.
pub(super) enum Not {
    /// It waits.
    Now(String),
    /// The choice is over.
    AtAll(Why),
}
impl From<String> for Not {
    fn from(why: String) -> Self {
        Self::Now(why)
    }
}

impl Places {
    /// The table says where each app is that runs or keeps something at a
    /// computer, or may: what 0.51 put there has no row yet, and a site that
    /// was put back to an older one has an old row. This record can be an old
    /// one too, so an app that the computer in the table has stays there.
    pub(super) fn written_down(&self, registry: &Registry) -> Result<(), String> {
        self.homes.finish()?;
        let table = self.homes.table()?;
        let rows = self.held().kept()?.apps.clone();
        let mut all = Ok(());
        for (app, row) in rows.into_iter().filter(|(_, r)| r.is_there()) {
            let (home, known) = (table.of(&app), self.number_at(registry, &row.on, &app));
            let there = home.computer == row.on.id;
            // One that the first computer had and lives elsewhere now stops
            // there (own.rs), but not where it has the higher number: then the
            // table is the old one.
            let first = row.on.is_first();
            if home.number >= known && (there || first) {
                continue;
            }
            let free = match there || first {
                true => Ok(()),
                false => self.left_by(registry, &app, &home.computer),
            };
            let did = free.and_then(|()| self.homes.moves(&app, &row.on.id, known, DAEDALUS));
            all = did.map(|_| ()).and(all);
        }
        all
    }

    /// An old copy stops, also one that this record does not know any more: its
    /// computer says a lower number than the table, and the computer the table
    /// names has the app. Where this record says that it is there, a person decides.
    pub(super) fn stops_old(&self, registry: &Registry) -> Result<(), String> {
        let table = self.homes.table()?;
        for node in approved(registry) {
            let says = node.status.as_ref().and_then(|s| s.containers.as_ref());
            for a in says.into_iter().flat_map(|c| &c.apps) {
                let home = table.of(&a.id);
                // 0: it does not say (before 0.52), or nobody put it there.
                let old = a.number > 0 && a.number < home.number && home.computer != node.id;
                if !old || !self.is_at(registry, &a.id, &home.computer) {
                    continue;
                }
                let mut held = self.held();
                let mut kept = held.kept()?.clone();
                let told = kept.lists.get(&node.id);
                if told.is_some_and(|l| l.gone.contains_key(&a.id))
                    || (kept.apps.get(&a.id)).is_some_and(|r| r.on.id == node.id)
                {
                    continue;
                }
                let key = hex::decode(&node.public_key).ok();
                let key = key.and_then(|k| k.try_into().ok()).ok_or("not a key")?;
                let on = Computer {
                    name: registry.node_name(&node.id).unwrap_or(node.id.clone()),
                    id: node.id.clone(),
                    key: Bytes32(key),
                };
                tracing::info!(app = a.id, computer = node.id, "placed: an old copy stops");
                self.leaves(&mut kept, &on, &a.id)?;
                self.keep(&mut held, kept)?;
            }
        }
        Ok(())
    }

    /// `computer`, where the table has it, has `app`. No where nobody can say.
    fn is_at(&self, registry: &Registry, app: &str, computer: &str) -> bool {
        if computer == homes::FIRST {
            return matches!(self.stays_at_first(app), Ok(Some(_)));
        }
        let node = approved(registry).find(|n| n.id == computer);
        node.is_some_and(|n| has(&n, app).is_some())
    }

    /// Nothing of `app` is at `computer`, where the table has it; or why that
    /// is not so, or not known.
    fn left_by(&self, registry: &Registry, app: &str, computer: &str) -> Result<(), String> {
        if computer == homes::FIRST {
            return self.stays_at_first(app)?.map_or(Ok(()), Err);
        }
        let mut all = approved(registry);
        let Some(node) = all.find(|n| n.id == computer) else {
            return Ok(());
        };
        let name = registry.node_name(&node.id).unwrap_or(node.id.clone());
        let says = node.status.as_ref().and_then(|s| s.containers.as_ref());
        let says = says.filter(|c| c.on && c.problem.is_none() && c.doing.is_none());
        match says {
            None => Err(format!("{name} has not said yet whether it has {app}.")),
            Some(c) if has(&node, app).is_some() || c.kept.iter().any(|k| k == app) => {
                Err(format!("{app} is on {name}, and so it stays there."))
            }
            Some(_) => Ok(()),
        }
    }

    /// Why `app` stays at the first computer. One without NixOS says it itself:
    /// the home's record can be lost while the app runs on.
    fn stays_at_first(&self, app: &str) -> Result<Option<String>, String> {
        match self.own.get() {
            None => (self.at_first)(app),
            Some(own) => Ok(own.has(app)?.then(|| {
                let here = crate::core::facts::hostname();
                format!("{app} is on {here}. It stays there: Daedalus cannot move it yet.")
            })),
        }
    }

    /// Whether a choice may be said to its computer. It may have waited for
    /// weeks, so what was asked when it was made is asked again.
    pub(super) fn may_go(&self, registry: &Registry, app: &str, row: &Row) -> Result<(), Not> {
        if let Some(why) = foreign(registry, row.only, &row.on) {
            return Err(Not::Now(why));
        }
        if !row.wanted {
            return Ok(());
        }
        self.knows_its_words(registry, row)?;
        let home = self.homes.table()?.of(app);
        let there = home.computer == row.on.id;
        let name = &row.name;
        if row.sent {
            // `written_down` puts it right once it can.
            return there.then_some(()).ok_or_else(|| {
                let file = homes::FILE;
                Not::Now(format!("{name} lives on another computer, as {file} says."))
            });
        }
        // None is of before 0.52, when nothing had moved.
        if !there && row.home.unwrap_or(1) != home.number {
            let says = "It moved to another computer since this was chosen. Choose again.";
            return Err(Not::AtAll(Word::Moved.says(says)));
        }
        let stays = match row.on.is_first() {
            true => None,
            false => self.stays_at_first(app)?,
        };
        let stays = stays.or_else(|| runs_already(registry, app, Some(&row.on.id)));
        stays.map_or(Ok(()), |why| Err(Not::AtAll(Word::Other.says(why))))
    }

    /// The Daedalus on its computer knows every word of its plan. This one does.
    pub(super) fn knows_its_words(&self, registry: &Registry, row: &Row) -> Result<(), Not> {
        let Some(plan) = row.plan.as_ref().filter(|_| !row.on.is_first()) else {
            return Ok(());
        };
        let theirs = version(registry, &row.on);
        plan.knows_its_words(theirs.as_deref())
            .map_err(|why| match theirs {
                None => Not::Now(format!("{} did not say its version yet.", row.on.name)),
                Some(_) => Not::AtAll(Word::Failed.says(why)),
            })
    }

    /// The number of the copy that computer says it has; 0 without one.
    pub(super) fn number_at(&self, registry: &Registry, on: &Computer, app: &str) -> u32 {
        if on.is_first() {
            return self.own.get().map_or(0, |own| own.number(app));
        }
        let node = summary(registry, on);
        node.map_or(0, |n| has(&n, app).map_or(0, |a| a.number))
    }
}

/// The computers of the home.
fn approved(registry: &Registry) -> impl Iterator<Item = NodeSummary> {
    let all = registry.list().into_iter();
    all.filter(|n| n.kind == NodeKind::Agent && n.state == NodeState::Approved)
}

/// The app at that computer, when it says it has it.
pub fn has<'a>(node: &'a NodeSummary, app: &str) -> Option<&'a ContainerApp> {
    let apps = node.status.as_ref()?.containers.as_ref()?;
    apps.apps.iter().find(|a| a.id == app)
}

/// Why an app that another computer has can be put nowhere else.
pub fn stays_on(name: &str, computer: &str) -> String {
    format!("{name} runs on {computer} already. It stays there: Daedalus cannot move it yet.")
}

/// That, for a computer that says it has the app and is not `but`.
pub(super) fn runs_already(registry: &Registry, app: &str, but: Option<&str>) -> Option<String> {
    let mut all = approved(registry).filter(|n| Some(n.id.as_str()) != but);
    all.find_map(|n| {
        let on = registry.node_name(&n.id).unwrap_or(n.id.clone());
        Some(stays_on(&has(&n, app)?.name, &on))
    })
}
