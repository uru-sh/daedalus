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

use super::lives::Not;
use super::{
    foreign, settle, version, Answer, Answers, Computer, Folder, Kept, Places, Row, DAEDALUS,
};
use crate::controller::homes;
use crate::controller::link::Registry;
use crate::controller::rotation::Keys;
use crate::identity::Identity;
use crate::line::talk;
use crate::list::{step, Images, Is, Line, List, Seen, Values, Wants, Why, Word, ANSWER};
use crate::net::Sock;
use crate::node::front::line;
use crate::util::{LockExt, Shutdown};

mod before;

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
pub(super) struct Next {
    on: Computer,
    number: u64,
    heard: u64,
    rows: BTreeMap<String, Row>,
    /// The apps that stop there for good (`Told::gone`).
    gone: BTreeMap<String, u64>,
}

impl Next {
    fn values(&self) -> Values {
        let its = self.rows.iter().filter(|(_, r)| !r.settled());
        let its = its.filter(|(_, r)| !r.values.is_empty());
        its.map(|(app, r)| (app.clone(), r.values.clone()))
            .collect()
    }

    /// It is still the last list, and the choice for `app` the one that is
    /// kept. A choice nobody heard is taken back without a new list, and the
    /// table can take seconds to write.
    fn stands(&self, kept: &Kept, app: &str) -> bool {
        let choice = |r: &Row| (r.since, r.on.id.clone());
        self.is_last(kept) && self.rows.get(app).map(choice) == kept.apps.get(app).map(choice)
    }

    fn is_last(&self, kept: &Kept) -> bool {
        let list = kept.lists.get(&self.on.id);
        list.is_some_and(|l| l.number == self.number)
    }
}

const CHANGED: &str = "it was changed meanwhile";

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
        // None that it has: there the ones that are there stay (`Carry::had`).
        had: match row.on.is_first() {
            true => Some(Images::new()),
            false => row.images.clone(),
        },
        disks: row.disks.clone(),
    })
}

impl Places {
    /// The lists that are not done yet.
    pub(super) fn due(&self) -> Vec<Next> {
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
                rows: (its.filter(|(_, r)| !r.gone && !r.held_back))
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

    /// The list is said without these. One whose choice is over stands as it
    /// stood before.
    fn leaves_out(&self, next: &Next, out: Vec<(&String, Not)>) {
        self.change(|kept| {
            for (app, not) in out {
                if !next.stands(kept, app) {
                    continue;
                }
                let Some(row) = kept.apps.get_mut(app) else {
                    continue;
                };
                row.held_back = true;
                let mut doing = self.doing.lock_ok();
                doing.remove(app);
                match not {
                    Not::Now(why) => {
                        doing.insert(app.clone(), (None, Some(Word::Other.says(why))));
                    }
                    Not::AtAll(why) => {
                        let seen = Seen {
                            thing: homes::thing(app),
                            of: row.since,
                            is: if row.runs() { Is::Runs } else { Is::Stuck },
                            next: None,
                            why: Some(why),
                            here: None,
                            keeps: row.data,
                        };
                        settle(row, seen);
                    }
                }
            }
            true
        });
    }

    /// The lines, once the table says that what they name lives there. None:
    /// something is left out, so the list is another one.
    pub(super) fn lines(&self, registry: &Registry, next: &Next) -> Result<Option<Vec<Line>>> {
        // The page says what it waits for.
        let waits = |why: String| {
            self.waits(next, &Word::NotRead.says(why.clone()));
            anyhow::anyhow!(why)
        };
        let table = self.homes.table().map_err(waits)?;
        let new = |row: &Row| !row.settled();
        let asked = next.rows.iter().filter(|(_, row)| new(row));
        let asked = asked.map(|(app, row)| (app, self.may_go(registry, app, row)));
        let out: Vec<_> = asked
            .filter_map(|(app, may)| Some((app, may.err()?)))
            .collect();
        if !out.is_empty() {
            self.leaves_out(next, out);
            return Ok(None);
        }
        let mut lines = Vec::new();
        for (app, row) in &next.rows {
            let mut home = table.of(app);
            if row.wanted && new(row) {
                let kept = self.held().kept().cloned();
                ensure!(kept.is_ok_and(|k| next.stands(&k, app)), CHANGED);
                let by = Some(row.by.as_str()).filter(|by| !by.is_empty());
                let known = self.number_at(registry, &next.on, app);
                let moved = (self.homes).moves(app, &next.on.id, known, by.unwrap_or(DAEDALUS));
                home = moved.map_err(waits)?;
            }
            // The number of a home that is elsewhere is not this copy's.
            let number = if home.computer == next.on.id {
                home.number
            } else {
                0
            };
            let mut line = line_of(app, row, number)?;
            let words = self.knows_its_words(registry, row);
            if foreign(registry, row.only, &row.on).is_some() || words.is_err() {
                // It stays as it is there, and its plan is not said again.
                line.wants = Wants::Stays;
            }
            lines.push(line);
        }
        lines.extend(next.gone.iter().map(|(app, since)| Line {
            thing: homes::thing(app),
            home: 0,
            since: *since,
            wants: Wants::Gone,
            forget: false,
            had: None,
            disks: BTreeMap::new(),
        }));
        Ok(Some(lines))
    }

    /// What is on its way is marked as heard, before it is said.
    fn sent(&self, next: &Next, only: Option<&str>) -> Result<()> {
        let its = |app: &str| only.is_none_or(|o| o == app) && next.rows.contains_key(app);
        let mut same = false;
        let mut news = false;
        let kept = self.change(|kept| {
            let mut new = next.rows.iter().filter(|(a, r)| its(a) && !r.settled());
            same = next.is_last(kept) && new.all(|(app, _)| next.stands(kept, app));
            let rows = kept.apps.iter_mut();
            for (_, row) in rows.filter(|(a, r)| its(a) && !r.settled() && !r.sent) {
                row.sent = true;
                news = true;
            }
            same && news
        });
        ensure!(same && (kept || !news), CHANGED);
        Ok(())
    }

    fn is_last(&self, next: &Next) -> bool {
        self.held().kept().is_ok_and(|kept| next.is_last(kept))
    }

    /// One word of a computer on its list. True: there is more to hear.
    fn hears(&self, next: &Next, answer: Answer) -> Result<bool> {
        let goes_on = answer.goes_on();
        match answer.why.clone() {
            Some(why) if why.word == Word::Old => {
                let new = next.rows.iter().filter(|(_, r)| !r.settled());
                let out = new.map(|(app, _)| (app, Not::AtAll(why.clone())));
                self.leaves_out(next, out.collect());
                self.heard(&next.on, next.number, vec![]);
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
        let Some(lines) = self.lines(registry, next)? else {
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
        folder: fn(&Places, &str, &Answers) -> Folder,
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
                    let mut did = this
                        .written_down(&registry)
                        .and_then(|()| this.stops_old(&registry))
                        .and_then(|()| this.says_again(&registry));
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
        waits.is_none_or(|(at, wait)| at.elapsed() >= wait)
            && (next.on.is_first() || registry.may_speak(key))
            && talking.now.lock_ok().insert(id.clone())
    }

    /// What waited and may be said now is in a new list: its computer has taken
    /// the one without it.
    fn says_again(&self, registry: &Registry) -> Result<(), String> {
        let rows = self.held().kept()?.apps.clone();
        for (app, row) in rows
            .into_iter()
            .filter(|(_, r)| r.held_back && !r.settled())
        {
            let may = self.may_go(registry, &app, &row);
            let mut doing = self.doing.lock_ok();
            if let Err(Not::Now(why)) = may {
                doing.insert(app, (None, Some(Word::Other.says(why))));
                continue;
            }
            doing.remove(&app);
            drop(doing);
            let mut held = self.held();
            let mut kept = held.kept()?.clone();
            let row = kept.apps.get(&app).filter(|r| r.held_back && !r.settled());
            let Some(mut row) = row.cloned() else {
                continue;
            };
            row.data = row.is_there();
            row.choose(self.next(&mut kept, &row.on)?);
            kept.apps.insert(app, row);
            self.keep(&mut held, kept)?;
        }
        Ok(())
    }

    fn speaks(
        self: &Arc<Self>,
        registry: &Arc<Registry>,
        keys: &Arc<Keys>,
        talking: &Arc<Talking>,
        next: Next,
    ) {
        let id = next.on.id.clone();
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
