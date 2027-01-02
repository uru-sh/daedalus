//! The sign-in with Cloudflare, while a person makes one change: in memory, and
//! given back to Cloudflare when that change is done, or soon after nobody
//! looked at it any more.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::Account;
use crate::controller::cloudflare::sign_in::{left_open, Client, Come, SignIn, MAY_BE_OPEN};
use crate::controller::cloudflare::{Cloudflare, Domain};
use crate::util::LockExt;

/// How long a sign-in that no change used is kept.
const UNUSED: Duration = Duration::from_secs(600);
/// Between two looks at whether the person came back.
const LOOK: Duration = Duration::from_millis(300);

/// What a sign-in may change.
#[derive(Clone, Debug, PartialEq)]
pub struct Allowed {
    pub domains: Vec<Domain>,
}

impl Allowed {
    pub fn account_of(&self, domain: &str) -> Option<Account> {
        let found = self.domains.iter().find(|d| d.name == domain)?;
        Some(Account {
            id: found.account.clone(),
            name: found.account_name.clone(),
        })
    }
    pub fn sees(&self, account: &str) -> bool {
        self.domains.iter().any(|d| d.account == account)
    }
}

enum Now {
    Out,
    /// Its page is open somewhere.
    Going {
        page: String,
        /// What the person copied, until it is looked at.
        pasted: Option<String>,
    },
    In {
        at: Cloudflare,
        allowed: Allowed,
        until: Instant,
    },
    /// A change uses it.
    Used,
}

/// As a page reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum SignedIn {
    Out,
    Going { page: String },
    In(Allowed),
    Used,
}

struct Held {
    now: Now,
    /// Which sign-in `now` is: a thread of an older one changes nothing.
    number: u64,
    /// Why the last one came to nothing.
    error: Option<String>,
    /// One of before may still be open at Cloudflare.
    open: Option<String>,
}

pub struct Sign {
    notes: PathBuf,
    held: Arc<Mutex<Held>>,
}

impl Sign {
    pub(super) fn new(dir: &Path) -> Self {
        let old = left_open(dir).unwrap_or_default();
        Self {
            notes: dir.into(),
            held: Arc::new(Mutex::new(Held {
                now: Now::Out,
                number: 0,
                error: None,
                open: (!old.is_empty()).then(|| MAY_BE_OPEN.into()),
            })),
        }
    }

    /// Opens a sign-in. Its page is in `stands`. `pauses`: whether to give up.
    pub(super) fn begin(
        &self,
        client: &Client,
        pauses: impl Fn(Duration) -> bool,
    ) -> Result<(), String> {
        self.end();
        // Of the one before this its port is free only when its thread is over.
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            match SignIn::begin(client, &self.notes) {
                Ok(new) => return self.follow(new, Cloudflare::with),
                Err(why) if Instant::now() > end || pauses(LOOK) => return Err(why),
                Err(_) => {}
            }
        }
    }

    /// Waits for the person, on a thread of its own.
    pub(super) fn follow(
        &self,
        new: SignIn,
        with: impl Fn(crate::controller::cloudflare::Key) -> Cloudflare + Send + 'static,
    ) -> Result<(), String> {
        let number = {
            let mut held = self.held.lock_ok();
            held.number += 1;
            held.error = None;
            held.now = Now::Going {
                page: new.page.clone(),
                pasted: None,
            };
            held.number
        };
        let held = self.held.clone();
        let run = move || {
            let mut sign_in = new;
            let came = loop {
                let pasted = {
                    let mut held = held.lock_ok();
                    let mine = held.number == number;
                    match &mut held.now {
                        Now::Going { pasted, .. } if mine => pasted.take(),
                        _ => return,
                    }
                };
                let was_pasted = pasted.is_some();
                let come = match pasted {
                    Some(address) => sign_in.pasted(&address),
                    None => sign_in.wait(LOOK),
                };
                match come {
                    Ok(Come::NotYet(still)) => sign_in = still,
                    Ok(Come::In(key)) => break Ok(key),
                    Err(why) => break Err(why),
                }
                if was_pasted {
                    held.lock_ok().error = Some("That is not the address of this sign-in. Copy the whole address of the page that did not open: it begins with http://127.0.0.1.".into());
                }
            };
            // Asked before anybody waits for the lock: it takes seconds.
            let now = came.and_then(|key| {
                let at = with(key);
                let domains = at.domains().map_err(|no| no.to_string())?;
                Ok((at, Allowed { domains }))
            });
            let mut held = held.lock_ok();
            if held.number != number {
                return;
            }
            (held.now, held.error) = match now {
                Ok((at, allowed)) => (signed(at, allowed), None),
                Err(why) => (Now::Out, Some(why)),
            };
        };
        let spawned = std::thread::Builder::new()
            .name("sign-in".into())
            .spawn(run);
        spawned.map(|_| ()).map_err(|e| e.to_string())
    }

    /// The address of the page that did not open.
    pub fn paste(&self, address: String) {
        let mut held = self.held.lock_ok();
        held.error = None;
        if let Now::Going { pasted, .. } = &mut held.now {
            *pasted = Some(address);
        }
    }

    /// Given back to Cloudflare, or not waited for any more.
    pub fn end(&self) {
        let mut held = self.held.lock_ok();
        if matches!(held.now, Now::Used) {
            return;
        }
        held.number += 1;
        held.error = None;
        let was = std::mem::replace(&mut held.now, Now::Out);
        // Ending it asks Cloudflare.
        drop(held);
        if let Now::In { at, .. } = was {
            if let Some(open) = at.end() {
                self.held.lock_ok().open = Some(open);
            }
        }
    }

    pub(super) fn forget_unused(&self) {
        let over = match &self.held.lock_ok().now {
            Now::In { until, .. } => Instant::now() > *until,
            _ => false,
        };
        if over {
            self.end();
        }
    }

    /// For one change, which has it alone.
    pub(super) fn take(&self) -> Option<(Cloudflare, Allowed)> {
        let mut held = self.held.lock_ok();
        match std::mem::replace(&mut held.now, Now::Used) {
            Now::In { at, allowed, .. } => Some((at, allowed)),
            other => {
                held.now = other;
                None
            }
        }
    }

    /// The change did not begin, so it is there for the next.
    pub(super) fn give_back(&self, at: Cloudflare, allowed: Allowed) {
        self.held.lock_ok().now = signed(at, allowed);
    }

    /// The change is over. `open`: it could not be ended.
    pub(super) fn used(&self, open: Option<String>) {
        let mut held = self.held.lock_ok();
        held.now = Now::Out;
        held.open = open.or(held.open.take());
    }

    /// How it stands, why the last one failed, and what may be open.
    pub fn stands(&self) -> (SignedIn, Option<String>, Option<String>) {
        let held = self.held.lock_ok();
        let now = match &held.now {
            Now::Out => SignedIn::Out,
            Now::Going { page, .. } => SignedIn::Going { page: page.clone() },
            Now::In { allowed, .. } => SignedIn::In(allowed.clone()),
            Now::Used => SignedIn::Used,
        };
        (now, held.error.clone(), held.open.clone())
    }

    /// The person read that one may be open. Not while there is one: it has its
    /// note beside them.
    pub fn read(&self) {
        let mut held = self.held.lock_ok();
        if !matches!(held.now, Now::Out) {
            return;
        }
        for note in left_open(&self.notes).unwrap_or_default() {
            let _ = std::fs::remove_file(note);
        }
        held.open = None;
    }
}

fn signed(at: Cloudflare, allowed: Allowed) -> Now {
    Now::In {
        at,
        allowed,
        until: Instant::now() + UNUSED,
    }
}
