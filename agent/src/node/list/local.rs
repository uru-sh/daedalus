//! The list asks the runner of this computer.

use std::sync::Arc;
use std::time::SystemTime;

use super::{Did, Runs};
use crate::core::shared::Shared;
use crate::list::{Images, Word};
use crate::node::containers::{self, Ask, Carry};

/// The containers here.
pub struct Local(pub Arc<Shared>);

impl Runs for Local {
    fn on(&self) -> Option<SystemTime> {
        containers::said_on()
    }
    fn free(&self) -> bool {
        self.0.containers.free()
    }
    fn ask(&self, carry: Carry) -> Result<u32, String> {
        self.0.containers.ask(Ask::Carry(carry))
    }
    fn answer(&self, id: u32) -> Option<Did> {
        let report = self.0.containers.get().filter(|r| r.doing.is_none())?;
        let last = report.last.filter(|l| l.id >= id)?;
        Some(match (last.id == id, last.ok, last.waits) {
            (false, ..) => Did::Unknown,
            (_, true, _) => Did::Done(last.said),
            (_, _, true) => Did::Waits(Word::NoInternet.says(last.said)),
            _ => Did::Not(Word::Failed.says(last.said)),
        })
    }
    fn doing(&self) -> Option<String> {
        self.0.containers.get()?.doing
    }
    fn bare(&self) -> bool {
        self.free()
            && (self.0.containers.get()).is_some_and(|r| r.problem.is_none() && r.apps.is_empty())
    }
    fn images(&self, app: &str) -> Option<Images> {
        let report = self.0.containers.get()?;
        let app = report.apps.into_iter().find(|a| a.id == app)?;
        Some(app.images())
    }
    fn put_secret(&self, app: &str, name: &str, lines: &str) -> Result<bool, String> {
        let new = containers::secret(app, name)?.is_none();
        containers::put_secret(app, name, lines).map(|()| new)
    }
    fn drop_secret(&self, app: &str, name: &str) {
        containers::drop_secret(app, name);
    }
    fn keeps(&self, app: &str) -> bool {
        containers::keeps(app)
    }
}
