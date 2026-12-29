//! What agent 0.50 says and keeps of the line, beside the newer fields: one
//! relay, and a note with room for one way. Read where the newer are missing,
//! and written so that an agent of 0.50 at the other end, or one that takes
//! this computer's place after an update went back, still finds its home.
//!
//! **Goes** with the other two `before.rs` when no computer runs 0.50 any more
//! (core/src/net/SPEC.md, Agent 0.50).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use daedalus_core::meeting::signed::Bytes32;
use daedalus_core::net::line::Relay;
use serde::{Deserialize, Serialize};

use crate::util::{write_atomic, Access, LockExt};

const TALKS: &str = "line-talks.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    /// `address/1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
}

impl Before {
    pub fn new(note: String, relays: &[Relay]) -> Self {
        let first = relays.first();
        Self {
            note: Some(note),
            relay: first.map(|r| r.url.clone()),
            pass: first.and_then(|r| r.pass.clone()),
        }
    }

    pub fn relays(&self) -> Vec<Relay> {
        let url = self.relay.clone().into_iter();
        let pass = &self.pass;
        url.map(|url| Relay {
            url,
            pass: pass.clone(),
        })
        .collect()
    }
}

/// The computers that once spoke `line/2`: nothing for them is sent in the
/// clear again (core/src/net/SPEC.md, What still goes in the clear).
#[derive(Default)]
pub struct Talks {
    /// None: in memory alone.
    file: Option<PathBuf>,
    now: Mutex<Spoke>,
}

#[derive(Default)]
struct Spoke {
    keys: HashSet<Bytes32>,
    /// The file is there and cannot be read: any of them may have.
    unknown: bool,
    unwritten: bool,
}

impl Talks {
    pub fn open(dir: &Path) -> Self {
        let file = dir.join(TALKS);
        let mut now = Spoke::default();
        match std::fs::read(&file) {
            Ok(text) => match serde_json::from_slice(&text) {
                Ok(keys) => now.keys = keys,
                Err(_) => now.unknown = true,
            },
            Err(e) => now.unknown = e.kind() != std::io::ErrorKind::NotFound,
        }
        if now.unknown {
            tracing::error!(file = %file.display(), "line: cannot be read, so no computer is asked for its models in the clear");
        }
        Self {
            file: Some(file),
            now: Mutex::new(now),
        }
    }

    pub fn has(&self, key: &[u8; 32]) -> bool {
        let now = self.now.lock_ok();
        now.unknown || now.keys.contains(&Bytes32(*key))
    }

    pub fn add(&self, key: &[u8; 32]) {
        let mut now = self.now.lock_ok();
        // A file that nobody could read is not written over.
        if now.unknown || (!now.keys.insert(Bytes32(*key)) && !now.unwritten) {
            return;
        }
        let Some(file) = &self.file else {
            return;
        };
        let text = serde_json::to_vec(&now.keys).expect("keys serialise");
        let kept = write_atomic(file, &text, Access::Private);
        now.unwritten = kept.is_err();
        if let Err(e) = kept {
            tracing::warn!(error = %e, "line: not kept");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_spoke_the_newer_line_is_never_forgotten() {
        let dir = std::env::temp_dir().join(format!("line-talks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(TALKS);
        let _ = std::fs::remove_file(&file);
        let (a, b) = ([1; 32], [2; 32]);
        let talks = Talks::open(&dir);
        assert!(!talks.has(&a));
        talks.add(&a);
        assert!(talks.has(&a) && !talks.has(&b));
        let again = Talks::open(&dir);
        assert!(again.has(&a) && !again.has(&b));

        // Damaged: it may have been anyone, and it stays as it is.
        std::fs::write(&file, "{").unwrap();
        let damaged = Talks::open(&dir);
        damaged.add(&a);
        assert!(damaged.has(&a) && damaged.has(&b));
        assert_eq!(std::fs::read(&file).unwrap(), b"{");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
