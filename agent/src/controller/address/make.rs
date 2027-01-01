//! Giving an app its address, and taking it away: the order of it, and what is
//! written down before each step. Nothing here is taken back after a cut. The
//! rows say what is wanted, so the next run reads Cloudflare again and does the
//! rest.

use std::io::Read;
use std::time::{Duration, Instant};

use super::{Account, Addresses, Allowed, Is, Kept, Left, NoAnswer, Reach, Row, Way};
use crate::address::{Ask, Said};
use crate::controller::cloudflare::plan::{self, Want, Whose};
use crate::controller::cloudflare::{http, Cloudflare, Home, Settled};
use crate::node::front::public::CLOSED;
use crate::util::LockExt;

/// How long an app may take to hear its name. It may start again with it, and
/// bring another version first.
const READY: Duration = Duration::from_secs(15 * 60);
/// A new name is known everywhere after some seconds, and the first line to
/// Cloudflare needs its program.
const OUTSIDE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 4 * 60 });
/// Asked before it is there, a name can stay unknown to this network for half an
/// hour.
const FIRST: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 5 });
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 2_000 });
const TURN: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// The app hears its name, on its computer.
    Ready,
    Tunnel,
    Name,
    Outside,
    /// Names are taken away at Cloudflare.
    Removing,
}

/// What is done now, or how the last one ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// None: names that are closed are taken away at Cloudflare.
    pub app: Option<String>,
    pub computer: String,
    pub step: Step,
    pub over: bool,
    /// Why it stopped.
    pub error: Option<String>,
    /// The name is somebody else's: nothing was begun, and another can be said.
    pub taken: bool,
    /// The first home of this copy may still live. What the change would take
    /// away from it: the person says first whether it does.
    pub copy: Option<Vec<String>>,
}

pub struct Show {
    pub app: String,
    pub computer: String,
    pub label: String,
    pub domain: String,
}

/// Why a run stopped.
enum Stop {
    Said(String),
    Taken(String),
    Copy(Vec<String>),
}

impl From<String> for Stop {
    fn from(why: String) -> Self {
        Self::Said(why)
    }
}

impl Addresses {
    pub fn job(&self) -> Option<Job> {
        self.job.lock_ok().clone()
    }

    /// Whether something is under way for this computer.
    pub(super) fn works_on(&self, computer: &str) -> bool {
        let job = self.job.lock_ok();
        job.as_ref()
            .is_some_and(|j| !j.over && j.computer == computer)
    }

    fn step(&self, step: Step) {
        if let Some(job) = self.job.lock_ok().as_mut() {
            job.step = step;
        }
    }

    /// Takes the one place for a job.
    fn begins(&self, app: Option<&str>, computer: &str, step: Step) -> Result<(), String> {
        let mut job = self.job.lock_ok();
        if job.as_ref().is_some_and(|j| !j.over) {
            return Err("Another address is being changed now. Wait until that is done.".into());
        }
        *job = Some(Job {
            app: app.map(Into::into),
            computer: computer.into(),
            step,
            over: false,
            error: None,
            taken: false,
            copy: None,
        });
        Ok(())
    }

    fn ends(&self, did: Result<(), Stop>) {
        let mut job = self.job.lock_ok();
        let Some(job) = job.as_mut() else { return };
        job.over = true;
        match did {
            Ok(()) => {}
            Err(Stop::Said(why)) => job.error = Some(why),
            Err(Stop::Taken(why)) => (job.error, job.taken) = (Some(why), true),
            Err(Stop::Copy(takes)) => job.copy = Some(takes),
        }
    }

    fn waits(&self, long: Duration) -> Result<(), Stop> {
        match self.pauses(long) {
            true => Err(Stop::Said("Your home stopped meanwhile.".into())),
            false => Ok(()),
        }
    }

    /// Its turn with this computer. A look there can wait for a program to end.
    fn waits_for_turn(&self, computer: &str) -> Result<super::Turn<'_>, Stop> {
        loop {
            if let Some(turn) = self.turn(computer) {
                return Ok(turn);
            }
            self.waits(TURN)?;
        }
    }

    /// Opens an app to whoever brings its key, or goes on where that was cut
    /// off. It answers once it has begun; `run` is the rest of it.
    pub fn show(&self, show: &Show) -> Result<impl FnOnce(&Self, &dyn Reach), String> {
        label(&show.label)?;
        self.kept()?;
        let (app, computer) = (show.app.clone(), show.computer.clone());
        let name = format!("{}.{}", show.label, show.domain);
        let domain = show.domain.clone();
        self.begins(Some(&app), &computer, Step::Ready)?;
        let Some((at, allowed)) = self.sign.take() else {
            let why = "The sign-in with Cloudflare is over. Sign in again.";
            self.ends(Err(Stop::Said(why.into())));
            return Err(why.into());
        };
        Ok(move |this: &Self, reach: &dyn Reach| {
            let _turn = match this.waits_for_turn(&computer) {
                Ok(turn) => turn,
                Err(stop) => return this.ends(Err(stop)),
            };
            let row = Row {
                computer,
                name,
                domain,
                is: Is::Making,
            };
            let begun = match this.before(reach, &at, &allowed, &app, &row) {
                Ok(way) => this.write_row(&app, &row, way),
                Err(stop) => Err(stop),
            };
            // Nothing was changed yet, so the sign-in is good for another try.
            if let Err(stop) = begun {
                this.sign.give_back(at, allowed);
                return this.ends(Err(stop));
            }
            let did = this.makes(reach, at, &app, &row);
            this.ends(did);
        })
    }

    /// All that can stand in the way, asked before anything is written.
    fn before(
        &self,
        reach: &dyn Reach,
        at: &Cloudflare,
        allowed: &Allowed,
        app: &str,
        row: &Row,
    ) -> Result<Way, Stop> {
        let on = &row.computer;
        let called = reach
            .name(on)
            .ok_or("That is not one of your computers.".to_string())?;
        if reach.lives(app)?.as_ref() != Some(on) {
            return Err(Stop::Said(format!("The app is not on {called} any more.")));
        }
        let said = reach.ask(on, &Ask::Look).map_err(|no| no.says(&called))?;
        if let Some(why) = said.cannot {
            return Err(Stop::Said(sentence(&why)));
        }
        let account = allowed.account_of(&row.domain);
        let account = account.ok_or("This sign-in does not see that domain.".to_string())?;
        let kept = self.kept()?;
        let had = kept.computers.get(on);
        if let Some(had) = had.filter(|w| w.account.id != account.id) {
            return Err(Stop::Said(format!(
                "{called} is reached through the Cloudflare account {} already, and {} is in {}. Use a domain of the first one, or close every address of {called} first.",
                had.account.called(), row.domain, account.called()
            )));
        }
        let mut way = had.cloned().unwrap_or_else(|| Way {
            whose: None,
            tunnel: None,
            account: account.clone(),
            name: called,
            left: Default::default(),
            copied: false,
        });
        way.account = account;
        let mut next = kept.clone();
        next.takes(app, row, way.clone());
        // A word that is not written down yet is of nobody: it finds nothing.
        let want = next
            .want(on, Whose::random())
            .ok_or("no such computer".to_string())?;
        let plan = at.plan(&want).map_err(|no| no.to_string())?;
        if let Some(no) = plan.left.iter().find(|l| l.name == row.name) {
            return Err(Stop::Taken(no.why.clone()));
        }
        if way.copied {
            if plan.tunnel.is_some() {
                let takes = plan.takes_away().into_iter().map(String::from);
                return Err(Stop::Copy(takes.collect()));
            }
            way.copied = false;
        }
        Ok(way)
    }

    fn write_row(&self, app: &str, row: &Row, way: Way) -> Result<(), Stop> {
        let wrote = self.change(|kept| {
            kept.takes(app, row, way);
            true
        });
        wrote.map(|_| ()).map_err(Stop::Said)
    }

    fn makes(&self, reach: &dyn Reach, at: Cloudflare, app: &str, row: &Row) -> Result<(), Stop> {
        let ready = self.ready(reach, app, row);
        if let Err(stop) = ready {
            self.sign.used(at.end());
            return Err(stop);
        }
        let way = self.kept()?.computers.remove(&row.computer);
        self.step(match way.is_some_and(|w| w.tunnel.is_some()) {
            true => Step::Name,
            false => Step::Tunnel,
        });
        let left = self.settles(reach, at, &row.computer)?;
        if let Some(no) = left.iter().find(|l| l.name == row.name) {
            return Err(Stop::Said(no.why.clone()));
        }
        self.opens(reach, app, row)
    }

    /// The app's computer knows the name, and keeps it closed.
    fn ready(&self, reach: &dyn Reach, app: &str, row: &Row) -> Result<(), Stop> {
        self.step(Step::Ready);
        let on = &row.computer;
        let called = self.called(reach, on);
        reach.put(app)?;
        let end = Instant::now() + READY;
        loop {
            let said = match reach.ask(on, &Ask::Look) {
                Ok(said) => Some(said),
                Err(NoAnswer::Away) => None,
                Err(old) => return Err(Stop::Said(old.says(&called))),
            };
            if let Some(said) = &said {
                self.remember(on, said);
            }
            let here = said.iter().flat_map(|s| &s.apps);
            if here
                .into_iter()
                .any(|h| h.app == app && h.name.as_ref() == Some(&row.name))
            {
                return Ok(());
            }
            if let Some(why) = reach.stuck(app) {
                return Err(Stop::Said(why));
            }
            if Instant::now() > end {
                return Err(Stop::Said(format!(
                    "{called} did not make it ready in time. Look at the app there, then go on."
                )));
            }
            self.waits(AGAIN)?;
        }
    }

    /// Makes Cloudflare as the rows of this computer want it, and then forgets
    /// what is gone there. It uses the sign-in up.
    fn settles(
        &self,
        reach: &dyn Reach,
        at: Cloudflare,
        computer: &str,
    ) -> Result<Vec<plan::Left>, Stop> {
        let Settled { done, open } = at.settle(&mut Change {
            all: self,
            reach,
            computer,
        });
        self.sign.used(open);
        let left = done.map_err(|no| no.to_string())?;
        let mut gone = Vec::new();
        self.change(|kept| {
            gone = kept.forgets(computer, &left);
            true
        })?;
        // Their plans open no name any more, and their keys go.
        for app in gone {
            if self.of(&app, computer).is_none() {
                if let Err(why) = reach.put(&app) {
                    tracing::warn!(app, why, "addresses: still in the app's plan");
                }
            }
        }
        Ok(left)
    }

    /// The last step: written down first, or a cut here would leave an address
    /// that is open and that the home knows nothing of.
    fn opens(&self, reach: &dyn Reach, app: &str, row: &Row) -> Result<(), Stop> {
        self.step(Step::Outside);
        let is = |is| {
            self.change(|kept| match kept.apps.get_mut(app) {
                Some(r) if r.name == row.name => {
                    r.is = is;
                    true
                }
                _ => false,
            })
        };
        if !is(Is::Open)? {
            return Err(Stop::Said("It was closed meanwhile.".into()));
        }
        let on = &row.computer;
        let called = || self.called(reach, on);
        let no = match reach.ask(on, &Ask::Open { app: app.into() }) {
            Ok(said) => {
                self.remember(on, &said);
                said.no
            }
            Err(no) => Some(no.says(&called())),
        };
        if let Some(why) = no {
            is(Is::Making)?;
            return Err(Stop::Said(sentence(&why)));
        }
        let end = Instant::now() + OUTSIDE;
        self.waits(FIRST)?;
        loop {
            let well = reach.outside(&row.name);
            if well || Instant::now() > end {
                let _ = reach.ask(on, &Ask::Opened { well });
            }
            if well {
                return Ok(());
            }
            if Instant::now() > end {
                return Err(Stop::Said(format!("{} is open, and it did not answer from outside yet. A new name can take some minutes. Daedalus goes on trying.", row.name)));
            }
            self.waits(AGAIN)?;
        }
    }

    /// Closes an app at once, without the internet. What is left at Cloudflare
    /// needs a sign-in. An answer in words: what the person should know of it.
    pub fn close(&self, reach: &dyn Reach, app: &str) -> Result<Option<String>, String> {
        let row = self.kept()?.apps.get(app).cloned();
        let on = match &row {
            Some(row) => Some(row.computer.clone()),
            None => reach.lives(app)?,
        };
        let on = on.ok_or("It has no address on the internet.")?;
        let called = self.called(reach, &on);
        // The front first: it is what a visitor meets.
        let asked = reach.ask(&on, &Ask::Close { app: app.into() });
        let wrote = self.change(|kept| {
            kept.shut(app);
            true
        });
        let said = match asked {
            Ok(said) => {
                self.remember(&on, &said);
                said.no.map(|why| sentence(&why))
            }
            Err(NoAnswer::Away) => Some(format!("{called} cannot be reached now, so this closes as soon as it is back. Until then the address is open if {called} is on and has internet.")),
            Err(old) => Some(old.says(&called)),
        };
        wrote.map_err(|why| {
            format!("{why} {}", said.as_deref().unwrap_or("The address is closed on its computer, and a restart of your home may not know that."))
        })?;
        // The tunnel stops with the last one, in the next look.
        self.look_soon(&on);
        Ok(said)
    }

    /// Takes the names that are closed away at Cloudflare, those of one computer.
    /// It answers once it has begun.
    pub fn sweep(&self, computer: &str) -> Result<impl FnOnce(&Self, &dyn Reach), String> {
        let kept = self.kept()?;
        if !kept.computers.contains_key(computer) {
            return Err("Nothing of this home is left there.".into());
        }
        self.begins(None, computer, Step::Removing)?;
        let Some((at, allowed)) = self.sign.take() else {
            let why = "The sign-in with Cloudflare is over. Sign in again.";
            self.ends(Err(Stop::Said(why.into())));
            return Err(why.into());
        };
        let computer = computer.to_owned();
        Ok(move |this: &Self, reach: &dyn Reach| {
            let _turn = match this.waits_for_turn(&computer) {
                Ok(turn) => turn,
                Err(stop) => return this.ends(Err(stop)),
            };
            if let Err(stop) = this.before_sweep(&at, &allowed, &computer) {
                this.sign.give_back(at, allowed);
                return this.ends(Err(stop));
            }
            let did = this.settles(reach, at, &computer);
            this.ends(did.and_then(|left| match left.first() {
                None => Ok(()),
                Some(no) => Err(Stop::Said(no.why.clone())),
            }));
        })
    }

    fn before_sweep(&self, at: &Cloudflare, allowed: &Allowed, on: &str) -> Result<(), Stop> {
        let kept = self.kept()?;
        let way = kept.computers.get(on).ok_or("It is gone.".to_string())?;
        if !allowed.sees(&way.account.id) {
            return Err(Stop::Said(format!(
                "This sign-in does not see the account {}, where the name is. Sign in to that one.",
                way.account.called()
            )));
        }
        let want = kept.want(on, Whose::random()).filter(|_| way.copied);
        let Some(want) = want else { return Ok(()) };
        let plan = at.plan(&want).map_err(|no| no.to_string())?;
        match plan.tunnel {
            Some(_) => {
                let takes = plan.takes_away().into_iter().map(String::from);
                Err(Stop::Copy(takes.collect()))
            }
            None => Ok(()),
        }
    }

    /// What a person said of the home this one is a copy of. If it still lives,
    /// its words, its tunnels and its names are not ours any more.
    pub fn copy_is(&self, lives: bool) -> Result<(), String> {
        self.change(|kept| {
            let copied = |way: &Way| way.copied;
            if lives {
                kept.computers.retain(|_, way| !copied(way));
                let there = &kept.computers;
                kept.apps.retain(|_, row| there.contains_key(&row.computer));
            }
            for way in kept.computers.values_mut() {
                way.copied = false;
            }
            true
        })?;
        let mut job = self.job.lock_ok();
        if job.as_ref().is_some_and(|j| j.copy.is_some()) {
            *job = None;
        }
        Ok(())
    }

    /// The person read how the last one ended.
    pub fn job_was_read(&self) {
        let mut job = self.job.lock_ok();
        if job.as_ref().is_some_and(|j| j.over) {
            *job = None;
        }
    }
}

impl Kept {
    /// `app` gets this name. One that it had before is left to be taken away.
    fn takes(&mut self, app: &str, row: &Row, mut way: Way) {
        let had = self.apps.get(app).cloned();
        if had.is_some_and(|had| (&had.name, &had.computer) != (&row.name, &row.computer)) {
            self.shut(app);
        }
        if let Some(now) = self.computers.get(&row.computer) {
            way.left.clone_from(&now.left);
        }
        way.left.remove(&row.name);
        self.computers.insert(row.computer.clone(), way);
        self.apps.insert(app.into(), row.clone());
    }

    /// What Cloudflare has no more, after a change that left `left` there. The
    /// apps whose names went.
    fn forgets(&mut self, computer: &str, left: &[plan::Left]) -> Vec<String> {
        let serves = self.on(computer).next().is_some();
        let Some(way) = self.computers.get_mut(computer) else {
            return Vec::new();
        };
        // With no name wanted, what is left may be a domain that was not seen.
        let stays = |name: &String, l: &Left| match serves {
            true => left
                .iter()
                .any(|no| no.name == *name || no.name == l.domain),
            false => !left.is_empty(),
        };
        let mut gone = Vec::new();
        way.left.retain(|name, l| {
            let stays = stays(name, l);
            if !stays {
                gone.push(l.app.clone());
            }
            stays
        });
        if !serves && way.left.is_empty() && way.tunnel.is_none() {
            self.computers.remove(computer);
        }
        gone
    }
}

/// This home's part of one change at Cloudflare.
struct Change<'a> {
    all: &'a Addresses,
    reach: &'a dyn Reach,
    computer: &'a str,
}

impl Change<'_> {
    fn said(&self, said: Result<Said, NoAnswer>) -> Result<Said, String> {
        let called = self.all.called(self.reach, self.computer);
        let said = said.map_err(|no| no.says(&called))?;
        match &said.no {
            Some(why) => Err(sentence(why)),
            None => Ok(said),
        }
    }
}

impl Home for Change<'_> {
    fn want(&mut self, new: Whose) -> Result<Want, String> {
        let mut want = None;
        self.all.change(|kept| {
            let Some(way) = kept.computers.get_mut(self.computer) else {
                return false;
            };
            let first = way.whose.is_none();
            let whose = way.whose.get_or_insert(new).clone();
            want = kept.want(self.computer, whose);
            first
        })?;
        want.ok_or_else(|| "Nothing of this computer is at Cloudflare.".into())
    }

    fn write(&mut self, tunnel: Option<&str>) -> Result<(), String> {
        self.all.change(|kept| {
            let way = kept.computers.get_mut(self.computer);
            way.map(|w| w.tunnel = tunnel.map(Into::into)).is_some()
        })?;
        if tunnel.is_some() {
            self.all.step(Step::Name);
        }
        Ok(())
    }

    fn keep(&mut self, tunnel: &str, key: &str) -> Result<(), String> {
        let ask = Ask::Keep {
            tunnel: tunnel.into(),
            key: key.into(),
        };
        let said = self.reach.ask(self.computer, &ask);
        self.said(said)
            .map(|said| self.all.remember(self.computer, &said))
    }

    fn gone(&mut self) -> Result<(), String> {
        // One that left the home hears nothing, and its tunnel opens nothing
        // once it is deleted.
        if self.reach.name(self.computer).is_none() {
            return Ok(());
        }
        let said = self.reach.ask(self.computer, &Ask::Gone);
        self.said(said)
            .map(|said| self.all.remember(self.computer, &said))
    }
}

/// One word before the domain: a certificate of theirs covers no more.
fn label(text: &str) -> Result<(), String> {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let ends = text.starts_with('-') || text.ends_with('-');
    match !text.is_empty() && text.len() <= 63 && !ends && text.bytes().all(ok) {
        true => Ok(()),
        false => Err("A name has small letters, numbers and dashes, and no dot.".into()),
    }
}

/// Opens `https://name/` as a stranger does: whether our closed door answers.
pub fn answers_outside(name: &str) -> bool {
    let opened = http(true).get(&format!("https://{name}/")).call();
    let Err(ureq::Error::Status(403, page)) = opened else {
        return false;
    };
    let mut text = String::new();
    let read = page.into_reader().take(64 << 10).read_to_string(&mut text);
    read.is_ok() && text.contains(CLOSED)
}

/// As a person reads it: with a capital, and an end.
pub fn sentence(why: &str) -> String {
    let mut all = why.trim().chars();
    let first = all.next().map(|c| c.to_uppercase().to_string());
    let text = first.unwrap_or_default() + all.as_str();
    match text.ends_with(['.', '!', '?']) {
        true => text,
        false => text + ".",
    }
}

impl Account {
    /// What the person is shown where Cloudflare gave no name.
    pub fn called(&self) -> &str {
        match self.name.is_empty() {
            true => &self.id,
            false => &self.name,
        }
    }
}
