//! Cloudflare's side of a computer's tunnel: the tunnel `daedalus-<computer>`,
//! and one record for each name that leads to it.
//!
//! A change is one reading of what the account holds, one list of steps
//! (plan.rs), and the steps. There is no memory of a change that was cut off:
//! the next reading finds what is there, and does the rest.
//!
//! A record is ours if it leads to this very tunnel and carries this tunnel's
//! mark. Any other is never changed or deleted, whatever its name.
//!
//! The access key lives in a `Key`: it is owned by the one `Cloudflare` that a
//! change uses up, and is never written, logged or shown. Where it comes from,
//! a sign-in (sign_in.rs) or a person who pastes it, is nothing to the rest.

pub mod look;
pub mod plan;
pub mod sign_in;

use std::io::Read;
use std::time::Duration;

use daedalus_queries::cloudflare::candidate::{record_id, shape_error};
use daedalus_queries::cloudflare::{hex_id, tunnel_id, BODY, HOST};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use plan::{leads_to, mark, named, Held, Left, Plan, Record, Step, Want};

/// One request, all of it.
const TIME: Duration = Duration::from_secs(20);
/// Zones and tunnels are asked for in pages of this many: the most `zones` gives.
const PAGE: usize = 50;
/// Records of a domain in one answer. The rest comes with the next.
const RECORDS: usize = 500;

/// An access key to somebody's Cloudflare account.
pub struct Key(Zeroizing<String>);

impl Key {
    /// One that a person made and typed in.
    pub fn pasted(text: &str) -> Result<Self, String> {
        match shape_error(text) {
            Some(why) => Err(why.into()),
            None => Ok(Self(Zeroizing::new(text.trim().into()))),
        }
    }
}

/// What `cloudflared` runs a tunnel with. It opens nothing else in the account.
pub struct Tunnel {
    pub id: String,
    pub key: Zeroizing<String>,
}

/// A domain of the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Domain {
    pub name: String,
    pub id: String,
    pub account: String,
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
    /// Cloudflare's own words.
    Refused(u16, String),
    /// A tunnel of this name that already ran, and that this home does not know.
    NotOurTunnel(String),
    /// The names are gone. The tunnel is not.
    TunnelStays(String),
}

impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::SignInOver => "Cloudflare does not accept this sign-in, or it has run out. Sign in again.",
            Self::NotAllowed => "This sign-in may not do that at Cloudflare. Sign in again, and allow tunnels, DNS and the list of domains.",
            Self::TooMany => "Cloudflare was asked too much at once. Wait five minutes, then try again.",
            Self::NoAnswer => "Cloudflare did not answer. Try again: it goes on where it stopped.",
            Self::Odd => "Cloudflare gave an answer that this version of Daedalus does not understand. Nothing more was changed.",
            Self::Refused(status, said) => return write!(f, "Cloudflare refused ({status}): {said}"),
            Self::NotOurTunnel(name) => return write!(f, "This Cloudflare account already has a tunnel {name} that this home did not make. Delete it at Cloudflare, or give this computer another name."),
            Self::TunnelStays(said) => return write!(f, "The names are gone, and the tunnel is still there. Cloudflare deletes it only when no computer is connected to it. Try again in a few minutes. It said: {said}"),
        })
    }
}
impl std::error::Error for No {}

/// What a change came to.
pub struct Settled {
    /// To run, if any name leads to it. Keep the ID before the key is handed
    /// on: a tunnel that already ran is known as ours by its ID alone.
    pub tunnel: Option<Tunnel>,
    pub left: Vec<Left>,
}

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
        }
        let mut all = Vec::new();
        for z in self.pages::<Zone>("/zones?")? {
            if !hex_id(&z.id) || !hex_id(&z.account.id) {
                return Err(No::Odd);
            }
            all.push(Domain {
                answers: z.status.as_deref() == Some("active"),
                name: z.name.to_lowercase(),
                id: z.id,
                account: z.account.id,
            });
        }
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }

    /// What it would take, and what stands in the way. Only reads.
    pub fn plan(&self, want: &Want) -> Result<Plan, No> {
        if !hex_id(want.account) || want.tunnel.is_some_and(|id| !tunnel_id(id)) {
            return Err(No::Odd);
        }
        let mut domains = self.domains()?;
        domains.retain(|d| d.account == want.account);
        let held = self.tunnel(want)?;
        let mut records = Vec::new();
        for d in &domains {
            records.extend(self.records(d)?);
        }
        plan::plan(want, &domains, held, &records)
    }

    /// Makes the account as `want` says. It uses the key up.
    pub fn settle(self, want: &Want) -> Result<Settled, No> {
        let Plan {
            mut tunnel,
            steps,
            left,
        } = self.plan(want)?;
        for step in &steps {
            match step {
                Step::MakeTunnel { name } => tunnel = Some(self.make_tunnel(want.account, name)?),
                Step::MakeName { zone, name } => {
                    let id = tunnel.as_deref().ok_or(No::Odd)?;
                    self.make_name(zone, name, id)?;
                }
                Step::DeleteName { zone, record, .. } => {
                    self.delete(&format!("/zones/{zone}/dns_records/{record}"))?;
                }
                Step::DeleteTunnel { id, .. } => {
                    let gone = self.delete(&format!("/accounts/{}/cfd_tunnel/{id}", want.account));
                    gone.map_err(|no| match no {
                        No::Refused(_, said) => No::TunnelStays(said),
                        no => no,
                    })?;
                    tunnel = None;
                }
            }
        }
        // Nobody runs a tunnel that no name leads to.
        let tunnel = match tunnel.filter(|_| !want.names.is_empty()) {
            None => None,
            Some(id) => Some(self.with_key(want.account, id)?),
        };
        Ok(Settled { tunnel, left })
    }

    /// The tunnel this home knows, or else the one of this computer's name.
    fn tunnel(&self, want: &Want) -> Result<Held, No> {
        #[derive(Deserialize)]
        struct Found {
            id: String,
            name: String,
            status: Option<String>,
            deleted_at: Option<String>,
        }
        let all = format!("/accounts/{}/cfd_tunnel", want.account);
        if let Some(id) = want.tunnel {
            match self.ask("GET", &format!("{all}/{id}"), None) {
                Ok(a) => {
                    let t: Found = read(a.result)?;
                    if t.deleted_at.is_none() {
                        return Ok(Held::Ours {
                            id: id.into(),
                            name: t.name,
                        });
                    }
                }
                Err(No::Refused(404, _)) => {}
                Err(no) => return Err(no),
            }
        }
        let name = named(want.computer);
        let found = self.pages::<Found>(&format!("{all}?is_deleted=false&"))?;
        let mut found = found
            .into_iter()
            .filter(|t| t.name == name && t.deleted_at.is_none());
        Ok(match found.next() {
            None => Held::None,
            // A run of ours was cut off before anybody had its key.
            Some(t) if t.status.as_deref() == Some("inactive") && tunnel_id(&t.id) => {
                Held::Ours { id: t.id, name }
            }
            Some(_) => Held::Others,
        })
    }

    /// Every record of a domain, however many answers it takes.
    fn records(&self, domain: &Domain) -> Result<Vec<Record>, No> {
        #[derive(Deserialize)]
        struct Found {
            id: String,
            name: String,
            #[serde(rename = "type")]
            kind: String,
            content: Option<String>,
            proxied: Option<bool>,
            comment: Option<String>,
        }
        let mut all = Vec::new();
        let mut cursor = String::new();
        loop {
            let path = format!("/zones/{}/dns_records?per_page={RECORDS}", domain.id);
            let url = ureq::get(&format!("{}{path}", self.url())).query("cursor", &cursor);
            let answer = self.send("GET", url.url(), None)?;
            for r in read::<Vec<Found>>(answer.result)? {
                if !record_id(&r.id) {
                    return Err(No::Odd);
                }
                all.push(Record {
                    zone: domain.id.clone(),
                    id: r.id,
                    name: r.name.to_lowercase(),
                    kind: r.kind,
                    content: r.content.unwrap_or_default(),
                    proxied: r.proxied == Some(true),
                    comment: r.comment.unwrap_or_default(),
                });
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

    fn make_name(&self, zone: &str, name: &str, tunnel: &str) -> Result<(), No> {
        let body = json!({
            "type": "CNAME", "name": name, "content": leads_to(tunnel),
            "proxied": true, "ttl": 1, "comment": mark(tunnel),
        });
        self.ask("POST", &format!("/zones/{zone}/dns_records"), Some(body))?;
        Ok(())
    }

    /// What is gone already is as good as deleted.
    fn delete(&self, path: &str) -> Result<(), No> {
        match self.ask("DELETE", path, None) {
            Ok(_) | Err(No::Refused(404, _)) => Ok(()),
            Err(no) => Err(no),
        }
    }

    fn with_key(&self, account: &str, id: String) -> Result<Tunnel, No> {
        let path = format!("/accounts/{account}/cfd_tunnel/{id}/token");
        let key: String = read(self.ask("GET", &path, None)?.result)?;
        let key = Zeroizing::new(key);
        Ok(Tunnel { id, key })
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
        let bearer = Zeroizing::new(format!("Bearer {}", *self.key.0));
        let to = self.http.request(method, url).set("Authorization", &bearer);
        let sent = match body {
            Some(body) => to.send_json(body),
            None => to.call(),
        };
        let answer = json_of(sent.map_err(refused)?)?;
        if answer["success"] == false {
            return Err(No::Refused(200, said(&answer)));
        }
        serde_json::from_value(answer).map_err(|_| No::Odd)
    }
}

/// Only to where it is told: no way round by a redirect.
fn http(https_only: bool) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .tls_connector(crate::os::tls())
        .user_agent(crate::http::USER_AGENT)
        .https_only(https_only)
        .redirects(0)
        .timeout(TIME)
        .build()
}

fn refused(e: ureq::Error) -> No {
    match e {
        ureq::Error::Status(401, _) => No::SignInOver,
        ureq::Error::Status(403, _) => No::NotAllowed,
        ureq::Error::Status(429, _) => No::TooMany,
        ureq::Error::Status(500.., _) | ureq::Error::Transport(_) => No::NoAnswer,
        ureq::Error::Status(status, r) => {
            No::Refused(status, said(&json_of(r).unwrap_or_default()))
        }
    }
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

/// The first thing Cloudflare says is wrong, short and without a secret.
fn said(answer: &Value) -> String {
    let words = answer["errors"][0]["message"].as_str();
    let words = daedalus_redact::redact(words.unwrap_or("it did not say why"));
    words
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}

/// A list that is not there is no empty list.
fn read<T: DeserializeOwned>(result: Option<Value>) -> Result<T, No> {
    serde_json::from_value(result.ok_or(No::Odd)?).map_err(|_| No::Odd)
}

#[cfg(test)]
mod tests;
