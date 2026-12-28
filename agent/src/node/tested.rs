//! The list of tested versions, as this computer has it (the format, and what
//! each case does: agent/pins/README.md).
//!
//! Two copies: the one this agent was built with, and the last one it was
//! given (`<data>/tested-1.signed`, kept as it came and checked again each
//! time it is read). The later one counts. It is asked for once a day, from
//! one address that never changes; the signature is what is trusted.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use daedalus_pins::{List, FORMAT};
use ed25519_dalek::VerifyingKey;

use crate::core::shared::Shared;
use crate::node::update::{fetch_capped, signed, verifying_keys};
use crate::time::{day, epoch_ms, now_rfc3339};
use crate::util::{write_atomic, Access, LockExt, Shutdown};

const BUILT_IN: &str = include_str!("../../../nix/tested/list.json");
/// What a signature of the list covers before the list itself.
const CONTEXT: &[u8] = b"daedalus tested list v1\0";
/// The format is in the name: another one is another file.
const FILE: &str = "tested-1.signed";
const LONGEST: u64 = 4 << 20;

const DAY: Duration = Duration::from_secs(24 * 3600);
const HOUR: Duration = Duration::from_secs(3600);
const LOOK_AT_THE_CLOCK: Duration = Duration::from_secs(300);

/// Why a list that came was thrown away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    NotSigned,
    AnotherKey,
    AnotherFormat,
    Unreadable,
    Older,
}

struct Lists {
    built_in: Arc<List>,
    given: Option<Arc<List>>,
    /// What came last and was thrown away.
    refused: Option<Refused>,
}

/// The signatures, an empty line, the list.
fn open(bytes: &[u8], keys: &[VerifyingKey]) -> Result<List, Refused> {
    let end = bytes.windows(2).position(|w| w == b"\n\n");
    let (head, text) = end.map_or((&bytes[..0], bytes), |at| (&bytes[..at], &bytes[at + 2..]));
    let signatures: Vec<_> = head
        .split(|b| *b == b'\n')
        .filter_map(|line| hex::decode(line).ok().filter(|s| s.len() == 64))
        .collect();
    if signatures.is_empty() {
        return Err(Refused::NotSigned);
    }
    let ours = |s: &Vec<u8>| signed(CONTEXT, text, s, keys).unwrap_or(false);
    if !signatures.iter().any(ours) {
        return Err(Refused::AnotherKey);
    }
    let format = serde_json::from_slice::<serde_json::Value>(text)
        .map_err(|_| Refused::Unreadable)?["format"]
        .as_u64();
    if format.is_some_and(|f| f != u64::from(FORMAT)) {
        return Err(Refused::AnotherFormat);
    }
    List::read(text).map_err(|why| {
        tracing::warn!(why, "the list of tested versions does not read");
        Refused::Unreadable
    })
}

impl Lists {
    fn new(kept: Option<&[u8]>, keys: &[VerifyingKey]) -> Self {
        let built_in = List::read(BUILT_IN.as_bytes()).expect("nix/tested/list.json");
        Self {
            built_in: Arc::new(built_in),
            given: kept.and_then(|b| match open(b, keys) {
                Ok(list) => Some(Arc::new(list)),
                Err(why) => {
                    tracing::warn!(?why, "the kept list of tested versions is not used");
                    None
                }
            }),
            refused: None,
        }
    }

    fn now(&self) -> &Arc<List> {
        let given = self.given.as_ref();
        let later = given.filter(|g| g.made > self.built_in.made);
        later.unwrap_or(&self.built_in)
    }

    /// What came from the internet. True when it is a new one, to be kept.
    fn take(&mut self, bytes: &[u8], keys: &[VerifyingKey]) -> Result<bool, Refused> {
        let came = open(bytes, keys).and_then(|list| match &self.given {
            Some(had) if list.made < had.made => Err(Refused::Older),
            Some(had) if list.made == had.made => Ok(false),
            _ => {
                self.given = Some(Arc::new(list));
                Ok(true)
            }
        });
        self.refused = came.err();
        came
    }

    /// How the list stands on `now`, in a sentence or two for a person.
    fn said(&self, now: &str) -> String {
        let list = self.now();
        let from = day(&list.made).unwrap_or_else(|| list.made.clone());
        let stays = format!("The one of {from} is used.");
        let newest = "The newest list of tested versions";
        match self.refused {
            Some(Refused::NotSigned) => {
                format!("{newest} is not signed, so it was thrown away. {stays}")
            }
            Some(Refused::AnotherKey) => format!(
                "{newest} is signed by someone who is not Daedalus, so it was thrown away. {stays}"
            ),
            Some(Refused::Unreadable) => {
                format!("{newest} cannot be read, so it was thrown away. {stays}")
            }
            Some(Refused::AnotherFormat) => {
                format!("{newest} is for a newer Daedalus, which this computer does not have yet. {stays}")
            }
            Some(Refused::Older) => format!(
                "This computer was given a list of tested versions that is older than the one it \
                 has, so it was thrown away. {stays}"
            ),
            None if list.old(now) => format!(
                "There is no news about tested versions since {from}. Your apps go on as they are."
            ),
            None => format!("The tested versions of apps are those of {from}."),
        }
    }
}

fn file() -> PathBuf {
    crate::core::paths::data_dir().join(FILE)
}

fn lists() -> &'static Mutex<Lists> {
    static LISTS: OnceLock<Mutex<Lists>> = OnceLock::new();
    LISTS.get_or_init(|| {
        let kept = std::fs::read(file()).ok();
        Mutex::new(Lists::new(kept.as_deref(), &keys()))
    })
}

/// The keys a list may be signed with: those of a release.
fn keys() -> Vec<VerifyingKey> {
    verifying_keys().unwrap_or_default()
}

/// The list that counts now.
pub fn list() -> Arc<List> {
    lists().lock_ok().now().clone()
}

/// How it stands, for a person.
pub fn said() -> String {
    lists().lock_ok().said(&now_rfc3339())
}

fn address() -> String {
    format!(
        "https://github.com/{}/releases/download/tested/{FILE}",
        crate::core::config::DEFAULT_REPO
    )
}

/// One look. True when what came was good.
fn look(lists: &Mutex<Lists>, keys: &[VerifyingKey], bytes: &[u8], file: &Path) -> bool {
    match lists.lock_ok().take(bytes, keys) {
        Ok(true) => {
            tracing::info!("a new list of tested versions");
            // Used all the same; the next one is asked for tomorrow.
            if let Err(e) = write_atomic(file, bytes, Access::Inherit) {
                tracing::warn!(error = %e, "the list of tested versions was not kept");
            }
            true
        }
        Ok(false) => true,
        Err(why) => {
            tracing::warn!(?why, "the list of tested versions was thrown away");
            false
        }
    }
}

/// Asks once a day, by the clock on the wall; after a look that failed sooner,
/// and each time later.
pub fn run_loop(_: Arc<Shared>, stop: Shutdown) {
    let mut wait = Duration::from_secs(60);
    let mut again = HOUR;
    while !sleep(&stop, wait) {
        let came = fetch_capped(&address(), LONGEST);
        let good = match came {
            Ok(bytes) => look(lists(), &keys(), &bytes, &file()),
            Err(e) => {
                tracing::info!(error = format!("{e:#}"), "no list of tested versions came");
                false
            }
        };
        wait = if good { DAY } else { again };
        again = if good { HOUR } else { (again * 2).min(DAY) };
    }
}

/// True when stopped. By the clock, which goes on while a computer sleeps; one
/// that was set back waits no longer for it.
fn sleep(stop: &Shutdown, total: Duration) -> bool {
    let now = || epoch_ms(&now_rfc3339()).unwrap_or_default();
    let since = now();
    let mut waited = Duration::ZERO;
    while waited < total {
        let step = (total - waited).min(LOOK_AT_THE_CLOCK);
        if stop.wait(step) {
            return true;
        }
        waited = (waited + step).max(Duration::from_millis(now().saturating_sub(since)));
    }
    stop.is_stopped()
}

#[cfg(test)]
mod tests;
