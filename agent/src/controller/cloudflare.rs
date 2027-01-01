//! Cloudflare's side of a computer's tunnel: the tunnel itself, and one record
//! for each name that leads to it.
//!
//! A change is one reading of what the account holds, one list of steps
//! (plan.rs), the steps, and a second reading. "Closed" is said of what the
//! second one shows, never of what was asked for. There is no memory of a
//! change that was cut off: the next one reads again and does the rest.
//!
//! A record is ours if it carries this computer's own word (`Whose`) and the ID
//! of the tunnel it leads to. Any other is never changed or deleted, whatever its
//! name. A tunnel is ours by the ID that the home wrote down, or by that word in
//! its name, and is deleted only with the word. What the computer is called says
//! nothing: two homes may share an account.
//!
//! The access key lives in a `Key`: it is owned by the one `Cloudflare` that a
//! change uses up, and is never written, logged or shown. Where it comes from,
//! a sign-in (sign_in.rs) or a person who pastes it, is nothing to the rest.
//! One from a sign-in is ended when it is dropped, and until Cloudflare says that
//! it has ended, a file says that it may be open (`sign_in::left_open`).

pub mod look;
pub mod plan;
pub mod sign_in;

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use daedalus_queries::cloudflare::candidate::{record_id, shape_error};
use daedalus_queries::cloudflare::{hex_id, tunnel_id, BODY, HOST};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::util::LockExt;
use plan::{leads_to, mark, Held, Left, Plan, Record, Step, Want, Whose};

/// One request, all of it.
const TIME: Duration = Duration::from_secs(20);
/// Zones and tunnels are asked for in pages of this many: the most `zones` gives.
const PAGE: usize = 50;
/// Records of a domain in one answer. The rest comes with the next.
const RECORDS: usize = 500;

/// An access key to somebody's Cloudflare account.
pub struct Key {
    text: Zeroizing<String>,
    /// How to end it, if a sign-in gave it. One that a person made is theirs.
    ends: Option<sign_in::Ends>,
}

impl Key {
    /// One that a person made and typed in.
    pub fn pasted(text: &str) -> Result<Self, String> {
        match shape_error(text) {
            Some(why) => Err(why.into()),
            None => Ok(Self {
                text: Zeroizing::new(text.trim().into()),
                ends: None,
            }),
        }
    }

    /// Ends it at Cloudflare. If it could not: what that means.
    fn end(&mut self) -> Option<String> {
        self.ends.take()?.end(&self.text)
    }
}

/// If no change was made with it. A crash does not come by here: a release stops
/// at once. The file stays then, as it does after this warning.
impl Drop for Key {
    fn drop(&mut self) {
        if let Some(why) = self.end() {
            tracing::warn!("{why}");
        }
    }
}

/// A domain of the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Domain {
    pub name: String,
    pub id: String,
    pub account: String,
    /// What the account is called, for the person who is asked.
    pub account_name: String,
    /// Cloudflare answers for it. Before that a name made there leads nowhere.
    pub answers: bool,
}

/// Why nothing more was done. What was done stays, and the next run goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    SignInOver,
    NotAllowed,
    TooMany,
    NoAnswer,
    Odd,
    /// The tunnel that is written down has another computer's word in its name.
    Another(String),
    /// Cloudflare's own words.
    Refused(u16, String),
    /// The home could not do its part, in its words.
    Home(String),
}

impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::SignInOver => "Cloudflare does not accept this sign-in, or it has run out. Sign in again.",
            Self::NotAllowed => "This sign-in may not do that at Cloudflare. Sign in again, and allow tunnels, names and the list of domains.",
            Self::TooMany => "Cloudflare was asked too much at once. Wait five minutes, then try again.",
            Self::NoAnswer => "Cloudflare did not answer. Try again: it goes on where it stopped.",
            Self::Odd => "Cloudflare gave an answer that this version of Daedalus does not understand. Nothing more was changed.",
            Self::Another(name) => return write!(f, "The tunnel {name} is written down for this computer, but it was made for another one. Nothing more was changed."),
            Self::Refused(status, said) => return write!(f, "Cloudflare refused ({status}): {said}"),
            Self::Home(why) => why,
        })
    }
}
impl std::error::Error for No {}

/// What the home does in a change. The rows are written where the settings
/// live; the tunnel is run on its own computer (node/way_in/).
pub trait Home {
    /// How it is to be. Asked when this change's turn has come: read earlier, it
    /// could bring back a name that was closed since.
    ///
    /// `new` is the word of a computer that has none yet. The home writes it down
    /// before it answers, so that a tunnel is never there without its word here.
    fn want(&mut self, new: Whose) -> Result<Want, String>;
    /// Writes down which tunnel is this computer's, or that it has none. The word
    /// stays. Nothing more is made at Cloudflare before this is done.
    fn write(&mut self, tunnel: Option<&str>) -> Result<(), String>;
    /// To be reached by this tunnel from now on. The key opens nothing else in
    /// the account.
    fn keep(&mut self, tunnel: &str, key: &str) -> Result<(), String>;
    /// No name leads here any more. Asked before Cloudflare is.
    fn gone(&mut self) -> Result<(), String>;
}

/// What a change came to. Both are for the person to read.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub struct Settled {
    /// Empty: a look afterwards shows all of it as it was wanted.
    pub done: Result<Vec<Left>, No>,
    /// The sign-in could not be ended, and what that means.
    pub open: Option<String>,
}

/// One change at a time: two would each act on what the other has changed.
static ONE: Mutex<()> = Mutex::new(());

/// The account, for one change.
pub struct Cloudflare {
    key: Key,
    base: String,
    http: ureq::Agent,
}

/// What every list and every answer comes in.
#[derive(Deserialize)]
struct Answer {
    result: Option<Value>,
    #[serde(default)]
    result_info: Option<Value>,
}

impl Cloudflare {
    pub fn with(key: Key) -> Self {
        Self::at(format!("https://{HOST}"), key)
    }

    fn at(base: String, key: Key) -> Self {
        let http = http(base.starts_with("https:"));
        Self { key, base, http }
    }

    /// The domains this key can see, by name.
    pub fn domains(&self) -> Result<Vec<Domain>, No> {
        self.zones("")
    }

    fn zones(&self, of: &str) -> Result<Vec<Domain>, No> {
        #[derive(Deserialize)]
        struct Zone {
            id: String,
            name: String,
            status: Option<String>,
            account: Account,
        }
        #[derive(Deserialize)]
        struct Account {
            id: String,
            #[serde(default)]
            name: String,
        }
        let mut all = Vec::new();
        for z in self.pages::<Zone>(&format!("/zones?{of}"))? {
            if !hex_id(&z.id) || !hex_id(&z.account.id) {
                return Err(No::Odd);
            }
            all.push(Domain {
                answers: z.status.as_deref() == Some("active"),
                name: z.name.to_lowercase(),
                id: z.id,
                account: z.account.id,
                account_name: z
                    .account
                    .name
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(80)
                    .collect(),
            });
        }
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }

    /// What it would take, and what stands in the way. Only reads.
    pub fn plan(&self, want: &Want) -> Result<Plan, No> {
        let known = want.tunnel.as_deref();
        if !hex_id(&want.account) || known.is_some_and(|id| !tunnel_id(id)) {
            return Err(No::Odd);
        }
        let mut domains = self.zones(&format!("account.id={}&", want.account))?;
        domains.retain(|d| d.account == want.account);
        let held = self.tunnel(want)?;
        let mut records = Vec::new();
        for d in &domains {
            records.extend(self.records(d)?);
        }
        Ok(plan::plan(want, &domains, held, &records))
    }

    /// Makes the account as the home wants it, and the home as the account is.
    /// It uses the key up, and ends the sign-in it came from.
    pub fn settle(mut self, home: &mut impl Home) -> Settled {
        let _turn = ONE.lock_ok();
        let done = self.change(home);
        let open = self.key.end();
        Settled { done, open }
    }

    /// Without a change. What it means if the sign-in could not be ended.
    pub fn end(mut self) -> Option<String> {
        self.key.end()
    }

    fn change(&self, home: &mut impl Home) -> Result<Vec<Left>, No> {
        let want = &mut home.want(Whose::random()).map_err(No::Home)?;
        if want.names.is_empty() {
            home.gone().map_err(No::Home)?;
        }
        let first = self.plan(want)?;
        write_down(first.tunnel.map(|t| t.id), want, home)?;
        let mut refused = BTreeMap::new();
        for step in &first.steps {
            match step {
                Step::MakeTunnel { name } => {
                    let id = self.make_tunnel(&want.account, name)?;
                    write_down(Some(id), want, home)?;
                }
                Step::MakeName { zone, name } => {
                    let id = want.tunnel.as_deref().ok_or(No::Odd)?;
                    match self.make_name(zone, name, id, &want.whose) {
                        // Of this name alone. The others are made all the same.
                        Err(no @ No::Refused(..)) => {
                            refused.insert(name.clone(), no.to_string());
                        }
                        done => done?,
                    }
                }
                Step::DeleteName { zone, record, .. } => {
                    self.delete_name(zone, record, &want.whose)?;
                }
                // Only when a look shows that its names are gone.
                Step::DeleteTunnel { .. } => {}
            }
        }

        let now = self.plan(want)?;
        let mut left = now.left;
        for step in now.steps {
            match step {
                Step::MakeTunnel { .. } => {}
                Step::MakeName { name, .. } => {
                    let why = refused.remove(&name);
                    let why = why.unwrap_or_else(|| {
                        format!("{name} was made, and Cloudflare does not show it. Try again.")
                    });
                    left.push(Left::new(&name, why));
                }
                Step::DeleteName { name, .. } => {
                    let why = format!("{name} is still at Cloudflare. Try again in a few minutes.");
                    left.push(Left::new(&name, why));
                }
                // The plan has it after the names. One of them is still there.
                Step::DeleteTunnel { .. } if !left.is_empty() => {}
                Step::DeleteTunnel { id, name } => {
                    let path = format!("/accounts/{}/cfd_tunnel/{id}", want.account);
                    let said = match self.delete(&path) {
                        Err(No::Refused(_, said)) => format!(" It said: {said}"),
                        done => done.map(|()| String::new())?,
                    };
                    // Its yes alone is not enough to forget the tunnel.
                    match self.tunnel(want)? {
                        None => write_down(None, want, home)?,
                        Some(_) => left.push(Left::new(&name, format!("The names are gone, and the tunnel {name} is still there. Cloudflare deletes it only when no computer is connected to it. Try again in a few minutes.{said}"))),
                    }
                }
            }
        }
        // Nobody runs a tunnel that no name leads to.
        if let (true, Some(id)) = (now.serves, &want.tunnel) {
            let key = self.tunnel_key(&want.account, id)?;
            home.keep(id, &key).map_err(No::Home)?;
        }
        Ok(left)
    }

    /// The tunnel this home wrote down, whatever it is called now, or else the one
    /// with our word: a run of ours was cut off before it heard the ID.
    ///
    /// Both are looked for in the list. "Gone" is then an empty one, and not a
    /// number of an error that their papers do not give.
    fn tunnel(&self, want: &Want) -> Result<Option<Held>, No> {
        #[derive(Deserialize)]
        struct Found {
            id: String,
            name: String,
            deleted_at: Option<String>,
            config_src: Option<String>,
        }
        let find = |of: &str, is: &dyn Fn(&Found) -> bool| {
            let all = format!(
                "/accounts/{}/cfd_tunnel?is_deleted=false&{of}",
                want.account
            );
            let found = self.pages::<Found>(&all)?.into_iter();
            let mut found = found.filter(|t| t.deleted_at.is_none() && tunnel_id(&t.id));
            Ok(found.find(is).map(|t| Held {
                local: t.config_src.is_none_or(|c| c == "local"),
                id: t.id,
                name: t.name,
            }))
        };
        if let Some(id) = &want.tunnel {
            let known = find(&format!("uuid={id}&"), &|t| t.id == *id)?;
            match known {
                Some(t) if want.whose.is_not_of(&t.name) => return Err(No::Another(t.name)),
                Some(t) => return Ok(Some(t)),
                None => {}
            }
        }
        find("", &|t| want.whose.made(&t.name))
    }

    /// Every record of a domain, however many answers it takes.
    fn records(&self, domain: &Domain) -> Result<Vec<Record>, No> {
        let mut all = Vec::new();
        let mut cursor = String::new();
        loop {
            let path = format!("/zones/{}/dns_records?per_page={RECORDS}", domain.id);
            let url = ureq::get(&format!("{}{path}", self.url())).query("cursor", &cursor);
            let answer = self.send("GET", url.url(), None)?;
            for r in read::<Vec<Shown>>(answer.result)? {
                all.push(r.record(&domain.id)?);
            }
            let info = answer.result_info.unwrap_or_default();
            match info["cursor"].as_str().filter(|c| !c.is_empty()) {
                None => return Ok(all),
                Some(same) if same == cursor => return Err(No::Odd),
                Some(more) => cursor = more.into(),
            }
        }
    }

    fn make_tunnel(&self, account: &str, name: &str) -> Result<String, No> {
        // `local`: what it carries is said on the computer, not in the account.
        let body = json!({"name": name, "config_src": "local"});
        let made = self.ask(
            "POST",
            &format!("/accounts/{account}/cfd_tunnel"),
            Some(body),
        )?;
        let made = made.result.unwrap_or_default();
        let id = made["id"].as_str().filter(|id| tunnel_id(id));
        id.map(Into::into).ok_or(No::Odd)
    }

    fn make_name(&self, zone: &str, name: &str, tunnel: &str, whose: &Whose) -> Result<(), No> {
        let body = json!({
            "type": "CNAME", "name": name, "content": leads_to(tunnel),
            "proxied": true, "ttl": 1, "comment": mark(tunnel, whose),
        });
        self.ask("POST", &format!("/zones/{zone}/dns_records"), Some(body))?;
        Ok(())
    }

    /// Read once more just before: somebody may have changed it since.
    fn delete_name(&self, zone: &str, record: &str, whose: &Whose) -> Result<(), No> {
        let path = format!("/zones/{zone}/dns_records/{record}");
        let now = match self.ask("GET", &path, None) {
            Err(No::Refused(404, _)) => return Ok(()),
            now => read::<Shown>(now?.result)?.record(zone)?,
        };
        match now.ours(whose) {
            true => self.delete(&path),
            false => Ok(()),
        }
    }

    /// What is gone already is as good as deleted.
    fn delete(&self, path: &str) -> Result<(), No> {
        match self.ask("DELETE", path, None) {
            Ok(_) | Err(No::Refused(404, _)) => Ok(()),
            Err(no) => Err(no),
        }
    }

    fn tunnel_key(&self, account: &str, id: &str) -> Result<Zeroizing<String>, No> {
        let path = format!("/accounts/{account}/cfd_tunnel/{id}/token");
        read(self.ask("GET", &path, None)?.result).map(Zeroizing::new)
    }

    /// A list that is counted in pages. The last one is not full.
    fn pages<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>, No> {
        let mut all = Vec::new();
        for page in 1.. {
            let path = format!("{path}per_page={PAGE}&page={page}");
            let more: Vec<T> = read(self.ask("GET", &path, None)?.result)?;
            let last = more.len() < PAGE;
            all.extend(more);
            if last {
                break;
            }
        }
        Ok(all)
    }

    fn url(&self) -> String {
        format!("{}/client/v4", self.base)
    }

    fn ask(&self, method: &str, path: &str, body: Option<Value>) -> Result<Answer, No> {
        self.send(method, &format!("{}{path}", self.url()), body)
    }

    /// One request, sent once. Not every answer says `success`: a deleted
    /// record's does not.
    fn send(&self, method: &str, url: &str, body: Option<Value>) -> Result<Answer, No> {
        let bearer = Zeroizing::new(format!("Bearer {}", *self.key.text));
        let to = self.http.request(method, url).set("Authorization", &bearer);
        let sent = match body {
            Some(body) => to.send_json(body),
            None => to.call(),
        };
        let answer = match sent {
            Ok(r) => json_of(r)?,
            Err(ureq::Error::Status(401, _)) => return Err(No::SignInOver),
            Err(ureq::Error::Status(403, _)) => return Err(No::NotAllowed),
            Err(ureq::Error::Status(429, _)) => return Err(No::TooMany),
            Err(ureq::Error::Status(500.., _) | ureq::Error::Transport(_)) => {
                return Err(No::NoAnswer)
            }
            Err(ureq::Error::Status(status, r)) => {
                let answer = json_of(r).unwrap_or_default();
                return Err(No::Refused(status, self.said(&answer)));
            }
        };
        if answer["success"] == false {
            return Err(No::Refused(200, self.said(&answer)));
        }
        serde_json::from_value(answer).map_err(|_| No::Odd)
    }

    /// The first thing Cloudflare says is wrong, short and without a secret:
    /// this very key, which no pattern knows, and what looks like one.
    fn said(&self, answer: &Value) -> String {
        let words = answer["errors"][0]["message"].as_str();
        let words = words.unwrap_or("it did not say why");
        let words = daedalus_redact::redact(&words.replace(self.key.text.as_str(), "…"));
        words
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect()
    }
}

/// A record as Cloudflare shows it.
#[derive(Deserialize)]
struct Shown {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    content: Option<String>,
    proxied: Option<bool>,
    comment: Option<String>,
}

impl Shown {
    fn record(self, zone: &str) -> Result<Record, No> {
        if !record_id(&self.id) {
            return Err(No::Odd);
        }
        Ok(Record {
            zone: zone.into(),
            id: self.id,
            name: self.name.to_lowercase(),
            kind: self.kind,
            content: self.content.unwrap_or_default(),
            proxied: self.proxied == Some(true),
            comment: self.comment.unwrap_or_default(),
        })
    }
}

/// Only what is not written there already.
fn write_down(now: Option<String>, want: &mut Want, home: &mut impl Home) -> Result<(), No> {
    if now != want.tunnel {
        home.write(now.as_deref()).map_err(No::Home)?;
        want.tunnel = now;
    }
    Ok(())
}

/// Only to where it is told: no way round by a redirect.
pub(in crate::controller) fn http(https_only: bool) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .tls_connector(crate::os::tls())
        .user_agent(crate::http::USER_AGENT)
        .https_only(https_only)
        .redirects(0)
        .timeout(TIME)
        .build()
}

fn json_of(r: ureq::Response) -> Result<Value, No> {
    if (300..400).contains(&r.status()) {
        return Err(No::Odd);
    }
    let mut body = Zeroizing::new(Vec::new());
    let read = r.into_reader().take(BODY as u64).read_to_end(&mut body);
    read.map_err(|_| No::NoAnswer)?;
    serde_json::from_slice(&body).map_err(|_| No::Odd)
}

/// A list that is not there is no empty list.
fn read<T: DeserializeOwned>(result: Option<Value>) -> Result<T, No> {
    serde_json::from_value(result.ok_or(No::Odd)?).map_err(|_| No::Odd)
}

#[cfg(test)]
pub(in crate::controller) mod tests;
