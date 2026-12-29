//! Whether this computer slept. Of its two clocks one stands still while a
//! Mac or a Linux computer sleeps, and one runs on: a sleep is what they
//! differ by. A computer that was only too busy to run its programs was awake,
//! and its lines still work. On Windows both clocks run on, so there a look
//! that comes as late as nobody waits for an answer is a sleep.

use std::time::{Duration, Instant, SystemTime};

use super::watch::ANSWER;

/// How often it is looked, and by how much the clocks must differ.
pub const LOOK: Duration = Duration::from_secs(1);
const LATE: Duration = Duration::from_secs(3);

pub struct Clocks {
    still: Instant,
    on: SystemTime,
}

impl Clocks {
    pub fn now() -> Self {
        Self {
            still: Instant::now(),
            on: crate::time::wall(),
        }
    }

    /// Looks again, `LOOK` after the last time: whether it slept between.
    pub fn slept(&mut self) -> bool {
        let last = std::mem::replace(self, Self::now());
        slept(
            self.still - last.still,
            // A clock that was set back says nothing. One that was set forward
            // by `LATE` looks like a sleep: the lines are made anew, once.
            self.on.duration_since(last.on).unwrap_or_default(),
        )
    }
}

fn slept(still: Duration, on: Duration) -> bool {
    on.saturating_sub(still) >= LATE || still >= LOOK + ANSWER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sleep_is_not_a_computer_that_was_busy() {
        let s = Duration::from_secs;
        assert!(!slept(s(1), s(1)));
        // Too busy to run its programs, for 2 and for 7 seconds.
        assert!(!slept(s(3), s(3)));
        assert!(!slept(s(8), s(8)));
        // The others have given up by then.
        assert!(slept(s(9), s(9)));
        // Linux and a Mac, and Windows.
        assert!(slept(s(1), s(4)));
        assert!(slept(s(1), s(30)));
        assert!(slept(s(30), s(30)));
        // The clock was set back.
        assert!(!slept(s(1), s(0)));
        assert!(!Clocks::now().slept());
    }
}
