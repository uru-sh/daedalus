//! What a change does, decided from what the account holds, before anything is
//! touched. Every rule about what is ours is here.

use std::collections::BTreeSet;
use std::fmt;

use sha2::{Digest, Sha256};

use super::Domain;

/// Begins the name of every tunnel we make.
const OURS: &str = "daedalus-";
const MARK: &str = "Made by Daedalus";
const TUNNELS: &str = ".cfargotunnel.com";

/// This one computer of this one home, in a word that says neither. Two of one
/// name in one account differ in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whose(String);

impl Whose {
    /// Of two IDs that never change: with another one, nothing at Cloudflare is
    /// ours any more. So neither is a name, nor a key that is changed at times.
    pub fn of(home: &str, computer: &str) -> Self {
        let both = Sha256::digest(format!("{home}\n{computer}"));
        Self(hex::encode(&both[..8]))
    }

    /// The name of its tunnel. A person reads the computer's in it.
    pub fn named(&self, computer: &str) -> String {
        format!("{OURS}{computer}-{}", self.0)
    }

    /// Whether a tunnel of this name was made for it, whatever the computer was
    /// called then.
    pub fn made(&self, tunnel: &str) -> bool {
        made_by_us(tunnel) && tunnel.ends_with(&format!("-{}", self.0))
    }
}

pub fn made_by_us(tunnel: &str) -> bool {
    tunnel.starts_with(OURS)
}

/// Where a record points so that a name leads to this tunnel.
pub fn leads_to(tunnel: &str) -> String {
    format!("{tunnel}{TUNNELS}")
}

/// The comment of every record we make. A free domain allows 100 characters.
pub fn mark(tunnel: &str, whose: &Whose) -> String {
    format!("{MARK}, tunnel {tunnel}, for {}", whose.0)
}

/// How one computer is to be reached, all of it: a name of ours that is not
/// here goes, and with no name at all the tunnel goes too.
pub struct Want {
    pub account: String,
    pub computer: String,
    pub whose: Whose,
    /// The tunnel this home wrote down for it.
    pub tunnel: Option<String>,
    pub names: BTreeSet<String>,
    /// Every domain of this account in which the home may have a name, those
    /// that are closed now too.
    pub domains: BTreeSet<String>,
}

/// The tunnel that is there already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub name: String,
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
    /// The tunnel it leads to.
    fn tunnel(&self) -> Option<String> {
        let to = self.content.to_ascii_lowercase();
        let id = to.strip_suffix(TUNNELS).filter(|_| self.kind == "CNAME")?;
        Some(id.into())
    }
    /// Only this may be deleted. The tunnel need not be there any more.
    pub fn ours(&self, whose: &Whose) -> bool {
        self.tunnel()
            .is_some_and(|t| self.comment == mark(&t, whose))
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

/// What stays as it is, against what was wanted, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// A name, a domain or a tunnel.
    pub name: String,
    pub why: String,
}

impl Left {
    pub fn new(name: &str, why: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            why: why.into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub tunnel: Option<Held>,
    /// A wanted name leads to it now.
    pub serves: bool,
    /// In this order.
    pub steps: Vec<Step>,
    pub left: Vec<Left>,
}

/// `domains` and `records` are all of the account's that the key can see.
pub fn plan(want: &Want, domains: &[Domain], tunnel: Option<Held>, records: &[Record]) -> Plan {
    let ours = |r: &Record| r.ours(&want.whose);
    let leads = |r: &Record| {
        r.tunnel()
            .is_some_and(|t| tunnel.as_ref().is_some_and(|h| h.id == t))
    };
    // As Cloudflare writes them: with a capital, a name of ours would look unwanted.
    let small =
        |all: &BTreeSet<String>| -> BTreeSet<_> { all.iter().map(|n| n.to_lowercase()).collect() };
    let names = small(&want.names);
    let (mut delete, mut make, mut left) = (Vec::new(), Vec::new(), Vec::new());
    let mut serves = false;

    for name in &names {
        let there: Vec<_> = records.iter().filter(|r| r.name == *name).collect();
        // Who made it does not matter: it does what is wanted.
        if there.iter().any(|r| leads(r) && r.proxied) {
            serves = true;
            continue;
        }
        match room(name, domains, &there, ours) {
            Err(why) => left.push(Left::new(name, why)),
            Ok(zone) => {
                // Ours, with Cloudflare's proxy switched off or to a tunnel that
                // is gone: made again.
                delete.extend(there);
                make.push(Step::MakeName {
                    zone,
                    name: name.clone(),
                });
            }
        }
    }
    let unwanted = || records.iter().filter(|r| !names.contains(&r.name));
    delete.extend(unwanted().filter(|r| ours(r)));
    let theirs: Vec<_> = unwanted().filter(|r| leads(r) && !ours(r)).collect();
    left.extend(theirs.iter().map(|r| {
        Left::new(&r.name, format!("{} still leads to this computer's tunnel. Daedalus did not make that record, or somebody changed its comment, so it stays. If it should go, delete it at Cloudflare.", r.name))
    }));

    // What cannot be seen is not known to be empty.
    let seen = |d: &String| domains.iter().any(|s| s.name == *d);
    let known = small(&want.domains);
    let unseen: Vec<_> = known.iter().filter(|d| !seen(d)).collect();
    left.extend(unseen.iter().map(|d| {
        Left::new(d, format!("This sign-in does not see {d}, so a name in it may still lead to this computer. Sign in again and allow that domain too."))
    }));

    let mut steps: Vec<_> = delete
        .iter()
        .map(|r| Step::DeleteName {
            zone: r.zone.clone(),
            record: r.id.clone(),
            name: r.name.clone(),
        })
        .collect();
    if !make.is_empty() && tunnel.is_none() {
        steps.push(Step::MakeTunnel {
            name: want.whose.named(&want.computer),
        });
    }
    steps.extend(make);

    if let (true, Some(Held { id, name })) = (names.is_empty(), &tunnel) {
        if !want.whose.made(name) {
            left.push(Left::new(
                name,
                format!("Daedalus did not make the tunnel {name}, so it stays."),
            ));
        } else if domains.is_empty() {
            left.push(Left::new(name, format!("This sign-in sees no domain, so names may still lead to the tunnel {name}, and it stays. Sign in again and allow your domains.")));
        } else if left.is_empty() {
            steps.push(Step::DeleteTunnel {
                id: id.clone(),
                name: name.clone(),
            });
        }
    }
    Plan {
        tunnel,
        serves,
        steps,
        left,
    }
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
    if !one_word(&name[..name.len() - domain.name.len() - 1]) {
        return Err(format!("{name} cannot be used. In front of {} goes one word of the letters a to z, numbers and hyphens, like photos.{0}.", domain.name));
    }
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

fn one_word(label: &str) -> bool {
    let fits = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (1..=63).contains(&label.len())
        && label.bytes().all(fits)
        && !label.starts_with('-')
        && !label.ends_with('-')
}
