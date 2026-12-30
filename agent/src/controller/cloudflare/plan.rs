//! What a change does, decided from what the account holds, before anything is
//! touched. Every rule about what is ours is here.

use std::collections::BTreeSet;
use std::fmt;

use super::{Domain, No};

/// Begins the name of every tunnel we make. One without it is never deleted.
const OURS: &str = "daedalus-";

/// The tunnel of a computer, by name.
pub fn named(computer: &str) -> String {
    format!("{OURS}{computer}")
}

/// Where a record points so that a name leads to this tunnel.
pub fn leads_to(tunnel: &str) -> String {
    format!("{tunnel}.cfargotunnel.com")
}

/// The comment of every record we make. A free domain allows 100 characters.
pub fn mark(tunnel: &str) -> String {
    format!("{MARK}, tunnel {tunnel}")
}
const MARK: &str = "Made by Daedalus";

/// How one computer is to be reached, all of it: a name of ours that is not
/// here goes, and with no name at all the tunnel goes too.
pub struct Want<'a> {
    pub account: &'a str,
    pub computer: &'a str,
    /// The tunnel this home made for it, if it did.
    pub tunnel: Option<&'a str>,
    pub names: &'a BTreeSet<String>,
}

/// What stands where our tunnel would.
#[derive(Debug, PartialEq, Eq)]
pub enum Held {
    None,
    Ours {
        id: String,
        name: String,
    },
    /// One of the same name, that this home does not know and that already ran.
    Others,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub zone: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub content: String,
    pub proxied: bool,
    pub comment: String,
}

impl Record {
    fn leads_to(&self, tunnel: &str) -> bool {
        self.kind == "CNAME" && self.content.eq_ignore_ascii_case(&leads_to(tunnel))
    }
    /// Only this may be deleted.
    fn ours(&self, tunnel: &str) -> bool {
        self.leads_to(tunnel) && self.comment == mark(tunnel)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    DeleteName {
        zone: String,
        record: String,
        name: String,
    },
    MakeTunnel {
        name: String,
    },
    MakeName {
        zone: String,
        name: String,
    },
    DeleteTunnel {
        id: String,
        name: String,
    },
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeleteName { name, .. } => write!(f, "delete the name {name}"),
            Self::MakeTunnel { name } => write!(f, "make the tunnel {name}"),
            Self::MakeName { name, .. } => write!(f, "make the name {name}"),
            Self::DeleteTunnel { name, .. } => write!(f, "delete the tunnel {name}"),
        }
    }
}

/// A name that stays as it is, against what was wanted, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub name: String,
    pub why: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// The tunnel that is there already.
    pub tunnel: Option<String>,
    /// In this order.
    pub steps: Vec<Step>,
    pub left: Vec<Left>,
}

/// `domains` and `records` are all of the account's that the key can see.
pub fn plan(want: &Want, domains: &[Domain], held: Held, records: &[Record]) -> Result<Plan, No> {
    let tunnel = match &held {
        Held::Ours { id, .. } => Some(id.as_str()),
        _ => None,
    };
    let ours = |r: &Record| tunnel.is_some_and(|t| r.ours(t));
    let leads = |r: &Record| tunnel.is_some_and(|t| r.leads_to(t));
    let (mut delete, mut make, mut left) = (Vec::new(), Vec::new(), Vec::new());

    for name in want.names {
        let there: Vec<_> = records.iter().filter(|r| r.name == *name).collect();
        // Who made it does not matter: it does what is wanted.
        if there.iter().any(|r| leads(r) && r.proxied) {
            continue;
        }
        match room(name, domains, &there, ours) {
            Err(why) => left.push(Left {
                name: name.clone(),
                why,
            }),
            Ok(zone) => {
                // Ours, with Cloudflare's proxy switched off: made again.
                delete.extend(there);
                make.push(Step::MakeName {
                    zone,
                    name: name.clone(),
                });
            }
        }
    }
    let unwanted = |r: &&Record| ours(r) && !want.names.contains(&r.name);
    delete.extend(records.iter().filter(unwanted));

    let mut steps: Vec<_> = delete
        .iter()
        .map(|r| Step::DeleteName {
            zone: r.zone.clone(),
            record: r.id.clone(),
            name: r.name.clone(),
        })
        .collect();
    if !make.is_empty() && tunnel.is_none() {
        let name = named(want.computer);
        if held == Held::Others {
            return Err(No::NotOurTunnel(name));
        }
        steps.push(Step::MakeTunnel { name });
    }
    steps.extend(make);

    let tunnel = tunnel.map(String::from);
    if let (true, Held::Ours { id, name }) = (want.names.is_empty(), held) {
        let others = records.iter().filter(|r| r.leads_to(&id) && !r.ours(&id));
        let others: Vec<_> = others.collect();
        for r in &others {
            left.push(Left {
                name: r.name.clone(),
                why: format!(
                    "{} leads to this computer's tunnel, and Daedalus did not make it. So the tunnel stays.",
                    r.name
                ),
            });
        }
        if others.is_empty() && name.starts_with(OURS) {
            steps.push(Step::DeleteTunnel { id, name });
        }
    }
    Ok(Plan {
        tunnel,
        steps,
        left,
    })
}

/// The domain to make a name in, or why it cannot be made.
fn room(
    name: &str,
    domains: &[Domain],
    there: &[&Record],
    ours: impl Fn(&Record) -> bool,
) -> Result<String, String> {
    let under = |d: &&Domain| name.ends_with(&format!(".{}", d.name));
    let Some(domain) = domains.iter().filter(under).max_by_key(|d| d.name.len()) else {
        return Err(format!(
            "The domain of {name} is not in this Cloudflare account, or this sign-in may not see it."
        ));
    };
    if let Some(taken) = there.iter().find(|r| !ours(r)) {
        return Err(if taken.comment.starts_with(MARK) {
            format!("{name} leads to another tunnel that Daedalus made. Close it on that computer first, or delete the name at Cloudflare.")
        } else {
            format!("{name} is used by something else. Choose another name.")
        });
    }
    if !domain.answers {
        return Err(format!(
            "{} is in this Cloudflare account, but Cloudflare does not answer for it yet. Finish moving it there first.",
            domain.name
        ));
    }
    Ok(domain.id.clone())
}
