//! Whether this computer slept. Of its two clocks one stands still while a
//! Mac or a Linux computer sleeps, and one runs on; on Windows both run on.
//! So a look that comes late by either of them means it slept, or its
//! programs did not run: what was open before it is not believed.

use std::time::{Duration, Instant, SystemTime};

/// How often it is looked, and how late a look must be.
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
        late(
            self.still - last.still,
            // A clock that was set back says nothing.
            self.on.duration_since(last.on).unwrap_or_default(),
        )
    }
}

fn late(still: Duration, on: Duration) -> bool {
    still.max(on) >= LOOK + LATE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_look_by_either_clock_is_a_sleep() {
        let s = Duration::from_secs;
        assert!(!late(s(1), s(1)));
        // A busy computer.
        assert!(!late(s(3), s(3)));
        // Linux and a Mac, and Windows.
        assert!(late(s(1), s(30)));
        assert!(late(s(30), s(30)));
        // The clock was set back.
        assert!(!late(s(1), s(0)));
        assert!(!Clocks::now().slept());
    }
}
