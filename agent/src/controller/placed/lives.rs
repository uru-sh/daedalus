//! Where an app lives, when the home's table, its record of choices and the
//! computers do not say the same: which of them is right, and what waits.

use super::{summary, Computer, Places, Registry, Row, Waiting};
use crate::api::wire::{NodeKind, NodeSummary};
use crate::controller::homes::{self, DAEDALUS};
use crate::link::wire::NodeState;
use crate::node::containers::ContainerApp;

/// Why an app does not go where it was chosen to go.
pub(super) enum Not {
    Now(String),
    AtAll(String),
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
        let rows = self.held().rows()?.clone();
        let mut all = Ok(());
        for (app, row) in rows {
            let sent = row.order.is_some_and(|o| o.sent);
            if !(row.runs || row.data || sent) {
                continue;
            }
            let (home, known) = (table.of(&app), number_at(registry, &row.on, &app));
            let there = home.computer == row.on.id;
            if there && home.number >= known {
                continue;
            }
            let free = match there {
                true => Ok(()),
                false => self.left_by(registry, &app, &home.computer),
            };
            let did = free.and_then(|()| self.homes.moves(&app, &row.on.id, known, DAEDALUS));
            all = did.map(|_| ()).and(all);
        }
        all
    }

    /// Nothing of `app` is at `computer`, where the table has it; or why that
    /// is not so, or not known.
    fn left_by(&self, registry: &Registry, app: &str, computer: &str) -> Result<(), String> {
        if computer == homes::FIRST {
            return (self.at_first)(app)?.map_or(Ok(()), Err);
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

    /// The app lives on the computer it was chosen for: the number to say it
    /// with. One that is said for the first time moves only when all is as it
    /// was at the choice.
    pub(super) fn goes_there(
        &self,
        registry: &Registry,
        app: &str,
        row: &Row,
        order: &Waiting,
    ) -> Result<u32, Not> {
        let home = self.homes.table()?.of(app);
        let there = home.computer == row.on.id;
        let name = &row.name;
        if order.sent && !there {
            return Err(Not::Now(format!(
                "{name} lives on another computer, as {} says.",
                homes::FILE
            )));
        }
        if !order.sent {
            if !there && order.from.unwrap_or(1) != home.number {
                return Err(Not::AtAll(format!(
                    "{name} moved after this was chosen, so nothing was started. Choose again."
                )));
            }
            let stays = (self.at_first)(app)?;
            let stays = stays.or_else(|| runs_already(registry, app, Some(&row.on.id)));
            if let Some(why) = stays {
                return Err(Not::AtAll(why));
            }
        }
        let by = Some(order.by.as_str()).filter(|by| !by.is_empty());
        let known = number_at(registry, &row.on, app);
        let home = self
            .homes
            .moves(app, &row.on.id, known, by.unwrap_or(DAEDALUS))?;
        Ok(home.number)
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

/// The number of the copy that computer says it has; 0 without one.
fn number_at(registry: &Registry, on: &Computer, app: &str) -> u32 {
    let node = summary(registry, on);
    node.map_or(0, |n| has(&n, app).map_or(0, |a| a.number))
}
