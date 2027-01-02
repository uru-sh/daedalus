//! A look at each computer, over and over: what its front has open against the
//! rows, and the tunnel it is to run. It closes and it takes away. It opens
//! nothing: that is a person's, with a fresh passkey.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Addresses, Is, NoAnswer, Reach};
use crate::address::{Ask, Here, Leads, Said};
use crate::node::way_in::{Report, State};
use crate::util::{LockExt, Shutdown};

const TURN: Duration = Duration::from_secs(1);
/// Between two looks at a computer that has an address, and at any other.
const LOOK: Duration = Duration::from_secs(10);
const LOOK_SELDOM: Duration = Duration::from_secs(120);
/// Between two tries from outside, the shortest and the longest.
const TRY: Duration = Duration::from_secs(15);
const TRY_MAX: Duration = Duration::from_secs(15 * 60);

/// What a computer said last.
#[derive(Clone, Default)]
pub struct Seen {
    pub reached: bool,
    /// It has to be updated first.
    pub old: bool,
    pub apps: Vec<Here>,
    pub way: Option<Report>,
    pub cannot: Option<String>,
    pub by_port: bool,
    /// It is to run a tunnel whose key it has not.
    pub needs_key: bool,
    due: Option<Instant>,
    outside: Option<(Instant, Duration)>,
}

impl Addresses {
    pub fn seen(&self, computer: &str) -> Seen {
        let seen = self.seen.lock_ok();
        seen.get(computer).cloned().unwrap_or_default()
    }

    pub(super) fn remember(&self, computer: &str, said: &Said) {
        let mut seen = self.seen.lock_ok();
        let s = seen.entry(computer.into()).or_default();
        (s.reached, s.old, s.by_port) = (true, false, said.by_port);
        s.apps.clone_from(&said.apps);
        s.way.clone_from(&said.way);
        s.cannot.clone_from(&said.cannot);
    }

    pub(super) fn look_soon(&self, computer: &str) {
        let mut seen = self.seen.lock_ok();
        seen.entry(computer.into()).or_default().due = None;
    }

    pub fn start(self: &Arc<Self>, reach: Arc<dyn Reach>, stop: Shutdown) {
        let _ = self.stop.set(stop.clone());
        let this = self.clone();
        let run = move || {
            while !stop.wait(TURN) {
                this.sign.forget_unused();
                for computer in this.due(&*reach) {
                    let (this, reach) = (this.clone(), reach.clone());
                    let look = move || this.look(&*reach, &computer);
                    // Without a thread it is looked at the next time.
                    let _ = std::thread::Builder::new()
                        .name("address".into())
                        .spawn(look);
                }
            }
        };
        let spawned = std::thread::Builder::new()
            .name("addresses".into())
            .spawn(run);
        if let Err(e) = spawned {
            tracing::error!(error = %e, "addresses: no thread, so nothing is closed by itself");
        }
    }

    /// Who is to be looked at now. Each is put off as it is handed out.
    fn due(&self, reach: &dyn Reach) -> Vec<String> {
        let now = Instant::now();
        let ways = self.kept().map(|k| k.computers).unwrap_or_default();
        let mut seen = self.seen.lock_ok();
        let mut due = reach.computers();
        due.retain(|id| {
            let s = seen.entry(id.clone()).or_default();
            if s.due.is_some_and(|at| now < at) {
                return false;
            }
            let often = ways.contains_key(id) || s.apps.iter().any(|h| h.open) || !s.reached;
            s.due = Some(now + if often { LOOK } else { LOOK_SELDOM });
            true
        });
        due
    }

    /// One look at one computer, and what follows from it.
    pub fn look(&self, reach: &dyn Reach, computer: &str) {
        let Some(_turn) = self.turn(computer) else {
            return;
        };
        let said = match reach.ask(computer, &Ask::Look) {
            Ok(said) => said,
            Err(no) => {
                let mut seen = self.seen.lock_ok();
                let s = seen.entry(computer.into()).or_default();
                (s.reached, s.old) = (no == NoAnswer::Old, no == NoAnswer::Old);
                return;
            }
        };
        self.remember(computer, &said);
        // A change that begins now waits for this turn.
        if self.works_on(computer) {
            return;
        }
        if let Err(why) = self.agree(reach, computer, &said) {
            tracing::warn!(computer, why, "addresses: not as it should be yet");
        }
    }

    fn agree(&self, reach: &dyn Reach, computer: &str, said: &Said) -> Result<(), String> {
        // An app that left takes no address along.
        for (app, _) in self.kept()?.on(computer) {
            if reach.lives(app)?.as_deref() != Some(computer) {
                tracing::warn!(app, computer, "addresses: its app left, so it is closed");
                self.change(|kept| {
                    kept.shut(app);
                    true
                })?;
            }
        }
        let kept = self.kept()?;
        for here in &said.apps {
            let row = kept.apps.get(&here.app).filter(|r| r.computer == computer);
            let wanted =
                row.is_some_and(|r| r.is == Is::Open && here.name.as_ref() == Some(&r.name));
            match (here.open, row) {
                (true, _) if !wanted => {
                    tracing::warn!(
                        app = here.app,
                        computer,
                        "addresses: open, and not wanted: closed"
                    );
                    let app = here.app.clone();
                    let said = reach.ask(computer, &Ask::Close { app });
                    let said = said.map_err(|no| no.says(&self.called(reach, computer)))?;
                    self.remember(computer, &said);
                    if let Some(why) = said.no {
                        return Err(why);
                    }
                }
                // Its computer lost the key, or somebody closed it there.
                (false, Some(row))
                    if row.is == Is::Open && here.name.as_ref() == Some(&row.name) =>
                {
                    tracing::warn!(
                        app = here.app,
                        computer,
                        "addresses: closed on its computer"
                    );
                    self.change(|kept| {
                        kept.shut(&here.app);
                        true
                    })?;
                }
                _ => {}
            }
        }
        let kept = self.kept()?;
        let tunnel = kept.computers.get(computer).and_then(|w| w.tunnel.clone());
        let leads = match (kept.on(computer).next(), tunnel) {
            (None, _) => Leads::None,
            (Some(_), Some(tunnel)) => Leads::By(tunnel),
            // It was cut off before there was one.
            (Some(_), None) => return Ok(()),
        };
        let said = reach.ask(computer, &Ask::Agree { leads });
        let said = said.map_err(|no| no.says(&self.called(reach, computer)))?;
        self.remember(computer, &said);
        if let Some(s) = self.seen.lock_ok().get_mut(computer) {
            s.needs_key = said.needs_key;
        }
        if let Some(why) = said.no {
            return Err(why);
        }
        let open = kept.on(computer).find(|(_, r)| r.is == Is::Open);
        if let Some((_, row)) = open {
            self.tries(reach, computer, &row.name, said.way.as_ref());
        }
        Ok(())
    }

    /// Connected is not reached: after each new line to Cloudflare an address is
    /// opened from outside again.
    fn tries(&self, reach: &dyn Reach, computer: &str, name: &str, way: Option<&Report>) {
        let waits = {
            let mut seen = self.seen.lock_ok();
            let s = seen.entry(computer.into()).or_default();
            if way.is_none_or(|w| w.state != State::Connected) {
                s.outside = None;
                return;
            }
            let (at, wait) = s.outside.unwrap_or((Instant::now(), TRY));
            if Instant::now() < at {
                return;
            }
            s.outside = Some((Instant::now() + wait, (wait * 2).min(TRY_MAX)));
            wait
        };
        let well = reach.outside(name);
        tracing::info!(
            computer,
            well,
            again = waits.as_secs(),
            "addresses: opened from outside"
        );
        let _ = reach.ask(computer, &Ask::Opened { well });
    }
}
