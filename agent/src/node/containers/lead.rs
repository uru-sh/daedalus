//! What the apps' own front (node/front/) hears of the apps here.

use daedalus_plan::document::{App, Who};

use super::{ends, Containers, ContainersReport, Machine};
use crate::node::front;

/// The apps with a way in, for the front. One that is not to be opened now has
/// the reason with it.
pub(super) fn opens<M: Machine>(
    r: &Containers<M>,
    now: Option<&ContainersReport>,
) -> Vec<front::App> {
    let apps = r.state.current.iter().flat_map(|p| &p.apps);
    let app = |(id, a): (&String, &App)| {
        let route = a.route.as_ref()?;
        let x = a.addresses.get(&route.address)?;
        let not = match now {
            None => Some("It is being started.".into()),
            Some(now) => match now.apps.iter().find(|a| a.id == *id) {
                None => now.problem.clone(),
                Some(a) if a.waiting.is_some() => a.waiting.clone(),
                Some(a) => {
                    let up = a.runs.iter().any(|r| r.name == x.run && r.running);
                    let why = a.stopped.as_ref().map_or("stopped", |_| ends::TOO_MUCH);
                    (!up).then(|| format!("It {why}. It is being started again."))
                }
            },
        };
        Some(front::App {
            id: id.clone(),
            name: a.name.clone(),
            who: route.who,
            network: route.home_network,
            public: (route.who == Who::Keyed).then(|| route.name.clone()),
            at: r.at(id, &x.run, x.port)?,
            not,
        })
    };
    apps.filter_map(app).collect()
}

/// What runs here, to the front. An app that left the plan, or that the plan no
/// longer opens to a key under its name, has no address any more. Not said
/// while a plan is on its way: it may be taken back.
pub(super) fn lead_to<M: Machine>(
    front: &front::Front,
    r: &Containers<M>,
    now: Option<&ContainersReport>,
) {
    named(front, r);
    front.here(opens(r, now));
}

fn named<M: Machine>(front: &front::Front, r: &Containers<M>) {
    if r.state.next.is_none() {
        let apps = r.state.current.iter().flat_map(|p| &p.apps);
        let keyed = apps.filter_map(|(id, a)| {
            let route = a.route.as_ref().filter(|r| r.who == Who::Keyed)?;
            Some((id.clone(), route.name.clone()))
        });
        front.named(&keyed.collect());
    }
}

/// The apps are switched off here. One that could not be stopped is not open
/// either, and its address stays for as long as it is in the plan.
pub(super) fn shut<M: Machine>(
    front: &front::Front,
    r: &mut Containers<M>,
    leave: impl FnOnce(&mut Containers<M>) -> Result<(), String>,
) -> Result<(), String> {
    front.here(vec![]);
    let left = leave(r);
    named(front, r);
    left
}
