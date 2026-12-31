//! What a change does, decided from what the account holds, before anything is
//! touched. Every rule about what is ours is here.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::Domain;

/// How a tunnel's name and a record's comment begin, for people to read. What is
/// ours is told by the word (`Whose`) alone, so it stays ours when the product
/// gets another name.
const OURS: &str = concat!(daedalus_names::home!(), "-");
const BY: &str = "Made by ";
const MARK: &str = concat!("Made by ", daedalus_names::product!());
const TUNNELS: &str = ".cfargotunnel.com";

/// One random word for each computer that has a tunnel. The home keeps it in its
/// settings, in that computer's row beside the tunnel's ID, for as long as the
/// row is there: with another word, nothing at Cloudflare is ours any more. It
/// is no secret.
///
/// A copy of a home has the same one. If its first computer still lives, the
/// copy takes a new word and forgets the tunnel's ID; see `Plan::takes_away`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Whose(String);

impl Whose {
    pub fn random() -> Self {
        let mut b = [0u8; 8];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
        Self(hex::encode(b))
    }

    /// The word in a tunnel's name, whatever the computer was called then.
    fn of(tunnel: &str) -> Option<Self> {
        let (_, word) = tunnel.rsplit_once('-')?;
        Self::try_from(word.to_string()).ok()
    }

    /// The name of its tunnel. A person reads the computer's in it.
    pub fn named(&self, computer: &str) -> String {
        format!("{OURS}{computer}-{}", self.0)
    }

    pub fn made(&self, tunnel: &str) -> bool {
        Self::of(tunnel).as_ref() == Some(self)
    }

    /// Made for another computer, or for another home.
    pub fn is_not_of(&self, tunnel: &str) -> bool {
        Self::of(tunnel).is_some_and(|w| w != *self)
    }
}

impl TryFrom<String> for Whose {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Self, Self::Error> {
        let fits = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        match word.len() == 16 && word.bytes().all(fits) {
            true => Ok(Self(word)),
            false => Err("not the word of a computer"),
        }
    }
}

impl From<Whose> for String {
    fn from(whose: Whose) -> Self {
        whose.0
    }
}

/// Where a record points so that a name leads to this tunnel.
pub fn leads_to(tunnel: &str) -> String {
    format!("{tunnel}{TUNNELS}")
}

/// The comment of every record we make. A free domain allows 100 characters.
pub fn mark(tunnel: &str, whose: &Whose) -> String {
    format!("{MARK}{}", mark_ends(tunnel, whose))
}

fn mark_ends(tunnel: &str, whose: &Whose) -> String {
    format!(", tunnel {tunnel}, for {}", whose.0)
}

/// How one computer is to be reached, all of it: a name of ours that is not
/// here goes, and with no name at all the tunnel goes too.
pub struct Want {
    /// Where its tunnel is, if it has one: in another account it is not found,
    /// and would be forgotten.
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
    /// What it carries is said on the computer, not in the account.
    pub local: bool,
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
        self.comment.starts_with(BY)
            && self
                .tunnel()
                .is_some_and(|t| self.comment.ends_with(&mark_ends(&t, whose)))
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

impl Plan {
    /// The names and the tunnel that would be gone after it.
    ///
    /// For a home that came back from a copy: the first one may still live, and
    /// has the same word. If there is a `tunnel`, show this list and ask before
    /// the first change; with an empty list too, or both would run that tunnel.
    pub fn takes_away(&self) -> Vec<&str> {
        let again = |gone: &String| {
            let made = |s: &Step| matches!(s, Step::MakeName { name, .. } if name == gone);
            self.steps.iter().any(made)
        };
        let gone = self.steps.iter().filter_map(|s| match s {
            Step::DeleteName { name, .. } if !again(name) => Some(name.as_str()),
            Step::DeleteTunnel { name, .. } => Some(name.as_str()),
            _ => None,
        });
        gone.collect()
    }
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

    if let (true, Some(Held { id, name, .. })) = (names.is_empty(), &tunnel) {
        if !want.whose.made(name) {
            left.push(Left::new(name, format!("The tunnel {name} does not have a name that Daedalus gives, so it stays. If it should go, delete it at Cloudflare.")));
        } else if domains.is_empty() {
            left.push(Left::new(name, format!("This sign-in sees no domain, so names may still lead to the tunnel {name}, and it stays. Sign in again and allow your domains.")));
        } else if left.is_empty() {
            steps.push(Step::DeleteTunnel {
                id: id.clone(),
                name: name.clone(),
            });
        }
    }
    if let (false, Some(Held { name, local, .. })) = (names.is_empty(), &tunnel) {
        if want.whose.made(name) && !local {
            left.push(Left::new(name, format!("Somebody changed the tunnel {name} to be managed at Cloudflare, so rules made there may decide what a visitor reaches. Delete it at Cloudflare and try again: Daedalus makes a new one.")));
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
