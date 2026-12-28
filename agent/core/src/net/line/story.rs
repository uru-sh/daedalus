//! What happened on this computer's lines: the last events, in memory alone,
//! for whoever asks why one ended. No address is ever in it.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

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

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    /// Milliseconds since 1970.
    pub at: u64,
    /// Which line since the start; 0 is of none of them.
    pub line: u64,
    pub what: String,
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.at, self.line, self.what)
    }
}

#[derive(Clone, Default)]
pub struct Story(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    lines: u64,
    events: VecDeque<Event>,
}

impl Story {
    /// The number of a new line.
    pub fn line(&self) -> u64 {
        let mut kept = self.0.lock_ok();
        kept.lines += 1;
        kept.lines
    }

    pub fn tell(&self, line: u64, what: impl Into<String>) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let event = Event {
            at: now.map_or(0, |t| t.as_millis() as u64),
            line,
            what: what.into(),
        };
        tracing::debug!(line, what = event.what, "line");
        let mut kept = self.0.lock_ok();
        if kept.events.len() == EVENTS {
            kept.events.pop_front();
        }
        kept.events.push_back(event);
    }

    pub fn all(&self) -> Vec<Event> {
        self.0.lock_ok().events.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_events_stay() {
        let story = Story::default();
        assert_eq!((story.line(), story.line()), (1, 2));
        for n in 0..EVENTS + 5 {
            story.tell(1, format!("{n}"));
        }
        let all = story.all();
        assert_eq!(all.len(), EVENTS);
        assert_eq!(all[0].what, "5");
    }
}
