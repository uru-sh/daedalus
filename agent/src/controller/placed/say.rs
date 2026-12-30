//! Says each computer its list, and hears how it stands. A computer is spoken
//! to once at a time, as soon as it is on its line and something changed. Who
//! may speak is asked before each list, and it is signed then, by today's key.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use daedalus_core::meeting::signed::Bytes32;
use daedalus_core::net::line::{Held, No, NoTalk};

use super::{foreign, version, Answer, Computer, Folder, Places, Row, DAEDALUS};
use crate::controller::homes;
use crate::controller::link::Registry;
use crate::controller::rotation::Keys;
use crate::identity::Identity;
use crate::line::talk;
use crate::list::before::{Order, Said, Stand, SAID};
use crate::list::{step, Line, List, Values, Wants, Why, Word, ANSWER};
use crate::net::Sock;
use crate::node::front::line;
use crate::util::{LockExt, Shutdown};

const LOOK: Duration = Duration::from_millis(300);
/// How long a computer on its line has to take a talk.
const OPEN: Duration = Duration::from_secs(5);
/// One that works on it says so every few seconds.
const QUIET: Duration = Duration::from_secs(30);
/// Between two tries, the shortest and the longest.
const AGAIN: Duration = Duration::from_secs(2);
const AGAIN_MAX: Duration = Duration::from_secs(60);

/// A computer that is being spoken to is not spoken to twice.
#[derive(Default)]
struct Talking {
    now: Mutex<BTreeSet<String>>,
    /// By the computer's ID: the last try, and the time to the next.
    tries: Mutex<BTreeMap<String, (Instant, Duration)>>,
}

/// What a computer is told: its list as it is now.
struct Next {
    on: Computer,
    number: u64,
    heard: u64,
    rows: BTreeMap<String, Row>,
    /// The apps that have no line any more.
    gone: BTreeSet<String>,
}

impl Next {
    fn values(&self) -> Values {
        let its = self.rows.iter().filter(|(_, r)| !r.settled());
        let its = its.filter(|(_, r)| !r.values.is_empty());
        its.map(|(app, r)| (app.clone(), r.values.clone()))
            .collect()
    }
}

fn line_of(app: &str, row: &Row, home: u32) -> Result<Line> {
    Ok(Line {
        thing: homes::thing(app),
        home,
        since: row.since,
        wants: match &row.plan {
            _ if !row.wanted => Wants::Off,
            None => Wants::Stays,
            Some(plan) => Wants::Plan(serde_json::to_value(plan)?),
        },
        forget: row.delete,
        had: row.images.clone(),
    })
}

impl Places {
    /// The lists that are not done yet.
    fn due(&self) -> Vec<Next> {
        let held = self.held();
        let Ok(kept) = held.kept() else {
            return Vec::new();
        };
        let due = kept.lists.iter().filter(|(_, l)| l.done < l.number);
        let next = |(id, list): (&String, &super::Told)| {
            let its = kept.apps.iter().filter(|(_, r)| r.on.id == *id);
            let on = || its.clone().next().map(|(_, r)| r.on.clone());
            Some(Next {
                on: list.on.clone().or_else(on)?,
                number: list.number,
                gone: list.gone.clone(),
                heard: list.heard,
                rows: (its.filter(|(_, r)| !r.gone))
                    .map(|(app, r)| (app.clone(), r.clone()))
                    .collect(),
            })
        };
        due.filter_map(next).collect()
    }

    /// Why what is on its way to `on` waits, for the pages.
    fn waits(&self, next: &Next, why: &Why) {
        let mut doing = self.doing.lock_ok();
        for app in next
            .rows
            .iter()
            .filter(|(_, r)| !r.settled())
            .map(|(a, _)| a)
        {
            doing.insert(app.clone(), (None, Some(why.clone())));
        }
    }

    /// A choice ends here, before its computer heard it.
    fn ends(&self, next: &Next, app: &str, row: &Row, why: Why) {
        let ran = row.runs;
        let seen = crate::list::Seen {
            thing: homes::thing(app),
            of: row.since,
            is: if ran {
                crate::list::Is::Runs
            } else {
                crate::list::Is::Stuck
            },
            next: None,
            why: Some(why),
            here: None,
            keeps: row.data,
        };
        self.heard(&next.on, next.number, vec![seen]);
    }

    /// The lines, once the table says that what they name lives there. None:
    /// one of them ended meanwhile, so there is another list.
    fn lines(&self, next: &Next) -> Result<Option<Vec<Line>>> {
        let table = self.homes.table();
        let table = table.map_err(|why| {
            // The page says what it waits for.
            self.waits(next, &Word::NotRead.says(why.clone()));
            anyhow::anyhow!(why)
        })?;
        let mut lines = Vec::new();
        for (app, row) in &next.rows {
            let mut home = table.of(app);
            if row.wanted && !row.settled() && home.computer != next.on.id {
                let moved = row.home.is_some_and(|number| number != home.number);
                if moved && !row.sent {
                    let says = "It moved to another computer since this was chosen. Choose again.";
                    self.ends(next, app, row, Word::Moved.says(says));
                    return Ok(None);
                }
                let by = Some(row.by.as_str()).filter(|by| !by.is_empty());
                home = (self.homes.moves(app, &next.on.id, by.unwrap_or(DAEDALUS))).map_err(
                    |why| {
                        self.waits(next, &Word::NotRead.says(why.clone()));
                        anyhow::anyhow!(why)
                    },
                )?;
            }
            lines.push(line_of(app, row, home.number)?);
        }
        Ok(Some(lines))
    }

    /// What is on its way is marked as heard, before it is said.
    fn sent(&self, next: &Next, only: Option<&str>) -> Result<()> {
        let its = |app: &str| only.is_none_or(|o| o == app) && next.rows.contains_key(app);
        let mut same = false;
        let mut news = false;
        let kept = self.change(|kept| {
            same = kept.lists.get(&next.on.id).map(|l| l.number) == Some(next.number);
            let rows = kept.apps.iter_mut();
            for (_, row) in rows.filter(|(a, r)| its(a) && !r.settled() && !r.sent) {
                row.sent = true;
                news = true;
            }
            same && news
        });
        ensure!(same && (kept || !news), "it was changed meanwhile");
        Ok(())
    }

    fn is_last(&self, next: &Next) -> bool {
        let held = self.held();
        let kept = held.kept().ok();
        let list = kept.and_then(|k| k.lists.get(&next.on.id));
        list.is_some_and(|l| l.number == next.number)
    }

    /// One word of a computer on its list. True: there is more to hear.
    fn hears(&self, next: &Next, answer: Answer) -> Result<bool> {
        let goes_on = answer.goes_on();
        match answer.why.clone() {
            Some(why) if why.word == Word::Old => {
                for (app, row) in next.rows.iter().filter(|(_, r)| !r.settled()) {
                    self.ends(next, app, row, why.clone());
                }
                return Ok(false);
            }
            Some(why) => {
                self.waits(next, &why);
                ensure!(goes_on, "{}", why.says);
            }
            None => self.heard(&next.on, next.number, answer.seen),
        }
        Ok(goes_on && self.is_last(next))
    }

    fn list(
        &self,
        next: &Next,
        lines: Vec<Line>,
        home: &Identity,
        to: &[u8; 32],
    ) -> Result<String> {
        List {
            home: Bytes32(*home.public_key().as_bytes()),
            computer: Bytes32(*to),
            number: next.number,
            heard: next.heard,
            lines,
            values: next.values(),
        }
        .sign(home)
    }

    /// Says one list, and hears what becomes of it.
    fn say(&self, registry: &Registry, keys: &Keys, next: &Next) -> Result<()> {
        let Some(lines) = self.lines(next)? else {
            return Ok(());
        };
        let home = keys.forward();
        if next.on.is_first() {
            let own = self.own.get().context("its own loop does not run yet")?;
            self.sent(next, None)?;
            let text = self.list(next, lines, &home, own.me())?;
            let mut did = Ok(false);
            own.hear(&text, Some(*home.public_key().as_bytes()), &mut |answer| {
                did = self.hears(next, answer.clone());
                matches!(did, Ok(true))
            });
            did?;
        } else {
            let line_to = registry.line().context("no line here")?;
            let held = line_to.held(&next.on.key.0).context("not on its line")?;
            match held.open(talk::LIST, OPEN) {
                Ok(talk) => {
                    self.sent(next, None)?;
                    let text = self.list(next, lines, &home, &next.on.key.0)?;
                    let mut sock = Sock::Line(talk);
                    speak(&mut sock, text)?;
                    loop {
                        let said = line(&mut sock, ANSWER, QUIET)?;
                        step();
                        if !self.hears(next, serde_json::from_str(&said)?)? {
                            break;
                        }
                    }
                }
                Err(NoTalk {
                    no: Some(No::Unknown),
                    ..
                }) => self.say_before(registry, &home, &held, next, lines)?,
                Err(e) => return Err(e).context("it takes no list"),
            }
        }
        tracing::info!(computer = %next.on.id, number = next.number, "placed: said");
        let held = self.held();
        let list = held.kept().ok().and_then(|k| k.lists.get(&next.on.id));
        // A newer one is said at once.
        ensure!(
            list.is_none_or(|l| l.done >= l.number || l.number != next.number),
            "not now"
        );
        Ok(())
    }

    /// The same to a Daedalus that knows no list (list/before.rs): each line
    /// that changed, the oldest first.
    fn say_before(
        &self,
        registry: &Registry,
        home: &Identity,
        held: &Held,
        next: &Next,
        mut lines: Vec<Line>,
    ) -> Result<()> {
        lines.retain(|l| {
            let row = daedalus_plan::rows::app_of(&l.thing).and_then(|app| next.rows.get(app));
            row.is_some_and(|r| !r.settled())
        });
        // An order leaves what it does not name, so what has no line is named.
        lines.extend(next.gone.iter().map(|app| Line {
            thing: homes::thing(app),
            home: 0,
            since: next.number,
            wants: Wants::Off,
            forget: false,
            had: None,
        }));
        lines.sort_by_key(|l| l.since);
        for its in lines {
            let app = daedalus_plan::rows::app_of(&its.thing).unwrap_or_default();
            let row = next.rows.get(app);
            // A computer that just came back has not said its version yet.
            let theirs = version(registry, &next.on);
            let theirs = match &its.wants {
                Wants::Plan(_) => theirs.context("its version is not known yet")?,
                _ => theirs.unwrap_or_default(),
            };
            let by = Bytes32(*home.public_key().as_bytes());
            let order = match Order::of(&its, by, &theirs, &next.values()) {
                Ok(order) => order,
                Err(why) => {
                    if let Some(row) = row {
                        self.ends(next, app, row, Word::Failed.says(why));
                    }
                    continue;
                }
            };
            let talk = held.open(talk::RUN, OPEN);
            let mut sock = Sock::Line(talk.context("it takes no orders")?);
            self.sent(next, Some(app))?;
            speak(&mut sock, order.sign(home, &next.on.key.0)?)?;
            loop {
                let said: Said = serde_json::from_str(&line(&mut sock, SAID, QUIET)?)?;
                ensure!(said.number == its.since, "an answer to another order");
                step();
                let stand = said.stand;
                self.heard(
                    &next.on,
                    next.number,
                    vec![said.seen(&its, row.is_some_and(|r| r.runs))],
                );
                match stand {
                    Stand::Doing => {}
                    Stand::Later => bail!("not now"),
                    _ => break,
                }
            }
        }
        // Nothing changed for it: an older one is not told what stays.
        self.heard(&next.on, next.number, vec![]);
        Ok(())
    }

    /// The first computer takes a list too, in its own loop.
    pub fn keeps_here(&self, own: Arc<crate::node::list::Lines>) {
        let _ = self.own.set(own);
    }

    /// Says what is due, until `stop`. `folder`: what this home's folders say
    /// of an app that runs on the first computer.
    pub fn start(
        self: &Arc<Self>,
        registry: Weak<Registry>,
        keys: Arc<Keys>,
        folder: fn(&str) -> Folder,
        stop: Shutdown,
    ) {
        let talking = Arc::new(Talking::default());
        let this = self.clone();
        let run = move || {
            let mut heard = Instant::now();
            // When the table is looked at next, and how long after that.
            let mut write = (Instant::now(), AGAIN);
            let mut looked = false;
            while !stop.wait(LOOK) {
                let Some(registry) = registry.upgrade() else {
                    return;
                };
                if heard.elapsed() >= AGAIN {
                    heard = Instant::now();
                    this.hear(&registry);
                }
                if Instant::now() >= write.0 {
                    let mut did = this.written_down();
                    // The folders are read once, so this is asked once.
                    if did.is_ok() && !looked && this.own.get().is_some() {
                        did = this.look(folder);
                        looked = did.is_ok();
                    }
                    let wait = match did {
                        Ok(()) => AGAIN,
                        Err(e) => {
                            tracing::warn!(error = %e, "placed");
                            (write.1 * 2).min(AGAIN_MAX)
                        }
                    };
                    write = (Instant::now() + wait, wait);
                }
                for next in this.due() {
                    if this.may(&registry, &talking, &next) {
                        this.speaks(&registry, &keys, &talking, next);
                    }
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("lists".into()).spawn(run) {
            tracing::error!(error = %e, "placed: no thread, so no app is sent anywhere");
        }
    }

    /// It can hear its list now, and may.
    fn may(&self, registry: &Registry, talking: &Talking, next: &Next) -> bool {
        let (id, key) = (&next.on.id, &next.on.key.0);
        if next.on.is_first() {
            if self.own.get().is_none() {
                return false;
            }
        } else if registry.line().is_none_or(|l| l.held(key).is_none()) {
            // Back on its line, it hears it at once.
            talking.tries.lock_ok().remove(id);
            return false;
        }
        let waits = talking.tries.lock_ok().get(id).copied();
        // What is another person's now is not said to it.
        let mut news = next.rows.values().filter(|r| !r.settled());
        waits.is_none_or(|(at, wait)| at.elapsed() >= wait)
            && (next.on.is_first()
                || (!news.any(|r| foreign(registry, r.only, &r.on).is_some())
                    && registry.may_speak(key)))
            && talking.now.lock_ok().insert(id.clone())
    }

    fn speaks(
        self: &Arc<Self>,
        registry: &Arc<Registry>,
        keys: &Arc<Keys>,
        talking: &Arc<Talking>,
        mut next: Next,
    ) {
        let id = next.on.id.clone();
        for row in next.rows.values_mut() {
            // It stays as it is there, and its plan is not said again.
            if foreign(registry, row.only, &row.on).is_some() {
                row.plan = None;
            }
        }
        let (this, registry) = (self.clone(), registry.clone());
        let (keys, all) = (keys.clone(), talking.clone());
        let say = move || {
            let id = &next.on.id;
            let said = this.say(&registry, &keys, &next);
            // What it does is known while it says so, and why it waits after.
            (this.doing.lock_ok())
                .retain(|app, (_, why)| why.is_some() || !next.rows.contains_key(app));
            let mut tries = all.tries.lock_ok();
            if let Err(e) = said {
                tracing::info!(computer = %id, error = format!("{e:#}"), "placed: said again later");
                let wait = tries.get(id).map_or(AGAIN, |(_, w)| *w * 2);
                tries.insert(id.clone(), (Instant::now(), wait.min(AGAIN_MAX)));
            } else {
                tries.remove(id);
            }
            drop(tries);
            all.now.lock_ok().remove(id);
        };
        let spawned = std::thread::Builder::new().name("list".into()).spawn(say);
        if spawned.is_err() {
            talking.now.lock_ok().remove(&id);
        }
    }
}

fn speak(sock: &mut Sock, text: String) -> Result<()> {
    sock.set_write_timeout(Some(QUIET))?;
    step();
    sock.write_all(text.as_bytes())?;
    sock.write_all(b"\n")?;
    step();
    Ok(())
}
