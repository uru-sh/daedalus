//! What happened on this computer's lines: the last events, in memory alone,
//! for whoever asks why one ended. No address is ever in it.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::util::LockExt;

/// How many are kept.
const EVENTS: usize = 200;

/// Why a line is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// This computer slept: nothing from before is believed.
    Slept,
    /// No way to the other computer was left.
    NoWay,
    /// The other computer did not answer the beat.
    Silent,
    /// Nothing came from it any more.
    Lost,
    /// The other side hung up.
    Theirs,
    /// This side did.
    Ours,
    /// It may no longer speak.
    Refused,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Slept => "this computer slept",
            Self::NoWay => "no way to the other computer was left",
            Self::Silent => "the other computer did not answer",
            Self::Lost => "nothing came from the other computer",
            Self::Theirs => "the other computer hung up",
            Self::Ours => "this computer hung up",
            Self::Refused => "the computer may no longer speak",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// Milliseconds since 1970.
    pub at: u64,
    /// Which line since the start; 0 is of none of them.
    pub line: u64,
    pub what: String,
}

/// One story for the process, whichever of its ends a line is of.
static STORY: Mutex<Kept> = Mutex::new(Kept::new());

struct Kept {
    lines: u64,
    events: VecDeque<Event>,
}

impl Kept {
    const fn new() -> Self {
        Self {
            lines: 0,
            events: VecDeque::new(),
        }
    }
    fn tell(&mut self, line: u64, what: String) {
        if self.events.len() == EVENTS {
            self.events.pop_front();
        }
        let at = crate::time::unix().as_millis() as u64;
        self.events.push_back(Event { at, line, what });
    }
}

/// The number of a new line.
pub fn line() -> u64 {
    let mut kept = STORY.lock_ok();
    kept.lines += 1;
    kept.lines
}

pub fn tell(line: u64, what: impl Into<String>) {
    let what = what.into();
    tracing::debug!(line, what, "line");
    STORY.lock_ok().tell(line, what);
}

/// The last things that happened on this process's lines, oldest first.
pub fn all() -> Vec<Event> {
    STORY.lock_ok().events.iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_events_stay() {
        let mut kept = Kept::new();
        for n in 0..EVENTS + 5 {
            kept.tell(1, format!("{n}"));
        }
        assert_eq!(kept.events.len(), EVENTS);
        assert_eq!(kept.events[0].what, "5");
    }
}
