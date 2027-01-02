//! What the addresses ask of the home around them (controller/address.rs): its
//! computers, where an app lives, and the two ways to say something to one. The
//! first computer of a home that keeps itself is asked without a line.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

use anyhow::{anyhow, Result};
use daedalus_core::net::line::{No, NoTalk};

use crate::address::{Ask, Said, LONGEST};
use crate::api::wire::NodeKind;
use crate::controller::address::{answers_outside, NoAnswer, Reach};
use crate::controller::home::apps;
use crate::controller::homes::{DAEDALUS, FIRST};
use crate::controller::link::Registry;
use crate::controller::placed::disks::Picked;
use crate::controller::placed::{Places, Put};
use crate::controller::questions::Answers;
use crate::line::talk;
use crate::link::wire::NodeState;
use crate::list::Is;
use crate::net::Sock;
use crate::node::front::{line, one_line};
use crate::service::web::operations::Context;
use crate::service::web::{own_home, placing};
use crate::util::Shutdown;

static HOME: OnceLock<Arc<Real>> = OnceLock::new();

pub(in crate::service) struct Real {
    registry: Weak<Registry>,
    /// This computer keeps its home by itself, so its own apps are among them.
    own: bool,
}

/// Before anything is asked of an address, and once.
pub(in crate::service) fn start(registry: &Arc<Registry>, own: bool, stop: Shutdown) {
    let Some(places) = registry.placed() else {
        return;
    };
    let registry = Arc::downgrade(registry);
    let real = HOME.get_or_init(|| Arc::new(Real { registry, own }));
    places.addresses.start(real.clone(), stop);
}

/// The home, for a page.
pub(super) fn home() -> Option<&'static Arc<Real>> {
    HOME.get()
}

/// How long a computer may take. The last two wait for a program to end.
fn within(ask: &Ask) -> Duration {
    Duration::from_secs(match ask {
        Ask::Gone | Ask::Agree { .. } => 600,
        _ => 30,
    })
}

impl Real {
    fn registry(&self) -> Result<Arc<Registry>, String> {
        let registry = self.registry.upgrade();
        registry.ok_or_else(|| "Daedalus is stopping.".into())
    }

    pub(super) fn is_own(&self) -> bool {
        self.own
    }

    pub(super) fn with<T>(
        &self,
        f: impl FnOnce(&Registry, &Arc<Places>) -> Result<T, String>,
    ) -> Result<T, String> {
        let registry = self.registry()?;
        let places = registry.placed().ok_or("Daedalus is still starting.")?;
        f(&registry, places)
    }

    fn key(&self, computer: &str) -> Option<[u8; 32]> {
        let registry = self.registry().ok()?;
        let node = registry.list().into_iter().find(|n| {
            n.id == computer && n.kind == NodeKind::Agent && n.state == NodeState::Approved
        })?;
        placing::key(&node)
    }

    fn over_the_line(&self, computer: &str, ask: &Ask) -> Result<Said> {
        let away = || anyhow!("not on its line");
        let key = self.key(computer).ok_or_else(away)?;
        let registry = self.registry().map_err(|e| anyhow!(e))?;
        anyhow::ensure!(registry.may_speak(&key), "not of this home");
        let held = registry.line().and_then(|l| l.held(&key));
        let talk = held.ok_or_else(away)?;
        let talk = talk.open(talk::ADDRESS, Duration::from_secs(5))?;
        let mut sock = Sock::Line(talk);
        sock.set_write_timeout(Some(Duration::from_secs(20)))?;
        sock.write_all(&one_line(ask))?;
        let text = line(&mut sock, LONGEST, within(ask))?;
        // Nothing of what was said: a key may be in it.
        serde_json::from_str(&text).map_err(|_| anyhow!("its answer cannot be read"))
    }
}

impl Reach for Real {
    fn computers(&self) -> Vec<String> {
        let first = (self.own && own_home::here()).then(|| FIRST.to_string());
        let all = self.registry().map(|r| r.list()).unwrap_or_default();
        let agents = all
            .into_iter()
            .filter(|n| n.kind == NodeKind::Agent && n.state == NodeState::Approved);
        first.into_iter().chain(agents.map(|n| n.id)).collect()
    }

    fn name(&self, computer: &str) -> Option<String> {
        if computer == FIRST {
            return self.own.then(crate::core::facts::hostname);
        }
        self.key(computer)?;
        let name = self.registry().ok()?.node_name(computer);
        Some(name.unwrap_or_else(|| computer.into()))
    }

    fn ask(&self, computer: &str, ask: &Ask) -> Result<Said, NoAnswer> {
        if computer == FIRST {
            let shared = own_home::shared().filter(|_| self.own);
            let shared = shared.ok_or(NoAnswer::Away)?;
            return Ok(crate::node::address::answer(&shared.front, ask));
        }
        self.over_the_line(computer, ask).map_err(|e| {
            let no = e.downcast_ref::<NoTalk>().and_then(|n| n.no);
            tracing::debug!(computer, error = format!("{e:#}"), "addresses: no answer");
            match no == Some(No::Unknown) {
                true => NoAnswer::Old,
                false => NoAnswer::Away,
            }
        })
    }

    fn lives(&self, app: &str) -> Result<Option<String>, String> {
        self.with(|registry, places| {
            if self.own && places.owns()?.contains_key(app) {
                return Ok(Some(FIRST.into()));
            }
            let all = places.all(registry)?.into_iter();
            let its = all.filter(|p| !matches!(p.is, Is::Off | Is::Leaving));
            Ok(its.into_iter().find(|p| p.app == app).map(|p| p.computer))
        })
    }

    fn put(&self, app: &str) -> Result<(), String> {
        let on = self.lives(app)?;
        if on.as_deref() == Some(FIRST) {
            // Its answers, its disks and its images stay as they are.
            let same = (&Answers::new(), Picked::new());
            return self.with(|_, places| apps::add(places, app, same, None, DAEDALUS));
        }
        let Some(computer) = on else {
            return Ok(());
        };
        self.with(|registry, places| {
            let placing = placing::placing_now(&Context::configured(), places)
                .ok_or("What the home knows of its apps cannot be read now.")?;
            let rows = places.all(registry)?;
            let had = rows.into_iter().find(|p| p.app == app);
            let person = had.as_ref().and_then(|p| p.only);
            let again = placing::PutIn {
                app: app.into(),
                computer,
                values: BTreeMap::new(),
                answers: Answers::new(),
                // None said: its files stay on the disk they are on.
                disks: Picked::new(),
            };
            let all = placing::known(registry, places, app);
            let put = placing::decide(again, &placing, &all, had, person, false)?;
            let by = DAEDALUS.into();
            places.put(registry, Put { by, ..put })
        })
    }

    fn stuck(&self, app: &str) -> Option<String> {
        let why = self.with(|registry, places| {
            if let Some((is, why, _)) = places.owns()?.remove(app).filter(|_| self.own) {
                return Ok(why.filter(|_| is == Is::Stuck));
            }
            let row = places.all(registry)?.into_iter().find(|p| p.app == app);
            Ok(row.filter(|p| p.is == Is::Stuck).and_then(|p| p.why))
        });
        Some(why.ok()??.says)
    }

    fn outside(&self, name: &str) -> bool {
        answers_outside(name)
    }
}
